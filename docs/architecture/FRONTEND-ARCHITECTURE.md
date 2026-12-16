# 프론트엔드 UI 구조

## 세션과 화면

`App`의 새 게임 버튼이 `useGameSession.start`에서 WASM의 `WebGame.start_run(seed, floor)`를 호출한다. WASM 인스턴스가 게임 상태를 소유한다. React는 명령을 보내고 확정 스냅샷을 표시한다. `GameScreen`은 전투, 보상, 원정 지도, 상점·보물, 이벤트와 휴식을 조합한다.

| 화면과 입력 | 책임 |
| --- | --- |
| `game/useGameInput.ts`와 `board/RunBoard.tsx` | 선택, 드래그, 승격, 능력과 소모품 대상 및 우클릭 주석 |
| `game/useGamePresentation.ts` | 확정 상태와 연출 상태의 진행, 입력 잠금과 적 이동 피드백 |
| `expedition/` | 영입, 강화, 휴식과 이벤트의 표시 및 대상 선택 |
| `Compendium.tsx` | 전역 기물·강화, 몬스터 조우와 상태이상 열람 |
| `game/useEnemyTurn.ts`와 `enemyWorker.ts` | 스냅샷 리비전에 대응하는 적 탐색 및 선택 인계 |

`resources.mana`, `moves[].mana_cost`, `can_end_turn`, `abilities`, `effect_choice`가 전투 입력을 구동한다. `reward_offers`는 아이템·영입·유물의 구체 타입을 사용한다. `rest`, `growth`, `recruit_placements`, `event`는 각 화면의 선택 후보를 제공한다. `event_action`은 방문 ID와 리비전을 제출한다. [Rust 스냅샷](../../crates/chesslayer/src/game/snapshot.rs) · [웹 타입](../../web/src/types.ts)

## 도구와 카탈로그

`compendium()`은 기물 배열을 반환한다. `encounter_catalog()`는 정규 조우의 시작 진형을, `simulator_catalog()`는 시작 로스터와 시뮬레이터 조우를 제공한다.

원정 디버거는 `expedition_debug_catalog()`의 노드·이벤트·아이템·유물 목록과 별도 기물·상태이상 조회를 사용한다. `WebGame.start_expedition_debugger`는 시드, 층, 편성, 소모품, 상태와 선택적 커스텀 지도를 받는다. `debug_dispatch`는 상태·자원 편집, 노드 진입·재시작과 테스트 승패를 처리한다. 일반 게임과 같은 `GameScreen`에서 조작한다. [도구 설정](../../web/src/expedition-debugger/configBuilder.ts) · [WASM API](../../crates/chesslayer-web/src/lib.rs)

## 저장과 조사

일반 원정과 디버거의 저장은 `runSaveAdapter.ts`, 시뮬레이터의 시작판·현재판은 `simulator/settings.ts`에서 관리한다. WASM은 버전과 슬롯 종류를 검사한다. 호환되지 않는 이전 슬롯은 메뉴에 안내하며 새 저장은 새 키에 작성한다. [저장 계약](../roadmap/SAVE_STATE_DESIGN.md)

은신 상태에서는 엔진이 공개할 위치·경로·전투 효과를 결정한다. `session_id`, `revision`, `request_id`가 일치하는 Worker 요청의 결과를 현재 명령으로 전달한다. UI 연출은 확정된 `combat_events`와 이벤트 상태를 읽으며 전투 결과를 계산하지 않는다.

## 검증

WASM 접점이나 웹을 바꾼 경우 `npm run wasm --prefix web`과 `npm run build --prefix web`을 실행한다. 플레이 흐름이 바뀌면 해당 브라우저 테스트를 실행한다. [테스트 정책](../development/TESTING.md)
