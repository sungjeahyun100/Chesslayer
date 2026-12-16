# 부대 게임 모드 추가

기본 캠페인 부대를 추가할 때는 `crates/chesslayer/src/modes/<squad>/mod.rs`를 만들고, `crates/chesslayer/src/modes/mod.rs`에 `mod <squad>;`와 `MODES`의 `&<squad>::DEFINITION` 항목을 추가한다. 기존 기물과 SVG를 재사용한다면 새 파일은 부대 모듈 하나다. 부대 선택, 도감, 시뮬레이터는 등록된 모드를 읽으며, 공용 UI는 부대 ID 하드코딩 없이 스냅샷의 `capabilities`·자원·인벤토리·보상 필드로 구동된다. [모드 등록부](../../crates/chesslayer/src/modes/mod.rs) · [복수귀 모드](../../crates/chesslayer/src/modes/avenger/mod.rs)

## 최소 수정 체크리스트

- [ ] **부대 정의 작성**: `crates/chesslayer/src/modes/<squad>/mod.rs`에 `ModeDefinition` 작성(`character`, `starting_roster`, `tech_tree`, `encounters`, `battle_rules`, `shop`, `rewards`, `route`).
- [ ] **모드 등록**: `crates/chesslayer/src/modes/mod.rs`에 `mod <squad>;`와 `MODES` 항목 추가.
- [ ] **전용 상태·명령 (필요 시)**: 원정 영구 상태가 필요하면 `starting_mode_state`로 `mode_state.custom` 초기값을 제공하고, 전용 명령이 있으면 `dispatch` 핸들러를 등록한다.
- [ ] **계약 검증**: `cargo test -p chesslayer --test content_contracts`로 로스터·테크트리·층 풀·기물 등록을 검증하고, 공용 UI 능력 조합을 바꿨으면 `npm run test:e2e --prefix web -- tests/mode-capabilities.spec.ts`를 실행한다.

## 정의 항목 구성

1. 고유 문자열 ID와 이름, 설명을 정하고 시작 로스터 함수(`starting_roster`)와 시작 유물을 등록한다. 초기 로스터가 기물의 인스턴스 ID와 전투 간에 유지되는 시작 칸을 결정한다.
2. 시작 로스터와 조우의 적 종류는 전역 기물 레지스트리(`content/pieces/`)의 ID로 지정한다. 이 부대의 영구 강화는 `tech_tree: &'static [UpgradeEdge]`(`from`, `to`, `key`, `effect`, `requirement`, `required_owned`)로 독립 선언한다. 시작 로스터에서 등록한 영구 강화 경로에 도달할 수 있어야 하며 순환이 없어야 한다. 성장 경로와 별도 전투용 연결이 없는 부대는 `tech_tree: &[]`, `combat_only_upgrades: &[]`로 시작한다. [기물 추가](adding-pieces.md) · [테크트리 타입](../../crates/chesslayer/src/modes/tech_tree.rs) · [복수귀 테크트리](../../crates/chesslayer/src/modes/avenger/tech_tree.rs)
3. `encounters`에 `&[EncounterDefinition]`을 등록한다. 예를 들어 1층 부대는 `RouteRules`에서 `last_floor: |_| 1`, `campaign: None`을 지정하고, 1층 일반·엘리트·보스 정의를 하나 이상씩 제공한다. 공용 지도 생성기가 `(floor, tier)` 기반 [`FloorPool::for_floor`](../../crates/chesslayer/src/content/encounters/mod.rs)로 후보를 자동 구성한다. `campaign_encounter_visible`, `setup_encounter`, `archived_simulator_encounter`의 기본값도 `None`이다. 별도 결전이나 무한 원정을 제공할 때 `finale`, `endless`, `endless_scaling`을 지정한다. [조우 등록](encounters.md)
4. `battle_rules`에 행동·마나 규칙을, `shop`에 [`ShopRules`](../../crates/chesslayer/src/game/shop.rs)(`offers: fn(&mut Game) -> Vec<ShopOffer>`와 `card_burn_cost`)를, `starting_mode_state`에 부대 전용 원정 초기 상태(`Option<fn(u32) -> serde_json::Value>`)를 지정한다. 기본 부대는 `BattleRules::default()`, `ShopRules::NONE`, `RewardRules::NONE`, `starting_mode_state: None`, `items: &[]`, `cards: None`으로 시작할 수 있다. 카드나 마나 등 사용하는 기능의 정책과 전용 명령을 부대 모듈에 등록한다. [카드 추가](adding-cards.md)

