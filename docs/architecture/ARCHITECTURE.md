# Chesslayer 시스템 아키텍처

## 계층과 소유권

| 계층 | 책임 |
| --- | --- |
| `chessembly` | 보드와 행동 자료형, 행마 언어 파서와 실행기 |
| `chesslayer::battle` | 합법 행동 후보, 마나와 턴, 능력과 후속 효과, 포획 및 승패 |
| `chesslayer::game` | 3층 원정, 기본 시작 로스터, 현재 노드, 영입·강화·골드와 인벤토리 |
| `chesslayer::content` | 전역 기물, 강화 경로, 조우와 배치, 유물 및 공용 효과 정의 |
| `chesslayer-web` | WASM 명령·스냅샷, 도구 카탈로그, 저장 및 Worker 요청 |
| `web` | 입력과 화면, 연출, 브라우저 슬롯 관리 |

[전투 엔진](BATTLE_ENGINE.md) · [프론트엔드](FRONTEND-ARCHITECTURE.md) · [콘텐츠 가이드](../game-design/README.md)

## 명령에서 화면까지

`WebGame::start_run(seed, floor)`가 `Game::new_run`을 통해 퀸과 지정 로얄 킹이 있는 대기판과 지도를 구성한다. 제품 세션은 1층부터 시작한다. 개발자 모드와 원정 디버거는 테스트할 층을 지정할 수 있다. `FloorPool`이 층별 일반·엘리트·보스 조우를 배정한다. 각 조우가 편성, 로얄 및 시작 규칙을 제공한다. [원정 생성](../../crates/chesslayer/src/game.rs) · [조우 등록부](../../crates/chesslayer/src/content/encounters/mod.rs)

`Game::dispatch`는 복제본에서 상태와 명령을 검사하고 성공하면 변경을 확정한다. 공통 명령은 `Game`, 방별 명령은 해당 `NodeDefinition`에서 처리한다. `Battle`이 제공한 합법 후보를 플레이어와 AI가 공통으로 사용한다. 브라우저에서 Worker가 반환한 적의 선택도 현재 판과 예고에 맞게 다시 확인한다. [노드 진입과 종료](../../crates/chesslayer/src/game/nodes/mod.rs) · [AI 탐색](AI_SEARCH.md)

## 전투와 원정 로스터

`Battle`이 현재 보드와 로스터를 소유한다. 생존한 기물은 전투 종료 때 시작 칸으로 돌아온다. `game/roster.rs`가 로얄 보호, 배치와 교체, 부활을 검사한다. `game/rewards.rs`가 포획 기록에서 영입 제안을 만들고 원정 재화를 처리한다. `game/growth.rs`가 진화석 사용과 변환·추출을 처리하며, 기물별 성장 경로는 `content/upgrades.rs`에서 읽는다. [전투 시작과 종료](../../crates/chesslayer/src/game/battle_flow.rs) · [휴식과 이벤트](../game-design/EVENTS.md)

## 도구와 저장

원정 디버거는 동일한 `Game`에 편성, 고정 보상, 커스텀 지도와 진입 체크포인트를 설정한다. 전투 시뮬레이터는 동일한 전투 시작 경로에 단일 조우를 제공한다. 기물 테스트장은 독립 보드에서 배치·행마·능력을 조사한다. 네이티브 독립 전투 API의 행동 예산은 전투 엔진의 입력 정책으로 사용할 수 있다.

저장은 원정, 시뮬레이터, 디버거 세션을 구별한다. 각 상태 소유자는 저장 타입과 복원 검증을 제공한다. `GameSave`가 이 상태들과 디버거 체크포인트를 조합하며 `BattleSave`는 독립 전투와 적 탐색에도 쓰인다. [저장 계약](../roadmap/SAVE_STATE_DESIGN.md)
