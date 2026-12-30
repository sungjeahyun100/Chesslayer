# Chesslayer 시스템 아키텍처

## 계층과 소유권

| 계층 | 책임 |
| --- | --- |
| `chessembly` | 보드와 행동 자료형, 행마 언어 파서와 실행기 |
| `chesslayer::profile` | 계정의 메타 재화, 종류별 획득 기록, 출정 준비 진형과 뽑기 횟수, 멱등 원정 정산 |
| `chesslayer::battle` | 합법 행동 후보, 마나와 턴, 능력과 후속 효과, 포획 및 승패 |
| `chesslayer::game` | 단일 던전 및 연속 크로니클 원정, 현재 노드, 영입·강화·골드와 원정 인벤토리, `ExpeditionSummary` |
| `chesslayer::content` | 전역 기물, 강화 경로, 조우와 배치, 던전 정의(`DungeonRegistry`), 유물 및 공용 효과 정의 |
| `chesslayer-web` | WASM 명령·스냅샷, 도구 카탈로그, 프로필·원정 저장 및 Worker 요청 |
| `web` | 입력과 화면(메인 허브·던전 선택·원정), 연출, 브라우저 슬롯 관리 |

[전투 엔진](BATTLE_ENGINE.md) · [프론트엔드](FRONTEND-ARCHITECTURE.md) · [영구 성장](../game-design/permanent-growth.md) · [콘텐츠 가이드](../game-design/README.md)

## 명령에서 화면까지

프로필의 `Profile::start_expedition`은 준비 진형으로 10층 원정을 생성한다. 원정이 만들어지면 준비 진형과 뽑기 횟수를 초기화한다. 원정 로스터는 독립된 `PlayerPiece`로 구성되며 `Game`이 영입·강화와 시작 진형 비용을 기록한다. 개발자 모드의 연습 원정과 원정 디버거는 메타 보상 대상에서 제외한다. [원정 생성](../../crates/chesslayer/src/game.rs) · [프로필](../../crates/chesslayer/src/profile.rs)

`Game::dispatch`는 복제본에서 상태와 명령을 검사하고 성공하면 변경을 확정한다. 공통 명령은 `Game`, 방별 명령은 해당 `NodeDefinition`에서 처리한다. `Battle`이 제공한 합법 후보를 플레이어와 AI가 공통으로 사용한다. 브라우저에서 Worker가 반환한 적의 선택도 현재 판의 합법 후보와 모노피스 전투의 활성 슬롯을 기준으로 다시 확인한다. [노드 진입과 종료](../../crates/chesslayer/src/game/nodes/mod.rs) · [AI 탐색](AI_SEARCH.md)

## 전투와 원정·영구 경계

`Battle`이 현재 보드와 로스터를 소유하며 `Profile`에 직접 접근하지 않는다. 생존한 기물은 전투 종료 때 시작 칸(`origin`)으로 돌아온다. `game/roster.rs`가 로얄 보호, 배치와 교체, 부활을 검사한다. `game/rewards.rs`가 포획 기록에서 영입 제안을 만들고 원정 재화를 처리한다. `game/growth.rs`가 진화석 사용과 변환·추출을 처리하며, 기물별 성장 경로는 `content/upgrades.rs`에서 읽는다. 원정 종료 시 `Profile::settle_expedition`이 지급액과 종류별 해금 진척도를 계산하고 원정 ID별 영수증을 저장한다. [전투 시작과 종료](../../crates/chesslayer/src/game/battle_flow.rs) · [휴식과 이벤트](../game-design/EVENTS.md) · [영구 성장](../game-design/permanent-growth.md)

## 도구와 저장

원정 디버거는 동일한 `Game`에 편성, 고정 보상, 커스텀 지도와 진입 체크포인트를 설정한다. 전투 시뮬레이터는 동일한 전투 시작 경로에 단일 조우를 제공한다. 기물 테스트장은 독립 보드에서 배치·행마·능력을 조사한다. 네이티브 독립 전투 API의 행동 예산은 전투 엔진의 입력 정책으로 사용할 수 있다.

저장은 영구 프로필(`ProfileSave`, `chesslayer.profile.v1`)과 원정·시뮬레이터·디버거 세션(`GameSave`, `chesslayer.run.v2` 등)을 분리해 관리한다. 각 상태 소유자는 저장 타입과 복원 검증을 제공한다. `GameSave`가 원정·전투 상태들과 디버거 체크포인트를 조합하며 `BattleSave`는 독립 전투와 적 탐색에도 쓰인다. [저장 계약](SAVE_STATE_DESIGN.md)
