# Chesslayer 시스템 아키텍처

## 계층과 상태 소유권

| 계층 | 소유하는 상태와 역할 |
| --- | --- |
| [`chessembly`](../../crates/chessembly/src/lib.rs) | 공용 보드·기물·좌표·액션 타입, DSL 파싱·실행과 행마 후보 생성. 언어의 계약은 [체섬블리 레퍼런스](../reference/CHESSEMBLY.md)를 참조한다. |
| [`Battle`](../../crates/chesslayer/src/battle.rs) | 보드, 기물 전투 능력치와 상태, 칸 효과, 난수·행동 예산, 후속 선택, 합법 행동과 전투 결과. 여기에 기물 ID·시작 칸·강화·생존 여부를 담는 아군 원정 로스터도 있다. |
| [`CardCombat`](../../crates/chesslayer/src/cards.rs) | 전투 한 판의 카드 더미와 마나, 카드 사용 검증과 턴 수명. 카드 시스템을 쓰는 세션은 영구 덱과 전투 상태를 `CardRunState`에 둔다. |
| [`Game`](../../crates/chesslayer/src/game.rs) | 선택한 모드 정의, 원정 단계와 명령 디스패치, 노드 방문·전투·보상 전환, 유물과 원정 자원을 관리한다. |
| [`content/*`](../../crates/chesslayer/src/content/) | 공용 콘텐츠 타입과 카탈로그 조회, 여섯 표준 기물 정의, 공유 상태·칸 효과·유물 처리 및 기존 도감과 테스트장용 조회 경로. |
| [`modes/*`](../../crates/chesslayer/src/modes/) | 부대별 로스터, 기물·강화·조우 카탈로그, 층과 원정 형식, 전투 설정과 보상 규칙을 등록한다. 복수귀의 카드·이벤트 정의도 이곳에 있다. |
| [`ai/*`](../../crates/chesslayer/src/ai/) | 조우별 적 정책, 탐색 예산과 평가. 현재 `Battle`에서 생성한 후보를 복제한 상태에 적용한다. |
| [`chesslayer-web`](../../crates/chesslayer-web/src/lib.rs)와 [React](FRONTEND-ARCHITECTURE.md) | WASM은 JSON 명령·조회·재생 어댑터다. React는 입력과 화면 상태, 애니메이션, 브라우저 저장 슬롯과 Worker 수명을 관리한다. |

## 명령에서 화면까지

1. 일반 원정과 전투 시뮬레이터는 `WebGame::dispatch`에서 JSON 명령을 디코딩하고 `Game::dispatch_for_history`로 전달한다. `Game::dispatch`가 원정 단계를 검사하고 전투·카드 또는 원정 처리를 호출한다. 디버거의 노드 지정·강제 전투 종료 같은 전용 조작도 Rust 어댑터에서 실행한다.
2. `Battle`은 현재 보드로 합법 후보를 만들고 검증한다. 후보에 해당하는 이동 또는 능력을 실행하고, 피해·포획·칸·상태 효과와 후속 선택, 턴과 승패를 해결한다. 카드의 경우 공통 처리기가 사용 조건을 검사하고 카드 정의의 효과를 적용한다. [전투와 효과 처리](BATTLE_ENGINE.md)
3. `Game`이 턴 인계, 보상과 원정 단계 전환을 처리한다. [`game/snapshot.rs`](../../crates/chesslayer/src/game/snapshot.rs)가 엔진 상태를 조회용 `Snapshot`으로 변환한다. `BattleEvent`는 규칙 발동에 쓰이고, `CombatEvent`는 확정된 결과를 화면에 제공한다.
4. 기물 테스트장은 `WebSandbox`·`Sandbox`를 통해 배치, 턴, 카드와 자원을 독립 설정한다. 이동·능력과 카드 사용에는 같은 Rust 실행기를 사용한다. AI Worker도 저장을 복원해 공용 `Battle` 경로에서 후보를 평가한다. [AI 정책과 탐색](AI_SEARCH.md)

## 게임 모드와 원정 형식

`modes::MODES`에 등록하는 `ModeDefinition`은 안정적인 문자열 ID를 가진다. `Game::new_run_with_mode`는 시작 요청의 부대 ID로 정의를 선택하고, `Game::mode_id()`는 세션의 게임 모드 ID를 반환한다. `RunMode`의 `campaign`과 `endless`는 각 부대가 지원하는 원정 형식이다. 복수귀는 기존 캠페인 경로와 무한 원정을 사용한다. [등록과 시작](../../crates/chesslayer/src/modes/mod.rs) · [복수귀 정의](../../crates/chesslayer/src/modes/avenger/mod.rs)

