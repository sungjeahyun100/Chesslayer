# Chesslayer 시스템 아키텍처

## 계층과 상태 소유권

| 계층 | 소유하는 상태와 역할 |
| --- | --- |
| [`chessembly`](../../crates/chessembly/src/lib.rs) | 공용 보드·기물·좌표·액션 타입, DSL 파싱·실행과 행마 후보 생성. 언어의 계약은 [체섬블리 레퍼런스](../reference/CHESSEMBLY.md)를 참조한다. |
| [`Battle`](../../crates/chesslayer/src/battle.rs) | 보드, 기물의 활성 레이어·전투 능력치·상태, 칸 효과, 난수·행동 예산·마나, 후속 선택, 합법 행동과 전투 결과·확정 포획 기록. 여기에 기물 ID·시작 칸·강화·생존 여부를 담는 아군 원정 로스터도 있다. |
| [`CardCombat`](../../crates/chesslayer/src/cards.rs) | 전투 한 판의 카드 더미, 카드 사용 검증과 턴 수명. 카드 시스템을 쓰는 세션은 영구 덱과 전투 카드 상태를 `CardRunState`에 둔다. 카드 사용은 `Battle`의 마나를 읽고 차감한다. |
| [`Game`](../../crates/chesslayer/src/game.rs) | 선택한 모드 정의, 활성 노드, 지도·층 전환과 공용 원정 자원을 관리한다. |
| [`content/*`](../../crates/chesslayer/src/content/) | 전역 기물 레지스트리(`pieces/`), 기물·능력 표시 메타데이터 SSOT(`pieces/presentation.rs`), 공용 콘텐츠 타입(`encounters/definition.rs`, `FloorPool`), 공유 상태·칸 효과·유물 처리 및 도감과 테스트장용 조회 경로. |
| [`NodeDefinition`](../../crates/chesslayer/src/game/nodes/mod.rs) | 모드가 등록한 노드별 진입·상태·행동·스냅샷·종료를 정의한다. 전투·엘리트·보스는 기본 전투 정의를 공유한다. |
| [`modes/*`](../../crates/chesslayer/src/modes/) | 부대별 `ModeDefinition`, 시작 로스터, 강화 테크트리(`tech_tree.rs`, `avenger/tech_tree.rs`), 조우, 층과 원정 형식, 전투·상점·보상·전용 초기 상태 규칙을 등록한다. 복수귀의 카드와 부대별 이벤트 정의도 이곳에 있다. |
| [`ai/*`](../../crates/chesslayer/src/ai/) | 조우별 적 정책, 탐색 예산과 평가. 현재 `Battle`에서 생성한 후보를 복제한 상태에 적용한다. |
| [`chesslayer-web`](../../crates/chesslayer-web/src/lib.rs)와 [React](FRONTEND-ARCHITECTURE.md) | WASM은 JSON 명령·조회·재생 어댑터다. React는 스냅샷의 `capabilities`·자원·인벤토리·보상과 Rust SSOT 표시 메타데이터를 받아 입력·화면·애니메이션·브라우저 저장 슬롯과 Worker 수명을 관리한다. |

일반 기물과 능력은 [`content/pieces/`](../../crates/chesslayer/src/content/pieces/mod.rs) 전역 레지스트리에 선언형으로 1회 정의하며, `PieceDefinition`은 부대별 강화 연결(`upgrades`·`required_owned`)을 갖지 않는다. 각 부대가 `ModeDefinition.tech_tree`에 `UpgradeEdge`로 성장 연결도를 독립 선언한다. 보드 구조·턴 규칙·기물이나 보스의 고유 상태 자체를 건드리는 예외적인 전투 기믹만 [`battle/specials/`](../../crates/chesslayer/src/battle/specials/mod.rs)(`avenger.rs`, `boss.rs`, `phoenix.rs`, `monopiece.rs`)에 격리한다.

## 명령에서 화면까지

1. 일반 원정과 전투 시뮬레이터는 `WebGame::dispatch`에서 JSON 명령을 디코딩하고 `Game::dispatch_for_history`로 전달한다. `Game::dispatch`가 원정 단계를 검사하고 전투·카드 또는 원정 처리를 호출한다. 디버거의 노드 지정·강제 전투 종료 같은 전용 조작도 Rust 어댑터에서 실행한다.
2. `Battle`은 현재 보드로 합법 후보를 만들고 검증한다. 후보에 해당하는 이동 또는 능력을 실행하고, 피해·포획·칸·상태 효과와 후속 선택, 턴과 승패를 해결한다. 카드의 경우 공통 처리기가 사용 조건을 검사하고 카드 정의의 효과를 적용한다. [전투와 효과 처리](BATTLE_ENGINE.md)
3. `Game`이 턴 인계, 보상과 원정 단계 전환을 처리한다. [`game/snapshot.rs`](../../crates/chesslayer/src/game/snapshot.rs)가 엔진 상태를 조회용 `Snapshot`으로 변환한다. `BattleEvent`는 규칙 발동에 쓰이고, `CombatEvent`는 확정된 결과를 화면에 제공한다.
4. 기물 테스트장은 `WebSandbox`·`Sandbox`를 통해 배치, 턴, 카드와 자원을 독립 설정한다. 이동·능력과 카드 사용에는 같은 Rust 실행기를 사용한다. AI Worker도 저장을 복원해 공용 `Battle` 경로에서 후보를 평가한다. [AI 정책과 탐색](AI_SEARCH.md)

