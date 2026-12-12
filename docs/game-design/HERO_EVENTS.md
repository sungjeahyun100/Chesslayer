# 영웅 부대 이벤트와 UI 연동

[영웅 이벤트 등록부](../../crates/chesslayer/src/modes/hero/events/mod.rs) · [웹 타입](../../web/src/types.ts) · [명령 생성 함수](../../web/src/hero/heroView.ts) · [기본 입력 예시](../../web/src/hero/HeroEventControls.tsx) · [복수귀 이벤트](EVENTS.md)

## 방문과 완료

[기존 지도](ACT_MAP.md)의 `event` 노드에서 `{"type":"select_node","id":0}`처럼 현재 선택 가능한 노드 ID를 보낸다. 영웅은 진입 시 아래 목록에서 조건을 만족하는 이벤트를 균등 추첨한다. 직전 방문과 같은 종류는 연속 추첨하지 않는다. 지도 생성, 방 확률, 복수귀의 이벤트 목록은 그대로다. `hero_ambush`와 복수귀의 `ambush`는 별개다.

| `event.kind` | 표시명 | `event.hero.category` | `service` | 추가 조건과 진입 처리 | 완료 방법 |
| --- | --- | --- | --- | --- | --- |
| `hero_rescue` | 구조 | `positive` | `recruit` | 휴식과 같은 풀에서 서로 다른 후보 최대 3종 확정 | 무료 1기 배치 또는 교체 후 결과 확인. 영입 없이 나가도 됨 |
| `hero_enhancement` | 강화의 방 | `positive` | `enhance` | 완전한 진화석 1개 즉시 지급 | 0회 이상 사용 후 나가기 |
| `hero_prayer` | 기도의 방 | `positive` | `revive` | 원래 칸이 비어 있는 부활 가능한 사망 기물이 있어야 함 | 무료 1기 부활 후 결과 확인 또는 나가기 |
| `hero_shop` | 상점 | `neutral` | `shop` | 기존 영웅 상점 개점 | `shop_leave` |
| `hero_sacrifice` | 제물방 | `neutral` | `sacrifice` | 생존 비로얄만 선택 가능 | 일괄 확정 후 결과 확인 또는 나가기 |
| `hero_blacksmith` | 대장장이의 방 | `neutral` | `enhance` | 진입 지급 없음 | 0회 이상 사용 후 나가기 |
| `hero_ambush` | 앰부쉬 | `negative` | `duel` | 생존 비로얄이 있어야 함. 무작위 1기로 즉시 전투 | 승패 처리 후 결과 확인 |
| `hero_minefield` | 함정 - 지뢰밭 | `negative` | `minefield` | 생존 비로얄이 있어야 함. 무작위 1기 사망 즉시 확정 | 결과 확인 |

화면은 먼저 `Snapshot.phase`로 결정한다. `node_kind`는 전투와 상점에서도 `event`다. `event.hero`가 있으면 영웅 전용 데이터가 제공된다. 제목과 문구는 `event.title`, `event.description`을 그대로 사용하고 분류는 `hero.category`를 읽는다. `grade`는 기존 표시 등급이다.

1. `phase: "event"`에서 `stage: "choosing"`이면 서비스 입력을 받는다. `event.choices`에는 이때 `leave`가 있다. 남은 후보, 강화석, 부활 횟수를 소진할 필요가 없다. 구조를 건너뛰어도 휴식의 스킵 골드는 지급되지 않는다.
2. `phase: "combat"` 또는 `"shop"`이면 해당 공용 화면에서 진행한다. 이때도 이벤트 정보가 유지되고 이벤트 종료 버튼은 없다.
3. `phase: "event"`에서 `stage: "resolved"`이면 이미 처리가 끝났다. `event.result.message`와 확정 데이터를 표시하고 `continue`를 보낸다.
4. 종료는 현재 `event.choices` 중 활성화된 ID로 `{"type":"event_choice","instance_id":1,"choice":"continue"}`를 보낸다. `leave`도 같은 형식이다. 일반 지도에서는 `phase: "map"`으로 복귀한다. 커스텀 지도의 마지막 방은 기존 규칙에 따라 `victory`가 될 수 있다. `stage: "completed"`는 직전 결과 보존용이다. 다음 방 진입 시 사라진다.

## 상태와 명령