신규 모드는 아군 로스터로 시작 보드를 구성한다. 복수귀는 기존 리플레이의 시작 상태를 재현하기 위해 종전 시작 보드를 등록한다. 전투가 시작되면 `Game`은 선택한 모드의 로스터, 조우, `PieceCatalog`, `BattleRules`를 넘긴다. `Battle`과 AI는 그 전투의 카탈로그에서 행마·능력·기물 특성과 강화 계보를 읽는다. 모드별로 같은 기물 키와 표시 이름에 독립된 정의를 둘 수 있다. 복수귀는 카드로 얻은 행마권을 사용하며 카드 없는 모드는 공용 행동 예산을 선택할 수 있다. [기물 카탈로그](../../crates/chesslayer/src/content/pieces/catalog.rs) · [전투 생성](../../crates/chesslayer/src/game/battle_flow.rs)

### 영웅 모드 구현 접점

- `modes/hero`에 콘텐츠와 `ModeDefinition`을 작성한 뒤 `MODES`에 추가한다. `starting_roster`, `encounters`, `pieces`, `route`가 시작 배치와 층 진행을 제공한다. `deploy`와 `route.endless_scaling`은 모드가 필요할 때 등록한다. 복수귀는 이 접점으로 기존 일반 조우의 수비 기물 추가와 무한 원정 강화를 적용한다. 영웅이 공유하는 표준 기물은 기존 기본 정의를 재사용할 수 있고, 전용 강화는 영웅의 카탈로그에 등록한다. [복수귀 등록 예시](../../crates/chesslayer/src/modes/avenger/mod.rs) · [카드 없는 테스트 모드](../../crates/chesslayer/src/modes/tests.rs)
- `BattleRules`로 행마 비용과 턴 기본 동작을 선택하고, 조우마다 초기 전투 설정을 조정할 때 `configure_battle`을 사용한다. `RewardRules`에서 승전 골드, 후보 목록, 강화 보상 조건을 결정한다. 카드 없이 시작하려면 `cards: None`을 선택한다. 이 경우 덱과 전투 카드 상태를 만들지 않는다. [모드 정의 구성](../../crates/chesslayer/src/modes/mod.rs) · [전투 종료 처리](../../crates/chesslayer/src/game/progression.rs)
- UI는 `snapshot.game_mode`로 전용 화면을 고르고 `snapshot.mode_state`에서 전용 상태를 읽는다. 복수귀는 `mode_state.cards`를 제공한다. 새 전용 상태가 필요하면 Rust와 TypeScript의 뷰를 함께 확장한다. 전용 명령은 `type: "mode"`, `game_mode`, `command`를 담은 봉투를 사용한다. 세션이 ID를 검증한 뒤 등록된 모드 핸들러가 내부 명령을 디코딩하고 실행 조건을 확인한다. 복수귀 핸들러는 기존 카드 명령 경로에 위임해 공용 가드를 적용한다. 상태 변경은 공용 엔진 API를 거치며 유효한 명령은 리플레이에 기록된다. [스냅샷과 웹 경계](FRONTEND-ARCHITECTURE.md) · [명령 디스패치](../../crates/chesslayer/src/game.rs)

## 전투와 원정 로스터

전투 보드는 현재 종류와 칸을 소유하고, 로스터는 같은 기물 ID의 영구 종류·강화·시작 칸·생존 정보를 유지한다. `Game`은 로스터를 따로 보관하지 않는다. 종류와 강화 계보를 읽을 때는 `player_pieces()`, 원정에 이월될 상태를 함께 읽을 때는 `outcome()`을 사용한다.

