# Chesslayer v1.0.0 전면개편 설계

2026-12-16 검토안. 현행 코드 기준 `7a5c6b4`. 아래의 모듈 배치, 타입과 API 이름은 구현 제안이다. [현행 게임 규칙](../game-design/README.md) · [개발 가이드](../development/AI_ONBOARDING.md) · [엔진 아키텍처](../architecture/ARCHITECTURE.md) · [웹 아키텍처](../architecture/FRONTEND-ARCHITECTURE.md) · [저장 계약](SAVE_STATE_DESIGN.md)

Phase 2의 현재 구현은 [엔진 아키텍처](../architecture/ARCHITECTURE.md)와 [저장 계약](SAVE_STATE_DESIGN.md)을 따른다. 아래 현행 구조 분석은 기준 커밋의 기록이며 던전·크로니클·영구 프로필은 후속 설계로 남아 있다.

## 1. 확정 범위

- 복수귀와 카드 시스템을 폐지한다. 영웅 부대의 전투·영입·강화·원정 흐름을 기본 게임으로 승격하고 부대 선택, 명칭, 확장 접점을 없앤다.
- 기존 1·2·3층을 **오프닝·폴리·모노**로 분리한다. 플레이어는 원하는 기본 던전에 입장할 수 있다. 보스 처치로 해당 던전의 플레이가 종료된다. 이후 출시하는 던전은 기본 던전 등록부에 추가한다.
- **크로니클**은 출시된 기본 던전을 한 층씩 연결하는 연속 원정이다. 기본 던전과 같은 조우·노드 정의를 사용한다.
- 원정에서 영입한 기물을 영구 인벤토리에 보관해 이후 원정의 시작 기물로 사용할 수 있게 한다. 합류 계약서 1장은 영구 인벤토리의 기물 하나를 시작 포지션에 추가한다. 위치 교환서 1장은 시작 기물 둘을 교환하거나 시작 기물 하나를 빈 칸으로 이동한다. 보상 발급, 인벤토리 반출, 편성 제한의 세부 규칙은 [결정 목록](#8-개발자-결정이-필요한-항목)에 둔다.

## 2. 현행 구조와 의존관계

### 부대에서 시작해 전투와 도구까지 전달되는 설정

| 계층 | 코드에서 확인한 연결 |
| --- | --- |
| 등록과 원정 생성 | `modes::MODES`에 `DEFAULT_MODE = avenger::DEFINITION`과 `hero::DEFINITION`이 등록된다. `ModeInfo`는 표시·해금 정보, `ModeDefinition`은 시작 로스터, 조우 필터·배치, 전투 규칙, 강화 트리, 상점·보상·아이템·이벤트·노드·경로, 임의 JSON 상태/조회/명령 및 저장 코덱을 묶는다. `Game::new_run_with_mode` → `new_run_with_route` → `from_definition`이 부대를 설치하고 `RunMode::{Campaign, Endless}`와 시작 층을 별도로 받는다. 테스트 전용 부대 `CARDLESS`, `INVENTORY`, `MANA`도 같은 등록부를 탄다. [모드 등록부](../../crates/chesslayer/src/modes/mod.rs) · [원정 생성](../../crates/chesslayer/src/game.rs) |
| 복수귀와 영웅 | `avenger::DEFINITION`은 `Battle::standard_roster`, 시작 유물·덱, `PlayerMovement::MoveRights`, `CardTurnRule::FreshFive`, 탄약 정책, 카드 상점과 이벤트, 캠페인/무한/최종 결전을 제공한다. `hero::DEFINITION`은 d1 퀸과 e1 킹(지정 로얄), 턴 마나 4 및 `ManaByKind`, 영입·진화석·휴식·상점·이벤트를 제공한다. 영웅은 `encounters`, `campaign_encounter_visible`, `deploy`, `configure_battle`, `ammo_capacity`를 복수귀 정의에서 직접 가져온다. 자체 `campaign` 생성기, 무한, 최종 결전, 시작 유물·카드가 없고 `RewardRules`의 지도 유물 후보도 비어 있다. [복수귀 정의](../../crates/chesslayer/src/modes/avenger/mod.rs) · [영웅 정의](../../crates/chesslayer/src/modes/hero/mod.rs) · [영웅 보상](../../crates/chesslayer/src/modes/hero/rewards.rs) |
| 명령과 노드 | `Game::dispatch`가 명령을 복제본에서 처리하고 성공 시 확정한다. `Command::Mode { game_mode, command }`는 등록부의 `dispatch`로 들어가 `HeroCommand` 등으로 디코딩된다. 일반 명령은 공통 처리 뒤 현재 `NodeDefinition`으로 전달된다. `NodeDefinitions::STANDARD`는 일반·엘리트·보스에 `CombatNode`, 나머지에 개별 처리기를 연결한다. 영웅은 휴식 구현을 `HeroRestNode`로 교체한다. 방문·보상·상점·결투는 `NodeStates`, 휴식은 `Arc<dyn Any + Send + Sync>`와 부대별 코덱으로 보관한다. [명령 진입](../../crates/chesslayer/src/game.rs) · [노드 처리기](../../crates/chesslayer/src/game/nodes/mod.rs) · [모드 코덱](../../crates/chesslayer/src/modes/state.rs) |
| 전투·AI·네이티브 호출 | `Game::start_battle_with_spec` → `begin_combat` → `Battle::with_registered_rules`가 기물과 강화 트리, 정책을 전달한다. `Battle::new`/`with_options`의 독립 기본판도 복수귀 등록부를 통해 정의를 연결하지만 `Standalone` 규칙은 `BattleRules::default()`다. `Battle::with_mode`는 카탈로그·트리·규칙을 직접 받는다. 플레이어·AI는 같은 전투 후보와 적용 경로를 사용한다. 적 Worker는 `BattleSearchRequest`로 전투를 별도 복원하며 예고 슬롯과 보스 승리 시 부활 여부를 입력받는다. [전투 진입](../../crates/chesslayer/src/game/battle_flow.rs) · [Battle 생성](../../crates/chesslayer/src/battle.rs) · [전투 복원](../../crates/chesslayer/src/battle/state.rs) · [적 턴](../../crates/chesslayer/src/game/enemy_turn.rs) · [탐색 요청](../../crates/chesslayer/src/ai/state.rs) |
| 도감·도구 기본값 | `content::encounters`가 복수귀 조우를 재노출한다. `ActMap::generate_for_floor`/`generate_endless`도 복수귀 지도 구현을 호출한다. `Game::new_simulator`는 `SimulatorConfig.squad`와 숫자 조우 인덱스로 찾아 가상 단일 노드를 만들고 일반 전투에 진입한다. `Sandbox`/`WebSandbox::for_mode`는 부대 정책에 의존하는 부분과 독립 보드·행마·능력 편집을 함께 제공한다. [조우 API](../../crates/chesslayer/src/content/encounters/mod.rs) · [지도 API](../../crates/chesslayer/src/map.rs) · [시뮬레이터 생성](../../crates/chesslayer/src/game.rs) · [Sandbox](../../crates/chesslayer/src/sandbox.rs) |

### 원정, 지도와 몬스터 생성

1. `CampaignRoute::Automatic { encounter_count }`는 배열 길이를 기록한다. `ModeDefinition::campaign_map`은 그 접두 범위를 받아 캠페인 필터와 `FloorPool::for_floor`로 `(floor, tier)` 후보를 구성하거나 복수귀 전용 생성기에 위임한다. `EncounterDefinition`은 문자열 `id`, 숫자 `index`, 층·등급·배치·로얄 결정·`StartRule`을 함께 가진다. 현재 `ENCOUNTERS`는 정규·기존 편성·최종 결전을 한 배열에 놓는다. 무한은 앞의 37개, 시뮬레이터는 추가 보관 편성까지 접근할 수 있다. `FloorPool::for_floor`는 `FinalBoss`를 일반 층 풀에서 제외한다. [경로 정의](../../crates/chesslayer/src/game.rs) · [조우 등록부](../../crates/chesslayer/src/modes/avenger/content/encounters/mod.rs) · [조우 타입](../../crates/chesslayer/src/content/encounters/definition.rs) · [층 풀](../../crates/chesslayer/src/content/encounters/mod.rs)
2. `ActMap::generate_floor`는 7열×15단계에 여섯 경로와 별도 보스 노드를 만든다. 첫 방은 일반전, 9단계는 보물, 마지막 단계는 휴식이고 나머지는 가중 추첨한다. 일반·엘리트·보스 방에 조우 핸들, 보물에 유물 후보를 넣는다. 지도/엘리트/보스 추첨과 원정·전투 RNG는 분리되어 있다. 다만 일반 조우 추첨은 지도 생성 RNG를 사용하며 `floors::seeded_layout`은 예전 소비 횟수까지 맞춘 다음 새 후보를 별도 추첨한다. `Game::assign_map_relics`는 일부 보물에 붙은 유물을 원정 풀에서 다시 배정한다. [지도 생성](../../crates/chesslayer/src/map.rs) · [복수귀 생성기](../../crates/chesslayer/src/modes/avenger/floors.rs) · [지도 유물 재배정](../../crates/chesslayer/src/game/progression.rs)
3. **같은 원본 조우 목록에도 두 지도 배정 방식이 있다.** 영웅은 공통 `FloorPool::generate`를 사용해 등급별 균등 추첨한다. 복수귀 1층은 첫 방의 `OpeningOnly`/`OpeningEligible`, 나머지 방의 후보 분리 및 `DoubleEncounterWeight`를 사용하고, 2·3층은 기존 지도 외형과 별도 배정 RNG를 쓴다. 1층 출현 계약을 옮길 때 어느 동작을 기준으로 삼는지 결정해야 한다. [영웅 경로](../../crates/chesslayer/src/modes/hero/mod.rs) · [기본 생성기](../../crates/chesslayer/src/content/encounters/mod.rs) · [복수귀 캠페인](../../crates/chesslayer/src/modes/avenger/floors.rs) · [현행 출현 명세](../game-design/encounters.md)
4. 방 선택은 `Game`의 `current_node`, `path`, `completed` 및 연결 간선으로 제한된다. `start_battle_with_spec`이 핸들을 정의로 바꾸어 `EncounterDefinition::encounter`로 적 인스턴스를 100부터 배치한다. `choose_random_royal`은 `UniformDeployed`일 때만 전투 진입 시 한 번 뽑는다. 배치 정책은 `AuthoredFormation`을 우선하며 일반전 재배치 `endless::defend_normal`은 이름과 달리 일반 원정도 공유한다. 전투 진입은 적 선공, 아비터, AI 티어·예고를 따로 결정한다. 아비터는 현재 캠페인·규칙 적용 층 2·비최종전·조우 태그의 조합이며 디버거 `rules_floor`/`arbiter`로 조작할 수 있다. [전투 준비](../../crates/chesslayer/src/game/battle_flow.rs) · [전역 배치 API](../../crates/chesslayer/src/content/encounters/mod.rs) · [방 선택과 진행](../../crates/chesslayer/src/game/progression.rs) · [전투 명세](../../crates/chesslayer/src/game/nodes/spec.rs)
5. `Game::check_finish`는 일반 전투에서 종료 판을 정리하고 승리 골드와 선택 보상을 생성한다. 결투는 저장해 둔 원정판으로 돌아가 이벤트 결과만 반영하고 시뮬레이터는 종료 판을 보여 준다. `continue_reward` → `finish_reward_stage` → `finish_boss`가 보스 보상 종료 때 부활·탄약 보충·층 상태 만료, 지도 교체 또는 승리를 처리한다. 현재 영웅은 3층까지, 복수귀 캠페인은 최종 결전까지, 무한은 다음 층으로 이어진다. `advance_floor`에는 예전 명시적 명령 경로도 남아 있다. `victory_revives_roster`는 현재 시뮬레이터 여부와 보스 방으로 추정하므로 새 전이 정책과 함께 수정할 지점이다. [전투 종료](../../crates/chesslayer/src/game/nodes/combat.rs) · [보상 종료와 층 전환](../../crates/chesslayer/src/game/progression.rs) · [AI 평가 문맥](../../crates/chesslayer/src/game/enemy_turn.rs)

조우의 시작 태그를 옮길 때 실제 실행 출처도 확인한다. 예를 들어 선봉대 조우는 `EnemyDoubleActions`를 표기하지만 선봉대장의 두 번째 진영 행동은 기물의 `PassiveAbility::SecondSideAction`과 전투 행동 예산으로 실행된다. 던전 설정에서 같은 행동을 한 번 더 부여하면 원래 기믹이 달라진다. 행마권도 `grant_move_rights`에서는 수치만 늘고 `Battle`의 `MoveRights` 정책에서 행동 비용·조작 권한으로 사용된다. 두 기능의 효과를 유지할지 결정할 때 메커니즘과 정의 참조를 함께 확인할 수 있다. [선봉대 조우](../../crates/chesslayer/src/modes/avenger/content/encounters/floor1/encounter_18.rs) · [선봉대장 정의](../../crates/chesslayer/src/content/pieces/vanguard_commander.rs) · [행동 예산](../../crates/chesslayer/src/battle.rs) · [행마권 처리](../../crates/chesslayer/src/battle/combat_state.rs)

### 로스터, 인벤토리와 저장의 소유권

| 수명 | 소유자와 주의점 |
| --- | --- |
| 전투 | `Battle`이 현재 판, 합법 후보·마나·턴·목표·효과·포획 기록과 플레이어 로스터를 보유한다. `sync_players`가 생존과 위치를 동기화한다. `outcome()`에는 시작 칸·영구 종류/강화·사망 상태가 남고, 보드에서는 활성 레이어나 일시 변화가 보인다. `reset_after_battle`이 `replace_roster_at_rest`를 통해 생존 기물을 시작 칸으로 돌린다. 지도·휴식의 영웅도 `Battle::for_roster`로 만든 대기판을 사용한다. [Battle과 로스터](../../crates/chesslayer/src/battle.rs) · [로스터와 전투 흐름](../../crates/chesslayer/src/game/battle_flow.rs) |
| 원정 | `Game`이 지도·진행·골드·탄약·이월 능력치·보상과 `Inventory`(아이템 키→수량)를 보유한다. `ItemDefinition`은 사용 단계·후보·효과를 정의한다. `Game::recruit_piece`는 새 `PieceId`와 기물의 시작 칸을 배정하고 같은 `Battle` 로스터를 수정한다. 기존 배치는 아군 1~2랭크를 사용하고 죽은 기물도 칸을 예약한다. 교체는 지정 로얄을 보호한다. `Game`에 별도 기물 컬렉션은 없다. [원정 상태](../../crates/chesslayer/src/game.rs) · [소모품](../../crates/chesslayer/src/game/inventory.rs) · [영입](../../crates/chesslayer/src/game/roster.rs) |
| 저장과 탐색 | `GameSave`는 `GameStateSave` 및 디버거 체크포인트를 조합한다. `BattleSave`는 독립 전투, 대기판, 결투 원본과 Worker 입력에 쓰인다. `SaveHeader.game_mode`와 `RestoreContext.mode`가 정의·정책·코덱을 연결한다. 형식은 `schema_version = 3`, 규칙은 `chesslayer-r7`이며 현행 복원은 캠페인 조우 수와 등록 목록 길이도 대조한다. 저장 지도는 문자열 `EncounterKey`를 현재 런타임 핸들로 다시 연결한다. 각 하위 소유자가 저장값과 검증을 관리한다. [원정 저장](../../crates/chesslayer/src/game/state.rs) · [공통 헤더](../../crates/chesslayer/src/save.rs) · [지도 복원](../../crates/chesslayer/src/map/state.rs) · [전투 저장](../../crates/chesslayer/src/battle/state.rs) |
| 브라우저 계정 | `Progress`는 층/부대/최종 결전 메타데이터다. 원정에도 값이 들어가며 `useRunStorage.recordProgress`가 일반 플레이 스냅샷을 `progress.ts`에서 병합하거나 `endless.ts`로 최고 기록을 갱신한다. `runSaveAdapter.ts`는 `localStorage`의 일반·무한·디버거 슬롯을 각각 쓴다. 큐는 한 탭 안에서 슬롯 쓰기 순서를 보장한다. 영구 기물이나 다중 저장 간 원자성은 제공하지 않는다. [진행도](../../web/src/progress.ts) · [저장 어댑터](../../web/src/game/runSaveAdapter.ts) · [저장 호출](../../web/src/game/useRunStorage.ts) · [최고 기록](../../web/src/endless.ts) |

### 외부 계약과 화면의 영향 범위

| 현행 계약 | 전환 지점 |
| --- | --- |
| WASM 시작·조회 | `WebGame::new`, `start_run`, `start_run_with_mode`, `start_game_mode(game_mode, seed, floor, progress, format)` 및 `catalog`의 부대 목록을 던전 목록·편성·시작 요청으로 바꾼다. `restore_slot`의 캠페인/무한 검사도 새 경로 종류에 맞춘다. [WASM API](../../crates/chesslayer-web/src/lib.rs) |
| 엔진→UI | `Snapshot`의 `game_mode`, `character`, `mode`, `floor`, `final_battle`, `progress`, `mode_state.cards/custom`와 `capabilities`가 세션과 표시를 함께 구분한다. `types.ts`의 `GameModeId`, `RunMode`, `ModeCommand`가 대응한다. 카드 플래그 및 손패·덱 필드를 없애고 원정 종류, 던전, 크로니클 위치, 노드별 영입/성장 모델을 명시한다. `resources.mana`, `moves[].mana_cost`, `node_actions`, `reward_offers`, `inventory`, 능력 대상·미리보기는 재사용한다. 공용 플래그는 실제 화면이 달라지는 값만 유지한다. [Rust 스냅샷](../../crates/chesslayer/src/game/snapshot.rs) · [웹 타입](../../web/src/types.ts) |
| UI→엔진 | `heroEventCommand`·`heroGrowthCommand` 등의 `{type:"mode",game_mode,command}`와 `heroView.ts`의 `mode_state.custom` 조회를 타입 있는 노드 명령과 뷰로 바꾼다. 이벤트 명령에는 방문 `instance_id`와 `revision` 검사를 유지한다. `move`, `use_ability`, `resolve_effect`, `end_turn`, `select_node`, 보상 확인과 적 선택을 재사용한다. [영웅 웹 계약](../../web/src/hero/heroView.ts) · [이벤트 계약](../game-design/EVENTS.md) · [명령 정의](../../crates/chesslayer/src/game.rs) |
| 앱·도감·도구 | `App`/`SquadSelection`/`useGameSession`이 부대·시작 층·형식을 고른다. `Compendium`은 부대별 `compendium()`과 `encounter_catalog_for_mode()`를 조회하고 `simulator_catalog()`는 `squads` 및 첫 등록 부대의 조우를 제공한다. `ExpeditionDebugger`는 부대별 카탈로그를 저장한다. 공통 기물·강화 조회와 던전별 몬스터 조회로 구성하고 시뮬레이터는 조우 키, 디버거는 던전 또는 커스텀 지도로 시작한다. [앱](../../web/src/app/App.tsx) · [부대 선택](../../web/src/SquadSelection.tsx) · [도감](../../web/src/Compendium.tsx) · [시뮬레이터](../../web/src/simulator/SimulatorApp.tsx) · [원정 디버거](../../web/src/expedition-debugger/ExpeditionDebugger.tsx) |
| Worker | `battle_search_request` → `recommend_battle_search` → 적 선택 명령으로 연결한다. 요청의 전투 정책 연결에서 부대 키를 제거한다. `session_id/revision/request_id` 비교, 현재 슬롯·합법 후보 재검증과 안개 적용은 유지한다. [WASM 경계](../../crates/chesslayer-web/src/lib.rs) · [웹 적 턴 인계](../../web/src/game/useEnemyTurn.ts) |

## 3. 파일·모듈 정리 계획

### 제거 대상

| 파일과 심벌 | 절단 순서와 존치 경계 |
| --- | --- |
| `crates/chesslayer/src/modes/avenger/mod.rs`, `events/`, `tech_tree.rs`, `content/cards.rs` 및 `content/mod.rs`의 `STARTING_DECK`, `RELIC_POOL` | 공유 조우·일반전 배치·탄약 용량을 먼저 꺼낸다. 복수귀의 덱·기습 예약/우회·룰렛·카드 소각 및 부대 강화 등록, 시작판·시작 유물 발급을 제거한다. 이벤트·조우·카드의 `pub use` 및 복수귀 하위 경로를 가리키는 `game` 재노출도 제거한다. [복수귀 루트](../../crates/chesslayer/src/modes/avenger/mod.rs) · [카드 정의](../../crates/chesslayer/src/modes/avenger/content/cards.rs) · [복수귀 이벤트](../../crates/chesslayer/src/modes/avenger/events/mod.rs) |
| `crates/chesslayer/src/cards.rs`, `cards/state.rs`, `content/cards/mod.rs`, `game/card_play.rs` | `CardKind`/후보·선택·비용·실행, `CardCombat`과 더미·드로우, `CardRunState`, 카드 발급 커서·제한 기록·저장 타입, `PlayCard*`, 카드 구매·덱 소각·카드 보상·카드 표시 분기를 제거한다. 혼합 파일 `game/{expansion,rewards,shop,snapshot}.rs`, `game/nodes/{combat,event,rest,spec}.rs`, `save.rs`, `battle/state.rs`, `sandbox.rs`는 카드 분기만 걷어낸다. 유물이 사용하는 `Rarity`는 유지 필요 시 콘텐츠 공통 위치로 옮긴다. [카드 상태](../../crates/chesslayer/src/cards.rs) · [효과 실행](../../crates/chesslayer/src/game/card_play.rs) · [상점](../../crates/chesslayer/src/game/shop.rs) · [유물 희귀도](../../crates/chesslayer/src/content/relics.rs) |
| `crates/chesslayer/src/battle/specials/avenger.rs`의 카드 호환 접점 | `card_used_this_turn`·`mark_card_used_this_turn`·`prepare_card_target`와 카드 전용 처리의 호출자를 먼저 정리한다. `summon_pawn`/`spawn_allied_pawn`, 일반 능력·행마가 사용하는 헬퍼는 호출자에 맞춰 이동한다. `PlayerMovement::MoveRights`의 카드 제어·비용 경로는 제거 후보이며 `GrantMoveRights`는 무희·사제·신도 등 현행 기물이 사용한다. 일시 강화·캐슬링·앙파상·턴 종료 규칙도 사용처 확인 후 정리한다. 공용 기능을 제거하거나 마나·추가 행마로 바꿀 경우 별도 규칙 결정이 필요하다. [전용 모듈](../../crates/chesslayer/src/battle/specials/avenger.rs) · [효과 명령](../../crates/chesslayer/src/battle/effect_command.rs) · [탐식의 신도](../../crates/chesslayer/src/content/pieces/glutton_follower.rs) · [가면의 무희](../../crates/chesslayer/src/content/pieces/masked_dancer.rs) |
| `crates/chesslayer/src/modes/{mod,state}.rs`, 테스트 전용 `modes/{tests,mana_tests}.rs`의 부대 정의 | 아래 이동을 끝낸 뒤 `ModeInfo`, `MODES`, `ModeDefinition`, `ModeSave`, `ModeStateCodec`, `dispatch/snapshot_view`, `RouteRules`와 부대별 `ShopRules`/`RewardRules`/`EventRules` 콜백 묶음을 제거한다. 테스트 전용 등록은 직접 준비한 전투·노드 조건으로 치환하고 일반 검증을 옮긴다. `on_battle_finished`와 `starting_mode_state`는 두 제품 정의가 모두 `None`이다. [정의](../../crates/chesslayer/src/modes/mod.rs) · [저장 분기](../../crates/chesslayer/src/modes/state.rs) |
| 웹 카드 전용 파일·리소스 | `CardFace.tsx`, `CardUpgradePanel.tsx`, `SandboxCards.tsx`, `components/CardHand.tsx`, `components/useCardMotion.ts`, `events/CardSelectView.tsx`, `styles/card-management.css`, `ContentArt.tsx`의 `CardArt`와 `assets/cards/*.{svg,webp}` 참조를 제거한다. `BattleScreen`, `BattleRewards`, `LocationPanel`, `PieceSandbox`, `Compendium`, 입력 상태·드래그·연출과 디버거/시뮬레이터의 카드 섹션만 걷어낸다. `EventArtwork`/`eventCatalog`의 복수귀 전용 아트 키(`roulette`, `lucky_day`, `random_burn`, `double_burn`, `disposal` 등)는 각 사용처를 대조한 뒤 미사용 리소스를 정리한다. 카드·이벤트 아트 범위는 로더, 키 목록 및 출처 문서로 확인했다. [카드 로더](../../web/src/ContentArt.tsx) · [이벤트 로더](../../web/src/events/EventArtwork.tsx) · [이벤트 아트 키](../../web/src/events/eventCatalog.ts) · [에셋 출처](../reference/ASSETS.md) |
| 부대 선택과 기존 경로의 진입점 | `web/src/SquadSelection.tsx`, `start_game_mode` 및 시작 별칭, 부대별 도감/디버거 카탈로그, 부대별 저장·프리셋 필드와 표시 문구를 전환 후 정리한다. 복수귀 전용 무한·최종 결전 생성 경로는 기본 던전/크로니클에서 제거한다. `content/endless.rs`의 `Scaling`, `ScalingSave` 및 무한 UI·스냅샷은 도구에서 무한 보정을 지원할지 결정한 뒤 삭제한다. `defend_normal`은 먼저 조우 배치로 이동한다. 최종 결전 편성의 도구 노출은 별도 결정이며 `BossState`/독재자 기물의 삭제 근거가 되지 않는다. [현행 진입](../../crates/chesslayer-web/src/lib.rs) · [무한과 배치](../../crates/chesslayer/src/content/endless.rs) · [독재자 기물 규칙](../../crates/chesslayer/src/battle/specials/boss.rs) |

공용 기물, 백·흑 SVG와 레이어 이미지, 노드 UI, 아이템 아트, 사격·탄창·시체·강제 종료·상태 효과를 참조 그래프로 판정한다. 복수귀 시작 유물/풀 제거와 유물 엔진의 삭제는 별개다. `TreasureNode`의 지급물, 비카드 유물의 제품·도구 사용 범위, 보조탄약 자원은 §8에서 결정한다. 현행의 빈 보물 방에 새 보상을 자동 배정하면 보상 규칙이 달라진다. [보물 처리](../../crates/chesslayer/src/game/nodes/treasure.rs) · [유물 효과](../../crates/chesslayer/src/content/relics.rs) · [전투 상태](../architecture/BATTLE_ENGINE.md)

### 이동 또는 통합 대상

| 현행 | 제안 위치와 처리 |
| --- | --- |
| `modes/hero/mod.rs::starting_roster`, `movement_costs.rs`, `modes/tech_tree.rs`, `hero/tech_tree.rs` | 기본 시작 로스터는 `game/roster.rs`, 마나 정책·종류별 비용은 `battle/mana.rs`와 비용 정의 모듈, `UpgradeTree`/`UpgradeEdge` 및 영구 트리는 `content/upgrades.rs` 계열로 옮긴다. 현재 비용표가 모든 전투 기물의 등록을 강제한다. 참가 경로별 비용, 승격 전 종류의 비용 차감 후 승격 종류 비용 사용, 지정 로얄과 종류의 분리를 유지한다. [마나 비용표](../../crates/chesslayer/src/modes/hero/movement_costs.rs) · [테크트리](../../crates/chesslayer/src/modes/tech_tree.rs) · [영웅 강화 정의](../../crates/chesslayer/src/modes/hero/tech_tree.rs) |
| `hero/{rewards,growth,services,shop,rest,events/}` | 포획 후보 `offers`/`placements`/`recruit`와 아이템 지급/수령은 `game/rewards.rs`와 `game/roster.rs`, `evolve`·변환·추출은 `game/growth.rs`, 아이템 정의와 수량은 `game/inventory.rs` 접점, `services`의 영입·부활 정책은 로스터 서비스, 상점 재고는 `game/shop.rs`로 연결한다. `HeroRestNode`를 `game/nodes/rest.rs` 기본 휴식에 통합하고 방문 상태를 구체 타입으로 둔다. 구조·강화·기도·상점·제물·대장간·앰부쉬·지뢰밭은 `game/nodes/event/`에서 정의별 진입과 고유 서비스를 유지한다. [영입 보상](../../crates/chesslayer/src/modes/hero/rewards.rs) · [성장](../../crates/chesslayer/src/modes/hero/growth.rs) · [서비스](../../crates/chesslayer/src/modes/hero/services.rs) · [휴식](../../crates/chesslayer/src/modes/hero/rest.rs) · [상점](../../crates/chesslayer/src/modes/hero/shop.rs) · [이벤트 등록](../../crates/chesslayer/src/modes/hero/events/mod.rs) |
| `avenger/content/encounters/{floor1,plain.rs,monopiece.rs}` 및 `avenger/floors.rs` 일부 | 현행 정규 편성에서 참조되는 정의를 `content/dungeons/{opening,poly,mono}/`로 옮기거나 거기서 명시적으로 참조한다. `content::encounters`의 정의·로얄 추첨·배치 헬퍼를 공용으로 둔다. 첫 방 후보, 가중치, 고정 편성 등의 선택은 던전 데이터 및 조우 시작 옵션으로 표현한다. 구 2~4층, `final_boss.rs`, `simulator_monopiece.rs` 및 기존 `floor1/` 일부 편성은 세 던전의 풀에 섞이지 않게 하고 도구 수록 여부로 정리한다. [현행 조우 분류](../../crates/chesslayer/src/modes/avenger/content/encounters/mod.rs) · [정규 층 기준](FLOOR_MONSTER_TEMPLATE.md#정규-원정-개편-기준) |
| `web/src/hero/`, `app/FloorOverlay.tsx`, `progress.ts`의 표시 도우미 | 영입·강화·휴식·이벤트 컴포넌트를 대응 화면/기능 폴더로 옮기고 `hero_*` 계약을 타입 있는 신규 이름으로 바꾼다. 공통 `InventoryPanel`, `ActMap`, 보드와 전투 화면을 공유한다. 던전명과 보스명은 카탈로그에서 읽고 실제 크로니클 전이에만 층 순번을 표시한다. [원정 이벤트와 휴식](../game-design/EVENTS.md) · [층 표시](../../web/src/app/FloorOverlay.tsx) · [현행 층명](../../web/src/progress.ts) |

## 4. 목표 구조와 데이터 모델

### 의존 방향

```mermaid
flowchart TD
    UI[웹 UI와 도구] --> WASM[WASM 명령과 조회]
    UI --> Host[브라우저 저장 어댑터]
    WASM --> Session[플레이 세션]
    Session --> Profile[영구 프로필과 시작 편성]
    Session --> Run[Game 원정 상태]
    Run --> Dungeon[던전과 조우 정의]
    Run --> Nodes[노드와 원정 서비스]
    Run --> Battle[Battle]
    Nodes --> Battle
    Dungeon --> Catalog[전역 기물과 강화 정의]
    Profile --> Catalog
    Battle --> Catalog
    Battle --> DSL[체섬블리]
    WASM --> Save[소유자별 상태 저장과 복원]
    Host --> Save
    Worker[적 탐색 Worker] --> Battle
```

`Game`은 기존 원정 오케스트레이터를 유지한다. 부대별 Factory·Strategy·Dispatcher를 던전 이름의 일대일 대체물로 만들 필요가 없다. 기본 전투·성장·상점·휴식은 직접 호출하고 `NodeDefinition`은 실제 다른 진입·처리·종료가 필요한 방들에 사용한다. 기물의 고유 효과, 이벤트 정의, `DungeonDefinition`과 그 데이터 차이는 독립 확장점이다. `Battle`은 상위의 `Game`·던전·프로필 없이 판을 생성·복원할 수 있어야 한다. 공개 네이티브 API와 테스트가 실제로 쓰는 독립 행동 예산/커스텀 규칙 주입은 필요 범위를 확인해 유지한다. `BattleRules`의 기본 정책과 저장용 표준 정책 키를 직접 연결하며 `chessembly`에는 변화가 필요 없다. [현행 전투 생성](../../crates/chesslayer/src/battle.rs) · [공용 후보·효과 계약](../architecture/BATTLE_ENGINE.md)

### 던전 정의, 경로와 전투 시작

| 값 | 제안 소유자와 불변식 |
| --- | --- |
| `DungeonKey`, `DungeonDefinition` | `content/dungeons`의 안정 문자열 ID, 표시명, 지도 규격·방 유형 정책, 행별/등급별 조우 풀, 보스와 던전 기본값. 출시 여부와 크로니클 등재 순서를 같은 등록 소스에서 관리한다. 정의마다 새 트레이트 구현을 강제하지 않는다. 예시 키 `opening`, `poly`, `mono`는 제안이다. |
| `EncounterKey`, `EncounterDefinition` | 전역 유일 키 또는 던전 키와 조합된 유일 키로 조우 조회를 고정한다. 편성·등급·로얄·시작 능력과 옵션은 기존 정의를 재사용한다. `floor`를 런타임 규칙 조건에서 제거하고 소속과 풀 순서를 던전에서 결정한다. 배치 순서와 적 ID 할당, 필요 시 런타임 인덱스를 보존한다. 저장/프리셋/외부 API는 키를 사용한다. |
| `RunRoute`, `DungeonProgress` | `Basic { dungeon }` 또는 `Chronicle { dungeons, cursor }`. 크로니클 시작 때 출시 목록을 정해진 순서로 고정하고 활성 던전은 그 커서로 읽는다. `Game`은 원정 ID, 시드·RNG, 현재 지도·경로·노드 상태, 던전 내부 진행과 전체 기록을 관리한다. 기본 던전 보스 보상 종료는 원정 종료, 크로니클에서는 다음 던전 또는 최종 종료다. 커스텀 지도 보스 정책은 디버거 문맥에 둔다. |
| `EncounterStartOptions` / 기존 `BattleOptions` | 던전 기본값·조우의 전투 시작 규칙에서 한 번 조립한다. 폴리의 아비터는 폴리 단독 또는 크로니클 내 어느 순번에서도 해당 조우에 동일하게 적용한다. `AuthoredFormation`, 선공, 고유 목표·로얄 선정·뚜렷한 AI 예고 출처를 유지한다. 실제 던전 규칙과 달리 판을 구성하는 디버거 오버라이드는 명시한다. |

| 기본 던전 | 옮길 현행 콘텐츠 | 이전 시 확인 |
| --- | --- | --- |
| 오프닝 | 현행 1층 일반 4종, 엘리트 3종 및 선봉대(`1F-B02`) | 기존 캠페인 필터로 제외되는 `HORDE`와 `HOOK_BOSS`를 자동 포함하지 않는다. 첫 방/이후 후보 차이와 마하라자 가중치는 결정 항목이다. |
| 폴리 | `plain::ENCOUNTERS` 일반 5종·엘리트 10종·최종진화체 | 고정 배치와 아비터를 조우 계약으로 이전한다. 이동/포획 이후 후속 효과·필수 선택을 마친 뒤 턴이 끝나는 순서를 양 진영과 소환 기물에서 검증한다. |
| 모노 | `monopiece::CAMPAIGN` 일반 5종·엘리트 4종·신성 불사조 | `AuthoredFormation`, 알과 부화, 은신·외곽 칸·시간 효과·미리보기와 적 예고 테스트를 이전한다. |

기본 던전 단독 입장과 크로니클은 같은 지도 생성 함수를 호출한다. 지도 난수 입력은 던전의 명시적 생성 설정, 원정 시드와 필요한 경우 경로 위치로 구성하고 보스·엘리트 및 전투 난수의 경계를 기록한다. 기존 전투 난수의 소비 순서를 콘텐츠 추첨 정리로 바꾸지 않도록 한다. 출시 던전 추가는 신규 크로니클부터 반영한다. 실행 중인 크로니클은 저장된 경로와 지도·난수를 복원한다. 이미 선택된 조우·앞으로 방문할 후보의 의미나 난수 순서를 바꾸는 출시라면 `ruleset_id` 변경 기준을 적용하며, 새 던전 키 등록만으로 기존 경로에 새 층을 끼우지 않는다. [지도 구현](../../crates/chesslayer/src/map.rs) · [규칙 버전 기준](SAVE_STATE_DESIGN.md#형식과-호환성-판정)

## 5. 영구 프로필, 시작 편성과 저장

### 소유권과 상태 모델

| 수명 | 제안 상태 |
| --- | --- |
| 계정 | `ProfileState`는 프로필 버전/저장 리비전, 영구 기물 목록, 두 문서 수량과 적용된 영구 변경 식별자를 관리한다. `OwnedPiece`에는 영구 ID `OwnedPieceId`, 정의 키 `PieceKey`, 필요 시 출처와 승인된 수준의 성장 데이터를 둔다. 같은 종류가 여러 번 들어오는 경우에 대비해 종류와 인스턴스 ID를 분리한다. 누적 기물끼리 합치는 규칙, 성장 저장 범위, 재사용 손실은 §8에서 결정한다. |
| 시작 전 | `StartingFormation`은 기본 기물 슬롯, 합류에 선택된 `OwnedPieceId`, 시작 칸과 지정 로얄을 가진다. `FormationDraft`는 기준 프로필 리비전, 편집 의도와 사용 예정 문서 수량을 갖는다. Rust가 후보·비용·중복·수량·칸·충돌·로얄 제약을 조회하고 확정 직전 다시 검증한다. 편집 중의 보관 정책과 실제 소모 시점은 결정 항목이다. |
| 원정 | `RunId`와 로스터 `PieceId`의 수명은 원정 범위다. 시작 확정 시 승인된 편성을 새로운 `PlayerPiece`/시작 칸으로 물질화한다. 반출 출처가 필요하면 `PieceId ↔ OwnedPieceId`를 보존한다. 영입은 전투 포획·휴식·구조·구매 등 실제 확정 경로를 공통 영입 경계에서 구조화해 기록한다. 기존 아군, 승격, 결투 임시 기물·전투 소환, 교체된 기물을 구별할 수 있어야 한다. 원정은 반출 후보가 될 획득 이력과 정산 진행을 보유한다. |
| 전투 | `Battle`은 현행과 같이 활성 보드·인스턴스·효과·포획 결과를 갖는다. 영구 인벤토리의 권한은 세션에서만 행사한다. 이번 개편의 첫 승인 범위에서는 `Battle`의 원정 로스터와 대기판을 재사용한다. 추후 경계를 분리한다면 노드·결투·이월·저장 전이를 별도 작업으로 옮긴다. |

현행 `hero/rewards.rs::offers`는 `CaptureRecord` 중 `victim_owner == ENEMY`, `captor_owner == Some(PLAYER)`를 피해자 ID별로 중복 제거한다. 이 값은 후보의 출처다. 영구 지급의 원본은 실제 영입이 성공한 시점의 사건으로 잡는다. `Game::recruit_piece`의 칸/교체/로얄 검증을 유지하면서 영입 출처를 전달하고, 포획 당시 레이어와 일시 승격·전투 능력치 대신 유효한 영구 정의·승인된 성장 값만 정산에 사용한다. `monster_only`는 현행 휴식 풀/도감의 분류에도 사용되며 일부 몬스터는 이미 포획 영입·상점에서 접근 가능하다. 어느 종류가 영구 인벤토리에 들어가고 시작할 수 있는지는 정의의 배치 가능성과 별도로 평가한다. [포획 기록](../../crates/chesslayer/src/battle/capture.rs) · [포획 보상](../../crates/chesslayer/src/modes/hero/rewards.rs) · [휴식 후보](../../crates/chesslayer/src/modes/hero/services.rs) · [상점 후보](../../crates/chesslayer/src/modes/hero/shop.rs) · [로스터 변경](../../crates/chesslayer/src/game/roster.rs)

### 쓰기와 재시도 계약

1. 세션 계층이 프로필과 플레이 원정을 조합한다. 원정 규칙은 `Game::dispatch`와 기존 노드/전투 API에서 계산하고 그 결과로 형식이 정해진 영구 변경 요청을 생산한다. 예를 들어 원정 시작 요청은 프로필 리비전·문서 사용량·검증된 새 로스터를 함께 확정한다. 영구 보상의 지급 시점은 규칙에서 선택하고 어느 시점이든 획득/정산 ID로 재처리를 차단한다. `RunId`와 획득 순번 또는 별도 확정 거래 ID를 사용한다. 지도 노드 ID와 전투 `PieceId`는 여러 지도·원정에서 재사용된다.
2. 원정·프로필이 같이 바뀌는 명령은 한 번의 영속 커밋이 필요하다. 제안은 브라우저 IndexedDB의 한 읽기/쓰기 트랜잭션에서 프로필과 해당 플레이 슬롯을 함께 쓰는 것이다. 호스트는 상태 JSON을 전달하고 거래의 저장 리비전을 대조한다. 게임 규칙·수량 계산은 Rust가 수행한다. 현행 슬롯별 `localStorage` 어댑터의 여러 키 쓰기를 연결하는 방식으로는 단일 탭 실패나 탭 간 동시 지출을 방지할 수 없다. [현행 슬롯 저장](../../web/src/game/runSaveAdapter.ts) · [현행 쓰기 큐](../../web/src/game/useRunStorage.ts)
3. 저장 성공 이후에 확정 상태를 새 세션 상태로 설치한다. 쓰기 실패는 직전 확정 상태를 유지하고 같은 거래를 재시도할 수 있게 한다. 재시도 중에는 같은 슬롯의 다음 변경을 직렬화한다. 커밋 뒤 응답을 잃으면 저장된 거래 ID와 상태를 다시 읽어 성공을 확인한다. 오래 열린 탭에서 프로필 리비전이 불일치하면 최신 상태를 읽고 후보를 다시 검증한다. 조회·복원·보상 화면 재열기에는 새 지급이나 문서 차감이 없다. 서버·클라우드 동기화는 현행 저장 계약의 별도 범위다.
4. 제품 세션과 개발 세션을 호스트 저장 계약에서도 구분한다. 시뮬레이터·디버거·개발자 원정의 강제 승패·로스터 조작·`restart_node`는 영구 프로필에 지급을 확정할 수 없다. 디버거는 테스트 편성/인벤토리 사본 및 기존 체크포인트를 사용한다. Worker는 전투 사본과 평가 문맥만 읽는다. 세션 종류·슬롯 제한은 복원 시에도 확인한다.

### 저장 형식과 복원 경계

- `ProfileSave`, `GameSave`, `BattleSave`의 논리적 수명과 버전을 구분한다. 원정/전투 형식과 동작이 함께 바뀌므로 v1.0.0 구현에서 `schema_version`과 `ruleset_id`를 함께 갱신한다. 프로필은 독립 스키마로 안정 키·수량·중복·발급 커서를 검증한다. 출시된 기물 정의를 교체하거나 내릴 때 기존 영구 소유권을 어떻게 해석할지 정해야 한다.
- `GameSave`에는 확정 경로와 커서·현재 지도·방문/보상/이벤트/결투 상태·로스터·이월·RNG, 영구 정산에 필요한 원정 측 식별자를 둔다. `BattleSave`에는 부대 없는 전투 정책 키, 효과·예고에 필요한 전투 상태 및 개체 참조를 둔다. `RestoreContext`는 정의·오류 경로 조회를 담당하며 조우·노드·전투 동작을 복원 과정에서 호출할 필요가 없다. 저장 후보를 모두 검증한 뒤 설치한다. [현행 복원 순서](SAVE_STATE_DESIGN.md#restore)
- v1.0.0은 구 부대·카드 원정을 해석하거나 변환하는 레거시 분기를 두지 않는다. 기존 원정 슬롯은 호환 불가를 안내하고 원본을 보존한다. 기존 계정 진행도 키와 무한 최고 기록 키를 독립 보존하며 새 프로필의 보상으로 환산하는 정책은 별도 결정이다. 새 포맷을 쓰는 디버거 프리셋/초안도 버전으로 구분하고 구 원문을 덮어쓰지 않는다. 출시 첫날부터 새 포맷의 왕복 검증을 적용한다. [기존 저장 책임](SAVE_STATE_DESIGN.md#개발-책임과-별도-설계) · [검증 정책](../development/TESTING.md#저장-변경의-왕복-검증)

## 6. 프로토콜, 디버거와 테스트 전환

### 새 API의 책임

| 제안 진입점 | 입력과 결과 |
| --- | --- |
| `dungeon_catalog`, `piece_catalog`, `encounter_catalog` | 출시 기본 던전과 크로니클 구성, 전역 기물/강화/능력 표시, 던전과 조우 안정 키를 조회한다. 몬스터 도감 미리보기의 배치 기준 진형·시드는 조회 요청이나 정의에 명시한다. 독립 시뮬레이터·디버거에서만 여는 조우는 제품 입장 후보에서 제외한다. |
| `profile_snapshot`, `formation_preview`, `start_expedition` | 두 문서 수량과 소유 목록, 명령으로 제출 가능한 편성 후보·비용, 새 원정 시작 결과를 반환한다. 시작은 `Basic { dungeon }` 또는 `Chronicle`, 시드와 확정할 편성 요청을 받는다. 시작 기물 선택, 문서 소모, 원정 생성 및 저장 실패 경계를 함께 검증한다. |
| `dispatch`, `snapshot` | 노드 단계·선택 후보·크로니클 위치와 유형이 있는 `recruit`, `evolve`, 휴식/이벤트 전용 명령으로 통신한다. 명령으로 제출할 대상 ID·비용의 원천은 Rust다. 상점 재고/이벤트 방문을 다시 조회하더라도 새 추첨이나 지급은 생기지 않는다. 전투 스냅샷과 Worker의 상태 리비전을 같은 시점에 확정한다. |
| `export_state`, `restore_slot`, 도구 명령 | 제품 슬롯의 분류는 경로와 세션 종류를 검사한다. 새 제품 슬롯을 경로별로 둘지 단일 슬롯으로 둘지는 §8에서 결정한다. 디버거와 시뮬레이터를 별도 테스트 세션으로 시작·복원한다. |

### 디버거·시뮬레이터·기물 테스트장

- `ExpeditionDebugConfig`/TS `ScenarioState`에서 부대와 층, 카드 `deck`·소각 잔여량·복수귀 이벤트 상태·원시 `mode_state`를 제거한다. 기본 던전/크로니클 위치 또는 사용자 작성 지도, 조우 키, 로스터·로얄·개시 상태·골드·마나·원정 인벤토리와 고정 보상/상품을 지정한다. `debug_jump(floor, row)`는 던전 또는 크로니클 위치와 지도 행을 명시하는 도구 명령으로 바꾸고 `rules_floor`는 해당 던전 설정 또는 명시적 전투 오버라이드로 바꾼다. `expedition_debug_mode_catalog`는 하나의 노드·아이템·이벤트 카탈로그와 던전 조우 조회로 치환한다. [Rust 설정](../../crates/chesslayer/src/game/debugger.rs) · [디버거 카탈로그](../../crates/chesslayer/src/game/debugger/catalog.rs) · [웹 구성기](../../web/src/expedition-debugger/configBuilder.ts)
- `CustomActMap`의 그래프·노드 명세 검증, 보스 `Victory`/`FollowEdges`, 정해지지 않은 보상과 빈 고정 보상의 차이, 진입 직후 체크포인트와 RNG 복원은 유지한다. `debug_inspect`는 타입이 있는 노드 상태를 보여 준다. `presets.ts`와 시뮬레이터 `settings.ts`의 브라우저 입력은 버전이 맞을 때만 해석한다. 일반 전투·노드 규칙은 도구에서 그대로 호출한다. [커스텀 노드 정의](../../crates/chesslayer/src/game/nodes/spec.rs) · [디버거 저장](../../crates/chesslayer/src/game/debugger/state.rs) · [프리셋](../../web/src/expedition-debugger/presets.ts) · [시뮬레이터 설정](../../web/src/simulator/settings.ts)
- `SimulatorConfig`는 조우 키·시드·테스트 편성/강화 및 필요한 전투 설정을 받는다. 영구 인벤토리나 덱을 복제하지 않고 종료 보드를 보존한다. `WebSandbox`는 배치·소유자 교환·행마·능력/선택·상태/효과 편집을 유지하며 `for_mode`, 덱/손패/드로우/카드 실행 API와 전용 UI를 정리한다. 유지하기로 한 독재자·구 편성은 별도 도구 카탈로그에 등록한다. [WASM 도구 API](../../crates/chesslayer-web/src/lib.rs) · [Sandbox 규칙](../../crates/chesslayer/src/sandbox.rs) · [시뮬레이터 테스트](../../crates/chesslayer/tests/simulator.rs)

### 검증 자산의 처리

| 현재 검증 | 이전 및 보강 |
| --- | --- |
| `tests/avenger.rs`, `fixtures/card_play.rs`, `modes/avenger`의 모듈 테스트, 웹 `avenger`, `card-management`, `shop-burn`, `events`, `drag-drop` | 덱·손패·소각·복수귀 이벤트·무한만 다루는 테스트는 제거한다. `avenger.rs`의 비치명 피격, 무장 해제, 일반 능력, 로얄 교체의 실패 원자성, 소환 기물의 ID·복귀, 독재자 상태처럼 유효한 규칙은 직접 엔진 준비 또는 기본 전투 fixture로 이전한다. 카드 입력만 검사하는 케이스와 보드·영입 드래그를 구분한다. [복수귀 테스트](../../crates/chesslayer/tests/avenger.rs) · [카드 fixture](../../crates/chesslayer/tests/fixtures/card_play.rs) · [웹 드래그](../../web/tests/drag-drop.spec.ts) |
| `modes/hero/{tests.rs,tests/events.rs}`, `content_contracts`, `act_map`, `encounters`, `simulator` | 마나 부족·원복·승격 비용, 영입 배치·중복 수령·사망 슬롯, 휴식·상점·영웅 이벤트 결투를 역할별 테스트로 옮긴다. 기물 ID/키/SVG·비순환 트리·각 던전의 유효한 세 등급과 보스·적 기물 비용표를 유지한다. 폴리 단독과 서로 다른 크로니클 순번에서 아비터가 유지되는지, 등록 조우가 실제 전투에 진입하는지 확인한다. [기본 게임 근거 테스트](../../crates/chesslayer/src/modes/hero/tests.rs) · [이벤트 테스트](../../crates/chesslayer/src/modes/hero/tests/events.rs) · [콘텐츠 계약](../../crates/chesslayer/tests/content_contracts.rs) · [지도 테스트](../../crates/chesslayer/tests/act_map.rs) |
| `battle/faction_tests.rs`, `battle_boundaries.rs`, `timed_monsters.rs`, `follower_abilities.rs`, 웹 `enemy-worker` | 180도 회전·소유자 교환에서 합법 후보, 발동·비용·상태·쿨다운과 실제 결과를 비교한다. 남는 행마권 관련 기물, 폴리 전투와 모노의 고유 상태를 우선 확인한다. 새 저장 경계가 바뀐 효과는 양쪽에서 저장 직후와 같은 다음 명령 이후를 비교한다. Worker와 직접 실행이 동일 판·예고·정산 정책에서 일치하고 과거 응답을 거부해야 한다. [진영 테스트](../../crates/chesslayer/src/battle/faction_tests.rs) · [전투 경계](../../crates/chesslayer/tests/battle_boundaries.rs) · [시간 효과](../../crates/chesslayer/tests/timed_monsters.rs) · [Worker 테스트](../../web/tests/enemy-worker.spec.ts) |
| `save_state.rs`, `chesslayer-web`의 `save_tests`, 웹 `save-compatibility`, `expedition-debugger` | `round_trip`/`apply_both`를 사용해 새 원정과 전투 정책, 영입과 성장, 상점 재추첨, 이벤트 결투, 대기 효과, 보스 보상, 크로니클 전환 및 체크포인트를 검증한다. 프로필/원정 왕복은 편성 확정 직후, 영입 후 정산 전·후, 같은 다음 성공/거부 명령에서 재수출·RNG·후보·문서 수량·거래 ID를 비교한다. 쓰기 중단·응답 유실·중복 지급 시도·탭 충돌 및 호환 불가 원본 보존은 WASM/호스트 경계에서 검증한다. [Rust 왕복](../../crates/chesslayer/tests/save_state.rs) · [WASM 이벤트 왕복](../../crates/chesslayer-web/src/save_tests/hero_events.rs) · [웹 저장](../../web/tests/save-compatibility.spec.ts) · [디버거 UI](../../web/tests/expedition-debugger.spec.ts) |
| 웹 `mode-capabilities`, `hero`, `hero-events`, `rest`, `rewards`, `simulator`와 출시 스모크 | 카드가 없다는 부대 조합 검사를 기본 마나·인벤토리·영입 계약으로 재작성한다. 세 던전 진입, 단독 완료, 크로니클 전환, 시작 편성, 새로고침 복원과 도구 격리를 대표 UI 경로에서 검증한다. `endless`, `final-boss`의 제품 화면 고정 사례는 폐기되는 경로와 보존되는 기물 기믹을 분리한다. [모드 계약](../../web/tests/mode-capabilities.spec.ts) · [영웅 이벤트 UI](../../web/tests/hero-events.spec.ts) · [보상 UI](../../web/tests/rewards.spec.ts) · [시뮬레이터 UI](../../web/tests/simulator.spec.ts) · [출시 검증](../development/TESTING.md#ci와-정식-출시) |

## 7. 구현 순서와 완료 조건

| 단계 | 의존성과 작업 | 완료 조건 |
| --- | --- | --- |
| 1. 공유 정의와 기준 사례 고정 | 현행 영웅 규칙·정규 조우의 대표 상태를 기존 테스트에서 지정한다. 마나 비용·탄약 정책, 배치 방식, 조우·기물별 특수 효과의 호출자를 확인하고 부대 밖으로 옮긴다. 제품에서 제거할 무한/최종 경로와 도구에 남길 정의를 결정한다. | 기본 킹/퀸 편성, 마나, 포획 영입, 성장, 폴리 아비터, 모노 편성과 대표 상태가 동작한다. 옮긴 조우·배치·기물 정책에서 `avenger::DEFINITION` 참조가 사라진다. `content_contracts`, `encounters`, 대표 전투·영웅 사례를 확인한다. |
| 2. 기본 게임과 카드 절단 | 1의 정의를 기본 전투·로스터·성장·상점·휴식/이벤트에 직접 연결한다. 보상/휴식/이벤트를 구체 타입으로 옮긴 뒤 복수귀·카드 저장, 전투/상점 분기, 모드 등록과 전용 테스트를 제거한다. 기존 세 지도 진행을 이 단계에서 검증할 때는 시작·지도 생성 함수에 기본 규칙을 직접 연결한다. 엔진/API/TS/도구의 카드·부대 계약 변경을 함께 검증한다. | 카드나 부대를 생성·선택·복원하는 제품/API 경로가 없고 기본 전투와 모든 유지 노드에 실제 진입한다. 엔진·WASM이 컴파일되고 수정된 웹의 형 검사와 대표 화면이 통과한다. 카드 삭제 뒤 양 진영의 공유 능력, 마나 부족과 실패 명령 원자성을 확인한다. |
| 3. 기본 던전과 크로니클 | 1의 던전별 정의와 2의 기본 진행을 사용한다. 숫자 층/배열 길이가 맡던 경로·보상·규칙을 분리한다. 던전 입구, 보스 후 전이, 도감·디버거·시뮬레이터의 키 조회를 연결하고 원정/전투 헤더와 슬롯을 갱신한다. 2~3은 하나의 출시 단위로 검증한다. | 오프닝·폴리·모노가 새 게임에서 독립 입장·완료된다. 크로니클에서 중간 보스 뒤 한 번만 다음 지도가 열리고 마지막 보스 뒤 종료된다. 새 정의 추가가 진행 중 크로니클의 순서를 바꾸지 않는다. 단독/연속·보상 이전/이후·체크포인트·적 추천 상태의 왕복과 같은 다음 명령 비교가 통과한다. |
| 4. 영구 프로필과 시작 편성 | §8의 반출·소모·정산 조건 확정 후 2의 영입 확정 경계와 3의 시작/완료 경계에 연결한다. 프로필/원정 저장 거래, 편성 명령과 미리보기, 메뉴 인벤토리, 실패·새로고침 처리를 구현한다. | 영입부터 승인된 정산, 다음 시작 편성까지 이어진다. 계약서 1장당 추가 1기, 위치 교환서 1장당 교환/이동 1회의 확정과 실패 시 원상 보존을 확인한다. 정산 전후 저장 복원, 커밋 중단·재시도, 다른 탭의 상충 변경 및 도구 격리 테스트가 통과한다. |
| 5. 정리와 출시 검증 | 제품·도구에서 쓰지 않는 복수귀 리소스, 메시지, 혼합 파일의 잔존 분기와 폐기 테스트를 제거한다. 콘텐츠 추가 가이드는 기물/던전 등록 흐름으로 개정하고, 아키텍처·스토리지·테스트 정책을 실제 구현에 맞춘다. | 기존 슬롯/계정·최고 기록 원본이 보존되고 새 저장 오류가 구분된다. 엔진과 WASM/웹 도구 진입점, 스모크, 저장 왕복이 통과한다. 정식 출시 전에 저장소의 전체 Rust·Clippy·웹 빌드·Playwright 검증을 실시한다. |

단계 1에서는 추출된 정의와 기준 동작을 검증하고, 제품 프로토콜을 실제 전환하는 단계에서 WASM과 웹을 함께 검증한다. 프로필 정책을 기다리는 동안 공유 코드 추출, 던전 정의 및 규칙 결정과 무관한 검증을 진행할 수 있다. [변경 규모별 검증](../development/TESTING.md#변경-범위에-맞는-검증) · [정식 출시 절차](../development/TESTING.md#ci와-정식-출시)

### 주요 위험과 완료 전 확인

| 위험 | 대응 |
| --- | --- |
| 복수귀 경로에 있는 공용 기능을 함께 삭제 | 조우·아비터·일반전 재배치·탄약·소환 및 기물 행마권/특수 효과의 사용자를 먼저 이동한다. `battle/specials`와 `content/pieces`의 호출자를 기준으로 삭제한다. 향후 살아남는 기물의 마나 체제와 양 진영 효과를 기준 사례에서 검증한다. |
| 층 숫자의 의미가 달라지며 밸런스가 변경 | `economy::get_battle_gold(kind, floor)` 및 `get_shop_reroll_cost(floor, rerolls)`는 현재 층에 비례한다. 던전의 기존 경제 기준과 크로니클 순번을 구분한다. 폴리 단독 1회차에 아비터나 2층 경제가 뜻하지 않게 사라지는 경우를 테스트한다. [경제 계산](../../crates/chesslayer/src/game/economy.rs) |
| 지도 재생성과 난수 오염 | 추첨 단계·정적 후보 순서와 시드 혼합을 고정한다. 기본/크로니클의 첫 지도와 던전 간 전이를 각각 테스트하고 이미 확정한 지도·재고·로얄·예고는 복원 시 다시 뽑지 않는다. |
| 보스를 이긴 시점과 종료 확정이 다름 | 보스 처치로 던전의 방 진행을 마감하고 남은 보상 처리가 있다면 종료를 확정하는 단계로 둔다. 보상 재진입·강제 종료·패배·저장 재개가 같은 던전 완료 송신을 반복하지 않는지 확인한다. 보스 승리 부활이 실제 있을 때만 AI 평가 문맥에 넣는다. |
| 프로필 중복 지급·문서 손실·정체성 충돌 | 원정 ID와 획득/거래 ID, 프로필 리비전, 슬롯·도구 격리, 단일 커밋을 사용한다. 사망/교체/제물/구매/재반출 경로를 보상 정책에서 구분하고 현재 로스터의 종류만 훑어 영구 인벤토리를 갱신하는 구현을 피한다. |
| 풍부한 기존 저장 상태의 회귀 | 원정, 결투 원본, 체크포인트, Worker로 흩어진 `BattleSave` 모두를 검증한다. 프로필 키 누락과 원정 규칙 불일치의 오류를 구분하고 손상 시 원본을 보존한다. 현재 소스의 에셋 참조를 정리할 때 재사용하는 기물·레이어·아트의 테스트와 출처 항목을 보존한다. |

## 8. 개발자 결정이 필요한 항목

| 결정 | 확정해야 할 선택과 영향 |
| --- | --- |
| **영구 지급 대상과 시점** | 전투 포획 후 실제 영입, 휴식/구조 영입, 상점 구매를 모두 같은 대상으로 볼지 정한다. 보스 완료, 크로니클 각 던전 완료, 원정 종료, 영입 즉시 중 언제 등록하는지와 패배·포기·앰부쉬·사망·교체·소각·제물의 처리 및 보상 확정 단계의 UX가 필요하다. 이 결정이 획득 이력과 커밋 시점을 정한다. |
| **반출·귀속·영구 성장** | 인벤토리에서 빌리는지, 빼내는지, 원정 결과에 따라 반환/소실되는지 정한다. 같은 종류 중복 허용과 최대 보유량, 재반출 기물의 중복 지급 여부, 영구 종류/강화 계보의 갱신, 사망 및 효과 이월 범위를 결정한다. 여러 저장 슬롯에서 같은 기물 사용을 허용할지도 함께 정한다. |
| **문서 획득과 소모 시점** | 합류 계약서·위치 교환서의 최초 보유량, 출처·수량·상한, 일반/크로니클 보상 차이, 편집 확정 또는 원정 출발 시 소모를 정한다. 취소·이전 편성 재사용·변경 되돌리기·동일 칸/같은 기물 조작이 수량에 미치는 영향을 정의한다. |
| **시작 기물과 칸 제한** | 기본 킹/퀸의 교환·제거 가능 여부, 합류 가능한 총수와 반복 배치, 시작 가능한 랭크·유효 칸, 로얄 및 몬스터 분류 기물의 허용 조건과 시작 시 대상 겹침을 결정한다. 현행 영입의 1~2랭크 규칙을 시작 편성에도 적용하는지는 별도 결정이다. |
| **오프닝 출현과 기본 던전 경제** | 첫 방 후보·마하라자 가중치에서 현행 영웅/복수귀 중 어느 경로를 기준으로 할지 정한다. 폴리·모노 단독 입장 시 기존 2·3층 골드·상점 가격 기준을 유지할지, 크로니클 순번으로 스케일할지, 보물 방/비카드 유물의 지급과 유지 여부도 결정한다. |
| **크로니클 규칙** | 최초 등재 순서와 새 던전의 삽입/추가 기준, 크로니클 시작 편성·문서 사용 범위, 던전 경계에서 로스터·사망 부활·골드·탄약·상태·아이템의 이월, 일반과 다른 난이도·보상·기록 및 재개 슬롯 수를 정한다. 접근 조건은 크로니클 자체에 대해 확인한다. |
| **기존 기믹과 도구 수록** | 행마권을 지급하는 플레이 가능 기물의 마나 체제 동작과 공유 탄약이 필요한 기물의 보충 정책을 결정한다. 독재자·구 편성·무한 보정을 도구에서 제공할지, 그때 어떤 카탈로그에 포함할지 확인한다. 구 계정 진행도와 무한 최고 기록을 새 프로필에서 표시하거나 별도로 보관할지는 제품 결정이다. |
