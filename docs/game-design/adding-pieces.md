# 기물과 테크트리 추가

모든 부대는 `crates/chesslayer/src/content/pieces/`의 전역 레지스트리를 공유한다. `PieceDefinition`에는 숫자 ID, Chesssembly 키, 표시 메타데이터(`presentation`), 행마, AI 가치와 전투 효과만 1회 작성하며, `upgrades`나 `required_owned` 필드는 갖지 않는다. 각 부대가 `ModeDefinition.tech_tree`에 `UpgradeEdge`로 성장 연결도를 독립 선언한다. [전역 기물 레지스트리](../../crates/chesslayer/src/content/pieces/mod.rs) · [표시 메타데이터 SSOT](../../crates/chesslayer/src/content/pieces/presentation.rs) · [테크트리 타입](../../crates/chesslayer/src/modes/tech_tree.rs) · [복수귀 테크트리](../../crates/chesslayer/src/modes/avenger/tech_tree.rs)

## 진영 독립성 계약

모든 기물은 소유 진영을 바꾸어도 같은 정의와 전투 능력을 사용한다. 행마와 상대 좌표는 보드의 방향을 따르고, 표적·행동 제한·발동 시점·지속시간은 시전자와 대상의 소유자에 상대적으로 정한다. UI 설명에도 자신·아군·상대·소유 진영을 사용한다.

플레이어와 AI는 공용 전투 엔진의 후보에서 행동을 선택한다. 대상 선택 UI, AI 우선순위, 부대 자원, 조우 목표와 원정 보상은 각 담당 모듈에서 결정한다. 종류의 로얄 특성과 편성에서 지정한 전투 목표를 각각 확인한다.

신규 기물의 양쪽 배치와 180도 회전은 전역 레지스트리를 순회하는 [진영 독립성 테스트](../../crates/chesslayer/src/battle/faction_tests.rs)가 확인한다. 후보를 여는 상태와 대상이 필요한 능력은 그 조건을 테스트에 마련한다. 반응형 효과, 종료 시점이나 고유 상태가 있으면 두 진영에서 실제 행동과 결과를 검증하고 저장 직후와 다음 명령 이후를 비교한다.

## 최소 수정 체크리스트

- [ ] **기물 정의 작성**: `crates/chesslayer/src/content/pieces/<piece>.rs`에 고유 `kind`·`key`·`movement`·`abilities`/`active_abilities`·`presentation`을 작성한다. 프론트엔드 카탈로그 파일(`pieceAbilityCatalog.ts`는 삭제됨)을 따로 수정할 필요가 없다.
- [ ] **전역 레지스트리 등록**: `crates/chesslayer/src/content/pieces/mod.rs`에 모듈 선언, `pub use`, 정의를 추가한다. 일반·강화 기물은 `ALL`, 모노피스 조우의 기물은 `MONOPIECE`에 등록한다. 양쪽 진영의 전투 정의 조회는 두 배열을 모두 사용한다.
- [ ] **영웅 부대 행마 비용 등록**. 모든 종류의 기물에 대해 종류 ID와 명시적 비용을 한 번씩 등록한다. 몬스터 전용 기물도 포함한다. [영웅 부대 행마 비용표](../../crates/chesslayer/src/modes/hero/movement_costs.rs)
- [ ] **SVG 에셋 추가**: `web/src/assets/pieces/<image_key>-white.svg`와 `<image_key>-black.svg`를 추가하고(레이어가 별도 `image_key`를 쓰면 함께 추가) `web/src/assets/pieces/provenance.json`에 출처를 기록한다.
- [ ] **부대 테크트리 연결 (강화 기물일 때)**: 해당 부대의 `tech_tree` 슬라이스(예: `modes/avenger/tech_tree.rs`)에 `UpgradeEdge`를 추가한다. 이미 등록된 기물끼리 연결할 때는 테크트리만 수정한다.
- [ ] **계약 검증**. `cargo test -p chesslayer --lib battle::faction_tests`, `cargo test -p chesslayer --test content_contracts`, `cargo test -p chesslayer --test content`를 실행한다.

일반 기물과 능력은 `content/pieces/`에 선언형으로 정의한다. 보드 구조·턴 규칙·기물이나 보스의 고유 상태 자체를 바꾸는 예외적이고 무거운 기믹만 [`battle/specials/`](../../crates/chesslayer/src/battle/specials/mod.rs)(`avenger.rs`, `boss.rs`, `phoenix.rs`, `monopiece.rs`)에 격리한다.

## 1. 완전한 정의 파일 만들기