| 시점 | 처리 |
| --- | --- |
| 전투 준비 | [`Game::starting_roster`](../../crates/chesslayer/src/game/battle_flow.rs)가 `outcome()`을 읽어 생존 ID에만 진형을 적용한다. 진형에 없는 기물은 영구 시작 칸을 우선 사용하고, 충돌하면 정해진 순서로 빈 칸을 찾는다. 조우가 전투 시작 시점의 로얄 추첨과 배치를 수행한다. |
| 전투 중 | `Battle::sync_players`가 보드의 위치와 생존을 로스터에 반영한다. 일시 승격·강화는 보드에 적용하고, 영구 강화는 `Battle::set_permanent_upgrade`를 통한다. 아기 만들기와 얼마나 박아댄 거야로 생성한 폰은 전투용 임시 기물로 배치한다. 임시 기물은 로얄 교체 같은 영구 편입 효과로 로스터에 등록된 경우에만 이월된다. |
| 전투 종료 | [`Game::check_finish`](../../crates/chesslayer/src/game/progression.rs)가 이월할 생존 기물의 능력치를 먼저 수집한다. 원정에서는 `Battle::reset_after_battle`이 등록된 저장 키에 이월 상태를 반영하고 생존 기물을 시작 칸으로 복귀시킨다. 사망 기물은 같은 ID와 시작 칸을 가진 채 위치가 비어 있다. 원정의 전투 카드 상태는 비우고 시뮬레이터에서는 최종 전투판을 표시한다. |
| 휴식·보상·층 전환 | 원정 효과가 같은 로스터와 엔진 API를 사용한다. 부활은 기존 ID와 시작 칸을 사용한다. 층 전환에서 상태 정의에 따라 층 이월 범위를 적용한다. 유물이 이월하는 체력·공격력과 원정 자원은 `Game`에서 관리한다. |

## 저장과 호환성

v32 저장에는 `game_mode`가 명시된다. 이전 `character`와 원정 형식 `mode`는 기존 키를 사용한다. v23–31 복수귀 저장은 `character` 또는 시뮬레이터·디버거의 시작 설정에 있는 `squad`에서 복수귀 ID를 복원하고, 다시 저장할 때 v32로 기록한다. 시작 설정과 모드 ID가 불일치하는 v32 저장은 재생 전에 거부한다. [저장 봉투와 복원](../../crates/chesslayer-web/src/lib.rs)

복원은 시작 설정과 시드에서 성공한 명령이나 디버거 조작을 재생한다. 구형 이력의 카드·유물·상태·칸 효과·보스 턴과 소환 호환 구간을 유지한다. v23–29의 이력은 적 행동 예고 도입 전의 규칙으로 재생한다. 현행 적 이동 기록은 출발 칸과 후보 인덱스를, 능력 기록은 능력 ID와 대상을 사용한다. 원정 리플레이의 명령 ID, 후보·보상 목록 순서, 난수 소비 시점은 저장 호환 계약의 일부다.

원정 재개와 적 AI Worker는 모두 이력 재생을 사용한다. 체크포인트 저장과 독립 리플레이는 [저장과 리플레이 분리 제안](../roadmap/SAVE_AND_REPLAY_DESIGN.md)에서 검토한다.

## 남은 경계

- 지도·휴식에서도 `Battle`이 로스터를 소유한다. 보드 위치와 생존은 변경 후 동기화에 의존하고 테스트장·디버거·네이티브 API에 일부 가변 필드 접근이 남아 있다. 전투 세션의 수명을 분리하려면 이 경계와 저장 복원을 먼저 확인한다.
- 부족의 독재자의 HP, 샷건, 갈고리, 능력 습득과 슬롯 소모는 `Battle`이 처리한다. 예고의 유지, 현재 보드 재검증과 실패 규칙, 구형 턴 재생은 [`game/dictator_turn.rs`](../../crates/chesslayer/src/game/dictator_turn.rs)에 있다. 창고의 탄약 한도 및 패배 조건은 원정과 전투 경계를 함께 사용한다.
- 시체·창고·불사조 실행기 등 일부 기존 특수 처리는 고정 기물 ID를 사용한다. 새 기물을 정의할 때는 전용 처리기와 충돌하지 않는 ID를 선택하고, 공용 효과 호출이나 모드의 능력 정의를 사용한다.
- 현재 보상 뷰는 카드·유물과 기존 기물 강화를 표현한다. 영웅이 전용 보상이나 성장 상태를 도입할 때는 해당 상태, 전용 명령과 UI를 추가한다. 원정 이벤트의 기존 상태와 테스트장·도감의 기본 콘텐츠 조회는 복수귀 호환 경로를 사용한다. [콘텐츠 개발 가이드](../game-design/README.md) · [테스트 정책](../development/TESTING.md)