## 보상과 성장

`RewardRules`의 `victory_gold`와 `offers`는 승전 시 자동 지급할 골드와 선택 후보를 정한다. `can_claim`은 후보와 현재 상태를 읽어 지급 조건을 검사하며, 지도에서 재방문 가능한 보상을 표시할 때도 호출된다. `claim`은 보상 효과를 실행하고, `can_continue`는 보상 단계를 완료하고 원정을 진행할 수 있는지 결정한다. 이미 완료한 보상을 다시 열었을 때는 같은 지도 상태로 돌아갈 수 있다. 공용 처리기는 후보 ID, 같은 후보의 중복 수령, 실패 시 원상 보존 및 원정 진행을 담당한다.

고유 보상은 `Reward::Custom(CustomReward { kind, name, description, image, data })`로 등록한다. `kind`와 `data`에는 보상 효과에 필요한 안정적인 키와 값을 두고, `claim`이 이를 해석한다. `Game::reward_offers_claimed()`는 현재 단계의 수령 수를 반환한다. 특정 후보의 수령 여부는 `Game::reward_offers()`와 `RewardOffer::is_claimed()`로 조회한다. 강화에는 `can_claim_upgrade`, `claim_upgrade`, `Game::reward_upgrades_claimed()`를 사용한다. 복수귀는 엘리트·보스 보상에서 강화 1회를 허용한다. 각 모드는 같은 접점에 다른 횟수·비용 정책을 등록할 수 있다. [보상 처리](../../crates/chesslayer/src/game/rewards.rs) · [복수귀 설정](../../crates/chesslayer/src/modes/avenger/mod.rs)

### 포획 결과와 영입

1. 승전 보상 후보를 만드는 `RewardRules::offers`에서 `game.capture_records()`를 읽는다. 마지막 로얄 포획을 포함한 이번 전투의 모든 확정 포획이 순서대로 들어 있다. 최종 위치나 보드 상태도 필요하면 `ModeDefinition::on_battle_finished`에 `fn(&mut Game)`을 등록한다. 원정에서 승패가 확정되면 이 함수를 보드·로스터 정리 전에 호출하며, 시뮬레이터는 최종 전투판을 그대로 표시한다. 포획 목록은 다음 전투가 시작될 때 교체되므로 보상 이후에도 필요한 항목은 모드의 보상 데이터나 전용 상태에 보관한다.
2. `victim_owner`, `captor_owner`, `cause`에 모드의 영입 조건을 적용한다. 상태·환경·자폭·기타 효과로 포획된 기물도 기록될 수 있고, 원인에 따라 포획자나 귀속 진영이 비어 있을 수 있다. 행동의 피격 대상과 `CombatEvent`는 화면에 사용한다.
3. `game.battle.piece_catalog().definition(record.victim_kind)`로 영입할 기물의 정의를 읽는다. `record.victim_layer`는 포획 당시 형태를 보존하며 영입할 기물은 정의의 `initial_layer`로 시작한다. 예를 들어 신성의 알을 부순 기록의 `victim_kind`는 신성 불사조다. 영입을 수락하는 명령에서 `game.recruit_piece(kind, origin, replace_id)`를 호출하면 전투 사이의 아군 1~2랭크(`rank` 6·7) 빈 칸에 새 인스턴스 ID와 시작 칸을 배정하거나 기존 비로얄 아군 기물을 교체한다(로얄 기물은 교체할 수 없으며, 로얄 종류를 영입해도 기존 플레이어 로얄 목표를 유지한다). [영입 처리](../../crates/chesslayer/src/game/roster.rs) · [포획 데이터](../../crates/chesslayer/src/battle/capture.rs)

