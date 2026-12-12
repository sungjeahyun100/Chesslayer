# 상태 기반 저장의 Rust 타입과 복원 계약

**설계 확정, 미구현** · [Goal 01 조사](SAVE_STATE_AUDIT.md) 기준 커밋 `1add71a`

신규 원정의 **다음 입력을 받을 수 있는 현재 상태**를 Rust가 직접 내보내고 복원한다. 동일한 규칙에서 같은 다음 명령을 주면 성공·거부, 상태 전이, 난수 소비, 효과 순서와 다음 선택지가 같아야 한다. 시작 직후, 복원 직후, 성공한 명령·디버거 조작의 확정 직후가 저장 경계다. 후속 입력을 기다리는 시점도 포함한다.

이 문서는 새 형식만 규정한다. v32를 포함한 과거 명령 봉투의 읽기·변환·재생·병행 지원은 설계 범위에서 제외한다. 현재 [WASM 저장 어댑터](../../crates/chesslayer-web/src/lib.rs)와 기존 슬롯은 그대로 동작한다. 독립 리플레이도 이 계약 밖이다.

| 타입 | 생산자 → 소비자 | 책임과 수명 |
| --- | --- | --- |
| [`Snapshot`](../../crates/chesslayer/src/game/snapshot.rs) | Rust 조회 → UI | 안개 적용, 더미 정렬, 합법 후보, 강화 표시 등 현재 화면용 투영. 저장·탐색 입력으로 받지 않는다. |
| [`GameSave`](#game) | `Game` → Rust 복원 | 원정과 현재 판, 비공개 상태, 다음 입력과 미래 추첨에 필요한 전체 값. 브라우저는 불투명한 문자열로 보관한다. |
| [`BattleSave`](#battle) | `Battle` → Rust 복원 | 원정에 의존하지 않고 한 판을 복원한다. 대기판·결투 원본도 같은 타입을 쓴다. |
| [`BattleSearchRequest`](#search) | Rust → Worker의 Rust | 한 번의 추천에 필요한 전투 데이터와 확정된 평가 문맥. 재개 슬롯에 쓸 수 없다. |

[강화 이력](#history) · [방문과 결투](#nodes) · [대기 선택](#choices) · [디버거](#debug) · [RNG](#rng) · [복원 순서](#restore) · [대조 체크리스트](#checklist)

## 1. 공개 API와 형식

다음은 `chesslayer`의 고유 메서드 서명이다. 아래 Rust 타입 블록은 한데 모아 읽을 수 있게 모듈 경로·가시성·Serde 속성을 생략한 필드 명세다. 실제 타입과 변환은 각 절에서 지정한 소유 모듈에 둔다.

```text
Game::export_state(&self) -> GameSave
Game::restore_state(state: GameSave) -> Result<Self, SaveError>
Battle::export_state(&self) -> BattleSave
Battle::restore_state(state: BattleSave) -> Result<Self, SaveError>
```

- `export_state`는 읽기 전용이다. 등록된 제품 세션에서는 항상 내보낼 수 있도록 생성·발동 시점에 정책과 정의의 키를 확보한다. 내보낼 때 함수 주소를 비교하거나 현재 판으로 출처를 추정하지 않는다.
- 각 소유자는 자기 타입의 `export_state(&self) -> XxxSave`와 `restore_state(state: XxxSave, ctx: &RestoreContext) -> Result<Self, SaveError>`를 구현한다. `ctx`는 검증한 모드·현재 등록부와 오류 경로만 빌린다. 무작위 추첨이나 실행 중인 `Game` 변경 권한이 없다. 문맥이 필요 없는 값 타입은 이를 생략한다.
- 루트는 하위 변환을 조합하고 경계 간 일관성을 검사한다. `chesslayer-web`은 JSON 입출력, 슬롯 종류 확인과 오류 전달을 맡는다. `web`은 저장 내부 필드를 읽거나 규칙을 복제하지 않는다. `chessembly`의 보드 API는 그대로 쓴다.

### Rust 모듈별 구현 위치

아래 경로는 `chesslayer` 크레이트 기준이다. 공개 저장 타입은 `save`에서 다시 내보낸다. 하위 타입은 해당 소유자가 생성과 검증을 모두 맡는다.

| 소유 모듈 | 관리하는 타입과 경계 |
| --- | --- |
| `save` | `SaveHeader`, `SaveError`, 내부 `RestoreContext`와 공통 인코딩. 콘텐츠별 분기를 두지 않는다. |
| `game`, `game::progression`, `map`, `content::endless` | `GameSave` 조합, 원정 자원과 진행 이력, `TraversalSave`, `ActMapSave`, `ScalingSave` |
| `game::roster`, `game::inventory`, `game`, `cards` | 영입 커서, `InventorySave`, `CardRunSave`, `CardCombatSave` |
| `game::nodes`, `game::rewards`, `game::shop`, `game::debugger` | 노드 조합·방문 수명·결투 문맥, 후보와 수령 상태, 상점, 디버거 설정과 진입 사본 |
| `modes`와 각 부대 모듈 | `ModeSave` 분기, 부대별 방문·서비스·보상·휴식·결투 종료. 복수귀 이벤트의 현행 모듈 경로는 `game::events`이고 소스는 `modes/avenger/events/`에 있다. |
| `battle`과 `battle::{combat_state, layers, capture, timed_effects, specials::boss}` | 판·로스터·턴·목표 조합과 정적 정책 연결, 능력치·레이어·포획·시간 효과·보스 |
| `battle::mechanics` 및 하위 모듈, `battle::abilities`, `battle::cell_effects` | 상태·사용권·자원·사격·두 큐, 발동 정의 연결, 칸 효과 |
| `game::enemy_turn`, `ai::intent`, `ai`, `content` | 원정의 예고 진행과 요청 구성, 내부 슬롯, 탐색 요청 검증·추천, `RngSave` 변환 |

### 공통 타입

```rust
use std::collections::{BTreeMap as Map, BTreeSet as Set};
use std::num::NonZeroU64;
use serde_json::Value;

struct SaveHeader {
    schema_version: u32,
    game_version: String,
    ruleset_id: String,
    game_mode: String,
}

enum SaveError {
    Decode { path: String, reason: String },
    UnsupportedSchema { found: u32, expected: u32 },
    RulesetMismatch { found: String, expected: String },
    MissingDefinition { path: String, registry: String, id: String },
    DuplicateId { path: String, id: String },
    InvalidReference { path: String, id: String },
    InvalidState { path: String, reason: String },
    InvalidRng { path: String },
    InvalidProgram { path: String, piece: Option<PieceKey>, layer: Option<LayerId> },
}

type PieceId = u32;
type CardId = u32;
type NodeId = u32;
type PlayerId = u16;
type LayerId = u16;
type Cell = u8;
struct PieceKey(String);
struct EncounterKey(String);
struct CardKey(String);
struct RelicKey(String);
struct ItemKey(String);
struct StatusKey(String);
struct EventKey(String);
struct AbilityKey(String);
struct ActiveKey(String);
struct CellEffectKey(String);
struct UpgradeKey(String);
```

### 형식과 호환성 판정

1. 신규 상태 형식은 `schema_version = 1`, 최초 규칙 식별자는 `ruleset_id = "chesslayer-r1"`로 시작한다. 두 값이 각각 엔진 상수와 정확히 같을 때만 호환된다. 먼저 스키마, 다음으로 규칙을 검사한다. JSON 경계에서는 본문 해석 전에 헤더를 읽고, 타입을 직접 받는 두 복원 API도 같은 검사를 한다. 헤더 없는 입력은 `Decode`다.
2. 필드·태그·인코딩 계약 변경은 스키마를, 같은 데이터에서 결과가 달라지는 규칙·정의·ID 의미·추첨 순서·RNG 변경은 규칙 식별자를 갱신한다. 양쪽이 바뀌면 둘 다 갱신한다. `game_version`은 저장한 게임의 배포 버전으로 진단에만 쓴다. 버전 문자열 비교나 별도 모드 리비전 판정은 없다.
3. `game_mode`는 부대 ID(`avenger`, `hero`)다. 등록 여부와 본문·중첩 전투의 소유자 일치는 데이터 검증에 속한다. 미등록 모드는 `MissingDefinition`, 등록된 다른 부대의 본문이나 잘못된 슬롯 종류는 `InvalidState`다. `RunMode`와 세션 종류는 별도 값이다.
4. 각 저장 타입은 값을 소유하고 `Serialize + Deserialize`를 구현한다. JSON은 필드명과 명시적으로 고정한 snake_case 태그를 쓴다. enum은 `type`으로 구분하고 내용이 있을 때만 `data`를 둔다. 키 타입은 문자열 하나로 표현한다. 모든 구조체 필드는 필수이며 `Option`의 없음은 명시적 `null`이다. 알 수 없는 필드·태그, 중복 키, 필수 필드 누락, 범위를 벗어난 정수를 묵인하지 않는다.
5. `Vec`은 실행 순서·중복을 그대로 둔다. `Map`은 키순 `[[key,value],…]`, `Set`은 정렬된 고유 원소 배열이다. 중복은 컬렉션으로 변환하기 전에 검사한다. 키 정렬은 ID 값 기준이다. 크기·카운터는 고정 폭으로 쓰고 `usize` 변환은 범위를 검사한다. 일반 `u64/i64`는 부호 규칙에 맞는 10진 문자열, [RNG](#rng)는 16진 문자열이다. JS 수치 변환을 거치지 않는다.

### 정의를 찾는 규칙

| 참조 | 저장하는 키와 복원 위치 |
| --- | --- |
| 모드·정책·노드 | [`modes::definition`](../../crates/chesslayer/src/modes/mod.rs)에서 모드, 테크트리, 노드 처리기, 카드·유물·상점·보상·이벤트·경로 정책을 연결한다. 전투의 정책 키와 적 예고의 출처는 별도로 보존한다. |
| 기물·몬스터·레이어·행마 | 전역 [`PieceDefinition.key`](../../crates/chesslayer/src/content/pieces/mod.rs) → 현재 `PieceType`. 레이어는 종류와 그 안의 명시적 `LayerId` 쌍이다. 초기 레이어도 유효하다. 행마 원문, `Program`, `Arc`, 이미지·카탈로그는 저장하지 않는다. |
| 조우 | 모드 안의 [`EncounterDefinition.id`](../../crates/chesslayer/src/content/encounters/definition.rs). 지도·기습·고정 명세·시뮬레이터 모두 ID로 찾은 뒤 현재 런타임 핸들로 바꾼다. 시뮬레이터 전용 등록 범위는 해당 세션에만 연다. |
| 카드·유물·상태·이벤트·아이템·칸 효과 | 고정된 `CardKind`, `Relic`, `StatusId`, `EventKind`의 문자열 키, `ItemDefinition.id`, `CellEffectId`를 해당 등록부에서 검증한다. 모드 한정 항목은 허용 범위도 검사한다. 현재 추첨 가능 목록을 전체 정의 목록으로 쓰지 않는다. |
| 강화·능력 | [테크트리](../../crates/chesslayer/src/modes/tech_tree.rs)의 강화 키는 여러 종류에서 쓰인다. 영구 종류부터 역순으로 `(목적 종류, UpgradeEdge.key)`를 찾아 이전 종류로 이동한다. 발동 정의의 `AbilityId`와 능동 능력의 `ActiveAbilityId` 키(`custom:` 포함)는 구분한다. 사용 기록은 키의 존재를, 대기 능력은 당시 정의의 출처까지 검사한다. |

모든 조회는 유일해야 한다. 누락은 예를 들어 `MissingDefinition { path: "current.map.nodes[4].encounter", registry: "avenger.encounters", id: … }`로 실패한다. 중복 등록은 `DuplicateId`다. 첫 항목 대체, 표시명 비교, 모르는 항목 삭제, 문자열 누수로 `'static` 생성은 금지한다. **정적 정의에 배열 위치를 쓰지 않는다.** 인스턴스 ID, 저장된 그래프의 노드 ID, 판의 칸 번호, 순서가 보존된 대기열의 커서는 동적 상태다.

<a id="game"></a>

## 2. 원정과 소유자

[`Game`](../../crates/chesslayer/src/game.rs)에는 원정 조합에 필요한 값만 둔다. `GameStateSave` 한 개가 한 시점이다. [디버거](#debug)만 같은 타입으로 진입 시점을 하나 더 가진다.

```rust
struct GameSave {
    header: SaveHeader,
    current: GameStateSave,
    checkpoint: Option<Box<GameStateSave>>,
}
struct GameStateSave {
    session: SessionSave,
    mode: RunMode,
    campaign_route: RouteSave,
    seed: u32,
    floor: u32,
    final_battle: bool,
    phase: RunPhase,
    progress: ProgressSave,
    mode_state: ModeSave,
    map: ActMapSave,
    traversal: TraversalSave,
    endless_scaling: Option<ScalingSave>,
    resources: ResourcesSave,
    inventory: InventorySave,
    next_recruit_id: PieceId,
    card_state: Option<CardRunSave>,
    nodes: NodeStatesSave,
    battle: BattleSave,
    enemy: EnemyTurnSave,
    rng: RngSave,
    history: RunHistorySave,
}
enum SessionSave { Run, Simulator, Debugger(Box<DebugSave>) }
enum RunMode { Campaign, Endless }
enum RunPhase { Map, Combat, Reward, Treasure, Rest, Victory, Defeat, Event, Shop }
enum RouteSave { Automatic { encounter_count: u32 } }
struct ProgressSave {
    highest_floor: u8, unlocked_squads: Vec<String>,
    final_unlocked: bool, final_defeated: bool,
}
enum ModeSave { Avenger(CustomState), Hero(CustomState) }
enum CustomState { Absent, Present(Value) }
struct ResourcesSave {
    relics: Vec<RelicKey>,
    carried_health: Map<PieceId, (i32, i32)>,
    carried_attack: Map<PieceId, i32>,
    ppongtta_piece: Option<PieceId>,
    gold: u32, ammo: Option<u32>,
    reinforcement_used: bool, hunger_protection_used: bool,
}
struct InventorySave { quantities: Map<ItemKey, u32> }
```

- `session`이 일반 원정, 시뮬레이터, 디버거를 결정한다. 시뮬레이터는 종료 보드까지 유지한다. 세션을 복원하는 데 초기 설정 사본이나 명령열이 필요하지 않다. `progress`는 현재 원정 안의 진행도다. 복원하면서 브라우저 계정 진행도로 덮어쓰지 않는다.
- `modes/avenger`와 `modes/hero`가 각각 `ModeSave`의 자기 분기를 변환·검증한다. 현재 두 모드의 기본값은 `Absent`다. `Present`는 디버거가 주입할 수 있는 기존 `mode_state` 원본 JSON을 유지하며 JSON null도 구별한다. 모드의 `snapshot_view` 출력은 넣지 않는다. 새 모드 고유 상태는 해당 모듈에 타입을 정의하고 이 경계에서 연결한다.
- 유물은 시작 유물을 포함한 획득 순서로 유지한다. 이월 체력은 (현재, 최대) 쌍이다. 탄약 없음과 0, 지정 대상과 아직 정하지 않음을 구별한다. [인벤토리](../../crates/chesslayer/src/game/inventory.rs)는 수량만 보유한다. [영입](../../crates/chesslayer/src/game/roster.rs)용 다음 ID는 제거·교체 뒤에도 원래 커서를 쓴다. 로스터 복사본을 원정에 추가하지 않는다.

### 지도와 진행

```rust
struct ActMapSave { rows: u32, nodes: Vec<MapNodeSave> }
struct MapNodeSave {
    id: NodeId, row: u32, lane: u32, kind: NodeKind,
    encounter: Option<EncounterKey>, relic: Option<RelicKey>, next: Vec<NodeId>,
}
enum NodeKind { Combat, Elite, Rest, Treasure, Boss, Event, Shop }
struct TraversalSave {
    current_node: Option<NodeId>, path: Vec<NodeId>, completed: Vec<NodeId>,
    last_cleared_node: Option<NodeId>, last_counted_node: Option<NodeId>,
    cleared_stages: u64, bosses_defeated: u32,
}
struct ScalingSave {
    stage: u64, extra_pieces: u32, health: i32, attack: i32,
    modifiers: Vec<ModifierKey>, special: Option<SpecialKey>,
}
enum ModifierKey {
    IronFormation, EliteTroops, Reinforcements, BattleReady,
    RoyalGuard, ReinforcedArmor, Berserker, TacticalDoctrine,
}
enum SpecialKey { ReinforcedBoss, ReinforcedElite, MixedArmy, DangerousFormation }
```

- [지도](../../crates/chesslayer/src/map.rs)는 기습·강제 노드가 반영된 현재 그래프를 저장한다. `id`는 이 지도 안에서 고유하며 현행 엔진의 `nodes[id]` 조건을 검사한다. 행·레인, 간선 대상·중복·순환, 경로의 참조와 연결, 현재·완료·마지막 노드를 검사한다. 시뮬레이터 단일 노드, 디버거 점프와 커스텀 지도는 각 진입 계약을 따른다.
- [진행](../../crates/chesslayer/src/game/progression.rs)의 승리 직후 계수와 보상 종료·재방문은 서로 다른 시점이다. 경로 길이로 횟수를 계산하지 않는다. 현재 층과 최종전 여부도 따로 둔다. `Automatic.encounter_count`는 이후 층 생성에 쓰이는 풀의 길이다. 신규 형식은 같은 규칙의 현재 카탈로그 길이를 검증한다. 풀의 순서, 조우의 수치 핸들이 예고 시드에 미치는 영향도 `ruleset_id` 계약에 포함한다.
- [무한 원정](../../crates/chesslayer/src/content/endless.rs)은 확정된 수정자 순서와 특수 규칙의 의미를 저장한다. 특수 규칙 없음은 `None`이다. 현재 `special`의 표시 문구와 `Modifier`의 표시용 직렬화는 소유 모듈에서 명시적 키로 변환한다. 배치와 능력치 보정을 다시 적용하지 않는다.

### 카드

```rust
struct CardSave { id: CardId, kind: CardKey }
struct CardRunSave {
    deck: Vec<CardSave>, next_card_id: CardId, cards_burned: u32,
    combat: CardCombatSave,
}
struct CardCombatSave {
    draw: Vec<CardSave>, hand: Vec<CardSave>, discard: Vec<CardSave>,
    exhausted: Vec<CardSave>, cost_overrides: Map<CardId, u32>,
    draw_locked: bool, turn_rule: CardTurnRule,
}
enum CardTurnRule { Standard, FreshFive }
```

`CardRunState`는 영구 덱과 발급 상태, [`CardCombat`](../../crates/chesslayer/src/cards.rs)은 네 더미와 비용·턴 상태를 소유한다. 카드 미사용 모드만 `card_state = None`이다. 영구 덱과 전투 더미는 같은 ID를 공유할 수 있다. 덱 내부와 네 더미 전체에서 각각 중복을 검사하고 공통 ID의 종류와 비용 변경 대상, 다음 ID 범위를 확인한다. 드로우는 벡터 끝에서 뽑는다. 정렬·셔플·첫 드로우를 하지 않는다. 마나는 전투에, 카드가 빌리는 RNG는 원정에 있다.

<a id="history"></a>

### 최소 진행 이력

```rust
struct RunHistorySave { log: Vec<String>, upgrades: Vec<UpgradeRecord> }
struct UpgradeRecord { source: UpgradeSource, id: PieceId, target: PieceKey }
enum UpgradeSource { Rest, Reward }
```

`Game` 소유 `RunHistory`에 최근 로그(현행 최대 60개)와 강화 기록 한 벡터를 둔다. [휴식](../../crates/chesslayer/src/game/nodes/rest.rs)의 `RestUpgrade`와 [보상](../../crates/chesslayer/src/game/rewards.rs)의 `ClaimUpgrade`가 성공했을 때만 각각 `Rest`, `Reward`를 같은 명령의 확정 사본에 한 번 추가한다. 거부·조회·재개 시 추가하지 않는다. 승격, 임시 강화, 이벤트·상점 강화, 개발자 교체, 영웅 전용 진화는 제외한다. 공용 강화 함수나 로그 문구에서 추론하지 않는다.

벡터 순서가 확정 순서다. 같은 기물의 반복과 합류 직전 경로를 보존하고 층 이동·사망·교체 때 잘라내지 않는다. 새 원정은 빈 벡터, 복원·디버거 재시작은 해당 시점의 벡터로 교체한다. `PlayerPiece.upgrades`는 규칙용 계보다. 화면 항목은 `UpgradeView { id: PieceId, target: PieceType }`로 정의한다.

| Rust가 `Snapshot`에 투영할 필드 | 순서를 유지하는 필터와 출력 |
| --- | --- |
| `upgrade_history` | `Rest`만 → `Vec<UpgradeView>` |
| `reward_upgrade_history` | `Rest`와 `Reward` 모두 → `Vec<UpgradeView>` |

대상 키는 현재 등록부의 숫자 종류로 투영한다. [저장 훅](../../web/src/game/useRunStorage.ts)의 `JSON.parse(saved).commands` 의존을 이 두 조회로 대체하는 계약이다. 화면은 기물 ID별로 순서를 유지한다. 디버거·시뮬레이터의 기존 빈 표시 정책은 유지한다. 전체 명령이나 두 필터 결과를 저장하지 않는다.

<a id="nodes"></a>

## 3. 노드와 방문 중인 이벤트

[`NodeStates`](../../crates/chesslayer/src/game/nodes/mod.rs)는 각 소유자의 상태를 동시에 보관한다. 현재 화면 하나로 줄이면 지도에서 다시 여는 보상, 방문 완료 결과, 영웅 이벤트 상점이 사라진다. 보물은 지도 노드의 `relic`에 있다.

```rust
struct NodeStatesSave {
    reward: RewardSave, shop: ShopSave, hero_rest: HeroRestSave,
    event: EventStateSave, duel: Option<DuelSave>,
}
struct RewardSave {
    node: Option<NodeId>, offers: Vec<RewardOfferSave>,
    upgrades_claimed: u32, next_id: u64,
}
struct RewardOfferSave { id: u64, reward: RewardValue, claimed: bool }
enum RewardValue {
    Card(CardKey), Relic(RelicKey), Hero(HeroRewardSave), DebugItem(ItemStack),
}
enum HeroRewardSave { GrowthItem(ItemStack), Recruit(PieceKey) }
struct ItemStack { id: ItemKey, quantity: u32 }
struct ShopSave { offers: Vec<ShopOfferSave>, bought: Vec<u32>, rerolls: Option<u32> }
struct ShopOfferSave { product: ProductSave, price: u32 }
enum ProductSave {
    Piece(PieceKey), Card(CardKey), Item(ItemStack), Relic(RelicKey),
    Upgrade { id: PieceId, target: PieceKey },
}
struct HeroRestSave {
    recruit_offers: Vec<PieceKey>, recruit_done: bool,
    recruit_skipped: bool, recruited_kind: Option<PieceKey>,
}
```

- [보상](../../crates/chesslayer/src/game/rewards.rs)은 발급 순서와 수령 여부를 유지한다. 현행 `next_id`는 **먼저 증가시킨 뒤 부여**한다. 후보 ID는 양수·고유하며 `next_id` 이하다. 목록을 비워도 카운터는 유지한다. [영웅 모듈](../../crates/chesslayer/src/modes/hero/rewards.rs)이 `hero_growth_item`의 `item_id/quantity`, `hero_recruit`의 `piece_kind`를 변환한다. 디버거의 `item`은 `item/quantity`다. 등록된 종류만 허용하고 이름·이미지·설명은 재조회한다.
- [상점](../../crates/chesslayer/src/game/shop.rs)의 `bought`는 저장한 재고 안에서 이미 산 슬롯의 순서다. 범위와 중복을 검사한다. 같은 상품이 여러 칸에 있어도 구별한다. 고정 재고의 `None`과 재추첨 0회를 구별한다. [영웅 휴식](../../crates/chesslayer/src/modes/hero/rest.rs)의 입장 후보와 거래 결과도 보존한다. 현재 배치 후보·가격 계산·수령 가능 여부는 각 소유자가 조회한다.

### 방문 상태 머신

```rust
struct EventStateSave {
    active: Option<VisitSave>, last: Option<EventKey>, instance_id: u32,
    ambushed: bool, ambush_combat: bool, next_battle_penalty: bool,
    ambush_rng_after_draw: Option<RngSave>,
}
struct VisitSave {
    instance_id: u32, kind: EventKey, stage: VisitStage,
    choices: Vec<EventChoiceSave>, body: VisitBody,
}
enum VisitStage {
    Choosing, Resolved(EventResultSave), Completed(Option<EventResultSave>),
}
enum VisitBody { Avenger(AvengerEventSave), Hero(HeroEventSave) }
struct EventChoiceSave {
    id: String, disabled: bool, card: Option<CardKey>, card_id: Option<CardId>,
}
struct AvengerEventSave {
    subtype: Option<HiddenSubtype>, entry_draw: Option<EntryDrawSave>,
    burn: Option<BurnSave>, battle: Option<AmbushBattleSave>,
}
enum HiddenSubtype { HiddenWarehouse, SuspiciousContract, SecretWeapon, TwistOfFate }
enum EntryDrawSave {
    Cards { candidates: Vec<CardKey>, selected: Vec<CardKey> },
    HiddenSubtype { candidates: Vec<HiddenSubtype>, selected: HiddenSubtype },
    CardBurn { candidates: Vec<CardSave>, selected: Option<CardSave> },
}
struct BurnSave { selected: Vec<CardSave>, remaining: u32 }
struct AmbushBattleSave {
    encounter: EncounterKey, victory_gold: u32,
    card_min_rarity: Rarity, max_card_offers: u32,
}
enum Rarity { Common, Rare, Epic, Legendary }
struct EventPieceSave { id: PieceId, kind: PieceKey, cell: Option<Cell> }
struct HeroEventSave { revision: u32, service: HeroServiceSave }
enum HeroServiceSave {
    Recruit { offers: Vec<PieceKey>, recruited_id: Option<PieceId> },
    Enhance { stones_gained: u32 },
    Revive { remaining: u32, cost: u32, revived: Vec<PieceId> },
    Shop,
    Sacrifice {
        stones_per_piece: u32, sacrificed: Vec<EventPieceSave>,
        count: u32, stones_gained: u32,
    },
    Duel {
        participant: EventPieceSave, start_cell: Cell,
        enemy: EventPieceSave, won: Option<bool>,
    },
    Minefield { target: EventPieceSave },
}
```

- [공용 이벤트](../../crates/chesslayer/src/game/nodes/event.rs)는 활성 방문이 없어도 직전 종류·방문 카운터와 다음 전투 플래그를 유지한다. 활성 방문 ID는 카운터와 일치한다. `Choosing`은 입력 대기, `Resolved`는 결과 확정, `Completed`는 선택지 없는 완료다. 떠나면 활성 방문을 지운다. 즉시 해결, 열어 둔 상점, 결투·기습 전투 중인 방문도 있으므로 `active.is_some()`과 `RunPhase::Event`를 동일시하지 않는다.
- [복수귀](../../crates/chesslayer/src/modes/avenger/events/mod.rs)는 선택지 ID·활성 제한·추첨 후보와 결과를 유지한다. 숫자 모양의 방문 내 선택지 ID와 실제 카드 키는 구별한다. 두 장 소각은 첫 선택 뒤 `selected`, `remaining`, 비활성 항목을 보존한다. 이때 선택한 카드는 아직 덱에 있다. 마지막 선택에서만 실제 소각한다. 무작위 소각은 진입 때 이미 끝난 결과일 수 있다. 기습은 싸우기와 우회 중 하나를 고르기 전까지 조우와 예약 RNG가 모두 있어야 한다.
- [영웅](../../crates/chesslayer/src/modes/hero/events/choices.rs)은 방문 내 `revision`과 서비스 분기를 유지한다. `instance_id`와 `revision`이 모두 맞는 후속 행동만 허용한다. 영웅 상점 재고는 `nodes.shop` 한 곳에 있다. 카테고리·제목·등급·문구는 이벤트 정의와 단계·선택 데이터에서, 현재 제안·배치·대상은 [방문 조회](../../crates/chesslayer/src/modes/hero/events/view.rs)에서 얻는다. 최초 비활성 상태는 보존하고 조회 시점 제한을 추가한다.

### 확정한 결과와 결투 복귀

```rust
struct EventResultSave {
    choice_id: Option<String>, message: String, roulette: Option<RouletteOutcome>,
    offers: Vec<EventOfferSave>, effects: Vec<EventEffectSave>,
}
enum RouletteOutcome { Success, Failure }
struct EventOfferSave { conditional: bool, effect: OfferKindSave }
enum OfferKindSave {
    Battle, Gold(i64), CardGain(Vec<CardKey>), CardBurn(Vec<CardSave>),
    RelicGain(Vec<RelicKey>), PieceLoss(Vec<EventPieceSave>),
    PieceUpgrade(Vec<UpgradeCandidateSave>),
    PieceStatus { status: StatusKey, pieces: Vec<EventPieceSave>, stacks: i32 },
    NextBattlePenalty { mana_delta: i32, hand_delta: i32 },
    HungerClear(Vec<EventPieceSave>),
}
struct UpgradeCandidateSave { piece: EventPieceSave, upgrades: Vec<PieceKey> }
enum EventEffectSave {
    BattleStarted(EncounterKey),
    Gold { before: u32, after: u32, requested_delta: i64 },
    CardGain(CardSave), CardBurn(CardSave), RelicGain(RelicKey),
    PieceLoss { before: EventPieceSave, after: EventPieceSave },
    PieceUpgrade { before: EventPieceSave, after: EventPieceSave },
    PieceStatus { status: StatusKey, piece: EventPieceSave, before: i32, after: i32 },
    NextBattlePenalty { before: bool, after: bool, mana_delta: i32, hand_delta: i32 },
}
struct DuelSave {
    expedition: Box<BattleSave>, round: u32, ammo: Option<u32>, finish: DuelFinish,
}
enum DuelFinish { HeroAmbush { instance_id: u32 } }
```

[`EventResult`](../../crates/chesslayer/src/modes/avenger/events/view.rs)의 당시 제안·적용 전후 값과 동적 결과 메시지는 해당 방문의 표시 기록이다. 이미 제거된 카드·기물도 당시 키와 ID를 쓴다. 결과를 명령처럼 재실행하지 않는다.

[`start_event_duel`](../../crates/chesslayer/src/game/battle_flow.rs) 시점에 `DuelFinish`와 원정판, 라운드, 탄약을 확보한다. 현재 `battle`은 결투판, `nodes.duel.expedition`은 원정판이다. 두 판을 독립 복원하고 영웅 방문 ID, `Duel { won: None, … }`, `capture_duel`과 전투 단계를 대조한다. 복원 시에는 두 판을 그대로 둔다. 이후 [실제 승패 확정](../../crates/chesslayer/src/game/nodes/combat.rs)에서만 `duel.take()`로 복귀 문맥을 한 번 소비하고 원정판·라운드·탄약·이벤트 단계 복귀 후 [영웅 결투 처리기](../../crates/chesslayer/src/modes/hero/events/ambush.rs)로 분기한다. 함수 포인터를 저장하지 않고, 일반 승리 보상·원정 패배 처리를 실행하지 않는다.

<a id="battle"></a>

## 4. 전투와 로스터

[`Battle`](../../crates/chesslayer/src/battle.rs)은 단독 복원이 가능해야 한다. `BattleSave.header`도 같은 검사 대상이다. 원정에 포함될 때 바깥과 스키마·규칙·부대가 일치해야 한다. `BattleStateSave`는 탐색에서도 재사용하는 한 판의 실행 데이터다.

```rust
struct BattleSave {
    header: SaveHeader, state: BattleStateSave, events: Vec<String>,
}
struct BattleStateSave {
    rules: BattleRulesSave,
    board: BoardSave,
    players: Vec<PlayerPieceSave>,
    moved_ids: Set<PieceId>,
    pieces: PieceCombatSave,
    turn: TurnSave,
    objectives: ObjectivesSave,
    boss_id: PieceId,
    boss: Option<BossSave>,
    capture_records: Vec<CaptureSave>,
    timed_effects: TimedEffectsSave,
    mechanics: MechanicsSave,
}
struct BattleRulesSave { profile: RulesProfile, mana: ManaProfile }
enum RulesProfile { Mode, Setup, Standalone }
enum ManaProfile { None, Mode, CarryMana }
struct BoardSave { cells: Vec<Option<PieceSave>> }
struct PieceSave { id: PieceId, kind: PieceKey, owner: PlayerId }
struct PlayerPieceSave {
    id: PieceId, kind: PieceKey, origin: Cell, position: Option<Cell>,
    moved: bool, upgrades: Vec<UpgradeKey>, persistent: Map<String, i32>,
}
struct PieceCombatSave {
    combat_stats: Map<PieceId, StatsSave>,
    active_layers: Map<PieceId, (PieceKey, LayerId)>,
    temporary_upgrades: Map<PieceId, PieceKey>,
    wards: Set<PieceId>, kind_passives: Map<PieceId, PassiveSave>,
    gambler_dice: Map<PieceId, u8>, absorbed: Map<PieceId, Set<PieceKey>>,
    limiter: Map<PieceId, LimiterSave>,
}
struct StatsSave {
    health: i32, max_health: i32, attack: i32, move_rights: u32,
    disarmed: bool, name: Option<String>, score_bonus: i32, score_multiplier: i32,
    temporary_health: i32, temporary_attack: i32, dies_next_turn: bool,
}
struct PassiveSave { agility: u8, ward: bool }
struct LimiterSave { owner: PlayerId, moves_left: u8 }
struct TurnSave {
    turn: PlayerId, phase: Phase, result: BattleResult,
    actions_left: u8, actions_per_turn: u8, normal_actions_used: u8,
    limiter_turn: bool, forced_turn_end: bool,
    initiative_turns_left: u8, enemy_initiative_turns_left: u8,
    mana: u32, movement_god_this_turn: bool,
    limited_cards_played_this_turn: Set<CardKey>,
    ppongtta_piece: Option<PieceId>, en_passant: Option<(PieceId, Cell)>,
}
enum Phase { Active, Finished }
enum BattleResult { Ongoing, Win { winner: PlayerId, reason: ResultReason } }
enum ResultReason { RoyalCaptured, Counterattack, SelfDefense, RacingGoal, HillGoal }
struct ObjectivesSave {
    enemy_racing_goal: Option<i32>, royal_id: PieceId, additional_royal_ids: Vec<PieceId>,
    king_id: PieceId, capture_duel: bool, arbiter: bool, self_defense_target: Option<PieceId>,
}
struct BossSave {
    hp: i32, max_health: i32, ammo: u8, hook: Option<PieceId>,
    movement_used: bool, special_used: bool,
}
struct CaptureSave {
    victim_id: PieceId, victim_kind: PieceKey, victim_layer: LayerId,
    victim_owner: PlayerId, captor_id: Option<PieceId>,
    captor_owner: Option<PlayerId>, cause: CaptureCause,
}
enum CaptureCause { Movement, Ability, FollowUp, Status, Environment, SelfDestruct, Other }
```

- **등록 연결.** 생성 시 `Battle`에 부대 ID와 정책 출처를 남긴다. `Mode`는 그 부대의 행마·능동 비용 정책(영웅 대기판 포함), `Setup`은 복수귀 초기판의 기본 행동 예산·추가 능동 비용 없음, `Standalone`은 `Battle::new/with_options`의 기본 규칙과 복수귀 트리다. 마나 정책은 없음, 모드 기본, [이월 유물 적용](../../crates/chesslayer/src/game/battle_flow.rs)의 세 키로 잇고 잔량은 `turn.mana`를 쓴다. 현재 원정 유물로 과거 판의 정책을 다시 고르지 않는다. 미등록 테스트용 함수 조합과 테스트장은 제품 저장 경계 밖이다.
- **보드.** [`Board`](../../crates/chessembly/src/board.rs)의 8×8 기본판, 기본 마스크와 진영·방향 카탈로그를 구성한다. [공간 팽창](../../crates/chesslayer/src/battle/timed_effects.rs)이 있으면 `SUBSPACE_CELLS`를 같은 순서로 붙인다. `cells`는 빈칸 포함 각각 64개 또는 100개다. `battle_position`과 `battle_cell`로 좌표를 변환한다. 시체·은신·소환·외곽의 점유를 그대로 둔다. 전투 중 숨겨진 위치를 UI에서 가져오지 않는다.
- **로스터.** `players`는 원래 순서, 영구 종류와 집, 현재 위치, 사망(`None`), 강화 계보, 지속 키를 가진다. `persistent`는 상태의 이월 키와 `royal`, `hunger_worsened`, `defected` 등 소유자가 허용하는 키를 검사한다. 판과 로스터의 ID 중복은 각 집합 안에서 검사한다. 생존 로스터의 위치·ID는 해당 아군과 일치해야 한다. 현재 종류는 승격·변신으로 다를 수 있고 임시 아군에는 로스터 항목이 없을 수 있다. 보드에서 로스터를 만들거나 `outcome()`으로 덮어쓰지 않는다.
- **인스턴스.** [능력치](../../crates/chesslayer/src/battle/combat_state.rs)의 변경된 이름, [활성 레이어](../../crates/chesslayer/src/battle/layers.rs), 이미 부여한 패시브, 주사위, 최초 임시 강화 전 종류까지 그대로 둔다. 전투의 지정 대상과 원정의 동명 값, 턴 마나와 미정산분을 합치지 않는다.
- **종료와 기록.** [보스 상태](../../crates/chesslayer/src/battle/specials/boss.rs)와 [확정 포획](../../crates/chesslayer/src/battle/capture.rs)은 해당 모듈에서 변환한다. 포획은 정리 뒤에도 영입에 쓰이므로 순서와 당시 레이어를 유지한다. `events`는 아직 원정 로그로 옮기지 않은 문자열만 보존한다. 직전 연출 묶음 `combat_events`는 재개 시 비워 중복 재생을 막는다.

### 지속 효과와 전투 메커니즘

```rust
struct TimedEffectsSave {
    subspace: Option<SubspaceSave>, time_stop: Option<TimeStopSave>,
    world_requires_normal_turn: bool,
}
struct SubspaceSave { actor_id: PieceId, remaining: u8, owner: PlayerId, casting_turn: bool }
struct TimeStopSave { actor_id: PieceId, remaining: u8 }
struct MechanicsSave {
    statuses: Map<PieceId, PieceStatusSave>,
    pending_agility: Map<PieceId, u8>, rng: RngSave, relics: Vec<RelicKey>,
    used: Set<AbilityUseSave>, turn_used: Set<AbilityUseSave>,
    corpse_eaten: [u32; 2], bell_targets: [Option<PieceId>; 2],
    pending_draw: u32, pending_mana: i32, pending_ammo: i32, ammo: u32,
    player_artillery: bool, enemy_actions: u8, rounds: u32,
    cell_effects: Map<Cell, Vec<CellEffectSave>>, next_cell_effect_sequence: u64,
    finished: bool, initial_allies: u32, last_stand: bool, killed_this_turn: bool,
    endless: bool, choices: Vec<PendingChoiceSave>, time_stop_choices: Vec<PendingChoiceSave>,
    temporary_pieces: Set<PieceId>, turn_moved: Set<PieceId>,
    mobilization_left: u8, revenge_ready: bool, relief_ready: bool,
    human_wave_left: u8, wave_movers: Set<PieceId>, last_defense_ready: bool,
    shooting: ShootingSave,
}
struct PieceStatusSave {
    hatch_turns_remaining: u8, ingredient: bool, blessing: bool,
    hunger: u8, madness: u8, guilt: u8, incapacitated: u8, incapacitated_fresh: bool,
    pest: u8, spirit_bomb: bool, excited: bool, corpse_bags: u8,
    agility: u8, weakness: u8, dining: bool, death_threshold: bool,
    explosive: bool, arbiter: bool,
}
enum AbilityUseSave {
    Piece(PieceId, AbilityKey), Active(PieceId, ActiveKey), Relic(RelicKey, AbilityKey),
}
struct CellEffectSave {
    id: CellEffectKey, source: CellSourceSave, expires_at_round: u32, sequence: u64,
}
struct CellSourceSave { owner: PlayerId, piece_id: Option<PieceId> }
struct ShootingSave {
    reckless: Set<PieceId>, aimed: Map<PieceId, u8>, propellant: Map<PieceId, u8>,
    fire_data_sharing: bool, shared_target: Option<PieceId>,
    entrenched_pending: Set<PieceId>, entrenched_ready: Set<PieceId>,
    suppressed: Set<PieceId>, shot_counts: Map<PieceId, u32>,
    shot_hits_this_turn: u8, regular_losses: u8,
}
```

[`Mechanics`](../../crates/chesslayer/src/battle/mechanics.rs)는 전투에 실제 적용된 유물 순서, 턴·전투별 사용권, 결산 완료 여부, 임시 ID 예약과 아직 정산하지 않은 자원을 갖는다. 두 칸 배열의 순서는 플레이어, 적이다. `rounds`와 원정의 `round`는 독립이다. 복원 중 `take_resource_effects`나 턴 종료 처리를 호출하지 않는다. [사격](../../crates/chesslayer/src/battle/mechanics/shooting.rs), 상태, 지속 효과와 [칸 효과](../../crates/chesslayer/src/battle/cell_effects.rs)는 각 소유자가 변환한다. 칸별 벡터의 적용 순서와 원본 `sequence`를 모두 유지한다. 현재 표시 직렬화가 생략하는 이 번호는 전투 전체에서 고유하고 `next_cell_effect_sequence`보다 작아야 한다.

<a id="choices"></a>

### 다음 입력까지 남는 선택

```rust
struct PendingChoiceSave {
    prompt_id: String, targets: Vec<ChoiceTarget>, can_finish: bool,
    effect: ChoiceEffectSave,
}
enum ChoiceTarget { Piece(PieceId), Cell(Cell) }
enum ChoiceEffectSave {
    Status(StatusChangeSave),
    Ability { actor: PieceSave, source: PieceSave, ability: AbilityRef },
    Formation, Relocate(PieceId), ReservePawn,
    Revenge(PieceId), LastDefense(PieceId), ExtraMove, ExtraMoveDestination(PieceId),
}
struct AbilityRef { kind: PieceKey, layer: LayerId, id: AbilityKey }
enum StatusChangeSave {
    Set(StatusKey, u8), Grant(StatusKey, u8), Reduce(StatusKey, u8), Clear(StatusKey),
}
```

1. [발동 시점](../../crates/chesslayer/src/battle/abilities.rs)에 최초 `actor`, `source`의 ID·종류·진영과 **정의를 조회한 종류·레이어·능력 ID**를 함께 캡처한다. 이 출처와 선택 안내 키 `prompt_id`는 구현 단계에서 대기 객체가 갖춰야 할 값이다. 발동 주체가 제거되거나 변해도 해당 레이어의 `abilities_on_layer`에서 정확한 정의를 찾는다. 안내 키는 표시 문구만 찾으며 분기는 `effect`가 결정한다.
2. [선택 처리기](../../crates/chesslayer/src/battle/mechanics/choices.rs)는 일반 `choices`와 시간정지 중의 `time_stop_choices`를 각각 앞에서부터 저장·복원한다. 첫 항목, 중복을 포함한 후보 순서와 `can_finish`를 유지한다. `Relocate`, `ReservePawn`, `ExtraMoveDestination`은 칸, 나머지는 기물 대상이다. 종류에 따라 기존 명령의 `10000 + cell`을 변환한다. `0`은 완료 가능할 때의 입력으로만 허용한다.
3. `Formation → Relocate(id) → Formation`과 `ExtraMove → ExtraMoveDestination(id)`는 각각 별도 대기 단계다. 선택이 생길 때 이미 지불한 사용권·비용을 다시 차감하지 않는다. 복원은 큐를 진행하지 않는다. 시간정지 해제 시점에만 기존 규칙으로 일부 후보와 완료 가능 여부를 갱신한다.
4. 다음 명령에서 기존 `resolve_choice → apply_choice`가 맨 앞 항목을 처리한다. 소멸한 대상의 재검사는 효과별 기존 처리기를 따른다. 큐 소진 후 강제 종료·행동 예산, `Game::finish_action`, 적 슬롯 종료 처리를 원래 순서로 수행한다. 호출 안에서 끝나는 `FnOnce`, 빌린 `EffectCommand`, 카드 효과와 지역 반응은 저장 경계를 넘지 않는다. 이후 추가되는 입력 대기도 소유 모듈의 enum과 다음 단계에 필요한 값으로 표현한다.

<a id="search"></a>

## 5. 적 턴의 소유권과 Worker 요청

```rust
struct EnemyTurnSave {
    round: u32,
    enemy_policy: EnemyPolicySave,
    enemy_intent_policy: Option<IntentPolicyRef>,
    enemy_intents: Vec<IntentSlotSave>,
    enemy_intent_step: u32,
    enemy_ability_rounds: Map<ActiveKey, u32>,
}
enum EnemyPolicySave { Standard(Tier), TribalDictator }
enum Tier { Normal, Elite, Boss }
struct IntentPolicyRef { opening_royal_kind: PieceKey }
struct IntentSlotSave { intent: IntentSave, boss_movement: Option<bool> }
enum IntentSave { Move, Ability { ability: ActiveKey }, Wait }

struct BattleSearchRequest {
    ticket: SearchTicket,
    header: SaveHeader,
    battle: BattleStateSave,
    tier: Tier,
    remaining_intents: Vec<IntentSlotSave>,
    victory_revives_roster: bool,
}
struct SearchTicket { session_id: u64, revision: u64, request_id: u64 }
```

**원정의 적 턴.** [전투 진입](../../crates/chesslayer/src/game/battle_flow.rs) 때 확정한 정책과 예고표 출처를 `game::enemy_turn`이 보존한다. `Some`이면 당시 배치한 주 로얄 종류로 그 정의의 `enemy_intents`를 찾는다. 표·가중치·조건 함수는 등록부가 소유한다. `None`은 명시적 정책이 없는 경우다. 현재 변신한 종류·노드 티어로 재선정하지 않는다. [내부 슬롯](../../crates/chesslayer/src/ai/intent.rs)의 `boss_movement`는 일반(`None`), 이동(`Some(true)`), 특수(`Some(false)`)를 구별한다.

`enemy_intent_step <= enemy_intents.len()`을 먼저 검사한다. 이미 쓴 슬롯과 남은 슬롯, 능력별 마지막 실행 라운드를 복원한다. 대상이 없어져 실행 불가능해진 예고도 유효하다. 다음 계획은 원래 계획 시점에만 시드·층·현재 노드 ID·재연결한 조우 핸들·완료 단계·라운드·능력 이력으로 생성한다.

**한 번의 추천.** [추천 경로](../../crates/chesslayer/src/game/enemy_turn.rs)와 [Worker](../../web/src/game/useEnemyTurn.ts)의 계약은 다음과 같다.

1. 발신 Rust가 원정 전투 단계, 활성 판, 적 턴, 일반 선택 대기 없음과 커서를 검사한 뒤 요청을 만든다. `BattleSave`에서 헤더와 실행 데이터만 취한다. 확정 `enemy_policy.tier()`, **남은 전체 슬라이스** `enemy_intents[step..]`, `!simulator && current_node.kind == Boss`의 계산 결과를 보낸다. 노드가 없으면 부활은 거짓이다. 독재자의 티어는 Boss다. 티어로 부활 여부를 추론하지 않는다.
2. Worker는 헤더·판·슬롯을 검증하고 `Battle::restore_state(BattleSave { header, state: battle, events: vec![] })`로 독립 사본을 만든다. 기존 `choose_intended`와 공용 합법 행동·적용·평가 경로로 한 번 추천한다. 원정·덱·상점·이벤트·로그·원정 RNG·다음 예고 생성기와 전체 이력을 보내지 않는다. 원본 전투 RNG도 전진하지 않는다.
3. 응답은 같은 `ticket`과 추천 하나 또는 추천 없음·오류다. 호스트는 게임 설치·재개마다 새 `session_id`, 명령·디버거 조작·재시작 확정마다 증가하는 `revision`, 요청마다 새 `request_id`를 부여한다. 세 값과 현재 Worker가 일치하는 미처리 요청만 한 번 수락한다. 취소·교체된 응답과 오류는 폐기한다. 이 값은 저장하지 않는다.
4. 실제 원정에서 해당 턴과 대기 상태, 현 슬롯, 대상과 합법성을 다시 검사해 기존 적 명령으로 확정한다. 추천 없음도 빈 선택의 적법성을 확인한다. 오류를 빈 선택으로 바꾸지 않는다. 현행 이동 명령의 후보 순번은 이 요청 시점에만 해석하며 영속 정의 키로 쓰지 않는다.

<a id="debug"></a>

## 6. 디버거의 진입 사본

```rust
struct DebugSave {
    map: Option<CustomMapSave>,
    node_override: Option<(NodeId, Option<NodeSpecSave>)>,
    custom_roster: bool, opening_statuses: Vec<DebugStatusSave>,
    debug_log: Vec<String>, debug_events: Vec<DebugEventSave>,
}
struct DebugStatusSave { id: PieceId, status: StatusKey, stacks: u8, ignore_cap: bool }
struct DebugEventSave {
    order: u64, kind: String, actor: Option<String>, target: Option<String>,
    result: String, state: Value,
}
struct CustomMapSave { nodes: Vec<CustomNodeSave>, boss_policy: CustomBossPolicy }
enum CustomBossPolicy { Victory, FollowEdges }
struct CustomNodeSave {
    id: NodeId, row: u32, lane: u32, kind: NodeKind,
    next: Vec<NodeId>, spec: Option<NodeSpecSave>,
}
enum NodeSpecSave {
    Battle(BattleSpecSave), Rest, Shop(Vec<ShopOfferSave>),
    Event(EventKey), Treasure(RelicKey),
}
struct BattleSpecSave {
    encounter: Option<EncounterKey>, rewards: Option<Vec<RewardValue>>,
    rules_floor: Option<u8>, arbiter: Option<bool>,
}
```

- [디버거](../../crates/chesslayer/src/game/debugger.rs)는 실제 지도 외에 [사용자가 작성한 지도와 강제 노드 명세](../../crates/chesslayer/src/game/nodes/spec.rs)를 보존한다. 명세 없음과 명시적 덮어쓰기 `Some((id, None))`, 기본 보상과 빈 고정 보상을 구분한다. 고정 보상은 카드·유물·디버거 아이템만, 고정 상품은 카드·아이템·유물·강화만 허용한다. 실제 추첨·지급 없이 등록과 노드 종류를 검증한다.
- `GameSave.checkpoint`는 디버거 소유의 진입 사본이다. 루트에만 이 필드가 있어 사본 안에 사본을 넣을 수 없다. 새 노드 진입 확정 직후의 원정 전체(보상·방문·결투·강화 이력과 모든 RNG 포함)를 독립 보관한다. 같은 부대의 디버거 세션만 허용한다. 재시작은 해당 시점을 복제한 뒤 같은 진입 사본을 다시 연결한다. 점프 시 비워진 상태도 그대로 유지한다.
- 디버거에서만 누적 로그와 순번을 포함한 기존 진단 출력을 보존한다. `DebugEventSave.state`는 당시의 진단용 JSON이다. 정적 정의를 내장하지 않으며 그 안의 과거 수치를 복원 입력이나 규칙 판단에 쓰지 않는다. 디버거 명령 전체나 처음의 설정 사본은 저장하지 않는다.

<a id="rng"></a>

## 7. 결정적 RNG

```rust
enum RngSave { Xorshift64V1(NonZeroU64) }
```

[`content::Rng(u64)`](../../crates/chesslayer/src/content/mod.rs)가 직접 변환한다. 태그는 `xorshift64_v1`, 내용은 현재 내부값을 높은 자리부터 **소문자 16진수 16자리**로 쓴 문자열이다. 예를 들어 시드 0의 초기값은 `{"type":"xorshift64_v1","data":"9e3779b97f4a7c15"}`다. 다른 태그, 0, 잘못된 길이·문자는 `InvalidRng`다. 생성 시드와 내부값은 별개다. 복원은 내부값을 직접 주입하며 `Rng::new`, 재추첨, 건너뛰기를 호출하지 않는다.

현재의 64비트 XOR 시프트(왼쪽 13, 오른쪽 7, 왼쪽 17), 거부 추출과 셔플 순서를 고정한다. 위 초기값에서 `index(10)` 두 번의 결과는 차례로 9와 4, 호출 뒤 상태는 각각 `dc1b77ae0bf34dad`와 `64f0eeb9026e6076`이다. 첫 호출 뒤 저장했다면 복원 후 첫 결과는 4여야 한다.

| [조사한 인스턴스](SAVE_STATE_AUDIT.md#rng) | 저장 위치 또는 수명 종료 |
| --- | --- |
| `Game.rng` | `GameStateSave.rng`. 원정·카드·로얄 추첨·호신용품 대상·일부 초기화가 공유한다. 카드 자원 문맥은 빌리기만 한다. |
| `Battle.mechanics.rng` | 각 `BattleSave.state.mechanics.rng`. 전투 생성 시점에 복제된 뒤 독립적으로 전진한다. 전투 주사위·무작위 효과·전투 RNG를 빌리는 카드가 포함된다. |
| 복수귀 기습 예약 | `GameStateSave.nodes.event.ambush_rng_after_draw`. 예약 조우와 쌍으로 유지한다. 전투 선택 때만 원정 RNG로 교체하고 우회하면 버린다. |
| 결투·진입 사본·탐색 | 결투 원본은 `nodes.duel.expedition.state.mechanics.rng`다. `checkpoint` 아래도 위 소유 경로마다 그 시점의 값이 있다. 요청은 `battle.mechanics.rng`의 독립 사본만 갖는다. |
| 생성 중에만 존재 | 지도 일반·엘리트·보스·층별·무한 조우, 지도 유물, 무한 수정자·적 배치, 영웅 상점·영입, 커스텀 지도·강제 노드, 예고 슬롯별 생성기는 폐기한다. 확정된 지도·재고·후보·판·예고를 위 타입에 저장한다. |
| 임시·외부 | 시작판·독립 전투 초기화용 시드 0 생성기, 원자성·합법성·탐색 사본, 모노피스 표본용 생성기는 추가 저장하지 않는다. 브라우저가 만든 원정 시드는 `seed`에 남는다. 편집기 ID 난수, `Sandbox.rng`와 테스트장 내부 전투 RNG는 원정 밖이다. `chessembly`와 WASM 어댑터에는 별도 게임 RNG가 없다. |

<a id="restore"></a>

## 8. 복원 순서와 실패 계약

1. **입력 검사.** 헤더 → 호환성 → 모드 등록 → 본문 순서로 검사한다. 어댑터는 요청한 슬롯과 세션·원정 형식을 대조한다. 본문은 값으로 디코딩하고 경로를 보존한다. 키 필드 자체가 없으면 `Decode`다. 입력에 있는 미등록 키는 조회 단계까지 원문으로 유지한다.
2. **소유자별 복원.** 별도 후보 객체 안에서 모드와 노드 처리기, 카드·보상 등 정의를 연결한다. 각 전투는 자체 헤더로 모드·정책·테크트리·카탈로그를 찾고, 등록된 기물과 레이어의 행마 및 `INITIAL_DOUBLE_STEP`을 파싱하거나 동일 규칙의 캐시를 사용한다. 실패하면 `InvalidProgram`이다. 보드와 로스터, 인스턴스 값, 두 큐, 예고와 RNG를 그대로 설치한다. 동일 절차를 결투 원본과 디버거 진입 사본에도 적용한다.
3. **경계 검사.** 정의가 없으면 `MissingDefinition`, 인스턴스·노드의 필수 참조가 없으면 `InvalidReference`, 중복이면 `DuplicateId`, 범위·단계·조합 위반은 `InvalidState`다. 예를 들어 `current.battle.state.mechanics.choices[0].effect.ability`처럼 소유 경계를 포함한 위치를 반환한다. 실패한 하위 상태를 기본값으로 바꾸지 않는다.
4. **확정.** 모두 성공한 경우에만 새 `Self`를 반환한다. 호스트는 그때 활성 세션을 교체하고 새 스냅샷을 조회한다. 실패 시 기존 세션, RNG, 입력 원문과 저장 슬롯을 그대로 둔다. 복원 자체는 쓰기·삭제·계정 병합을 하지 않는다.

복원 경로에서는 `Game::new_run*`, `Battle::build`, 노드 진입, 전투 시작 설정, 상태 부여, `sync_players`, 턴 진행, 보상 생성, AI 재계획, 과거 명령 디스패치를 호출하지 않는다. 처리 중에만 유효한 상태는 아래 초기값으로 둔다.

| 경계 | 검증 기준과 허용할 예외 |
| --- | --- |
| 원정 ↔ 노드 | 모드가 지원하는 원정 형식·층·최종전, 현재 노드 종류와 단계, 보상 재방문·상점·이벤트·결투의 조합을 검사한다. 이벤트 노드에서 기습 전투·보상이나 영웅 상점이 열릴 수 있다. |
| 원정 ↔ 전투 | 일반 전투 진행 중에는 활성 판과 진행 중 결과가 필요하다. 원정 단계와 판 단계를 일괄 대응시키지 않는다. 복수귀 시작판은 지도에서도 활성일 수 있고 영웅 대기판은 `Finished + Ongoing`과 적 로얄 ID 0을 허용한다. 시뮬레이터의 종료 보드는 정리하지 않는다. |
| 판 ↔ 개체 | 칸·진영·ID·집의 유효성, 레이어 소속, 목표·행동 예산·시간 효과와 대기 단계의 조합을 검사한다. 원래부터 현재 생존이 필요한 참조만 점유를 요구한다. 포획·사망·변신, 소환 예약, 과거 이력, 칸 효과 출처, 이미 큐에 담긴 후보는 현재 판에 없을 수 있다. 결투 중 원정 이월 참조는 보관한 원정판 기준이다. |
| 진행 ↔ 발급·선택 | 카드·영입·보상·방문·칸 효과 카운터의 각 발급 규칙, 선택지 ID와 대상 태그, 소각 잔여량, 서비스 종류·리비전, 예고 커서를 확인한다. 명령 제출 시점의 합법성 검사를 앞당겨 기존 선택이나 슬롯을 버리지 않는다. |

<a id="checklist"></a>

## 9. Goal 01 대조 체크리스트

기준 커밋에서 조사한 Rust 구조체 50개의 필드 377개를 대조했다. 하위 타입을 포함해 같은 이름으로 담은 313개 외에 다음 64개는 별도 대응을 확인했다. 분기 구성을 유지한 enum 26종은 122개 변형이 모두 대응한다. 아래 체크는 **명세에 소유자와 처리 방침을 배정했다**는 뜻이다. 실제 저장과 복원의 동등성은 구현 후 검증한다.

| 원본 | 같은 이름의 저장 필드가 없는 경우 |
| --- | --- |
| `Game` 15개 | `simulator/expedition_debugger/debug` → `session`, `definition` → 헤더의 부대 ID. 나머지 11개는 과거 재생 전용이다. |
| 이벤트 관련 15개 | `hero/result` → 방문 본문과 단계, `EventPiece.definition` → 종류 키, `EventBattleView.id/index` → 조우 키 하나. 카테고리·제목·설명·등급·선택 라벨과 현재 제안·조우 메타데이터는 재구성한다. |
| `Battle`과 `BattleRules` 18개 | 카탈로그·테크트리·프로그램 4개와 행마·능동 비용 함수 2개는 재연결한다. 연출·호출·테스트장 5개는 초기화하고 구형 재생 7개는 제외한다. |
| `Mechanics`와 대기·시간 효과 9개 | 재진입 가드와 탐색 전용 5개는 초기화한다. `PendingChoice.view`와 `Subspace.view`는 소유 값으로 풀고 `EffectChoice.name`은 안내 키로 대체한다. |
| `Board` 7개 | 크기 2개, 마스크, 외곽 좌표, 기물·진영 이름과 방향은 고정 규격·시간 효과·등록부로 구성한다. |

### 저장

- [x] [원정·지도·카드](#game) — 세션·원정 형식·경로·층·단계·진행도·모드 원본, 변경된 그래프와 진행 커서, 무한 보정, 자원·이월·지정·사용권·재고·발급 ID, 영구 덱과 네 더미.
- [x] [노드](#nodes) — 보상 재방문, 상품과 구매 순서, 영웅 휴식, 방문·추첨·소각·예약·결과·서비스, 결투 두 판과 복귀 단계.
- [x] [전투](#battle) — 보드·로스터, 개체·레이어·강화·시체·숨은 칸, 목표·예산·종료, 보스·포획, 상태와 트리거 사용 기록, 자원 미정산분, 사격·칸·시간 효과와 [두 선택 큐](#choices).
- [x] [적 턴](#search)과 [RNG](#rng) — 확정 정책과 예고 출처·슬롯·커서·능력 라운드, 원정·각 판·예약·진입 사본별 현재 내부값.
- [x] [표시 이력](#history)과 [디버거](#debug) — 강화 출처·기물·목표·순서, 최근 로그와 미전송 로그, 커스텀 명세·강제 설정·개시 상태·진단 기록·비재귀 진입 사본.

### 비저장과 재구성

- [x] **등록부에서 재연결** — `definition`, `piece_catalog`, `upgrade_tree`, `rules`의 함수, `programs`, `initial_double_step`, 정적 편성·배치·카드·유물·정책표·효과, 노드 트레이트 객체와 콜백. 결투 복귀·대기 능력은 저장한 태그와 출처로 연결한다.
- [x] **조회 시 재계산** — 안개·표시 카탈로그·행동 후보·비용·미리보기·표시 스택, 모드 뷰·영입 배치·보상 가능 여부·뽕따 선택 필요 여부, 구형 이름의 화면용 투영, 탐색 해시·전이표·평가 캐시.
- [x] **호출 종료 시 폐기** — `capture_origin`, `copied_piece_kind`는 `None`, `record_action_events`는 `true`, `combat_events`와 `reacting`은 비움, `search_shot_outcome`, `search_boss_shots`, `search_boss_shot_chance`, `search_random_index`, `search_random_arity`는 `None`이다. 빌린 노드·효과 문맥, 지역 RNG와 Worker 요청도 폐기한다. 제품 전투의 `sandbox`는 `false`다.
- [x] **과거 재생 전용** — `SavedRun`, `commands`, `debug_ops`, 구간 길이, `enemy_intent_history`, `replaying_command`, `replay_search_intents`, `boss_plans`, `boss_sequence_step`, [구형 재생 플래그·이행 사본](SAVE_STATE_AUDIT.md#prefixes)은 새 형식에 없다. 신규 세션의 비활성값만 사용한다. [현행 공용 동작](SAVE_STATE_AUDIT.md#shared)은 유지한다.
- [x] **호스트에 유지** — [계정 진행도·무한 최고 기록·시작 시 비교값·슬롯별 개발자 표시·개발자 설정·도구 설정과 초안](SAVE_STATE_AUDIT.md#storage), 제출 전 카드·승격·드래그·휴식 입력, 애니메이션과 Worker 수명은 Rust 저장 밖이다.

### 구현 후 판정 기준

- 왕복 직후에는 원래의 소유 값과 재수출한 값을 비교한다. 배포 버전 변경과 직전 연출 초기화만 구분한다. 두 사본에 같은 다음 명령을 적용해 성공과 거부, 각 RNG 비트, 후속 큐·예고·효과·보상 순서까지 비교한다.
- 우선 사례는 두 큐와 외곽 기물이 있는 판, 보스의 다음 슬롯, 기습 양쪽 분기, 첫 소각 선택 직후, 영웅 결투 종료·서비스 재입력, 상점 재추첨, 보상 재방문·영입·층 전환, 디버거 재시작이다. 동일 전투의 일반 보스와 시뮬레이터 추천은 각자의 부활 문맥으로 비교한다.
- 배포 버전만 다르면 복원에 성공해야 한다. 스키마·규칙 불일치, 중첩 사본의 누락된 정의, 중복 ID·잘못된 참조, 손상된 RNG와 오래된 Worker 응답은 거부한다. 실패 후 원본 불변과 강화 이력 중복 방지도 확인한다.
