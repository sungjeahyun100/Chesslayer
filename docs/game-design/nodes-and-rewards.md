# 노드 내용물과 보상 추가 가이드

Chesslayer의 노드 동작은 공용 원정 엔진(`Game`)과 [`NodeDefinition`](../../crates/chesslayer/src/game/nodes/mod.rs)으로 분리되어 있으며, 보상은 원정 내부 보상(`Reward`)과 원정 밖 영구 보상(`PermanentRewardGrant`)을 엄격히 구분한다.

## 1. 새로운 노드 내용물 추가 방법

### 기존 노드 종류에 새 내용물 추가

기존 `NodeKind`(`Combat`, `Elite`, `Rest`, `Event`, `Shop`, `Treasure`, `Boss`)에 새 조우·이벤트·상점 상품·유물을 추가할 때는 공용 노드 파이프라인을 수정하지 않는다.

| 대상 노드 | 수정 위치 | 비고 |
| --- | --- | --- |
| 전투 / 엘리트 / 보스 | `crates/chesslayer/src/content/encounters/`, `content/dungeons/<dungeon>.rs` | `EncounterDefinition` 추가 후 던전의 등급별 풀 연결 |
| 이벤트 | `crates/chesslayer/src/game/nodes/event.rs` 등 | `DungeonDefinition.events` 목록으로 던전별 출현 범위 지정 |
| 보물 | `crates/chesslayer/src/content/relics.rs`, `MapGenerationRules.relic_pool` | 던전 지도 유물 풀에서 중복 유물은 금화 50으로 대체 지급 |
| 상점 / 휴식 | `crates/chesslayer/src/game/shop.rs`, `game/nodes/rest.rs`, `game/growth.rs` | `ITEMS`, `default_shop_offers`, 진화석 규칙 사용 |

### 새로운 노드 유형(`NodeKind`) 또는 상태(`NodeState`) 추가

1. **지도·노드 종류 등록**: [`crates/chesslayer/src/map.rs`](../../crates/chesslayer/src/map.rs)의 `NodeKind`와 `MapGenerationRules`(고정 행, 무작위 가중치)를 확장한다.
2. **노드 구현체 작성**: [`crates/chesslayer/src/game/nodes/`](../../crates/chesslayer/src/game/nodes/mod.rs) 아래 모듈을 만들고 `NodeDefinition`(`state`, `snapshot`, `on_enter`, `available_actions`, `dispatch`)을 구현한 뒤 `NodeStates`와 `definition()` 매핑에 연결한다.
3. **명령·스냅샷·저장 연결**:
   - 필요한 `Command`를 [`game.rs`](../../crates/chesslayer/src/game.rs)에 추가하고, `RunPhase` / `Snapshot` 필드를 [`snapshot.rs`](../../crates/chesslayer/src/game/snapshot.rs)와 [`web/src/types.ts`](../../web/src/types.ts)에 반영한다.
   - 노드가 자체 상태를 가지면 `game/nodes/state.rs` 및 `game/state.rs`에 저장·복원을 추가하고 [`SAVE_STATE_DESIGN.md`](../architecture/SAVE_STATE_DESIGN.md) 기준으로 `SCHEMA_VERSION` / `RULESET_ID` 갱신 여부를 판단한다.
4. **디버거·프론트엔드 연결**:
   - [`game/nodes/spec.rs`](../../crates/chesslayer/src/game/nodes/spec.rs)의 `NodeSpec`과 [`game/debugger/catalog.rs`](../../crates/chesslayer/src/game/debugger/catalog.rs)에 디버거 진입/목록을 추가한다.
   - [`web/src/screens/GameScreen.tsx`](../../web/src/screens/GameScreen.tsx), [`web/src/ActMap.tsx`](../../web/src/ActMap.tsx), [`web/src/expedition-debugger/NodeInspectorDrawer.tsx`](../../web/src/expedition-debugger/NodeInspectorDrawer.tsx)에서 해당 `phase`/`node.kind` 화면을 렌더링한다.

## 2. 신규 보상 정의 방법

### 원정 내 보상 (`Reward`, `game/rewards.rs`)

전투 승리와 노드가 지급하는 일회성 원정 보상은 [`crates/chesslayer/src/game/rewards.rs`](../../crates/chesslayer/src/game/rewards.rs)에서 관리한다.

1. **보상 변형 추가**: `Reward` 열거형(`Relic`, `Item`, `Recruit`)에 새 보상 타입을 추가하거나, 기존 `ItemDefinition`(`game/growth.rs`의 `ITEMS`)·`Relic`(`content/relics.rs`)을 추가한다.
2. **전투·던전 보상 규칙 연결**:
   - 금화와 등급별 드랍 확률/수량은 던전 정의의 `DungeonRewardRules`([`content/dungeons/mod.rs`](../../crates/chesslayer/src/content/dungeons/mod.rs))에서 설정한다.
   - 보상 수령 및 멱등 커서(claim 여부)는 `RewardState`와 `apply_reward_offer`가 담당한다.
3. **저장·디버거·UI 반영**:
   - `Reward` 및 `RewardState` 직렬화는 [`game/rewards/state.rs`](../../crates/chesslayer/src/game/rewards/state.rs)에서 관리한다.
   - 커스텀 보상 지정이 필요하면 [`DebugReward`](../../crates/chesslayer/src/game/nodes/spec.rs)와 [`expedition_debug_catalog`](../../crates/chesslayer-web/src/lib.rs)를 갱신한다.
   - UI 렌더링은 [`web/src/BattleRewards.tsx`](../../web/src/BattleRewards.tsx)와 [`web/src/expedition/RecruitPanel.tsx`](../../web/src/expedition/RecruitPanel.tsx)에서 `reward.type` 분기로 처리한다.

### 영구 보상 (`PermanentRewardGrant`, `profile.rs`)

원정 종료 후 영구 인벤토리 기물이나 영구 재화(합류 계약서·위치 교환서)를 지급할 때는 전투/원정 엔진에서 `Profile`을 직접 수정하지 않는다.

1. **원정 종료 사실 수집**: `Game::expedition_summary()`가 `ExpeditionSummary`(`expedition_id`, `settlement_id`, `outcome`, `dungeon_ids`, `recruited_pieces`)를 생성한다.
2. **정산 번들 구성 및 멱등 지급**: 정산 계층에서 `PermanentRewardGrant`(`grant_id`, `pieces`, `join_contracts`, `position_swaps`)를 만들어 `Profile::apply_reward_grant`로 전달한다.
3. **원칙**:
   - 지급에 실패하면(미등록 기물, `CORPSE` 등 비전투 기물, 빈 `expedition_id`, 오버플로) 어떤 재화/기물도 부분 반영하지 않고 원자적으로 거부한다.
   - `grant_id`(공백 trim 후 정규화)가 `applied_transactions`에 이미 존재하면 `ProfileError::DuplicateTransaction`을 반환해 중복 지급을 차단한다. [영구 성장 상세](permanent-growth.md)