WASM의 `game.dispatch(JSON.stringify(command))`는 성공 시 새 **전체 Snapshot의 JSON 문자열**을 반환한다. 거절하면 오류가 발생하며 부대, 재화, RNG, 방문 진행과 명령 기록은 유지된다. React의 `send(command)`는 수락 여부를 반환한다. 이후 전달되는 최신 스냅샷에서 결과를 읽는다. 조회는 `JSON.parse(game.snapshot())`을 사용한다.

`event.instance_id`는 방문 순번이다. 전용 명령에는 방문 순번과 `event.hero.revision`이 모두 필요하다. `revision`은 0에서 시작해 이 방문의 전용 행동이 수락될 때마다 증가한다. 확률 강화 실패도 유효한 시도다. 같은 입력을 재전송하면 이전 번호가 거절된다. 저장 형식의 `mode_revision`과 구별한다.

```ts
// web/src/hero/heroView.ts
if (state.phase === "event" && state.event?.hero && state.event.stage === "choosing") {
  send(heroEventCommand(state.event, { type: "sacrifice", piece_ids: selectedIds }))
}
```

위 함수는 다음 형태의 명령을 만든다. 숫자는 예시다.

```json
{
  "type": "mode",
  "game_mode": "hero",
  "command": {
    "type": "event",
    "instance_id": 1,
    "revision": 0,
    "action": { "type": "sacrifice", "piece_ids": [4, 77] }
  }
}
```

### 스냅샷 필드

`EventView.hero`는 아래 공통 필드와 해당 서비스 한 행을 합친 객체다. [실제 타입 정의](../../web/src/types.ts)의 `HeroEventView`, `HeroEventAction`, `HeroEventCommand`를 가져와 사용한다. `id`는 인스턴스 ID, `kind`는 종류 번호다. 기본 보드 인덱스는 a8이 0, e8이 4, e2가 52, h1이 63이다.

```ts
type PieceKind = { kind: number, key: string, name: string }
type EventPiece = PieceKind & { id: number, cell: number | null }
type Placement = { cell: number, replace_id: number | null }
type HeroData = { category: "positive" | "neutral" | "negative", revision: number } & (
  | { service: "recruit", offers: PieceKind[], placements: Placement[], recruited_id: number | null }
  | { service: "enhance", targets: number[], stones_gained: number }
  | { service: "revive", targets: number[], cost: number, remaining: number, revived: number[] }
  | { service: "shop" }
  | { service: "sacrifice", targets: number[], stones_per_piece: number, sacrificed: EventPiece[], count: number, stones_gained: number }
  | { service: "duel", participant: EventPiece, start_cell: number, enemy: EventPiece, won: boolean | null }
  | { service: "minefield", target: EventPiece }
)
```

- `targets`와 `placements`는 선택 대기 중인 스냅샷에서 엔진이 계산한다. `rest_options`에서 ID로 이름, 종류, 강화 이력, 사망 여부, `origin`과 현재 `cell`을 찾는다. 사망 기물은 `cell: null`이다. 휴식용 `can_revive`, `can_upgrade`를 이벤트 버튼 판정에 쓰지 않는다.
- 처리 후 부대 전체는 같은 응답의 `rest_options`, 생존 기물은 `pieces`, 다음 전투 예상 배치는 `next_battle_pieces`를 본다. 전투 중에는 참가자만 보인다. 재화는 `gold`와 `inventory`가 기준이다. 명세의 완전한 강화석은 게임의 기존 **완전한 진화석**(`perfect_evolution_stone`)이다.
- `event.result`는 결과 확인이 필요한 경우 채워진다. `choice_id`는 `recruit`, `revive`, `sacrifice` 또는 자동 처리 시 `null`이다. 영웅 서비스의 세부 결과는 `event.hero`에 있다. 사망은 공용 `result.effects`에도 남는다.

### 전용 action과 반환된 스냅샷