아래는 대각선 두 칸을 뛰는 **새 기물 예시**다. 중간 칸은 검사하지 않고 도착 칸의 아군/적 여부를 공통 계산기가 판정한다. 아직 등록된 콘텐츠가 아니므로 2단계 등록을 함께 적용한다.

`crates/chesslayer/src/content/pieces/dancer.rs`의 예시다.

```rust
use super::{movement, PieceDefinition};
use crate::PieceType;

pub const DANCER: PieceType = 101;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    value: 30,
    description: "대각선 두 칸을 뛰어 이동·포획합니다. 중간 기물은 뛰어넘습니다.",
    ..PieceDefinition::new(DANCER, "dancer", "무희", movement)
};

fn movement() -> String {
    movement::steps(&[(-2, -2), (-2, 2), (2, -2), (2, 2)])
}
```

`101`은 예시다. 전역 레지스트리에서 사용 가능한 종류 ID와 키를 확인하고 다른 기물과 겹치지 않게 지정한다. 같은 룩을 출발점으로 삼아도 부대마다 서로 다른 강화 연결을 선언할 수 있다. 보드의 `Piece.id`는 배치할 때 따로 배정한다.

### 기본 속성

`PieceDefinition::new(kind, key, name, movement)`의 네 인자는 필수다.

| 속성 | 설명 |
| --- | --- |
| `kind: PieceType` | `u16` 숫자 종류 ID. 0은 예약하고, 이미 출시한 ID는 유지한다. |
| `key: &'static str` | 보드 카탈로그/DSL의 고유 이름. `piece(dancer)`, `transition(dancer)` 등이 참조하므로 단순한 영문 식별자를 권장 |
| `name: &'static str` | UI·기록의 한글 이름 |
| `movement: fn() -> String` | Chesssembly 소스를 반환. 각 전투 시작 때 파싱 |

다음은 필요한 경우에만 덮어쓴다.

| 선택 속성 | 기본값 | 설명 |
| --- | --- | --- |
| `value: i32` | `10` | AI 기물 가치 산정의 기본값 |
| `combat_profile: Option<(PieceClass, i32)>` | `None` | 카드가 참조하는 전투 분류와 점수. 비어 있으면 전투 엔진의 기본 분류와 점수를 사용한다. 예를 들어 `Some((PieceClass::Minor, 3))`은 표시 이름과 무관하게 경량 기물 점수 3을 지정한다. |
| `family: PieceFamily` | `Other` | 나이트·비숍 계열에 해당하면 정의에 분류를 지정한다. |
| `enemy_policy: Option<EnemyPolicy>` | `None` | 주 로얄로 배치됐을 때 사용할 AI 정책. 기본 탐색 예산은 전투 노드 등급을 따른다. |
| `enemy_intents: Option<IntentPolicy>` | `None` | 주 로얄로 배치됐을 때 사용할 행동 예고 정책. 비어 있으면 편성에 공통 기본값을 적용한다. |
| `description: &'static str` | `""` | 실제 능력 설명. 등록 시 반드시 작성하며 UI가 그대로 표시 |
| `presentation: PiecePresentation` | `PiecePresentation::EMPTY` | 도감·검사 화면·전투 사이드바에서 공유하는 행마 유형·보조 안내·지속 특성 표시 메타데이터([`presentation.rs`](../../crates/chesslayer/src/content/pieces/presentation.rs) SSOT) |
| `promotions: &'static [PieceType]` | `&[]` | 최종 랭크 승격 대상. 휴식 강화와 독립적인 목록 |
| `initial_double_step: bool` | `false` | 기존 폰 첫 두 칸 규칙 재사용. 일반 행마는 별도로 정의 |
| `royal`, `pawn`, `infantry`, `monster_only` | `false` | 전투 분류와 도감의 기본 역할. 부대가 시작 로스터나 영구 강화에 사용하는 기물은 그 부대의 아군 항목에 표시된다. |
| `can_act: bool` | `true` | 자체 이동·능력을 실행할 수 있는지 지정 |
| `capture_condition: CaptureCondition` | `Default` | 포획 판정을 기본 규칙 또는 읽기 전용 함수로 정의 |
| `layers`, `initial_layer` | `&[]`, `0` | 형태별 재정의 목록과 배치 시 초기 레이어 ID |

이미지는 `web/src/assets/pieces/<image_key>-white.svg`와 `<image_key>-black.svg`로 등록한다. 기본 `image_key`는 기물의 `key`이며, 레이어에서 다른 `image_key`를 지정하면 그 키의 SVG도 필요하다. 공용 `PieceImage.tsx`는 시체에 `corpse.svg`를 사용한다. 신규 이미지의 원본 경로·변경 내용·라이선스 확인 상태는 `web/src/assets/pieces/provenance.json`에 기록한다. [에셋 안내](../reference/ASSETS.md)