## 게임 모드와 원정 형식

`modes::MODES`에 등록하는 `ModeDefinition`은 안정적인 문자열 ID를 가진다. `Game::new_run_with_mode`는 시작 요청의 부대 ID로 정의를 선택하고, `Game::mode_id()`는 세션의 게임 모드 ID를 반환한다. `RunMode`의 `campaign`과 `endless`는 각 부대가 지원하는 원정 형식이다. 복수귀는 기존 캠페인 경로와 무한 원정을 사용한다. [등록과 시작](../../crates/chesslayer/src/modes/mod.rs) · [복수귀 정의](../../crates/chesslayer/src/modes/avenger/mod.rs)

신규 모드는 아군 로스터로 시작 보드를 구성한다. 복수귀는 기존 리플레이의 시작 상태를 재현하기 위해 종전 시작 보드를 등록한다. 전투가 시작되면 `Game`은 전역 기물 레지스트리와 선택한 부대의 로스터, 조우, 테크트리, `BattleRules`를 전달한다. `Battle`과 AI는 레지스트리에서 행마·능력·기물 특성을, 부대 테크트리에서 강화 계보를 읽는다. 복수귀는 카드로 얻은 행마권을 사용하며, 카드 없는 모드는 공용 행동 예산 또는 마나 기반 행마를 선택할 수 있다. [기물 레지스트리](../../crates/chesslayer/src/content/pieces/mod.rs) · [전투 생성](../../crates/chesslayer/src/game/battle_flow.rs)

### 영웅 모드 구현 접점