| 입력 | 사용 방법과 결과 |
| --- | --- |
| `{type:"recruit", offer_index, cell, replace_id}` | `offers`의 0부터 시작하는 인덱스와 `placements`의 한 항목을 그대로 전송한다. 빈칸은 `replace_id:null`이다. 확정 시 새 ID가 `recruited_id`에 들어가고 `resolved`가 된다. 후보를 다시 고를 수 없다. |
| `{type:"revive", piece_id}` | `targets`에서 하나를 보낸다. 휴식과 같은 원래 칸·동일 ID·강화 이력을 유지한다. `cost`만큼 금화를 내고 `remaining`이 감소하며 `revived`에 ID가 추가된다. 횟수 또는 대상이 소진되면 `resolved`가 된다. |
| `{type:"evolve", piece_id, target, stone, count}` | `targets`의 ID와 `upgrade_paths`의 해당 기물 경로에서 선택한 목적 종류 번호를 보낸다. `stone`은 `"perfect"` 또는 `"imperfect"`다. 수량과 확률은 `getHeroGrowthView(state).evolution_costs`에서 읽는다. 처리 후에도 `choosing`이며 보유량과 기물 종류, 이력을 갱신한다. |
| `{type:"use_item", id, target}` | 강화 서비스에서 변환과 경험 추출에 사용한다. `inventory[].usable`과 `targets`를 따른다. 변환은 `{type:"none"}`, 추출은 `{type:"piece",id}`다. 결과는 갱신된 인벤토리와 로스터에 반영된다. |
| `{type:"sacrifice", piece_ids}` | `targets`의 서로 다른 ID 배열을 한 번에 보낸다. 배열 전체가 유효해야 한다. `sacrificed`는 선택 순서의 제거 전 기물과 위치, `count`는 제물 수, `stones_gained`는 실제 지급량이다. 빈 배열도 0기로 확정된다. |

구조의 후보·교체 미리보기와 제물의 체크 상태는 화면에서만 보관한다. 선택 취소는 로컬 상태를 비운다. 최종 확인 전까지 변경 명령이 필요 없다. 교체할 기물과 위치를 임의로 조합하면 거절된다. 제물은 강화 단계와 무관하게 기물당 1개를 주며, 사망 목록에서도 빠지므로 부활할 수 없다.

강화 화면은 [HeroUpgradeScreen](../../web/src/hero/HeroUpgradeScreen.tsx), [HeroConsumableBar](../../web/src/hero/HeroConsumableBar.tsx), `heroGrowthCommand(state, action)`을 공유한다. `mode_state.custom`에서 비용, 변환, 추출 미리보기를 읽는다. `stones_gained`는 방 진입 때 지급한 수량이다. 강화 실패와 명령 거절은 구별한다. 실패 시 진화석이 소비되며 기존 종류가 유지된다. 휴식 전용 `rest_*`와 방문 정보가 없는 강화·소모품 명령은 이벤트에서 거절된다.

## 상점과 앰부쉬

### 상점

[기존 상점 화면](../../web/src/LocationPanel.tsx)을 사용한다. 아래 명령은 모두 최상위 `type`으로 보낸다. 별도의 이벤트 완료 명령은 없다.

| 명령 | 결과 |
| --- | --- |
| `{type:"shop_buy", index}` | `shop_products[].index`의 상품을 구매한다. `purchased`, `gold`, 부대 또는 인벤토리가 바뀐다. |
| `{type:"shop_incinerate", id}` | `shop_roster.incineration`의 기물 ID를 소각한다. 잔액과 슬롯이 갱신된다. |
| `{type:"shop_reroll"}` | 명시적인 유료 새로고침이다. `shop_reroll_cost`와 상품 목록이 갱신된다. 화면 표시나 복원 중 호출하지 않는다. |
| `{type:"shop_leave"}` | 이벤트 노드를 완료하고 원정으로 복귀한다. |

### 앰부쉬

진입 응답부터 `phase: "combat"`이다. `hero.participant.cell`은 원래 위치, `start_cell`은 임시 시작 칸, `enemy`는 적의 시작 정보다. 전투 진행 중 `won`은 `null`이다. `fight`, `bypass` 선택이나 별도 전투 시작 명령이 없다.

