# Chesslayer 시스템 아키텍처

## 계층과 상태 소유권

| 계층 | 소유하는 상태와 역할 |
| --- | --- |
| [`chessembly`](../../crates/chessembly/src/lib.rs) | 공용 보드·기물·좌표·액션 타입, DSL 파싱·실행과 행마 후보 생성. 언어의 계약은 [체섬블리 레퍼런스](../reference/CHESSEMBLY.md)를 참조한다. |
| [`Battle`](../../crates/chesslayer/src/battle.rs) | 보드, 기물 전투 능력치와 상태, 칸 효과, 난수·행동 예산, 후속 선택, 합법 행동과 전투 결과. 여기에 기물 ID·시작 칸·강화·생존 여부를 담는 아군 원정 로스터도 있다. |
| [`CardCombat`](../../crates/chesslayer/src/cards.rs) | 전투 한 판의 손패·뽑기·버리기·소멸 더미와 마나, 카드 사용의 공통 검증과 턴 수명. 카드 효과는 콘텐츠 정의를 통해 실행한다. |
| [`Game`](../../crates/chesslayer/src/game.rs) | 원정 단계와 명령 디스패치, 지도·층·보상·상점·이벤트, 영구 덱·유물·골드·탄약·해금, 전투 간 자원 이월과 다음 원정 단계 결정. |
| [`content/*`](../../crates/chesslayer/src/content/) | 기물·카드·유물·상태·칸 효과·부대·몬스터의 정의와 등록. 범용 실행 경로를 조합하고, 고유 처리가 필요한 규칙은 전용 경계로 연결한다. |
| [`ai/*`](../../crates/chesslayer/src/ai/) | 조우별 적 정책, 탐색 예산과 평가. 현재 `Battle`에서 생성한 후보를 복제한 상태에 적용한다. |
| [`chesslayer-web`](../../crates/chesslayer-web/src/lib.rs)와 [React](FRONTEND-ARCHITECTURE.md) | WASM은 JSON 명령·조회·재생 어댑터다. React는 입력과 화면 상태, 애니메이션, 브라우저 저장 슬롯과 Worker 수명을 관리한다. |

## 명령에서 화면까지

1. 일반 원정과 전투 시뮬레이터는 `WebGame::dispatch`에서 JSON 명령을 디코딩하고 `Game::dispatch_for_history`로 전달한다. `Game::dispatch`가 원정 단계를 검사하고 전투·카드 또는 원정 처리를 호출한다. 디버거의 노드 지정·강제 전투 종료 같은 전용 조작도 Rust 어댑터에서 실행한다.
2. `Battle`은 현재 보드로 합법 후보를 만들고 검증한다. 후보에 해당하는 이동 또는 능력을 실행하고, 피해·포획·칸·상태 효과와 후속 선택, 턴과 승패를 해결한다. 카드의 경우 공통 처리기가 사용 조건을 검사하고 카드 정의의 효과를 적용한다. [전투와 효과 처리](BATTLE_ENGINE.md)
3. `Game`이 턴 인계, 보상과 원정 단계 전환을 처리한다. [`game/snapshot.rs`](../../crates/chesslayer/src/game/snapshot.rs)가 엔진 상태를 조회용 `Snapshot`으로 변환한다. `BattleEvent`는 규칙 발동에 쓰이고, `CombatEvent`는 확정된 결과를 화면에 제공한다.
4. 기물 테스트장은 `WebSandbox`·`Sandbox`를 통해 배치, 턴, 카드와 자원을 독립 설정한다. 이동·능력과 카드 사용에는 같은 Rust 실행기를 사용한다. AI Worker도 저장을 복원해 공용 `Battle` 경로에서 후보를 평가한다. [AI 정책과 탐색](AI_SEARCH.md)

## 전투와 원정 로스터

전투 보드는 현재 종류와 칸을 소유하고, 로스터는 같은 기물 ID의 영구 종류·강화·시작 칸·생존 정보를 유지한다. `Game`은 로스터를 따로 보관하지 않는다. 종류와 강화 계보를 읽을 때는 `player_pieces()`, 원정에 이월될 상태를 함께 읽을 때는 `outcome()`을 사용한다.