- `modes/<squad>`에 `ModeDefinition`을 작성한 뒤 `MODES`에 추가한다. `starting_roster`, `tech_tree: &'static [UpgradeEdge]`, `encounters`, `route`가 시작 배치·강화 연결·층 진행을 제공한다. `route.campaign: None`이면 `(floor, tier)` 기반 [`FloorPool::for_floor`](../../crates/chesslayer/src/content/encounters/mod.rs)가 자동으로 층별 일반·엘리트·보스 풀을 구성한다. `deploy`와 `route.endless_scaling`은 모드가 필요할 때 등록한다. 표준 기물과 몬스터는 전역 기물 레지스트리 ID를 공유한다. [복수귀 등록 예시](../../crates/chesslayer/src/modes/avenger/mod.rs) · [부대 테크트리](../../crates/chesslayer/src/modes/tech_tree.rs) · [카드 없는 테스트 모드](../../crates/chesslayer/src/modes/tests.rs)
- `BattleRules`로 행마(`player_movement`), 마나 정책(`mana`), 아군 능동 능력의 추가 마나 비용(`ability_mana_cost`)을 등록하고, 조우마다 초기 전투 설정을 조정할 때 `configure_battle`을 사용한다. `cards: None`과 마나 기반 행마를 함께 사용할 수 있다. [모드 정의 구성](../../crates/chesslayer/src/modes/mod.rs) · [전투와 효과 처리](BATTLE_ENGINE.md)
- `starting_mode_state: Option<fn(u32) -> serde_json::Value>`로 원정 시드에서 부대 전용 영구 상태(`mode_state.custom`)를 초기화할 수 있다. 상점은 `shop: ShopRules`로 상품 생성(`ShopOffer` / `ShopProduct`)과 카드 소각 비용 정책을 선언한다. [상점 처리](../../crates/chesslayer/src/game/shop.rs)
- `RewardRules`에서 승전 골드, 보상 생성·지급, 수령 한도, 강화 처리, 보상 종료 조건을 결정한다. 기물 영입이나 소모품처럼 모드가 정의하는 보상은 `Reward::Custom`의 종류 키와 데이터를 사용한다. `ModeDefinition.items`에 등록한 소모품은 정책에서 `Game::grant_item`으로 지급한다. [모드 개발 가이드](../game-design/adding-characters.md)
- 영입 후보는 `Game::capture_records()`에서 조회한다. 정리 전 최종 보드가 필요한 모드는 `ModeDefinition::on_battle_finished`를 등록한다. 영입을 확정할 때는 [`Game::recruit_piece`](../../crates/chesslayer/src/game/roster.rs)를 호출해 전투 사이의 아군 1~2랭크에 기물을 배치하거나 기존 비로얄 기물을 교체한다. [영입 구현 접점](../game-design/adding-characters.md#포획-결과와-영입)
- 프론트엔드 공용 화면은 부대 ID(`"avenger"`) 분기 대신 스냅샷의 `capabilities`(`has_cards`, `can_end_turn`, `uses_mana_movement`, `uses_move_rights`, `has_inventory`), `resources.mana`, `moves[].mana_cost`, `reward_offers`, `inventory`로 동작한다. 기물·능력의 표시 메타데이터도 Rust([`content/pieces/presentation.rs`](../../crates/chesslayer/src/content/pieces/presentation.rs))가 단일 진실 원천(SSOT)으로 제공한다. 모드의 `snapshot_view`는 영웅 부대의 성장 비용과 영입 위치처럼 현재 상태에서 계산한 정보를 `mode_state.custom`에 제공한다. 전용 명령은 `type: "mode"`, `game_mode`, `command` 봉투로 등록된 `dispatch` 핸들러에 전달한다. 상태 변경은 공용 엔진 API를 거치며 유효한 명령은 리플레이에 기록된다. [스냅샷과 웹 경계](FRONTEND-ARCHITECTURE.md) · [명령 디스패치](../../crates/chesslayer/src/game.rs)

## 전투와 원정 로스터

전투 보드는 현재 종류와 칸을 소유하고, 로스터는 같은 기물 ID의 영구 종류·강화·시작 칸·생존 정보를 유지한다. `Battle`의 활성 레이어는 인스턴스 ID와 종류를 기준으로 추적하며, 레이어 전환 뒤에도 기물의 종류와 인스턴스 ID·진영·현재 칸·시작 칸·강화 이력·로얄 지정이 유지된다. `Game`은 로스터를 따로 보관하지 않는다. 종류와 강화 계보를 읽을 때는 `player_pieces()`, 원정에 이월될 상태를 함께 읽을 때는 `outcome()`을 사용한다. [레이어 전환](../../crates/chesslayer/src/battle/layers.rs)

| 시점 | 처리 |
| --- | --- |
| 전투 준비 | [`Game::starting_roster`](../../crates/chesslayer/src/game/battle_flow.rs)가 `outcome()`을 읽어 생존 ID에만 진형을 적용한다. 진형에 없는 기물은 영구 시작 칸을 우선 사용하고, 충돌하면 정해진 순서로 빈 칸을 찾는다. 조우가 전투 시작 시점의 로얄 추첨과 배치를 수행한다. |
| 전투 중 | `Battle::sync_players`가 보드의 위치와 생존을 로스터에 반영한다. 일시 승격·강화는 보드에 적용하고, 영구 강화는 `Battle::set_permanent_upgrade`를 통한다. 아기 만들기와 얼마나 박아댄 거야로 생성한 폰은 전투용 임시 기물로 배치한다. 임시 기물은 로얄 교체 같은 영구 편입 효과로 로스터에 등록된 경우에만 이월된다. |
| 전투 종료 | [`Game::check_finish`](../../crates/chesslayer/src/game/nodes/combat.rs)가 원정 모드의 `on_battle_finished`를 호출한 뒤 이월할 생존 기물의 능력치를 수집한다. `Battle::reset_after_battle`이 등록된 저장 키에 이월 상태를 반영하고 생존 기물을 시작 칸으로 복귀시킨다. 사망 기물은 같은 ID와 시작 칸을 가진 채 위치가 비어 있다. 확정 포획 기록은 보드 정리 후에도 보상 정책에서 조회할 수 있다. 원정의 전투 카드 상태는 비우고 시뮬레이터에서는 최종 전투판을 표시한다. |
| 휴식·보상·층 전환 | 원정 효과가 같은 로스터와 엔진 API를 사용한다. 부활은 기존 ID와 시작 칸을 사용한다. 층 전환에서 상태 정의에 따라 층 이월 범위를 적용한다. 유물이 이월하는 체력·공격력과 원정 자원은 `Game`에서 관리한다. |

## 저장과 호환성

v32 저장에는 `game_mode`가 명시된다. 이전 `character`와 원정 형식 `mode`는 기존 키를 사용한다. v23–31 복수귀 저장은 `character` 또는 시뮬레이터·디버거의 시작 설정에 있는 `squad`에서 복수귀 ID를 복원하고, 다시 저장할 때 v32로 기록한다. 시작 설정과 모드 ID가 불일치하는 v32 저장은 재생 전에 거부한다. [저장 봉투와 복원](../../crates/chesslayer-web/src/lib.rs)

모드가 `save_revision`을 선언하면 저장 봉투에 `mode_revision`을 기록하고 재생 전에 일치 여부를 확인한다. 영웅 부대는 리비전 1부터 새 시작 편성과 마나 규칙을 재생한다. 영웅 리비전 3에서 [전용 이벤트](../game-design/HERO_EVENTS.md)를 도입했다. 이전 리비전의 기존 명령 구간은 이벤트 자동 통과를 재현한다. 리비전 필드가 없는 영웅 초안 저장에는 새 원정을 안내한다.

복원은 시작 설정과 시드에서 성공한 명령이나 디버거 조작을 재생한다. 구형 이력의 카드·유물·상태·칸 효과·보스 턴과 소환 호환 구간을 유지한다. v23–29의 이력은 적 행동 예고 도입 전의 규칙으로 재생한다. 현행 적 이동 기록은 출발 칸과 후보 인덱스를, 능력 기록은 능력 ID와 대상을 사용한다. 원정 리플레이의 명령 ID, 후보·보상 목록 순서, 난수 소비 시점은 저장 호환 계약의 일부다.

활성 레이어와 확정 포획 기록은 명령 재생 중 다시 생성한다. 정의의 함수 포인터는 콘텐츠에 등록하며 저장 봉투의 형식은 v32를 유지한다. 신성 불사조와 신성의 알의 기존 종류 ID와 키는 편성·도감·이전 기록의 직접 참조를 위해 유지한다. 불사조에서 변한 알의 종류는 신성 불사조이며, 포획 시점의 레이어에 알 형태가 기록된다.

보상 후보 ID는 원정에서 생성 순서대로 부여하며 같은 보상 단계를 다시 열 때 유지된다. `claim_reward_offer`는 후보 ID를 기록한다. `choose_reward`와 `claim_reward`는 기존 카드·유물 인덱스를 해석하며 같은 수령 조건을 적용한다. `choose_reward`는 수령과 진행 조건을 모두 통과해야 확정된다. `use_item`은 등록된 소모품 ID와 대상 값을 기록한다. 복원 시 모드에서 보상과 지급을 다시 실행한 후 사용 명령을 적용한다. 보상 상태, 인벤토리 수량, 마나와 정책 함수는 저장 봉투에 별도로 직렬화할 필요가 없다. [보상 처리](../../crates/chesslayer/src/game/rewards.rs) · [인벤토리](../../crates/chesslayer/src/game/inventory.rs)

원정 재개와 적 AI Worker는 모두 이력 재생을 사용한다. 아직 구현하지 않은 [상태 저장 타입과 복원 계약](../roadmap/SAVE_STATE_DESIGN.md)은 원정 재개와 적 AI 요청의 입력을 분리한다. 독립 리플레이는 [저장과 리플레이 분리 제안](../roadmap/SAVE_AND_REPLAY_DESIGN.md)에서 검토한다.

## 남은 경계

- 지도·휴식에서도 `Battle`이 로스터를 소유한다. 보드 위치와 생존은 변경 후 동기화에 의존하고 테스트장·디버거·네이티브 API에 일부 가변 필드 접근이 남아 있다. 전투 세션의 수명을 분리하려면 이 경계와 저장 복원을 먼저 확인한다.
- 부족의 독재자의 HP, 샷건, 갈고리, 능력 습득과 슬롯 소모는 [`battle/specials/boss.rs`](../../crates/chesslayer/src/battle/specials/boss.rs)에 격리되어 있으며, 예고의 유지·재검증·실패 규칙과 구형 턴 재생은 [`game/dictator_turn.rs`](../../crates/chesslayer/src/game/dictator_turn.rs)에 있다. 창고의 탄약 한도 및 패배 조건은 원정과 전투 경계를 함께 사용한다.
- 시체·창고 등 일부 기존 특수 처리는 고정 기물 ID를 사용한다. 새 기물을 정의할 때는 전용 처리기와 충돌하지 않는 ID를 선택하고, 공용 효과 호출이나 모드의 능력 정의를 사용한다.
- 성장 포인트처럼 독립 저장 수명이 필요한 모드는 `starting_mode_state`(`mode_state.custom`)와 전용 `dispatch` 명령을, 전투 간 영입은 `Game::recruit_piece`를 사용한다. 원정 이벤트는 모드별 등록부와 공용 이벤트 노드를 사용한다. 테스트장·도감의 기본 콘텐츠 조회는 복수귀 호환 경로를 사용한다. [콘텐츠 개발 가이드](../game-design/README.md) · [테스트 정책](../development/TESTING.md)