- 기존 전투 화면에 `pieces`, `moves`, `abilities`, `effect_choice`, 마나와 적 예고를 전달한다. `{type:"move",from,to,promotion?}`, `{type:"use_ability",from,ability,targets}`, `{type:"resolve_effect",target}`, `{type:"end_turn"}`과 기존 적 Worker의 선택 명령을 사용한다. 명령마다 최신 전투 스냅샷이나 종료 결과를 받는다. [전투·Worker 계약](../architecture/FRONTEND-ARCHITECTURE.md)
- 적 포획 시 `won:true`이고 별도 승리 보상은 없다. 아군 참가자 제거 시 `won:false`이고 그 기물만 원래 로스터에서 사망 처리된다. 참가자의 마나 비용과 능력을 유지하며 목표 칸 도달만으로 승리하지 않는다.
- 종료 동작의 응답은 `phase:"event"`, `stage:"resolved"`다. 이 시점에 원래 배치와 부대가 이미 복원된다. 전투 마지막 장면에는 이전 보드와 `combat_events`를 사용한다. `continue_reward`나 원정 패배 화면을 열지 않는다. 시작 효과로 즉시 종료될 수도 있다.

### 지뢰밭과 사망 연출

지뢰밭은 진입 응답이 곧 `resolved`다. `hero.target.id`와 `hero.target.cell`이 추첨한 대상과 **제거 전 칸**이다. 지뢰밭과 앰부쉬 패배의 `event.result.effects`에는 `{kind:"piece_loss",before:EventPiece,after:EventPiece}`가 들어간다. `after.cell`은 `null`이며 일반 사망으로 부활할 수 있다. 연출이 끝나면 결과 확인만 보낸다.

## 디버거, 저장과 재진입

- 원정 디버거에서 영웅 부대를 선택하고 원정 경로 빌더에서 지점을 이벤트로 바꾼다. 무작위 또는 8종 중 하나를 선택한다. `expedition_debug_mode_catalog("hero")`의 `events`와 `nodes`가 목록의 원본이다. 기도의 방은 사망 아군을, 앰부쉬와 지뢰밭은 생존 비로얄을 준비한다. 지정 진입도 대상 유효성을 검사한다.
- 커스텀 노드에 `"kind":"event","spec":{"type":"event","kind":"hero_prayer"}`를 설정한다. 지도에서 즉시 진입하려면 `game.debug_dispatch(JSON.stringify({type:"enter_node",kind:"event",spec:{type:"event",kind:"hero_prayer"}}))`를 호출한다. 결과는 일반 진입과 같은 스냅샷 문자열이다. `spec`을 생략하면 무작위다. `{type:"restart_node"}`는 진입 **직후** 체크포인트로 돌아가며 이후의 선택은 되돌린다.
- `game.save()`와 `WebGame.restore(saved)`로 시드와 수락된 명령을 재생한다. v32의 영웅 `mode_revision`은 3이다. 리비전 1·2 기록은 `legacy_hero_event_steps` 구간만 당시의 이벤트 자동 통과를 재현한다. 이후 방문부터 새 규칙을 사용한다.
- 재진입 시 스냅샷만 읽는다. 복원한 결과를 다시 연출할지는 화면에서 결정할 수 있다. 연출 중복을 막으려면 저장 슬롯·방문 순번·단계로 구분한다. 화면 로딩, 새로고침, 뒤로 가기, 애니메이션 콜백에서 진입, 추첨, 지급, 제거, 강제 승패를 호출하지 않는다.
- UI는 로얄 여부, 부활 가능성, 배치 가능 칸, 비용과 강화 확률, 보상 수량, 전투 종료를 독자적으로 판정하지 않는다. 기물 이름이나 로그로 규칙을 추론하지 않는다. 부대 편집과 디버거 강제 승패는 일반 플레이 명령으로 사용하지 않는다.

## 임시 규칙과 조정 위치

- [앰부쉬 설정](../../crates/chesslayer/src/modes/hero/events/ambush.rs)의 적 종류는 **룩**, 아군 시작 칸은 **e2**로 임시 지정했다. 적 위치 e8은 고정이다. 전투 중 탄약과 임시 상태는 이월하지 않고 사망 결과만 반영한다.
- [이벤트 정의](../../crates/chesslayer/src/modes/hero/events/mod.rs)에서 기도의 방은 1회·0골드, 제물방은 영구 제거, 지뢰밭은 부활 가능한 사망으로 정했다. 구조와 기도의 방도 사용하지 않고 나갈 수 있다. 후보가 없는 제물방은 그냥 나갈 수 있다.
- 초기 선택 풀 순서와 임시 전투 설정은 재생 결과에 영향을 준다. 이미 저장된 기록의 재생 경계를 검토한 뒤 변경한다.