## 2. 등록하기 — 필수

`crates/chesslayer/src/content/pieces/mod.rs`에 모듈과 정의를 추가한다.

모듈은 기존 선언과 함께 둔다.

```rust
mod dancer;
pub use dancer::DANCER;
```

`ALL` 배열에는 해당 정의를 추가한다.

```rust
dancer::DEFINITION,
```

모든 부대에서 `pieces::DANCER`로 종류 ID를 참조한다. 전투는 각 정의의 `kind`로 프로그램을 조회한다.

영웅 부대의 `COSTS`에 같은 종류 ID와 그 기물의 행마 마나 소비량을 한 줄로 추가한다. 이 값은 기물별로 조정하며, 전투에서 영구 강화나 승격이 적용되면 현재 종류의 항목을 사용한다. `cargo test -p chesslayer --test content compendium_reads_registered_squad_content`는 비용표가 전역 레지스트리와 일대일로 대응하는지 확인한다. [영웅 부대 행마 비용표](../../crates/chesslayer/src/modes/hero/movement_costs.rs)

### 적 행동 예고 표

`IntentPolicy::Fixed`는 라운드별 `IntentSlot` 목록을 받는다. 일반 슬롯의 `boss_movement`는 `None`으로 둔다.

`IntentPolicy::Random`은 `crate::ai::intent::WeightedIntent` 목록을 받는다. 항목에 행동 종류, 가중치, 선택적인 조건 함수를 지정한다. 재사용 간격은 조건 함수에서 능력의 마지막 실행 라운드와 현재 라운드를 비교해 표현할 수 있다. [행동 예고 방식과 기본값](../architecture/AI_SEARCH.md#행동-예고)

## 3. 행마와 Chesssembly 연결

`Battle`은 전역 레지스트리의 `key`로 보드 카탈로그를 만들고 기본 행마와 레이어별 `LayerMovement::Program`을 `Program::parse()`로 파싱한다. 턴 중 `Battle::battle_actions(from)`가 활성 레이어를 기준으로 행마와 등록된 능력의 합법 후보를 만든다. `Battle::apply_battle_action()`은 행동 수, 이동 이력, 가호, 지속 상태, 로얄 판정을 처리한다.

Chesssembly는 현재 보드에서 행마 후보를 만든다. 추기경의 무제한 분기 반사는 `cardinal.rs`의 `native_movement`가 같은 행마 자료형으로 후보를 만든다.

### 공통 조합 함수

`content/pieces/movement.rs`:

- `steps(directions)`: 각 방향의 `take-move(dx,dy)`를 `;`로 연결. 나이트, 킹처럼 지정한 변위 한 번의 이동/포획에 사용한다.
- `slides(directions)`: 각 방향의 `take-move(dx,dy) repeat(1)`. 빈 칸을 따라 반복하고 첫 적 포획에서 멈추며 아군을 통과하지 않는다.
- `DIAGONAL`, `ORTHOGONAL`, `KNIGHT`: 기존 방향 순서.
- `all_directions()`: 대각선 다음 직선 순서. 퀸·킹·아마존이 공유한다.

아마존의 정의는 `movement::slides(&movement::all_directions())`와 `movement::steps(movement::KNIGHT)`를 합친다. 퀸·나이트는 각 정의 파일에 방향 순서가 지정된 스크립트를 둔다. 같은 행마를 물려받는 강화는 기존 함수를 참조할 수 있다. 태풍 폰은 템페스트 폰의 행마를 참조하고 자신의 능력만 추가한다. 후보 순서는 동점 AI와 인덱스를 사용하는 적 이동 명령에 영향을 준다.

### 직접 DSL 반환

`movement()`는 다음처럼 기존 DSL을 그대로 반환할 수도 있다.

```rust
fn movement() -> String {
    "move(0,1); enemy(-1,1) take(-1,1); enemy(1,1) take(1,1)".into()
}
```

각 체인은 원점에서 시작한다. 방향 `+1`인 플레이어의 `(dx,dy)`는 `(file + dx, rank - dy)`이며, 적은 두 축이 반전된다. 연쇄·분기와 행마식의 실행 조건은 [체섬블리 레퍼런스](../reference/CHESSEMBLY.md)를 따른다.

## 4. 실제 게임에 등장시키기

등록한 종류를 게임에 배치하려면 해당 공급처에 연결한다.

### 적 편성 — 선택한 전투에 출현시키려면

대상 부대의 조우 정의 파일(신규 조우는 의미 있는 파일명 권장, 기존 복수귀 레거시 조우는 `modes/avenger/content/encounters/floorN/encounter_*.rs`)에서 `EncounterDefinition.placements`에 배치를 추가한다. 예를 들어 다음 항목은 c7에 예시 기물을 배치한다.

```rust
Placement::new(DANCER, 2, 1),
```

적 인스턴스 ID는 배치 목록 순서에 따라 100부터 할당한다. 고정 로얄은 `royal_id`와 `additional_royal_ids`에 배치 ID로 지정한다. 새 편성은 `floor`와 `tier`를 지정한 정의를 `encounters::ENCOUNTERS` 끝에 추가한다. [조우 등록](encounters.md)

### 아군 시작 진형 — 필요할 때만

모드에 등록한 `starting_roster`가 원하는 종류와 시작 칸을 반환하도록 구성한다. 시작 진형이 영구 로스터의 ID와 부활 원점을 결정한다. 기존 부대의 진형 변경은 저장 복원에 영향을 준다. [부대 추가](adding-characters.md)

### 휴식 강화·다른 콘텐츠의 참조 — 필요할 때만

부대의 `tech_tree`에 해당 연결을 등록한다. 다음 예시는 폰에서 무희로 이어지는 강화 하나다.

```rust
UpgradeEdge {
    from: pieces::PAWN,
    to: pieces::DANCER,
    key: "dancer",
    effect: "대각선 두 칸을 뛰어 이동·포획합니다.",
    requirement: "살아 있는 폰 · 쉼터 행동 1회",
    required_owned: &[],
},
```

`key`는 저장되는 강화 이력에 쓰이므로 출시 후 유지한다. 복합 강화는 해당 연결의 `required_owned`에 필요한 종류를 나열한다. 쉼터, 보상, 도감의 강화 정보와 저장 이력은 같은 부대 테크트리에서 읽는다. 최종 랭크 승격은 기물의 `promotions`에 등록한다. [복수귀 테크트리](../../crates/chesslayer/src/modes/avenger/tech_tree.rs)

## 5. 특수 능력의 경계

- 기존 DSL로 표현 가능한 조건부 행마·제자리 포획·교환·종류 변환은 정의의 `movement()`에서 작성할 수 있다. 기존 액션 적용기가 실행한다.
- `initial_double_step: true`는 일반 폰/바운싱 폰의 첫 두 칸 규칙을 재사용한다. 이동한 적이 없고 플레이어 rank 6 / 적 rank 1일 때, 두 칸 모두 비어 있는 후보만 일반 후보 뒤에 붙인다. DSL은 `movement.rs`, 이동 이력 검사는 `Battle`이 담당한다.
- 가호·역습·로얄 보호는 종류별 행마가 아니라 공통 전투 규칙이다. 새 기물에도 기존 규칙이 적용된다.
- 반응형 능력은 기물 정의의 `abilities`에 등록한다. [`AbilityDefinition`](../../crates/chesslayer/src/battle/abilities.rs)에 `AbilityId`, `AbilityTrigger`(`AfterPieceAction`, `AfterCorpseCapture`, `AfterAlliedCorpseCapture`, `OnMove`, `OnCapture`, `OnDamaged`, `OnTurnStart`, `OnTurnEnd`, `OnDefeat`), `AbilityCondition`, `AbilityTargeting`(`Actor`, `Other`, `RandomAlly`, `Ally`, `EnemyNonroyal`), `AbilityLimit`과 `AbilityEffect`(`GrantMoveRights`, `RemovePiece`, `GrantStatus`, `ReduceStatus`, `PlayerResources`, `CurrentPlayerResource`, `Damage`, `Heal`, `Summon`, `ApplyCellEffect`, `TransitionLayer`, `Resources`) 목록을 조합한다. 같은 효과를 물려받는 강화형은 동일한 `AbilityId`와 정의를 참조할 수 있다.
- 직접 선택하는 능력은 `active_abilities`에서 후보 생성과 실행 동작을 연결한다. 사격 프로필을 쓰는 기물은 같은 정의에서 프로필을 선택한다. 살아 있는 기물이 제공하는 진영 규칙은 `passive_abilities`에 연결한다. 정찰병의 시작 보너스, 기수의 행마 주사위, 언덕의 왕의 승리 칸, 창고의 폭발에는 각각 `starting_bonuses`, `rolled_movement`, `movement_goal`, `on_defeat`가 있다. [전투 능력과 효과](../architecture/BATTLE_ENGINE.md)
- 기물 전용 능동 능력은 같은 파일에서 `ActiveAbilityDefinition::custom(CustomActiveAbility { ... })`로 등록할 수 있다. 검사 화면·사이드바·도감의 표시 정보는 Rust의 [`content/pieces/presentation.rs`](../../crates/chesslayer/src/content/pieces/presentation.rs)가 단일 진실 원천(SSOT)이므로 `PieceDefinition.presentation` 또는 `PieceLayer.presentation`에 둔다. 반응 효과의 설명은 `AbilityDefinition::with_presentation`으로 등록하고, 도감에 별도 설명을 표시하려면 `PassivePresentation::in_compendium()`을 사용한다.
- `transition(name)`은 등록된 `key`로 전투 보드의 종류를 변환한다. 최종 랭크 승격은 Battle이 `promotions`를 확인해 같은 효과를 붙인다. 로얄은 전투 중 인스턴스 ID로 추적한다. 다음 전투의 아군 로얄은 영구 `royal` 지정과 로얄 종류 정의로 확인한다.
- 로얄 포획과 승패는 전투 엔진에서 판정한다. 캐슬링과 앙파상 카드는 전투 엔진의 능력 경로를 사용한다. [카드 정의와 효과](adding-cards.md)

### 레이어와 포획조건

형태가 바뀌는 기물은 `PieceDefinition.layers`에 필요한 재정의만 추가한다. `PieceLayer::new(id)`에서 생략한 `image_key`, `name`, `description`, `presentation`, `movement`, `can_act`, `capture_condition`, `active_abilities`, `abilities`, `passive_abilities`는 기물 정의의 값을 상속한다. 능력 슬라이스를 `Some(&[])`로 지정하면 해당 형태에서 기본 정의의 능력을 비운다. `initial_layer`는 기물을 배치할 때 사용하며 기본 레이어 0도 필요에 따라 명시적으로 정의할 수 있다. 행마 재정의는 `LayerMovement::Program(행마_함수)` 또는 `LayerMovement::Native(후보_함수)`를 사용한다. `on_turn_end`는 아군과 적군 양 진영의 턴 종료에 모두 실행된다.

기물 정의나 레이어의 `CaptureCondition::Custom(fn(&CaptureContext<'_>) -> bool)`에서 피격자·활성 레이어·최종 체력·원인과 관련 상태를 읽어 판정한다. `Default`는 유효 체력이 0 이하이거나 시체화될 때 포획으로 본다. 효과에서 형태를 바꿀 때는 `Battle::transition_piece_layer(at, layer)`를 호출한다. 전환 시 `PieceLayer.starting_stats`를 만나면 체력과 공격력을 적용하며 최초 배치에는 기물 정의의 `starting_stats`를 우선한다.

신성 불사조의 레이어 0은 기존 행마와 이미지를 상속하고, 체력이 소진되면 `on_defeat`에서 레이어 1로 전환한다. 레이어 1은 `divine_egg` 이미지, 이동 불가 행마, 기본 포획조건과 적 턴 종료 반응을 등록한다. 부화할 때는 같은 API로 레이어 0에 복귀한다. 두 형태가 같은 인스턴스 ID와 종류를 사용한다. 기존 `divine_egg` 종류는 이전 편성과 도감에서 읽을 수 있다. [신성 불사조 정의](../../crates/chesslayer/src/content/pieces/nova_phoenix.rs) · [레이어와 포획 처리](../architecture/BATTLE_ENGINE.md#기물-레이어와-확정-포획)

## 6. 확인하기

전역 기물 ID·키와 이미지, 부대별 시작 로스터와 강화 경로는 `cargo test -p chesslayer --test content_contracts`로 확인한다. DSL 파싱과 도감 연결은 `cargo test -p chesslayer --test content`로 확인한다. 행마를 변경했다면 `new_movements`, `variants`, `composite_pieces` 중 해당 통합 테스트를 실행한다. Chesssembly 문법이나 계산기를 변경한 경우 `cargo test -p chessembly`도 실행한다.

새 행마는 시뮬레이터 또는 기물 테스트장에서 양쪽 진영의 경계·차단·포획을 확인한다. 이미지 변경은 해당 화면에서 확인하고, 자산 등록 방식을 수정했으면 `npm run test:e2e --prefix web -- tests/content-art.spec.ts`로 양측 키의 실제 자산 연결을 검사한다. [작업별 검증과 WASM 준비](../development/TESTING.md)