## 소모품 등록

1. 모드의 `ModeDefinition.items`에 고유 ID, 이름, 설명, 이미지 키와 사용 가능한 원정 단계를 담은 `ItemDefinition`을 추가한다.
2. `can_use`와 `targets`에서 조건과 후보를 계산한다. 대상이 없는 소모품은 후보로 `vec![ItemTarget::None]`을 반환한다. 기물은 인스턴스 ID, 칸은 보드 인덱스로 지정한다. 후보 순서를 고정하고 같은 조회를 명령 검증과 화면([`InventoryPanel.tsx`](../../web/src/components/InventoryPanel.tsx))에 사용한다.
3. `consume`에서 효과를 기존 `Game`·`Battle` API를 통해 적용한다. 사용과 후처리가 모두 성공하면 효과가 확정되고 수량이 하나 줄어든다.
4. 지급 정책은 보상 수령처럼 지급을 확정하는 명령의 핸들러에서 `Game::grant_item(id, quantity)`을 호출한다. 보유 수량은 `Game::inventory().quantity(id)`, 사용 후보는 `Game::item_targets(id)`로 조회한다. [인벤토리 구현](../../crates/chesslayer/src/game/inventory.rs)

## 마나 기반 행마

`BattleRules.mana`에 `ManaPolicy`의 초기값과 턴 회복 규칙을 지정한다. 회복은 `ManaRecovery::Reset` 또는 `ManaRecovery::Add`로 등록한다. `PlayerMovement::ManaByKind(fn(PieceType) -> u32)`는 기물 종류별 고정 비용을 적용하며, `PlayerMovement::Mana(fn(&Battle, Piece) -> u32)`는 전투 상태를 참조하는 비용 규칙을 받는다. 아군 능동 능력에도 공용 마나를 소비하려면 `BattleRules.ability_mana_cost`에 `Some(fn(&Battle, Piece, ActiveAbilityId) -> u32)`를 등록한다. 카드 없는 모드는 `cards: None`을 그대로 사용할 수 있다. [전투 규칙](../../crates/chesslayer/src/battle.rs) · [마나 처리](../../crates/chesslayer/src/battle/mana.rs)

영웅 부대는 종류별 고정 비용을 사용하며 기본 퀸의 비용은 2다. 새 기물을 전역 레지스트리에 추가할 때마다 영웅 부대 비용표에 그 종류의 비용을 등록한다. 전투 중 승격하는 행마는 출발 종류의 비용을 지불하고, 이후 행마는 승격된 종류의 비용을 지불한다. 전투 스냅샷의 `pieces[].move_mana_cost`와 `moves[].mana_cost`, 다음 전투 배치의 `next_battle_pieces[].move_mana_cost`, 부대별 도감의 `pieces[].move_mana_cost`는 같은 비용 규칙을 사용한다. 도감 비용은 해당 종류를 아군으로 운용할 때의 값이다. [영웅 부대 행마 비용표](../../crates/chesslayer/src/modes/hero/movement_costs.rs) · [기물 등록](adding-pieces.md)

복원은 현재 등록된 모드 ID와 기물·강화·조우의 키를 사용한다. 지도 및 전투 상태와 난수는 저장된 값을 이어받는다. 부대 고유 상태는 해당 모듈이 저장과 복원을 관리한다. 전역 기물 레지스트리와 부대별 강화·조우는 `cargo test -p chesslayer --test content_contracts`, 공용 UI의 능력 플래그(`capabilities`)·마나·소모품·보상 동작은 `npm run test:e2e --prefix web -- tests/mode-capabilities.spec.ts`로 확인한다. 고유 상태를 추가하거나 바꾸면 해당 상태와 다음 명령을 비교하는 저장 왕복 사례를 추가한다. [왕복 테스트 정책](../development/TESTING.md#저장-변경의-왕복-검증)
