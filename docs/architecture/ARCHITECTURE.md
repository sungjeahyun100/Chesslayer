# Chesslayer 시스템 아키텍처

## 계층과 소유권

| 계층 | 책임 |
| --- | --- |
| `chessembly` | 보드와 행동 자료형, 행마 언어 파서와 실행기 |
| `chesslayer::profile` | 계정 단위 영구 인벤토리(`OwnedPieceId`), 영구 재화, 시작 포지션(`StartingPosition`), 멱등 보상 정산과 중복 거래 검증 |
| `chesslayer::battle` | 합법 행동 후보, 마나와 턴, 능력과 후속 효과, 포획 및 승패 |
| `chesslayer::game` | 단일 던전 및 연속 크로니클 원정, 현재 노드, 영입·강화·골드와 원정 인벤토리, `ExpeditionSummary` |
| `chesslayer::content` | 전역 기물, 강화 경로, 조우와 배치, 던전 정의(`DungeonRegistry`), 유물 및 공용 효과 정의 |
| `chesslayer-web` | WASM 명령·스냅샷, 도구 카탈로그, 프로필·원정 저장 및 Worker 요청 |
| `web` | 입력과 화면(메인 허브·던전 선택·원정), 연출, 브라우저 슬롯 관리 |

[전투 엔진](BATTLE_ENGINE.md) · [프론트엔드](FRONTEND-ARCHITECTURE.md) · [영구 성장](../game-design/permanent-growth.md) · [콘텐츠 가이드](../game-design/README.md)

## 명령에서 화면까지

영구 프로필(`Profile`)이 시작 포지션(`StartingPosition`)을 소유한다. `WebGame::start_dungeon_with_profile`은 `Game::new_dungeon_with_starting_position`을 호출해 `DungeonRegistry`에서 선택된 `DungeonDefinition`의 지도(`ActMap::generate_for_dungeon`), 조우, 이벤트, 보상 규칙으로 원정을 시작한다(`WebGame.start_chronicle`은 등록된 전체 기본 던전을 순서대로 잇는 크로니클을 시작한다). 원정 시작 시 `StartingPosition::materialize_roster()`가 시작 기물을 독립된 `PlayerPiece` 인스턴스로 복제하므로, 원정 중 사망·강화·영입·소모품 사용은 `Profile`에 직접 반영되지 않는다. 개발자 모드와 원정 디버거는 테스트할 던전·층·로스터를 직접 지정할 수 있다. [원정 생성](../../crates/chesslayer/src/game.rs) · [던전 레지스트리](../../crates/chesslayer/src/content/dungeons/mod.rs) · [조우 등록부](../../crates/chesslayer/src/content/encounters/mod.rs)

`Game::dispatch`는 복제본에서 상태와 명령을 검사하고 성공하면 변경을 확정한다. 공통 명령은 `Game`, 방별 명령은 해당 `NodeDefinition`에서 처리한다. `Battle`이 제공한 합법 후보를 플레이어와 AI가 공통으로 사용한다. 브라우저에서 Worker가 반환한 적의 선택도 현재 판의 합법 후보와 모노피스 전투의 활성 슬롯을 기준으로 다시 확인한다. [노드 진입과 종료](../../crates/chesslayer/src/game/nodes/mod.rs) · [AI 탐색](AI_SEARCH.md)

## 전투와 원정·영구 경계

`Battle`이 현재 보드와 로스터를 소유하며 `Profile`이나 `PermanentInventory`에 직접 접근하지 않는다. 생존한 기물은 전투 종료 때 시작 칸(`origin`)으로 돌아온다. `game/roster.rs`가 로얄 보호, 배치와 교체, 부활을 검사한다. `game/rewards.rs`가 포획 기록에서 영입 제안을 만들고 원정 재화를 처리한다. `game/growth.rs`가 진화석 사용과 변환·추출을 처리하며, 기물별 성장 경로는 `content/upgrades.rs`에서 읽는다. 원정 종료 시 `Game::expedition_summary()`는 사실 요약만 반환하고, 영구 정산은 `Profile::apply_reward_grant`가 `grant_id` 멱등 키로 별도 처리한다. [전투 시작과 종료](../../crates/chesslayer/src/game/battle_flow.rs) · [휴식과 이벤트](../game-design/EVENTS.md) · [영구 성장](../game-design/permanent-growth.md)

## 도구와 저장

원정 디버거는 동일한 `Game`에 편성, 고정 보상, 커스텀 지도와 진입 체크포인트를 설정한다. 전투 시뮬레이터는 동일한 전투 시작 경로에 단일 조우를 제공한다. 기물 테스트장은 독립 보드에서 배치·행마·능력을 조사한다. 네이티브 독립 전투 API의 행동 예산은 전투 엔진의 입력 정책으로 사용할 수 있다.

저장은 영구 프로필(`ProfileSave`, `chesslayer.profile.v1`)과 원정·시뮬레이터·디버거 세션(`GameSave`, `chesslayer.run.v2` 등)을 분리해 관리한다. 각 상태 소유자는 저장 타입과 복원 검증을 제공한다. `GameSave`가 원정·전투 상태들과 디버거 체크포인트를 조합하며 `BattleSave`는 독립 전투와 적 탐색에도 쓰인다. [저장 계약](SAVE_STATE_DESIGN.md)
