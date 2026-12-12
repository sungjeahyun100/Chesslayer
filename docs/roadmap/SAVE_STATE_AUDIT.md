# 체슬레이어 저장 의존성과 상태 소유권 조사

기준 커밋 `1add71a` · `version/v1.0.0` · 현행 저장 v32 · 읽기 v23–32

조사 단위는 **시작·복원 직후 또는 성공한 명령·디버거 조작이 끝난 시점**이다. 이 시점에도 다음 입력을 기다리는 효과와 이벤트가 있다. 아래의 ‘보존’은 같은 입력에서 같은 상태·난수 소비·결과를 이어가기 위해 확보할 정보다. ‘재구성’은 같은 규칙과 등록부에서 다시 얻을 수 있는 정보다. 정확한 화면·진단 이력에만 필요한 값은 따로 표시했다. 새 저장 포맷이나 지원 종료 정책은 정하지 않았다.

경로는 별도 표시가 없으면 [`crates/chesslayer/src/`](../../crates/chesslayer/src/) 기준이다. 웹 경로는 저장소 루트 기준이다. 줄 번호는 조사 커밋 기준이다.

| 먼저 확인할 질문 | 결론 |
| --- | --- |
| 현재 저장의 원본은 어디인가 | [`WebGame`의 `save: SavedRun`](../../crates/chesslayer-web/src/lib.rs#L117)에 시작 조건과 성공 이력을 누적한다. 실행 중인 `Game`은 별도 필드다. |
| 전체 기록이 필요한 곳은 어디인가 | [세션·Worker·디버거·시뮬레이터·강화 UI](#history)가 서로 다르게 사용한다. Worker는 같은 문자열을 복원과 응답 유효성 검사에 모두 쓴다. 강화 UI는 저장 쓰기 전에 JSON 내부를 직접 읽는다. |
| 현재 스냅샷으로 이어갈 수 있는가 | [원정](#game)과 [전투](#battle)에 비공개 상태가 있다. 손패 외 더미 순서, 은신 위치, 실행 대기 데이터, RNG 내부값, 예고의 보스 슬롯 구분 등이 조회 결과에서 사라진다. |
| 직렬화의 주요 예외는 무엇인가 | [(a) 두 선택 큐와 정적 능력 참조, 원정판을 보관하는 결투, 디버거 체크포인트](#continuations), [(b) AI의 전투 외 컨텍스트](#worker), [(c) 현행 기능과 공유되는 호환 코드](#shared)다. |
| 난수와 계정 데이터의 소유자는 누구인가 | [난수](#rng)는 원정·전투에 독립된 내부 상태가 있고 기습에 예약본이 있다. [브라우저](#storage)는 같은 출처의 `localStorage`에서 원정과 진행도·최고 기록을 별도 키로 관리한다. |

<a id="history"></a>

## 1. 저장과 복원 호출 경로

### WASM 경계

[`crates/chesslayer-web/src/lib.rs`](../../crates/chesslayer-web/src/lib.rs#L8)의 `#[wasm_bindgen]` 선언이 원본이다. `web/src/wasm/chesslayer_web.js`, `chesslayer_web.d.ts`, `chesslayer_web_bg.wasm.d.ts`는 로컬 생성물이다. TypeScript는 `../wasm/chesslayer_web` 등에서 `WebGame`을 가져온다. 저장·스냅샷·추천은 각각 별도 JSON 문자열이다.

| 경로와 심볼 | 처리와 계약 |
| --- | --- |
| `lib.rs:8–85` · `SavedRun`, `EnemyIntentHistory` | `version`, `character`, `game_mode`, `mode_revision`, `seed`, 시작 `floor: u8`, `mode: RunMode`, `campaign_route`, 시작 `progress`, `commands: Vec<Command>`, [13개 구간](#prefixes), `enemy_intent_history`, `simulator`, `expedition_debugger`, `debug_ops`. `deny_unknown_fields`가 적용된다. `commands`는 디버거도 빈 배열로 필요하다. |
| [`WebGame::new/start_run/start_run_with_mode/start_game_mode`](../../crates/chesslayer-web/src/lib.rs#L123) | `Game::new_run_with_mode`와 시작 조건 사본 생성. `game_mode`는 부대, `mode`는 campaign/endless다. 정규 신규 경로는 `Automatic { encounter_count }`. `progress`와 `floor`는 시작 당시 값으로 유지된다. |
| `lib.rs:205,247` · `start_simulator`, `start_expedition_debugger` | 각각 별도 설정과 기본 진행도. 시뮬레이터는 봉투에 `floor=1`, 경로 없음. 실제 층은 조우 정의로 정한다. 디버거는 설정과 경로를 담고 개발자 모드를 켠다. |
| [`WebGame::dispatch`](../../crates/chesslayer-web/src/lib.rs#L344) → [`Game::dispatch_for_history`](../../crates/chesslayer/src/game/enemy_turn.rs#L133) → [`Game::dispatch`](../../crates/chesslayer/src/game.rs#L791) | JSON 해석 후 새 이벤트 입력의 `instance_id`, `DeveloperSetUpgrade` 권한 확인. 자동 `EnemyStep` 등은 실제 추천·선택으로 기록한다. `Game` 복사본에 적용·확정 후 일반/시뮬레이터는 `commands`, 디버거는 `DebugOp::Command`를 추가한다. 실패는 기록하지 않는다. 거부 때 직전 연출 묶음이 지워질 수 있다. |
| `lib.rs:87–108,289–325` · `DebugOp::apply`, `debug_apply` | `Jump`, `EnterNode`, `FinishBattle`, `EndRun`, `Custom { operation: ExpeditionDebugOp }`와 일반 명령을 한 순서로 기록한다. [`ExpeditionDebugOp`](../../crates/chesslayer/src/game/debugger.rs#L79)는 `EditRoster/SetStatus/SetResources/RestartNode/EnterNode/FinishBattle`을 처리한다. `debug_inspect`, `debug_enemy_search`, `inspect_enemy`, `recommend_enemy_battle`, `snapshot`은 조회다. |
| `lib.rs:363–401` · `set_developer_mode`, `save`, `can_resume`, `resume_problem`, `restore` | `save()`는 `serde_json::to_string(&self.save)`. `developer_mode`는 별도 런타임 값이다. 일반 슬롯 사전 확인은 헤더·형식과 전용 설정 유무까지 검사한다. 명령 유효성까지 보증하지 않는다. `restore`는 복구한 `Game`과 정규화한 봉투를 함께 두고 디버거 여부로 개발자 모드를 초기화한다. |

[`saved_run_mode`와 `restore_saved_run`](../../crates/chesslayer-web/src/lib.rs#L403)의 실행 순서는 다음과 같다.

1. JSON 헤더에서 폐기된 `floor_one_beta`를 먼저 거부한다. 버전 범위, 등록 부대와 설정의 `squad` 또는 `character`를 확인한다. v23–31은 복수귀만 허용하고 `game_mode`가 없으면 시작 설정에서 얻는다. `mode` 누락 시 `Campaign`이 기본이다. v32는 명시한 부대와 `character`도 일치해야 한다. 복수귀의 `save_revision`은 없음, 영웅은 3이며 1·2의 이행을 허용한다. 리비전 없는 영웅 초안은 거부한다.
2. `SavedRun` 전체를 역직렬화한다. 캠페인 경로가 무한 원정·시뮬레이터에 있는 경우를 거부하고, 누락된 구간을 채운 뒤 길이·부대·예고 구간을 검증한다. 버전·부대·영웅 리비전·예고 이력을 정규화한다. 경로 누락 시 복원에 `CampaignRoute::Legacy`를 사용한다. `simulator`의 실제 경로는 별도 생성자가 정한다.
3. [`Game::new_expedition_debugger_with_route`](../../crates/chesslayer/src/game/debugger.rs#L151) → [`Game::new_simulator`](../../crates/chesslayer/src/game.rs#L538) → [`Game::new_run_with_route`](../../crates/chesslayer/src/game.rs#L592) 우선순위로 하나를 호출한다. 일반 슬롯의 `resume_problem`과 직접 호출하는 `restore`의 검증 범위는 다르다. 후자는 디버거의 비어 있지 않은 `commands`를 거부하나 두 전용 설정의 동시 존재나 일반 봉투의 잉여 `debug_ops`를 대칭적으로 거부하는 검사는 없다.
4. 초기 아비터·공간·확장·적 예고 설정 후, 디버거는 `debug_ops`를 돌며 `EnemyStep`과 빈 `EnemyStepSelected`, 그리고 예고 도입 전 구간을 지난 위치의 명시적 적 선택 3종만 `replay_command`로 보내고 나머지는 `op.apply`로 실행한다. 일반/시뮬레이터는 `commands`를 순회하며 `replay_legacy_command` 또는 `replay_command`를 호출한다. 각 단계의 인덱스가 호환 구간 전환 기준이다. 복원 중에는 WASM의 새 입력 검사와 기록 추가를 다시 거치지 않는다.
5. 경계와 마지막 단계에서 폐기 카드 정리, 효과·로스터·예고 이행을 끝낸다. 구간 길이는 다음 재저장을 위해 봉투에 남는다. `restore` 자체는 브라우저에 쓰지 않는다. 일반 세션의 `install`과 디버거의 `installGame`이 성공한 복원 결과를 즉시 다시 저장한다.

- [`game.rs::Command`](../../crates/chesslayer/src/game.rs#L121)의 `Mode { game_mode, command }` 은 모드 전용 입력 JSON을 이력에 보관한다. [`modes/avenger/mod.rs::dispatch`](../../crates/chesslayer/src/modes/avenger/mod.rs#L193)는 카드 명령으로 변환하고 [`modes/hero/mod.rs::dispatch`](../../crates/chesslayer/src/modes/hero/mod.rs#L138)는 이벤트·진화·보상 영입·휴식 명령을 처리한다. 해당 모드 명령 스키마도 과거 기록의 의존성이다.

### 전체 명령 기록 소비처

| 소비처와 경로 | 실제 의존성 |
| --- | --- |
| [`web/src/game/useGameSession.ts:48–100`](../../web/src/game/useGameSession.ts#L48) · `send/install/start/resume` | 시작·재개와 매 성공 명령 뒤 `persist(game.save(), snapshot, developerRun)`. 재개는 `readSavedRun` → `WebGame.restore` → `install`. 일반 화면의 연출은 명령 직전·직후 스냅샷을 쓴다. |
| [`web/src/game/useEnemyTurn.ts`](../../web/src/game/useEnemyTurn.ts#L5), [`web/src/enemyWorker.ts`](../../web/src/enemyWorker.ts#L4) | 세 화면이 공용으로 매 적 행동마다 저장 문자열 전체를 보내고 복원한다. 응답 폐기 조건에도 같은 문자열이 필요하다. [직접 읽는 상태](#worker)는 더 적다. |
| [`web/src/expedition-debugger/ExpeditionDebugger.tsx:192–317`](../../web/src/expedition-debugger/ExpeditionDebugger.tsx#L192) · `installGame/send/debugDispatch/resumeSavedRun` | 일반·커스텀 조작 후 `saveActiveRun(game.save())`, 재개 시 `WebGame.restore`. React는 `debug_ops`를 직접 파싱하지 않는다. 현재 화면에서 임의 시점의 이력 잘라내기, 전이 전후 저장 JSON 내보내기·비교, `debug_enemy_search` 호출은 찾지 못했다. [기존 제안서](SAVE_AND_REPLAY_DESIGN.md)의 설명과 차이가 있다. 노드 재시작은 [별도 사본](#continuations)을 사용한다. |
| [`web/src/game/useRunStorage.ts:64–94`](../../web/src/game/useRunStorage.ts#L64) · `persist` | `JSON.parse(saved).commands.filter(...)`의 유일한 제품 UI 직접 소비처다. 휴식은 `rest_upgrade`만, 보상은 `rest_upgrade`와 `claim_upgrade`를 발생 순으로 수집한다. 파싱과 필터는 슬롯 쓰기 `try` 바깥이다. 키가 빠지면 이미 엔진이 명령을 확정한 뒤 슬롯 쓰기 전에 예외가 난다. |
| [`web/src/app/App.tsx:48`](../../web/src/app/App.tsx#L48) → [`screens/GameScreen.tsx:171`](../../web/src/screens/GameScreen.tsx#L171) → [`screens/RestScreen.tsx:20`](../../web/src/screens/RestScreen.tsx#L20) → [`RestPanel.tsx:49,86`](../../web/src/RestPanel.tsx#L49) → [`UpgradeTree.tsx:196–206`](../../web/src/UpgradeTree.tsx#L196) | `rewardUpgradeOpen`으로 이력을 선택하고 기물 ID별 `target` 순서를 `acquired`로 넘긴다. 합류 간선은 직전 목표도 읽는다. 승격, 전투 임시 강화, 개발자 교체, 영웅 전용 명령 등은 이 집계에 들어가지 않는다. 동등 표시에는 **강화 출처·기물 ID·목표·순서**가 필요하다. 로스터의 최종 종류나 일반 강화 경로만으로 같은 표시를 보장할 수 없다. |
| [`web/src/ExpeditionStatus.tsx:37–50`](../../web/src/ExpeditionStatus.tsx#L37), [`web/src/upgradeTree.ts:207–260`](../../web/src/upgradeTree.ts#L207) | 개발자 상태창과 `UpgradeTreeCanvas`의 `resolvePieceLineage/classifyUpgradeTree`는 `piece.upgrades`·정의 경로를 활용한다. 위 휴식·보상 UI와 구분된다. 디버거·시뮬레이터의 `GameScreen`은 두 이력에 빈 배열을 넘긴다. |
| [`web/src/simulator/SimulatorApp.tsx:84,136–162,224–237`](../../web/src/simulator/SimulatorApp.tsx#L136), [`game.rs:265,538`](../../crates/chesslayer/src/game.rs#L538) | `SimulatorConfig { squad, encounter, seed, deck, relics, upgrades }`로 한 노드 전투를 생성한다. `WebGame`은 명령을 쌓고 Worker가 이를 복원한다. 재시작은 메모리의 `config.current`로 새로 시작한다. 브라우저에는 설정만 남고 전투 재개 슬롯은 없다. `check_finish`가 최종 보드를 유지한다. |
| [`crates/chesslayer-web/src/lib.rs:821`](../../crates/chesslayer-web/src/lib.rs#L821), [`sandbox.rs:133`](../../crates/chesslayer/src/sandbox.rs#L133) | 기물 테스트장 `WebSandbox/Sandbox`는 전투·카드·난수를 별도로 가진다. `SavedRun`과 Worker의 원정 재생 경로를 사용하지 않는다. |

<a id="storage"></a>

## 2. 브라우저 저장소의 물리적 분리

**키 단위로 분리된다.** 같은 출처의 같은 `localStorage`를 공유하며 별도 데이터베이스나 계정별 저장 영역은 없다. 시작 당시의 계정 정보와 비교용 기록은 원정에도 일부 포함된다.

| 키 | 값과 소유 코드 |
| --- | --- |
| `chesslayer.progress.v1` | [`web/src/progress.ts`](../../web/src/progress.ts#L3) · `readProgress/mergeProgress`. `highest_floor`, `unlocked_squads`, `final_unlocked`, `final_defeated`. 현재 병합은 층을 1–4로 제한하고 부대 배열은 `["avenger"]`로 고정하며 두 플래그는 OR한다. 엔진의 부대 등록 목록과 구별한다. |
| `chesslayer.endless.best.v1` | [`web/src/endless.ts`](../../web/src/endless.ts#L1) · `readEndlessBest/mergeEndlessRecord/updateEndlessBest`. 도달 단계, 완료 수, 층, 시드·부대·시점·보스·덱·유물 등 최고 기록. |
| `chesslayer.run.v1` + `chesslayer.run.developer.v1` | [`web/src/game/useRunStorage.ts`](../../web/src/game/useRunStorage.ts#L8) · 일반 저장 문자열과 이 원정을 개발자 모드에서 시작했는지 나타내는 별도 문자열. |
| `chesslayer.endless.run.v1` | `{ run: 저장 문자열, developerRun, previousBest }`. `beginEndlessRun`의 시작 시점 비교 기준을 유지한다. 최고 기록의 최신 원본은 별도 키에 있다. |
| `chesslayer.developer_mode.v1` | 현재 개발자 모드 설정. 각 슬롯의 `developerRun`과 별개다. `install`이 WASM에 현재 설정을 적용한다. |
| `chesslayer.expedition-debugger.run.v1`, `chesslayer.expedition-debugger.draft.v2`, `chesslayer.expedition-debugger.presets.v1` | [`web/src/expedition-debugger/presets.ts`](../../web/src/expedition-debugger/presets.ts#L3) · 활성 디버거 저장, 편집 초안, 프리셋. 디버거 재개 예외 경로는 `clearSavedRun()`으로 활성 키를 삭제한다. |
| `chesslayer.simulator.settings.v1` | [`web/src/simulator/settings.ts`](../../web/src/simulator/settings.ts#L3) · 부대, 조우, 덱, 유물, 강화 설정만 복원한다. 새 전투 시드는 제외된다. |

- `useGameSession.start`는 시작 진행도를 전달하고 `SavedRun.progress`에 복제한다. 현재 `Game.progress`는 별도로 변한다. [`Game::unlock_boss`](../../crates/chesslayer/src/game/progression.rs#L220)는 정규 최종전 승리 시 `final_defeated`를 설정한다. 계정 진행도는 비개발자 정규 원정의 스냅샷과 기존 값을 병합해 쓴다.
- 최고 기록 갱신은 비개발자 무한 원정에서 현재 노드가 있거나 완료 단계가 있을 때만 시도한다. 디버거·시뮬레이터는 이 `persist`를 호출하지 않는다. 일반 슬롯의 헤더 비호환·복원 실패 시 자동 삭제 경로는 없다. 여러 키 쓰기는 한 트랜잭션으로 묶여 있지 않다.

<a id="game"></a>

## 3. 원정의 상태 소유권

### `Game` 본체

[`game.rs:297–355`](../../crates/chesslayer/src/game.rs#L297)에서 `Game`은 `Clone`을 구현한다. 전체 명령 벡터를 갖지 않는다. 실제 현재 상태를 보유하고 `WebGame`이 기록을 별도로 보유한다.

| 분류 | 필드 | 복원 기준과 근거 |
| --- | --- | --- |
| 보존 | `simulator`, `expedition_debugger`, `mode`, `campaign_route`, `seed`, `floor`, `final_battle`, `phase` | 세션 종류, 원정 형식, 경로와 카탈로그 길이, 원정 시드, 현재 층 `u32`, 최종전 여부, `RunPhase`. 시작 층 0은 최종전 요청이다. 현재 층 숫자만으로 최종전을 구별할 수 없다. |
| 재연결 | `definition: &'static ModeDefinition` | [`modes/mod.rs:29,249`](../../crates/chesslayer/src/modes/mod.rs#L29) · `mode_id()`와 규칙 리비전으로 `modes::definition` 선택. 제품 등록은 `avenger`, `hero`다. |
| 보존 | `map`, `current_node`, `path`, `completed`, `last_cleared_node`, `last_counted_node`, `cleared_stages`, `bosses_defeated` | [`map.rs:35,84`](../../crates/chesslayer/src/map.rs#L35) · `ActMap { rows, nodes }`, 각 `MapNode { id, row, lane, kind, encounter, relic, next }`의 내용과 순서. `record_node_clear`는 승리 직후 중복 계수를 방지하고 `select_node`는 마지막 보상 재방문을 허용한다. 기습·강제 노드가 지도 내용을 수정한다. 층 직접 시작과 층 전환의 지도 시드도 다르다. |
| 보존 | `progress`, `mode_state`, `next_recruit_id`, `inventory` | `Progress` 현재값, 모드의 원본 `Option<serde_json::Value>`, [`game/roster.rs`](../../crates/chesslayer/src/game/roster.rs#L4)의 다음 영입 ID, [`game/inventory.rs`](../../crates/chesslayer/src/game/inventory.rs#L5)의 `quantities`. 제거된 개체 때문에 현재 최대 ID만으로 복구하지 않는다. 아이템 ID는 모드 정의로 검증·재연결한다. 현행 두 모드의 `starting_mode_state`는 `None`이고 영웅 화면은 `snapshot_view`로 계산한다. |
| 보존 | `relics`, `carried_health`, `carried_attack`, `ppongtta_piece`, `gold`, `ammo`, `reinforcement_used`, `hunger_protection_used` | 시작 유물을 포함한 획득 순서가 `latest_formation`에 쓰인다. 기물별 이월 체력 쌍·공격력, 대상 지정, 자원, 보상 단계 1회성 플래그다. `ammo: Option<u32>`의 없음과 0을 구분한다. `ppongtta_choice_pending()`은 유물·대상·단계·생존자에서 계산한다. |
| 보존·하위 소유 | `battle`, `card_state`, `nodes`, `debug`, `rng` | 전투 중이 아닐 때도 전투 객체가 로스터를 소유한다. 하위 상태와 별도 RNG는 아래 참조. |
| 보존 또는 검증된 재계산 | `endless_scaling`, `round`, `enemy_policy`, `enemy_intent_policy`, `enemy_intents`, `enemy_intent_step`, `enemy_ability_rounds` | [`content/endless.rs:37`](../../crates/chesslayer/src/content/endless.rs#L37) · `Scaling { stage, extra_pieces, health, attack, modifiers, special }`. 적용된 배치와 능력치는 이미 전투에 있다. 단계·수정자 또는 생성 입력과 규칙 버전을 보존한다. `special`은 문자열이지만 `Scaling::deploy/apply`도 읽으므로 효과를 재현할 때 의미를 보존해야 한다. 적 계획은 [6절](#worker) 참조. |
| 표시·진단 | `log`, `debug_log`, `debug_events` | `Game::log`는 최근 60개를 유지한다. 디버거 추적은 누적되며 `debug_event`의 순번은 길이에 의존한다. 동일한 기록 화면과 진단 출력을 유지하려면 별도 보존한다. |
| 구형 재생·전환 | `legacy_enemy_intent`, `replay_search_intents`, `boss_plans`, `boss_sequence_step`, `replaying_command`, `legacy_content`, `legacy_expansion_content`, `legacy_hero_economy`, `legacy_hero_events`, `legacy_boss_turn`, `legacy_boss_choice` | [7절](#prefixes)의 이행용 상태다. 특히 마지막 선택이 남은 `legacy_boss_choice`와 `boss_sequence_step`, 이행 전 디버거 진입 사본을 일괄 초기화할 수 없다. |

### 카드와 노드

| 소유 타입 | 보존할 상태 | 재구성할 수 있는 부분 |
| --- | --- | --- |
| [`game.rs:275` · `CardRunState`](../../crates/chesslayer/src/game.rs#L275), [`cards.rs:9–28` · `CardCombat`](../../crates/chesslayer/src/cards.rs#L9) | 카드 시스템 존재 여부, 영구 `deck`, `next_card_id`, `cards_burned`, 전투 `combat`의 `draw/hand/discard/exhausted` **실제 순서**, 각 `Card { id, kind }`, `cost_overrides`, `draw_locked`, `turn_rule`. 드로우는 벡터 끝에서 뽑는다. | `CardKind::definition`, 비용·대상·사용 가능 여부. 동일 정책이면 `CardTurnRule`도 연결 가능하다. 카드를 쓰는 전투에서 마나는 `Battle`에 있다. |
| [`game/nodes/mod.rs:20` · `NodeStates`](../../crates/chesslayer/src/game/nodes/mod.rs#L20) | `event`, `duel`, `shop`, `reward`, `hero_rest`의 동시 상태. 보물은 `map.nodes[id].relic`에 있다. | `NodeState<'_>`는 빌린 조회 값이다. `NodeDefinitions::for_phase/for_kind/combat_stage`로 처리기를 찾는다. `NodeTransition/NodeExit`는 호출 도중 사용한다. |
| [`game/rewards.rs:6–53` · `RewardState`](../../crates/chesslayer/src/game/rewards.rs#L6) | `node`, 순서 있는 `offers`, `upgrades_claimed`, `next_id: u64`. `RewardOffer { id, reward, claimed }`, `Reward::Card/Relic/Custom`의 종류와 데이터. `clear` 후에도 다음 ID는 증가한다. 지도에서 다시 열 수 있어 화면을 닫아도 필요하다. | `can_claim`, `reward_continuation`, 기존 인덱스 뷰, `CustomReward.name/description/image`. [`modes/hero/rewards.rs`](../../crates/chesslayer/src/modes/hero/rewards.rs#L12)의 `hero_growth_item`, `hero_recruit`와 디버거의 `item`은 각각 `CustomReward.data`에 `item_id/quantity`, `piece_kind`, `item/quantity`를 사용한다. 이미 추첨한 후보는 다시 생성하지 않는다. |
| [`game/shop.rs:7–55` · `ShopState`](../../crates/chesslayer/src/game/shop.rs#L7) | 상품 순서와 `ShopOffer { product, price }`, `ShopProduct::Piece/Card/Item/Relic/Upgrade`의 ID·종류·수량·대상, 구매 인덱스 `bought`, `rerolls: Option<u32>`. 디버거 고정 상품의 `None`과 일반 상점의 `Some(0)`은 다르다. | 구매 가능 여부, 상품 문구, 소각 환급·재추첨 비용 등. 영웅 이벤트 상점도 [`ShopNode::on_enter`](../../crates/chesslayer/src/game/nodes/shop.rs#L10)를 호출한다. |
| [`modes/hero/rest.rs:11` · `HeroRestState`](../../crates/chesslayer/src/modes/hero/rest.rs#L11) | `recruit_offers`, `recruit_done`, `recruit_skipped`, `recruited_kind`. | 배치 후보, 부활·강화 가능 여부와 가격. 진화석 수량은 인벤토리 소유다. |
| [`game/nodes/event.rs:4` · `EventState`](../../crates/chesslayer/src/game/nodes/event.rs#L4) | `active`, `last`, `ambushed`, `ambush_combat`, `next_battle_penalty`, 방문 카운터 `instance_id`, `ambush_rng_after_draw`. 현재 이벤트가 없어도 다음 추첨·전투에 쓰이는 값이 있다. | `EventState::view`에서 현재 조건에 맞춰 갱신하는 후보·비활성 표시만 재계산한다. [대기 중인 방문](#continuations)은 별도 상태다. |
| [`game/debugger.rs:16` · `DebugState`](../../crates/chesslayer/src/game/debugger.rs#L16) | `map: Option<Arc<CustomActMap>>`, `node_override: Option<(usize, Option<NodeSpec>)>`, `checkpoint`, `custom_roster`, `opening_statuses`. 실제 생성 지도 외에 원래 명세와 다음 전투용 상태가 필요하다. | [`game/nodes/spec.rs`](../../crates/chesslayer/src/game/nodes/spec.rs#L5) · 사용자 지도와 보스 정책, 노드별 `BattleSpec`의 고정 보상·조우·`rules_floor/arbiter`, 고정 상점·이벤트·보물 등은 데이터다. 이를 처리하는 등록부와 카탈로그는 재연결한다. |

[`game/debugger.rs:95–143` · `ExpeditionDebugConfig`](../../crates/chesslayer/src/game/debugger.rs#L95)는 초기 주입값을 담는다. `squad/seed/floor`, `map`, `roster/upgrades/dead/statuses`, `deck/cards_burned/relics/gold/ammo/inventory`, `carried_health/carried_attack/ppongtta_piece`, `cleared_stages/bosses_defeated`, `reinforcement_used/hunger_protection_used`, `next_battle_penalty/ambushed/last_event`, `mode_state`다. 복원 후의 동적 값은 위 각 소유자에 분산된다. 특히 `dead`는 로스터의 위치, `last_event`는 `EventState.last`로 바뀐다.

<a id="battle"></a>

## 4. 전투와 하위 상태

### `Battle` 본체

[`battle.rs:250–314`](../../crates/chesslayer/src/battle.rs#L250)에서 `Battle`은 보드와 원정 로스터를 함께 갖는다. [`Game::check_finish`](../../crates/chesslayer/src/game/nodes/combat.rs#L309)는 결투 복귀, 시뮬레이터 종료, 일반 전투 정리를 다르게 처리한다. 일반 전투는 이월 수치를 수집하고 `reset_after_battle`로 로스터를 정리하며 카드 전투 더미를 비운 뒤 승리 보상을 생성한다.

| 분류 | 필드 | 복원 기준 |
| --- | --- | --- |
| 보존 | `board`, `players`, `moved_ids` | [`chessembly/src/board.rs:22,49`](../../crates/chessembly/src/board.rs#L49) · `Board.cells`의 칸별 `Piece { kind, owner, id }`와 비어 있는 칸, 좌표 대응, 외곽 칸까지 유지한다. `PlayerPiece { id, kind, origin, position, moved, upgrades, persistent }`의 순서, 영구 종류·집·사망(`None`)·강화 키·지속 키는 별개다. 보드에는 임시 승격·소환·적·시체가 있으며 사망 로스터는 보이지 않는다. |
| 보존 | `combat_stats`, `active_layers`, `temporary_upgrades`, `wards`, `kind_passives`, `gambler_dice`, `absorbed`, `limiter` | 기물별 능력치, 기본과 다른 `(PieceType, LayerId)`, 전투 한정 강화 전 종류, 가호, 적용된 `KindPassive { agility, ward }`, 이미 굴린 값, 흡수한 종류 집합, `LimiterState { owner, moves_left }`. 보너스를 다시 지급하면 안 된다. |
| 보존 | `mana`, `movement_god_this_turn`, `limited_cards_played_this_turn`, `ppongtta_piece`, `en_passant` | 마나 잔량, 턴 한정 상태·사용 카드 종류, 이번 전투의 지정 대상, 앙파상 대상 ID·칸. 원정의 같은 이름 필드와 수명이 다르다. |
| 보존 | `turn`, `phase`, `result`, `enemy_racing_goal`, `royal_id`, `additional_royal_ids`, `king_id`, `capture_duel`, `arbiter`, `self_defense_target` | 현재 진영, 전투 단계, [`lib.rs:18` · `GameResult/ResultReason`](../../crates/chesslayer/src/lib.rs#L18), 실제 승리 조건·추첨된 대상·복수 로얄. 원정 단계와 전투 단계는 독립이다. |
| 보존 | `actions_left`, `actions_per_turn`, `normal_actions_used`, `limiter_turn`, `forced_turn_end`, `initiative_turns_left`, `enemy_initiative_turns_left` | 이번 턴 잔여량·소모·강제 종료와 양측 선공 잔여 턴. 대기 선택이 끝나야 턴이 넘어갈 수 있다. |
| 보존 | `boss`, `boss_id`, `capture_records`, `timed_effects`, `mechanics` | [`battle/specials/boss.rs:4` · `BossState`](../../crates/chesslayer/src/battle/specials/boss.rs#L4)의 `hp/max_health/ammo/hook/movement_used/special_used`. [`battle/capture.rs:57` · `CaptureRecord`](../../crates/chesslayer/src/battle/capture.rs#L57)의 `victim_id/victim_kind/victim_layer/victim_owner/captor_id/captor_owner/cause`를 확정 순서대로 유지한다. 전투판 정리 뒤에도 영웅 영입 후보와 조회에 쓰인다. |
| 재구성·일부 보존 | `piece_catalog`, `upgrade_tree`, `programs`, `initial_double_step`, `rules`, `sandbox` | 모드에서 전역 기물 정의·영구/전투 전용 강화 연결과 행마 프로그램을 재구성한다. `BattleRules.player_movement/ability_mana_cost`의 함수는 다시 연결하고 실제 행마 정책·마나 정책은 보존하거나 동일 입력으로 복원한다. `sandbox`는 세션 종류에서 결정되며 원정·시뮬레이터는 테스트장이 아니다. |
| 호출 중 임시 | `capture_origin`, `copied_piece_kind`, `record_action_events` | `with_capture_origin`과 [`battle/specials/boss.rs:262`](../../crates/chesslayer/src/battle/specials/boss.rs#L262)의 복제 실행은 이전 값을 복구한다. `GeneratedBattleAction::project`는 탐색 사본에서 연출 기록을 끈다. 일반 명령 경계는 각각 없음·없음·기록 켬이 기준이다. |
| 표시·진단 | `events`, `combat_events` | `Game::events`가 문자열을 로그로 옮긴다. `CombatEvent`는 확정 연출 묶음이며 다음 명령에서 보통 비운다. 동일한 직후 화면·아직 옮기지 않은 로그를 원하면 보존 범위를 정해야 한다. `capture_records`와 수명이 다르다. |
| 구형 재생 | `legacy_subspace`, `legacy_card_balance`, `legacy_cell_effects`, `legacy_gun_barrage`, `legacy_enemy_only_arbiter`, `legacy_divinity`, `legacy_summons` | 구간 처리가 끝난 일반 상태에서는 해제된다. 이행 결과로 바뀐 보드·사용 한도·로스터·지속 효과는 남는다. |

- [`battle/combat_state.rs:15` · `CombatStats`](../../crates/chesslayer/src/battle/combat_state.rs#L15)는 `health`, `max_health`, `attack`, `move_rights`, `disarmed`, `name`, `score_bonus`, `score_multiplier`, `temporary_health`, `temporary_attack`, `dies_next_turn`을 포함한다. 등록된 기물명과 인스턴스의 변경된 이름은 구분한다.
- [`Battle::sync_players`](../../crates/chesslayer/src/battle/effects.rs#L385), [`outcome/finish_persistent_statuses`](../../crates/chesslayer/src/battle/mechanics/statuses.rs#L313), [`replace_roster_at_rest`](../../crates/chesslayer/src/battle.rs#L1129)가 각기 위치·이월 값·휴식판을 다룬다. `persistent`에는 `content/statuses.rs`의 저장 키 외에 로얄 지정이나 `hunger_worsened` 같은 키도 있다. `finish_boss`는 층 수명 상태를 정리한다. 일반 전투 중 `outcome()` 하나로 현재 보드와 원본 로스터를 모두 대체할 수 없다.
- `Board.width/height`는 현행 시작 시 8×8, `playable`은 기본 마스크, `piece_names/color_names/color_directions`는 `Battle::build`의 등록 정보다. `extra_cells`의 좌표 순서는 [`battle/timed_effects.rs:26` · `SUBSPACE_CELLS`](../../crates/chesslayer/src/battle/timed_effects.rs#L26)에서 다시 얻을 수 있다. 확장 여부와 64–99번 칸 점유 상태는 필요하다.

### `Mechanics`와 진행 중 효과

[`battle/mechanics.rs:56–128`](../../crates/chesslayer/src/battle/mechanics.rs#L56)의 필드다. 현재 화면에서 숨긴 값, 한 번 쓴 권리, 다음 턴에 반영할 값도 아래에 포함했다.

| 분류 | 필드와 내용 |
| --- | --- |
| 보존 | `statuses: HashMap<PieceId, PieceStatus>`의 `hatch_turns_remaining`, `ingredient`, `blessing`, `hunger`, `madness`, `guilt`, `incapacitated`, `incapacitated_fresh`, `pest`, `spirit_bomb`, `excited`, `corpse_bags`, `agility`, `weakness`, `dining`, `death_threshold`, `explosive`, `arbiter`. 표시용 스택으로 신선도·만료 조건을 모두 알 수 없다. |
| 보존 | `rng`, `relics`, `used`, `turn_used`, `corpse_eaten`, `bell_targets`, `finished`, `initial_allies`, `last_stand`, `killed_this_turn`, `endless`, `player_artillery`, `enemy_actions`, `rounds`. `AbilityUse::Piece/Active/Relic`는 소유자와 능력 ID 쌍이다. `finished`는 지속 상태 결산의 중복을 방지한다. 전투의 `rounds`와 원정의 `round`는 별도 필드다. |
| 보존·경계 확인 | `pending_agility`, `pending_draw`, `pending_mana`, `pending_ammo`, `ammo`. [`take_resource_effects`](../../crates/chesslayer/src/battle/mechanics.rs#L378)와 [`Game::resource_effects`](../../crates/chesslayer/src/game.rs#L683)가 정산하며 시간정지는 드로우를 제한한다. 미정산분을 다시 소비하거나 누락하지 않도록 한다. `pending_agility`는 다음 진영 턴까지 남을 수 있다. |
| 보존 | `temporary_pieces`, `mobilization_left`, `revenge_ready`, `relief_ready`, `human_wave_left`, `wave_movers`, `last_defense_ready`, `reckless`, `aimed`, `propellant`, `fire_data_sharing`, `shared_target`, `entrenched_pending`, `entrenched_ready`, `suppressed`, `shot_counts`, `shot_hits_this_turn`, `regular_losses`, `turn_moved`. `turn_moved`는 이번 턴의 이동 기록으로 유물·상태 처리에 쓰인다. 이미 사라진 임시 기물 ID가 같은 전투에서 재사용되지 않게 하는 집합도 포함한다. |
| 보존 | `choices`, `time_stop_choices` 두 큐. [아래 (a)](#continuations) 참조. |
| 보존 | `cell_effects: BTreeMap<usize, Vec<CellEffectInstance>>`와 `next_cell_effect_sequence`. [`battle/cell_effects.rs:27`](../../crates/chesslayer/src/battle/cell_effects.rs#L27)의 효과 ID, `source { owner, piece_id }`, `expires_at_round`, 적용 순서. `sequence`는 `#[serde(skip)]`인 실행 중 식별자다. 원본과 다음 번호를 함께 보존하거나, 진행 중 호출이 없는 경계에서 순서와 유일성을 유지해 함께 재부여할 수 있다. |
| 호출·탐색 전용 | `reacting`은 재진입 방지용으로 호출 전후 삽입·삭제된다. `search_shot_outcome`, `search_boss_shots`, `search_boss_shot_chance`, `search_random_index`, `search_random_arity`는 탐색 복제본의 결과 지정·분기 조사용이다. |

[`battle/timed_effects.rs:57–80` · `TimedEffects`](../../crates/chesslayer/src/battle/timed_effects.rs#L57)는 `subspace`의 `view { actor_id, remaining }`과 **`owner`, `casting_turn`**, `time_stop { actor_id, remaining }`, 해제 후 제약인 `world_requires_normal_turn`까지 필요하다. 첫 두 효과의 공개 잔여 턴만으로 종료 시점을 결정할 수 없다.

<a id="continuations"></a>

## 5. (a) 직렬화가 까다로운 실행 문맥과 대기 상태

### 다음 명령까지 살아 있는 데이터

1. **두 개의 선택 큐.** [`battle/mechanics.rs:20–53`](../../crates/chesslayer/src/battle/mechanics.rs#L20)의 `PendingChoice { view, effect }`는 `VecDeque` 두 곳에 저장된다. [`battle/mechanics/choices.rs:23–69,105–239`](../../crates/chesslayer/src/battle/mechanics/choices.rs#L23)의 `pending_choice()`는 일반 큐 맨 앞의 `EffectChoice { name, targets, can_finish }` 사본만 공개한다. `enqueue`는 시간정지 중 `time_stop_choices`에 넣는다. 해제 뒤 `restore_choices_after_time_stop`이 일부 대상을 다시 구하고 종료 가능하게 만든다. 두 큐의 구분·순서·후속 효과를 보존해야 한다. `0`은 완료 가능할 때 종료, 일부 선택의 `10000 + 칸 번호`는 칸 대상이다. 기물 ID로 일괄 해석할 수 없다.
2. **실행할 선택 종류.** `ChoiceEffect::Status(StatusChange::{Set,Grant,Reduce,Clear})`, `Ability { actor, source, ability }`, `Formation` → `Relocate(PieceId)`, `ReservePawn`, `Revenge(PieceId)`, `LastDefense(PieceId)`, `ExtraMove` → `ExtraMoveDestination(PieceId)`. `ChoiceEffect::Ability`에는 당시 `actor`와 `source` 각각의 `Piece { id, owner, kind }`와 `&'static AbilityDefinition`이 들어간다. [`resolve_ability_targets/resolve_queued_ability_target`](../../crates/chesslayer/src/battle/abilities.rs#L606)는 원본 발동 주체와 선택 시점 조건을 모두 사용한다. 이미 사라지거나 변한 기물도 있을 수 있다. 원본을 보존하고 능력 ID와 정의 출처(필요 시 종류·레이어)를 검증해 재연결해야 한다. 이름이나 현재 보드의 종류만으로 역추론하면 안 된다.
3. **후속 턴 처리.** [`Game::resolve_effect`](../../crates/chesslayer/src/game/battle_flow.rs#L301) → `Battle::resolve_choice/apply_choice` 후 일반 턴 정리, 구형 보스 슬롯과 적 예고 완료 처리를 한다. `forced_turn_end`, 행동 예산, 사용한 능력과 남은 예고가 여기에 연결된다. `Game::prepare_node_command`의 시간정지·뽕따 선택 제약도 유지해야 한다.
4. **진행 중인 이벤트.** [`modes/avenger/events/view.rs:73–130,264–334`](../../crates/chesslayer/src/modes/avenger/events/view.rs#L73)의 `EventView`는 `EventState.active`가 실제로 소유한 데이터다. `instance_id/kind/subtype/stage`(`Choosing/Resolved/Completed`), `choices`의 `EventChoiceView { id, label, disabled, card, card_id, offers }`, `entry_draw`의 후보와 실제 추첨, `burn.selected/remaining`, `battle`의 예약 조우, `result`의 `EventResult { choice_id, message, roulette, offers, effects }`, `hero`를 구분한다. `EventBattleView`는 조우 `id/index`, 표시용 `name/description/floor/tier`와 `victory_gold/card_min_rarity/max_card_offers`를 함께 담는다. 이미 적용한 소각이나 지급을 다시 실행하지 않는다. `title/description/grade`와 선택 라벨은 표시용이며, 동적으로 생성된 결과 문구·당시 값까지 같은 화면을 원하면 보존한다. [`EventState::view`](../../crates/chesslayer/src/modes/avenger/events/view.rs#L324)는 복사본의 제안·현재 대상만 갱신한다.
5. **영웅 방문과 거래.** [`modes/hero/events/view.rs:7`](../../crates/chesslayer/src/modes/hero/events/view.rs#L7), [`choices.rs:33`](../../crates/chesslayer/src/modes/hero/events/choices.rs#L33) · `HeroEventView.category/revision/service`. `revision`은 같은 방문에서 이미 처리한 입력을 구별하며 모드 리비전과 별개다. `Recruit`의 `offers/recruited_id`, `Enhance`의 `stones_gained`, `Revive`의 `remaining/cost/revived`, `Shop`의 실제 상점 상태, `Sacrifice`의 `stones_per_piece/sacrificed/count/stones_gained`, `Duel`의 `participant/start_cell/enemy/won`, `Minefield`의 `target`이 남는다. 현재 `placements/targets`는 선택 단계에서 `HeroEventView::refresh`로 다시 계산한다.
6. **임시 전투와 원래 전투의 동시 보관.** [`game/nodes/mod.rs:29` · `EventDuel`](../../crates/chesslayer/src/game/nodes/mod.rs#L29)은 `expedition: Arc<Battle>`, `round`, `ammo`, `finish: fn(&mut Game, bool) -> Result<(), String>`을 보유한다. [`start_event_duel`](../../crates/chesslayer/src/game/battle_flow.rs#L179)이 원본을 보관하고 현재 `Game.battle`을 1대1 전투로 바꾼다. `check_finish`는 원본을 되돌린 뒤 콜백을 실행한다. 현행 연결은 [`modes/hero/events/ambush.rs:24,53` · `start → resolve`](../../crates/chesslayer/src/modes/hero/events/ambush.rs#L24)다. 두 전투 상태와 복귀 문맥을 저장하고 모드·이벤트 종류로 콜백을 다시 찾을 수 있어야 한다. 복수귀 기습의 예약 RNG와는 별개다.
7. **디버거의 한 단계 사본.** [`game/debugger.rs:496–533`](../../crates/chesslayer/src/game/debugger.rs#L496) · `capture_node_checkpoint`가 진입 직후 `Game`을 복제하고 사본 안의 `debug.checkpoint`를 비운 뒤 `Arc<Game>`으로 둔다. `restart_debug_node`가 이를 복제하고 현재 호환 구간을 반영한다. `debug_jump`는 사본을 지운다. 전체 이력을 빼더라도 재시작을 유지하려면 **자기 자신을 포함하지 않는 진입 사본** 또는 동등한 복구 근거가 필요하다. 현재 상태만 저장하면 진입 때의 RNG·상점·전투를 되돌릴 수 없다.

### 등록부, 함수 포인터, 트레이트 객체, 캐시

| 경로와 심볼 | 재구성 기준 |
| --- | --- |
| [`modes/mod.rs`](../../crates/chesslayer/src/modes/mod.rs#L29), [`game/nodes/mod.rs:65`](../../crates/chesslayer/src/game/nodes/mod.rs#L65) | `ModeDefinition`의 시작 로스터, 조우 필터·배치, 전투 설정·종료, 모드 초기화·스냅샷·명령, `CardRules/ShopRules/RewardRules/RouteRules/EventRules`, `ItemDefinition`의 콜백은 정적 정의다. `NodeDefinitions`는 전투·엘리트·보스·휴식·상점·이벤트·보물의 `&'static dyn NodeDefinition`을 가진다. 영웅의 `HeroRestNode`처럼 부대별로 다르다. |
| [`battle.rs:99–116,548–687`](../../crates/chesslayer/src/battle.rs#L99), [`game/battle_flow.rs:105–134,336`](../../crates/chesslayer/src/game/battle_flow.rs#L105) | `PlayerMovement::Mana(fn)`, `ability_mana_cost`는 정적 정책이다. `configured_mana_policy`는 `CarryMana` 유물에 따라 달라진다. 복수귀 대기판도 실제 전투와 규칙 구성이 다르다. `Arc<BTreeMap<(PieceType, Option<LayerId>), Program>>`, `Arc<Program>`은 등록된 행마와 `INITIAL_DOUBLE_STEP`을 파싱한 결과다. `Battle::build` 전체를 다시 호출하면 시작 효과·주사위·랜덤 대상이 중복될 수 있다. |
| [`content/pieces/mod.rs:374–514`](../../crates/chesslayer/src/content/pieces/mod.rs#L374), [`battle/active_abilities.rs:291–392`](../../crates/chesslayer/src/battle/active_abilities.rs#L291), `battle/abilities.rs`, `content/statuses.rs`, `battle/cell_effects.rs`, `content/relics.rs` | `PieceDefinition/PieceLayer`, 전용 행마·시점 처리기, `CustomActiveAbility.targets/execute`, `AbilityDefinition.effects`, `Trigger::Phase`, `CellEffectDefinition.condition/effect`, 유물 반응은 정의다. `AbilityId`, `CellEffectId`, 상품·아이템 등 `&'static str`은 소유 문자열을 검증해 등록부 키로 연결한다. `ActiveAbilityId`는 이미 Serde를 구현한다. |
| [`content/cards/mod.rs:74–134`](../../crates/chesslayer/src/content/cards/mod.rs#L74), [`cards.rs:107–129`](../../crates/chesslayer/src/cards.rs#L107) | `CardDefinition`의 `requirement/effect/target_candidates`는 함수 포인터이고 여러 규칙 필드와 함께 `serde(skip)`된다. 이벤트 내부의 카드 정의도 종류로 복구해야 한다. `CardResources/CardEffectContext`는 RNG·자원을 빌리며 `CardResolution::finish_turn`까지 한 호출에서 처리한다. |
| [`ai/intent.rs:79–95`](../../crates/chesslayer/src/ai/intent.rs#L79), [`ai/search.rs`](../../crates/chesslayer/src/ai/search.rs#L45), `battle/fog.rs` | `IntentPolicy::Fixed/Random`의 정적 표와 `WeightedIntent.condition` 함수는 원래 정책 출처로 연결한다. 매 추천의 `Search`, 전이표·평가 캐시, `Battle::search_hash`, `FogOfWar`, 합법 후보와 미리보기는 다시 계산한다. |
| `game/battle_flow.rs::perform_action`, `battle/capture.rs::with_capture_origin`, `battle/effect_command.rs::EffectCommand<'_>`, `battle/abilities.rs::Reaction` | `FnOnce`·캡처 클로저, 빌린 효과 명령, 이벤트 처리 중의 지역 변수는 동기 호출 안에서 소비된다. 조사한 소유 필드에는 다음 입력까지 들고 있는 `Box<dyn Fn…>` 형태의 캡처 클로저가 없다. 지속되는 것은 위의 정적 참조, 함수 포인터와 대기 데이터다. |

**조회 결과의 한계.** [`game/snapshot.rs:68,276,289,489,530`](../../crates/chesslayer/src/game/snapshot.rs#L68)의 `Game::snapshot`은 안개로 위치를 가리고 더미를 ID순으로 정렬하며 모드 원본을 뷰로 바꿀 수 있다. `EnemyIntentView`는 `slot.intent`를, `effect_choice`는 큐 첫 항목의 뷰를 받는다. `Battle::debug_state`와 `Mechanics::debug_state`도 실행용 선택과 RNG를 온전히 제공하지 않는다. [`web/src/game/useGameInput.ts`](../../web/src/game/useGameInput.ts#L21)의 미확정 카드·능력 대상, 승격 창, 드래그, 휴식 선택은 명령 제출 전 UI 상태이며 현행 재개에도 저장되지 않는다.

<a id="worker"></a>

## 6. (b) AI Worker가 필요로 하는 전투 외 컨텍스트

**추천 1회**와 **다음 예고 생성·적용**을 구분해야 한다. 현재는 Worker마다 전체 원정을 처음부터 복원하므로 아래 두 작업의 상태를 모두 재구성한다.

| 구간 | 실제 읽는 값과 심볼 |
| --- | --- |
| 브라우저 요청 | [`useEnemyTurn`](../../web/src/game/useEnemyTurn.ts#L5)은 활성 화면·`phase === "combat"`·`turn === 1`·`!effect_choice`를 확인한 뒤 650ms 후 `engine.current.save()`를 보낸다. 일반·시뮬레이터는 연출 중, 디버거는 추가로 상태 편집 중 요청을 막는다. [`enemyWorker.ts`](../../web/src/enemyWorker.ts#L4)는 WASM 초기화 → `WebGame.restore` → `recommend_enemy_battle` → 선택 또는 오류 반환 → `free` 순으로 처리한다. |
| **현행 추천의 직접 입력** | [`game/enemy_turn.rs:168–260`](../../crates/chesslayer/src/game/enemy_turn.rs#L168) · `enemy_battle_recommendation → enemy_choice(false)`. `Game.phase`, `legacy_enemy_intent` 분기, `enemy_policy.tier()`, `remaining_enemy_intents() = &enemy_intents[enemy_intent_step..]`, `victory_revives_roster()`가 `Battle` 밖에 있다. 부활은 `!self.simulator`이고 `current_node`가 가리키는 `map.nodes[id].kind`가 `NodeKind::Boss`일 때만 평가에 반영한다. 보스 티어와 부활 여부는 별개다. `battle.turn`은 전투 자체에서 확인한다. |
| 남은 슬롯 | [`ai/intent.rs:33–76`](../../crates/chesslayer/src/ai/intent.rs#L33) · `IntentSlot { intent, boss_movement: Option<bool> }`의 **남은 전체 순서**를 `StandardTier::choose_intended`로 넘긴다. `Move/Ability { ability }/Wait` 외에 보스의 이동·특수 구분, 실행 주체 `battle.boss_id` 제약이 있다. 탐색은 같은 턴 후속 슬롯도 고려한다. |
| 정책을 정하는 시점 | [`start_battle_with_spec/begin_combat`](../../crates/chesslayer/src/game/battle_flow.rs#L57), [`EnemyPolicy::for_encounter`](../../crates/chesslayer/src/ai.rs#L61) · 배치한 주 로얄의 전용 정책, 노드 등급, 복수귀 기습의 엘리트 보정, 무한 `TacticalDoctrine`이 관여한다. `TribalDictator`의 현행 티어는 Boss다. `enemy_intent_policy`는 전투 시작 당시 주 로얄 종류의 `enemy_intents`에서 별도로 정한다. 변형 뒤 현재 보드로 재선정하면 달라질 수 있다. |
| 다음 예고 | [`Game::plan_enemy_turn`](../../crates/chesslayer/src/game/enemy_turn.rs#L89)과 `ai::announce`는 `enemy_intent_policy`, `seed`, `floor`, `current_node`로 찾은 `node.id/encounter`, `cleared_stages`, `round`, `enemy_ability_rounds`를 쓴다. `perform_action`이 적 능력별 마지막 실행 라운드를 기록하고 `begin_player_turn`이 다음 계획을 만든다. 이 정보는 이미 정해진 슬롯으로 이번 추천만 계산할 때 직접 읽지 않는다. 카드·행마·선택 후 현재 보드에서 기존 예고를 다시 추첨하면 안 된다. |
| 구형 이력 | `legacy_enemy_intent`에서는 표준 정책이 `choose`로 고른다. 독재자는 [`game/dictator_turn.rs::committed_recommendation`](../../crates/chesslayer/src/game/dictator_turn.rs#L66)에서 `boss_plans[boss_sequence_step]`을 재검증한다. 선택 없는 구형 명령은 `enemy_recommendation()` → `enemy_choice(true)`에서 `Classic` 정책을 사용할 수 있다. `replay_search_intents`는 [`ai/intent/legacy.rs::announce_search_history`](../../crates/chesslayer/src/ai/intent/legacy.rs#L13) 제어용이다. 복원이 끝나면 이미 예고된 슬롯을 유지한다. |
| 응답·적용 | 추천 이동은 `EnemyStepSelected { from, index }`, 은신 기물은 `EnemyPieceStepSelected { piece_id, index }`, 능력은 `EnemyAbilitySelected { from, ability, targets, copied_kind }`다. 추천 없음은 빈 `EnemyStepSelected`로 보낸다. 브라우저는 **Worker 객체 동일성 + 요청 당시 저장 문자열과 현재 재직렬화 문자열의 완전 일치**를 요구한다. [`perform_enemy_selection`](../../crates/chesslayer/src/game/enemy_turn.rs#L305)이 현재 후보·슬롯과 빈 선택의 합법성을 재검사한다. |

따라서 추천 한 번에 필요한 현행 전투 외 정보는 전투 단계 확인 결과, 확정 정책 티어, 남은 내부 슬롯, 부활 평가 여부로 줄일 수 있다. 여기에는 전체 덱·금화·상점·이벤트 이력 자체가 들어가지 않는다. 전달할 전투에는 전투가 보유한 유물·상태·난수·사용 이력·정책 연결 정보가 여전히 필요하다. 저장 문자열 비교를 유지한다면 `HashMap/HashSet` 출력 순서도 안정적이어야 한다. 별도의 요청 식별을 쓰는 경우에도 이전 전투나 이전 단계의 응답을 거부하는 성질은 보존해야 한다.

<a id="prefixes"></a>

## 7. 호환 구간과 단계별 이행

[`crates/chesslayer-web/src/lib.rs:441–645`](../../crates/chesslayer-web/src/lib.rs#L441)에서 `N`은 일반·시뮬레이터의 `commands.len()` 또는 디버거의 `debug_ops.len()`이다. 두 `*_commands` 필드는 **`commands.len()`만** 기준으로 한다. 아래 조건은 이전 저장을 읽을 때 길이를 설정하는 규칙이다. 이미 이행한 v32에도 구간 값이 남을 수 있다. 인덱스는 0부터 시작하며 일반적으로 `index < 길이`인 동안 구 규칙을 적용한다.

| `SavedRun` 필드 | 길이 결정 | 실제 분기와 전환 |
| --- | --- | --- |
| `legacy_boss_commands` | 주어진 값, 기본 0. v19 기원이나 v19 직접 읽기는 지원하지 않음 | [`game/dictator_turn.rs:16–58`](../../crates/chesslayer/src/game/dictator_turn.rs#L16) · `replay_legacy_command`가 `legacy_boss_turn`으로 단일 행동 턴을 재현한다. `finish_legacy_replay` 때 대기 선택이 있으면 `legacy_boss_choice`와 단계가 남는다. `finish_legacy_enemy_slot/resume_plan_after_legacy_choice`가 마지막 선택 뒤 처리한다. |
| `legacy_content_commands` | v23은 전체 명령 수, 그 외 기록값 | `Game.legacy_content` → [`modes/avenger/mod.rs:64`](../../crates/chesslayer/src/modes/avenger/mod.rs#L64)의 구 카드 풀, `cards.rs::effective_definition`의 `BloodOffering.legacy_cost`, `game/shop.rs::card_shop_stock`, `game/rewards.rs::card_rewards`, `modes/avenger/events/mod.rs::enter_random_event/enter_event`의 소각 이벤트·중복 추첨. [`remove_retired_cards`](../../crates/chesslayer/src/game.rs#L422)가 경계에 `Rename/EnPassant`를 영구 덱·전투 더미·비용 변경·상점에서 제거하고 구매 인덱스를 보정한다. |
| `legacy_expansion_steps` | v23–24 → N | [`game/progression.rs::begin_legacy_expansion_replay`](../../crates/chesslayer/src/game/progression.rs#L5)에서 `legacy_expansion_content` 설정 후 지도 유물 재배정. `legacy_expansion` 인자로 선택하는 `LEGACY_REWARD_POOL`, `LEGACY_RELIC_POOL`과 `expansion_upgrade_allowed`가 카드·유물·이벤트 및 신성 후보(`TYPHOON_PAWN/ELASTIC_BODY`)를 제한한다. |
| `legacy_card_balance_steps` | v23–25 → N | `Battle.legacy_card_balance` · [`battle/specials/avenger.rs::card_used_this_turn`](../../crates/chesslayer/src/battle/specials/avenger.rs#L130), [`modes/avenger/content/cards.rs:143,833`](../../crates/chesslayer/src/modes/avenger/content/cards.rs#L143)의 `MajorOrder` 대상과 `remove_matching` 로얄 보호. 구간 중에도 사용 집합에 기록하므로 해제 시점의 턴 한도를 보존한다. |
| `legacy_divinity_steps` | v23–26 → N | [`game/expansion.rs::set_legacy_divinity_replay`](../../crates/chesslayer/src/game/expansion.rs#L29)와 [`battle/specials/avenger.rs:50–126`](../../crates/chesslayer/src/battle/specials/avenger.rs#L50) · `legacy_divinity`가 `LegacyDivinityUpgrade { kind, path_len, in_current_battle }`을 추적한다. 과거 영구 변경을 되돌리고 진행 중 효과는 임시 강화로 전환한다. `battle/movement.rs:759`의 이전 주사위 소비, `battle/combat_state.rs`의 로얄 교체와 `game/rewards.rs:194`의 후속 영구 강화도 관련된다. |
| `legacy_cell_effect_steps` | v23–27 → N | `Battle.legacy_cell_effects` · [`battle/movement.rs::execute_reposition`](../../crates/chesslayer/src/battle/movement.rs#L158), `battle/cell_effects.rs::resolve_legacy_cell_entry`, `battle/active_abilities.rs::apply_follow_up_action`, `battle/specials/avenger.rs::en_passant`, `battle/specials/boss.rs:315`의 강제 이동에서 이전 칸 진입 판정을 사용한다. |
| `legacy_gun_barrage_steps` | v23–28 → N | [`modes/avenger/content/cards.rs::gun_barrage`](../../crates/chesslayer/src/modes/avenger/content/cards.rs#L1056) · `Battle.legacy_gun_barrage`일 때 이전 4개 랭크 제거, 해제 후 현행 5개 랭크 범위 효과. |
| `legacy_enemy_intent_steps` | v23–29 → N | [`game/enemy_turn.rs:37–86`](../../crates/chesslayer/src/game/enemy_turn.rs#L37) · `legacy_enemy_intent`, `perform_legacy_enemy_selection`, `game/dictator_turn.rs::perform_dictator_selection`. 예고 도입 전 행동과 보스 고정 계획을 재현하고 `finish_legacy_enemy_intent_replay`에서 잔여 보스 행동을 슬롯으로 옮기거나 다시 계획한다. |
| `legacy_summon_steps` | v23–30 → N | [`game/expansion.rs:5`](../../crates/chesslayer/src/game/expansion.rs#L5)와 [`battle/specials/avenger.rs:5,208`](../../crates/chesslayer/src/battle/specials/avenger.rs#L5) · `legacy_summons: Option<BTreeMap<PieceId, bool>>`의 값은 이번 전투 여부다. 이전 로스터 편입을 정리하고 현재 임시 기물과 로얄로 편입된 예외를 구분한다. 만료 소환의 보드·선택·이월 수치·뽕따 대상도 정리한다. |
| `legacy_arbiter_steps` | `ThreeFloors`, 시뮬레이터, 디버거에서 누락 시 N. 그 외 유효 길이 0 | [`battle/mechanics/statuses.rs:81–108`](../../crates/chesslayer/src/battle/mechanics/statuses.rs#L81)의 `legacy_enemy_only_arbiter`. 구간 중 적 전용, 해제 때 활성 전투 아군 재동기화. `battle.rs:1456`의 이동 판정도 참조한다. 적용 대상 전투를 정하는 현재 `configure_battle`과 디버거 `BattleSpec.arbiter`는 별도다. |
| `legacy_subspace_steps` | 버전과 무관하게 누락·null이면 N | [`battle/timed_effects.rs::set_legacy_subspace_replay/finish_timed_turn`](../../crates/chesslayer/src/battle/timed_effects.rs#L89) · `legacy_subspace`는 양측 턴 차감, 해제 시 소유자 턴의 잔여 1을 2로 보정한다. [`content/pieces/monopiece.rs:128,165`](../../crates/chesslayer/src/content/pieces/monopiece.rs#L128)의 예고 조건과 첫 행마 선호에도 관여한다. |
| `legacy_hero_economy_steps` | 영웅 리비전 1 → N, 이행 기록 없으면 0 | `Game::set_legacy_hero_economy_replay` → `legacy_hero_economy`. [`modes/hero/rewards.rs:18`](../../crates/chesslayer/src/modes/hero/rewards.rs#L18)에서 1층 기준 골드, [`growth.rs:25`](../../crates/chesslayer/src/modes/hero/growth.rs#L25)와 `mod.rs::snapshot_view`에서 지도 성장, `rest.rs::HeroRestNode`에서 기본 휴식 처리로 위임한다. 골드 외에 허용 단계와 휴식 동작도 바뀐다. |
| `legacy_hero_event_steps` | 영웅 리비전 1·2 → N, 이행 기록 없으면 0 | `Game::set_legacy_hero_event_replay` → `legacy_hero_events`. [`modes/hero/events/mod.rs::enter`](../../crates/chesslayer/src/modes/hero/events/mod.rs#L196)에서 추첨 없이 `NodeTransition::Complete`. 리비전은 현재 3으로 올리고 새 방문부터 이벤트를 추첨한다. |

### 접두사 검색만으로 놓치는 경로

- **예고 규칙은 두 경계가 있다.** `enemy_intent_history: EnemyIntentHistory`는 누락 시 `Search`, 신규는 `Patterns`다. v30 미만 또는 `Search`면 탐색 구간 끝을 N, `SearchPrefix(k)`면 k로 정한다. `Patterns`면 탐색 구간이 없다. `legacy_enemy_intent_steps ≤ 탐색 끝(없으면 0) ≤ N`을 검사한다. `Some(0)`도 초기 계획 단계의 `begin_search_intent_replay`를 호출하므로 `Patterns`와 의미가 다를 수 있다. `finish_search_intent_replay`는 이미 공개한 슬롯을 유지하고 플래그만 해제한다.
- **명령 해석.** [`Game::replay_command`](../../crates/chesslayer/src/game.rs#L779)의 `replaying_command`, 선택 없는 `EnemyStep`, 빈 선택 및 인덱스형 적 명령, [`ai/standard.rs::Classic`](../../crates/chesslayer/src/ai/standard.rs#L155), `ai.rs::candidates`, `ai/search.rs`, `ai/analysis.rs`, `ai/dictator.rs`, `ai/evaluation.rs`의 이전 후보·평가 경로가 연결된다. [`game/nodes/combat.rs:105–287`](../../crates/chesslayer/src/game/nodes/combat.rs#L105)는 `SpecialAction`, `KingReposition`, `UseAbility`, 카드 단일/이름/다중 선택, 인덱스/ID 보상을 병행한다. 구형 복수귀 `EventChoice`는 `instance_id` 누락을 허용하나 새 WASM 입력은 거부한다. `game/progression.rs::advance_floor`는 이미 지도가 바뀌어 현재 노드가 없으면 과거 명령을 무동작으로 수용한다.
- **이행 상태의 전파.** [`game/battle_flow.rs:127–134`](../../crates/chesslayer/src/game/battle_flow.rs#L127)는 전투를 교체할 때 아비터·신성·소환·칸 효과·공간 설정을 전달한다. `legacy_card_balance`, `legacy_gun_barrage`는 어댑터가 각 단계에서 설정한다. [`restart_debug_node`](../../crates/chesslayer/src/game/debugger.rs#L512)는 이전 체크포인트와 현재 정책을 별도로 조정한다. `Battle::search_hash`도 일부 호환 플래그를 해시에 넣는다.
- **키·풀·경로.** `CampaignRoute::Legacy`(복수귀 4층), `ThreeFloors`(이전 3층), `Automatic { encounter_count }`는 이후 층에도 영향을 준다. [`modes/avenger/floors.rs`](../../crates/chesslayer/src/modes/avenger/floors.rs#L10)의 `legacy/replay_three_floors/automatic/ambush_encounter`, `modes/mod.rs::campaign_map`, `modes/tech_tree.rs::recorded_edge/upgrade_lineage`의 목적지 키 허용을 확인했다. 기존 기물·조우·강화 ID와 후보 순서는 이력 해석에도 쓰인다.

<a id="shared"></a>

### (c) 현행 기능과 혼동하기 쉬운 호환 코드

| 이름·경로 | 오늘도 호출되는 부분 또는 경계 |
| --- | --- |
| [`battle/active_abilities.rs::BattleAction::legacy_action`](../../crates/chesslayer/src/battle/active_abilities.rs#L167), `ordered_special_actions` | 현행 `indexed_enemy_choice`와 `EnemySelection::resolve` 모두 같은 필터로 인덱스를 만든다. 일부 능력도 인덱스 공간에 포함된다. `battle/movement.rs::actions_from`, `battle/mechanics.rs::special_actions`, `battle.rs`의 공개·테스트장 액션 변환 경로도 공유한다. |
| [`content/cell_effects.rs::legacy_cell_effects(id)`](../../crates/chesslayer/src/content/cell_effects.rs#L68) | `fallout_cells/plague_cells`용 조회 투영이다. 동명의 `Battle.legacy_cell_effects: bool`은 과거 재배치 판정 플래그다. |
| [`game/rewards.rs::legacy_offers/legacy_choice/claim_legacy_reward`](../../crates/chesslayer/src/game/rewards.rs#L20) | 현재 `CombatNode::snapshot`의 `rewards/reward_choice`, 디버거 조회, `choose_reward/claim_reward`의 카드·유물 인덱스 변환. 현행 [`BattleRewards.tsx`](../../web/src/BattleRewards.tsx#L98)는 `claim_reward_offer`와 후보 ID를 사용한다. |
| [`game/shop.rs::ShopState::legacy_cards`](../../crates/chesslayer/src/game/shop.rs#L78), `Game::legacy_card_shop` | 카드 전용 상점의 스냅샷·모드 카드 뷰와 디버거 조회를 제공한다. 실제 재고는 `ShopState.offers/bought/rerolls`다. |
| [`ModeDefinition.legacy_setup_encounter`](../../crates/chesslayer/src/game.rs#L450) | **신규 복수귀**도 `Some(0)`으로 초기 보드를 만든다. 영웅은 `None`으로 `Battle::for_roster`를 사용한다. |
| [`LEGACY_ENCOUNTER_COUNT`](../../crates/chesslayer/src/modes/avenger/content/encounters/mod.rs#L96), `floors::legacy` | 앞 37개는 **현행 무한 원정**의 조우 풀이고 이 경계는 `is_campaign_encounter` 필터에도 쓰인다. `ActMap::generate_for_floor`도 옛 지도 생성기로 연결된다. 구버전 구간용 `LEGACY_REWARD_POOL/LEGACY_RELIC_POOL`과 수명이 다르다. |
| [`legacy_monopiece.rs::definition`](../../crates/chesslayer/src/modes/avenger/content/encounters/legacy_monopiece.rs#L4), `archived_simulator_encounter` | 복수귀 구 시뮬레이터 핸들 1000–1009의 명시적 조회가 가능하다. 폐기된 독립 `floor_one_beta` 저장 거부와 구별된다. 현재 모노피스 기물·행동 자체는 현행 콘텐츠다. |
| `legacy_boss_choice`, `legacy_subspace`, `legacy_enemy_only_arbiter`, `legacy_divinity`, `legacy_summons` | 구간 전용 플래그라도 경계에서 실데이터를 이행하거나 마지막 선택까지 영향을 준다. 현재 `BossState`, `TimedEffects`, 양측 아비터, `temporary_upgrades`, `temporary_pieces`는 계속 쓰인다. |
| [`battle/mechanics/relics.rs:80,179`](../../crates/chesslayer/src/battle/mechanics/relics.rs#L80), [`content/pieces/divine_egg.rs`](../../crates/chesslayer/src/content/pieces/divine_egg.rs#L29) | `configure_v030`과 등록 순서에 따른 유물 반응은 일반 전투에서 실행된다. 기존 알 종류는 직접 배치·도감·부화와 연결된다. `content/relics.rs::PopulationMobilization`은 구 샌드박스·재생 호환용 빈 효과다. `Rename/EnPassant` 카드 정리와 현재 전투의 `en_passant` 상태도 구분한다. |

<a id="rng"></a>

## 8. RNG 전수 목록

제품 Rust 코드의 게임용 생성기는 [`content/mod.rs:21–46` · `content::Rng(u64)`](../../crates/chesslayer/src/content/mod.rs#L21) 한 타입이다. `Clone, Hash`를 구현하며 내부값은 비공개다. `new(u32)`는 `0x9e3779b97f4a7c15`를 더해 초기화한다. `index`는 xorshift(13, 7, 17)와 거부 추출, `shuffle`은 `index`를 사용한다. 임의 시점 재개에는 시작 시드와 별개로 **현재 64비트 상태**가 필요하다. JS에서 전체 JSON을 파싱해 다시 쓰는 경로라면 64비트 정수 정밀도도 확인해야 한다. 테스트 전용 픽스처는 아래 제품 목록에서 제외했다.

### 필드로 남는 난수

| 소유 필드와 타입 | 생성·사용·복구 기준 |
| --- | --- |
| [`game.rs:336,508` · `Game.rng: Rng`](../../crates/chesslayer/src/game.rs#L508) | `Game::from_definition`에서 `Rng::new(seed)`. 원정·카드·일부 전투 초기화가 함께 소비한다. |
| [`battle/mechanics.rs:81` · `Mechanics.rng: Rng`](../../crates/chesslayer/src/battle/mechanics.rs#L81) | [`Battle::build:778`](../../crates/chesslayer/src/battle.rs#L778)에서 전달받은 RNG를 복제한다. 실제 전투는 `choose_random_royal` 뒤에 복제하고, 이후 두 생성기가 독립적으로 전진한다. 예를 들어 시작 주사위는 전투 RNG를, `self_defense_target` 추첨은 전달받은 원정 RNG를 사용한다. |
| [`game/nodes/event.rs:11` · `EventState.ambush_rng_after_draw: Option<Rng>`](../../crates/chesslayer/src/game/nodes/event.rs#L11) | [`modes/avenger/events/mod.rs:142–150,567–572`](../../crates/chesslayer/src/modes/avenger/events/mod.rs#L142) · `enter_event`가 원정 RNG 사본으로 `floors::ambush_encounter`를 예약한다. `resolve_event_choice`에서 전투 선택 시만 원정 RNG로 교체하고 우회하면 폐기한다. 선택 대기에는 예약된 조우와 복제본이 모두 필요하다. |
| [`sandbox.rs:139–161` · `Sandbox.rng: Rng`](../../crates/chesslayer/src/sandbox.rs#L139) | `Rng::new(0)`으로 시작하는 테스트장 카드용 생성기다. 내부 `Battle`에도 별도의 `Mechanics.rng`가 있다. 원정 저장 대상 밖이다. |

`EventDuel.expedition`은 원본 전투의 RNG까지, `DebugState.checkpoint`는 진입 시점 `Game` 전체의 RNG까지 내포한다. 명령 원자성을 위한 사본, 합법성 검사와 AI 탐색용 사본은 별도 장기 소유자가 아니다.

### 실제 소비 경로

| 스트림 | 소비 위치 |
| --- | --- |
| 원정 → 전투·카드 | `game/battle_flow.rs:68,124,148,331` · `choose_random_royal`, `Battle::with_mode`, `CardCombat::start_with_rule/begin_turn`. `game.rs::resource_effects`, `game/card_play.rs::play_card`, `cards.rs::draw_cards` 및 `CardResources.rng/CardEffectContext.rng`는 같은 `&mut Rng`를 빌린다. `modes/avenger/content/cards.rs::divinity`도 이 참조를 쓴다. |
| 원정 → 보상·상점·휴식 | [`game/expansion.rs:42–150`](../../crates/chesslayer/src/game/expansion.rs#L42) · `roll_card_candidates/roll_unique_cards/configure_expansion`의 희귀도·후보·시작 드로우·무작위 대상, `game/rewards.rs::card_rewards`, `game/shop.rs::card_shop_stock`의 복수귀 재고 셔플, `game/nodes/rest.rs:154` 무한 원정 유물 교체. |
| 원정 → 이벤트·영웅 | `modes/avenger/events/mod.rs::enter_random_event/enter_event/resolve_event_choice`와 카드·소각·숨은 종류·기물·강화·유물·보급·룰렛 추첨. `modes/hero/events/mod.rs::enter/random_participant`, `modes/hero/rewards.rs::offers`, `modes/hero/growth.rs:172`의 진화 성공 판정. |
| 전투 | `battle.rs::roll_gambler_die`, `battle/abilities.rs::resolve_ability_targets`, `battle/movement.rs::execute_reposition`, `battle/mechanics.rs::boss_shot_hit`, `battle/mechanics/shooting.rs::roll_shot/penetrate`, `battle/mechanics/statuses.rs::advance_pest/eat_corpse`, `battle/mechanics/piece_rules.rs::resolve_banquet_bells`, `battle/specials/monopiece.rs`의 실전 무작위 효과. `modes/avenger/content/cards.rs::relocate_next_to_king`은 카드 효과이지만 `battle/specials/avenger.rs::random_battle_index`로 전투 RNG를 소비한다. |

### 지역 생성기와 복제본

아래 값은 호출이 끝나면 사라진다. 이미 결정된 지도·상품·영입 후보·예고·적 배치가 현재 상태에 남는다. 재개할 때 생성기를 새로 돌려 결과를 덮어쓰면 이전 후보 순서나 규칙에 다시 의존하게 된다.

| 생성 위치 | 시드와 역할 |
| --- | --- |
| [`map.rs:123–124` · `ActMap::generate_floor`](../../crates/chesslayer/src/map.rs#L123) | 지도 `rng`와 `elite_rng` 두 개. 전달받은 시드에 각각 `0x41c7_9e35`, `0xe11e_0001`과 `(floor - 1) << 24`를 XOR한다. 지도 경로·노드·조우·보물에 사용한다. |
| [`content/encounters/mod.rs:67` · `FloorPool::generate`](../../crates/chesslayer/src/content/encounters/mod.rs#L67) | 공통 자동 지도용 `boss_rng`는 `seed ^ 0x3fac_2701 ^ floor`. 일반·엘리트는 위 두 생성기를 빌린다. |
| [`modes/avenger/floors.rs:33,50,121`](../../crates/chesslayer/src/modes/avenger/floors.rs#L30) | `replay_three_floors`와 `automatic`의 지역 생성기는 `seed ^ CAMPAIGN_DRAW_SEED ^ floor`이며 상수는 `0x3fac_2701`. `endless`는 `seed ^ floor.wrapping_mul(0x9e37_79b9)`에 `0xe0d1_e55a`를 XOR해 조우를 배정한다. `legacy/seeded_layout`은 지도 생성기들을 빌린다. |
| [`game/progression.rs:13,205–211`](../../crates/chesslayer/src/game/progression.rs#L13) | `assign_map_relics`가 `self.seed ^ 0x0300_00ab`로 유물 슬롯을 다시 채운다. 정규 층 전환의 지도 입력은 `self.seed ^ self.floor.wrapping_mul(0x9e37_79b9)`이다. 디버거 `debug_jump`도 별도의 층 입력을 계산한다. |
| [`content/endless.rs:61,199`](../../crates/chesslayer/src/content/endless.rs#L61) | `Scaling::for_stage`는 `seed ^ stage as u32 ^ 0xe11d_1357`로 수정자를 섞고 `Scaling::apply`는 `stage as u32 ^ enemies[0].id`로 마이너 대상 하나를 고른다. |
| [`modes/hero/shop.rs:24–25` · `offers`](../../crates/chesslayer/src/modes/hero/shop.rs#L24) | `game.rng.clone().index(u32::MAX as usize)`에서 얻은 값에 `rerolls`를 wrapping 덧셈해 별도 재고 RNG를 만든다. 원정 스트림은 전진하지 않는다. |
| [`modes/hero/services.rs:24–33` · `draw_recruit_offers`](../../crates/chesslayer/src/modes/hero/services.rs#L24) | 원정 RNG의 복제본에서 같은 방식으로 뽑고 층·경로 길이·현재 노드 ID를 섞어 별도 RNG로 셔플한다. 영웅 휴식과 구조 이벤트가 공유한다. |
| [`game/nodes/spec.rs:208` · `CustomActMap::build`](../../crates/chesslayer/src/game/nodes/spec.rs#L208), [`game/debugger.rs:545` · `enter_debug_node_with_spec`](../../crates/chesslayer/src/game/debugger.rs#L545) | 각각 `game.seed ^ 0x41c7_9e35`, `self.seed ^ id.wrapping_mul(0x9e37_79b9)`에 해당하는 u32 입력으로 `node_content`를 결정한다. |
| [`ai/intent.rs:104–116,185` · `IntentSeed::rng_for_slot`](../../crates/chesslayer/src/ai/intent.rs#L104) | `run_seed`·`battle_id`의 원소 4개·`round`·슬롯을 고정 폭 little-endian FNV-1a로 섞어 상위와 하위 32비트를 XOR한다. 무작위 예고 슬롯별 생성기다. 고정 표는 라운드로 순환한다. |
| [`battle.rs:201–218` · `GeneratedBattleAction::project`](../../crates/chesslayer/src/battle.rs#L201), [`battle/specials/monopiece.rs:432–435,618–621`](../../crates/chesslayer/src/battle/specials/monopiece.rs#L432) | 탐색은 복제한 전투에서 결과를 지정한다. `Whirlwind`, `unequal_exchange`의 `projected_rng`는 각각 `0x65e6_159d`, `0xbaca_b7e1`과 표본 번호에 `0x9e37_79b9`를 곱한 값을 XOR한다. 표본 지정이 없으면 실전 전투 생성기를 쓴다. `Search` 자체에 장기 보관하는 별도 RNG는 없다. |
| `game.rs:455`, `battle.rs:490,529,848`, `sandbox.rs:150` | `Game::from_definition`의 복수귀 시작판, `Battle::new/for_roster/sandbox_with_catalog`, 테스트장 카드 초기화는 각각 시드 0을 사용한다. `Battle::with_options/with_mode`는 호출자가 넘긴 생성기를 사용한다. |
| 브라우저 | [`web/src/game/useGameSession.ts:79`](../../web/src/game/useGameSession.ts#L79), [`web/src/simulator/SimulatorApp.tsx:224`](../../web/src/simulator/SimulatorApp.tsx#L224)에서 `crypto.getRandomValues(new Uint32Array(1))`. 디버거의 `ExpeditionDebugger.tsx:567`은 `Math.random()`으로 선택 시드를 만든다. 같은 파일 839·858과 `configBuilder.ts:29`는 편집기 ID용이다. `chessembly`·`chesslayer-web`에는 독립 게임 RNG 생성기가 없다. |

## 9. 검증 범위와 개편 시 확인점

- **수행** — Rust·웹 소스에서 저장 호출, 키, 명령 배열, 모든 `legacy_*` 기호, RNG 생성·복제·소비, 함수·정적 참조와 상태 소유 필드를 교차 확인했다. `cargo test -p chesslayer-web --locked --lib save_tests` 결과는 **36개 통과, 실패 0개**였다. [`lib.rs::save_tests`](../../crates/chesslayer-web/src/lib.rs#L939)와 [`save_tests/hero_events.rs`](../../crates/chesslayer-web/src/save_tests/hero_events.rs#L12)에 일반·구형 저장, 디버거 재시작, 이벤트 결투·상점·선택, 시간정지·공간, 예고와 적 명령, 이행 후 재저장 사례가 있다.
- **정적 대조만 수행** — `web/tests/save-compatibility.spec.ts`, `endless.spec.ts`, `enemy-worker.spec.ts`, `simulator.spec.ts`, `expedition-debugger.spec.ts`는 슬롯·Worker 경계를 다룬다. `developer-mode.spec.ts`, `hero.spec.ts`, `mode-capabilities.spec.ts`는 `commands`를 직접 검사한다. `floor-one-beta.spec.ts`, `floor-one-monsters.spec.ts`, `final-boss.spec.ts`, `helpers/uiRuns.ts`에도 저장·복원 입력이 있다.
- **생략** — 프로덕션 변경이 없어 Rust 전체 테스트, Clippy, WASM 재생성, 웹 빌드·브라우저 E2E는 실행하지 않았다. 현재 상태 직렬화와 이력 재생의 동등성은 구현 전이므로 검증되지 않았다.
- **후속 비교에 적합한 경계** — 두 선택 큐·외곽 칸·구 보스 선택이 남은 전투, 기습의 전투/우회 직전, 결투 종료 직전, 두 장 소각의 중간, 영웅 방문 리비전·상점 재추첨, 보상 재방문과 다음 ID, 보스/시뮬레이터의 동일 배치, 노드 재시작 직후가 우선이다. 동일 시점의 화면과 함께 **같은 다음 명령의 결과·난수 상태·후속 슬롯·보상 순서**를 비교해야 숨은 상태 손실을 찾을 수 있다.