| 시점 | 처리 |
| --- | --- |
| 전투 준비 | [`Game::starting_roster`](../../crates/chesslayer/src/game/battle_flow.rs)가 `outcome()`을 읽어 생존 ID에만 진형을 적용한다. 진형에 없는 기물은 영구 시작 칸을 우선 사용하고, 충돌하면 정해진 순서로 빈 칸을 찾는다. 조우가 전투 시작 시점의 로얄 추첨과 배치를 수행한다. |
| 전투 중 | `Battle::sync_players`가 보드의 위치와 생존을 로스터에 반영한다. 일시 승격·강화는 보드에 적용하고, 영구 강화는 `Battle::set_permanent_upgrade`를 통한다. 로스터에 등록되지 않은 전투 소환물은 전투 밖으로 이월되지 않는다. |
| 전투 종료 | [`Game::check_finish`](../../crates/chesslayer/src/game/progression.rs)가 이월할 생존 기물의 능력치를 먼저 수집한다. 원정에서는 `Battle::reset_after_battle`이 등록된 저장 키에 이월 상태를 반영하고 생존 기물을 시작 칸으로 복귀시킨다. 사망 기물은 같은 ID와 시작 칸을 가진 채 위치가 비어 있다. 원정의 전투 카드 상태는 비우고 시뮬레이터에서는 최종 전투판을 표시한다. |
| 휴식·보상·층 전환 | 원정 효과가 같은 로스터와 엔진 API를 사용한다. 부활은 기존 ID와 시작 칸을 사용한다. 층 전환에서 상태 정의에 따라 층 이월 범위를 적용한다. 유물이 이월하는 체력·공격력과 원정 자원은 `Game`에서 관리한다. |

## 저장과 호환성

[`SavedRun`](../../crates/chesslayer-web/src/lib.rs)은 현재 v28이다. 브라우저는 v23–28 봉투를 읽으며 일반 원정은 복수귀 부대만 복원한다. 시작 설정·시드에서 성공한 명령이나 디버거 조작을 재생하고, 해당 이력 구간에 구형 카드·유물·상태·칸 효과와 보스 턴 호환 규칙을 적용한다. 현행 적 이동 기록은 출발 칸과 후보 인덱스, 능력 기록은 능력 ID와 대상 등을 사용한다. 예고 행동은 실전에서 확정된 명령을 기록한다. 원정 리플레이의 명령 ID, 후보·보상 목록 순서, 난수 소비 시점은 저장 호환 계약의 일부다.

원정 재개와 적 AI Worker는 모두 이력 재생을 사용한다. 체크포인트 저장과 독립 리플레이는 [저장과 리플레이 분리 제안](../roadmap/SAVE_AND_REPLAY_DESIGN.md)에서 검토한다.

## 남은 경계

- 지도·휴식에서도 `Battle`이 로스터를 소유한다. 보드 위치와 생존은 변경 후 동기화에 의존하고 테스트장·디버거·네이티브 API에 일부 가변 필드 접근이 남아 있다. 전투 세션의 수명을 분리하려면 이 경계와 저장 복원을 먼저 확인한다.
- 부족의 독재자의 HP, 샷건, 갈고리, 능력 습득과 슬롯 소모는 `Battle`이 처리한다. 예고의 유지, 현재 보드 재검증과 실패 규칙, 구형 턴 재생은 [`game/dictator_turn.rs`](../../crates/chesslayer/src/game/dictator_turn.rs)에 있다. 창고의 탄약 한도 및 패배 조건은 원정과 전투 경계를 함께 사용한다.
- 전용 실행 지점을 가진 효과는 발동 시점과 기존 저장에서의 도달 여부를 점검한 뒤 변경한다. 활성 콘텐츠 정의는 [콘텐츠 개발 가이드](../game-design/README.md), 범위별 검증은 [테스트 정책](../development/TESTING.md), 구형 구현과 검증 기록은 [아카이브](../archive/README.md)를 참조한다.
