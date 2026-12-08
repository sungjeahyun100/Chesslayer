# 프론트엔드 UI 구조

React는 WASM 명령과 스냅샷을 연결해 원정 상태와 전투 결과를 표시한다. 게임 규칙의 실행 경계는 [엔진 아키텍처](ARCHITECTURE.md)에 있다.

## 책임과 의존 방향

```text
web/src/
  main.tsx                    React 마운트와 스타일 진입점
  app/
    App.tsx                   최상위 화면 선택, 세션과 화면 연결
    AppChrome.tsx             상단 바와 플레이 안내
    FloorOverlay.tsx          기존 층 전환 오버레이
  game/
    useGameSession.ts         WASM 초기화·시작·복원·명령·적 조회
    useRunStorage.ts          저장·해금·개발자 설정·강화 이력
    useEnemyTurn.ts           적 워커 실행과 오래된 결과 차단
    useGamePresentation.ts    확정 상태를 표시 상태로 넘기는 지점
    inputState.ts             입력 모드, reducer, 공통 입력 정책
    useGameInput.ts           클릭·드롭 의도 해석, 엔진 명령 전송
    useBoardDrag.tsx          포인터 드래그와 드롭 표시
    combatPlan.ts            전투 이벤트를 화면 재생 단계로 변환
    statusVisuals.ts         상태 변화와 발동의 시각 표시
  screens/
    HomeScreen.tsx            메인 메뉴
    GameScreen.tsx            원정 화면 조립, 현황·보상 오버레이 관리
    BattleScreen.tsx          전투 보드·손패·정보 패널 배치
    RestScreen.tsx            휴식 및 보상 강화 화면
    OutcomeScreen.tsx         상점·이벤트·보물·승리·패배 화면
  board/
    ChessBoard.tsx            64칸 보드와 렌더링 슬롯
    RunBoard.tsx              전투·휴식·강화 표시를 보드에 연결
    BoardPiece.tsx            기물 및 상태 배지
    TargetPreview.tsx         이동·포획·능력·칸 효과 표시
    CombatEffects.tsx        이동·사격·갈고리 등 애니메이션
    useBoardAnnotations.ts    우클릭 표식 및 드래그 화살표
  components/
    BattleHeading.tsx         전투·휴식 공통 제목과 턴 표시
    CombatResources.tsx       마나·포탄량 등 전투 자원 표시
    EnemyIntentPanel.tsx      적 행동 예고 표시
    InventoryPanel.tsx        전투·보상·원정 소모품 목록과 대상 선택
    PieceInspector.tsx        선택한 기물의 정보와 능력 버튼
    PieceInspectionScreen.tsx 기물 상세 검사 화면
    pieceInspectionData.ts    Rust presentation·상태 기반 검사 뷰 조립
    pieceInfo.ts              Rust presentation 기반 행마·특수능력 요약
    MovementVisualizer.tsx    도감·검사용 행마 미리보기 보드
    CardHand.tsx              손패 및 카드 선택 전달
    ActionHint.tsx            대상 선택 안내·확인·취소
    RelicList.tsx             유물 목록
  simulator/                  전투 시뮬레이터의 별도 진입점과 설정
  expedition-debugger/        원정 디버거의 별도 진입점과 조사 화면
  styles/                     책임별 스타일, 기존 cascade 순서 유지
  style.css                   순서가 명시된 CSS import 진입점
```

`SquadSelection`, `ActMap`, `BattleRewards`, `Compendium`, `PieceSandbox`, `UpgradeTree` 등 화면별 컴포넌트는 `web/src/`에 있고, 공통 전투·휴식 화면은 `screens/`에서 조립한다.

흐름은 **화면 → 입력 컨트롤러 → 게임 세션/WASM → 확정 Snapshot → 표시 계층 → 화면**이다. 렌더링 컴포넌트는 `WebGame`을 참조하지 않는다. 기물 테스트장은 별도의 `WebSandbox`와 입력 로직을 사용하며 `ChessBoard`·`BoardSquare` 등의 표현 컴포넌트를 공유한다. 시뮬레이터와 원정 디버거는 별도 페이지에서 같은 `WebGame` 규칙을 사용한다.

## 게임 모드 세션과 능력 기반 UI

부대 선택은 WASM의 `catalog()`에서 등록된 모드 목록을 읽는다. `WebGame.start_game_mode(gameMode, seed, floor, progress, format)`로 세션을 시작한다. `gameMode`는 등록된 부대 식별자이고 `format`은 `campaign` 또는 `endless`다. 원정과 전투의 최상위 화면에는 `data-game-mode`와 `data-has-cards`가 설정된다. [세션 시작](../../web/src/game/useGameSession.ts) · [WASM API](../../crates/chesslayer-web/src/lib.rs)

공용 화면은 부대 ID(`"avenger"`) 문자열로 분기하지 않고 스냅샷이 선언하는 기능 플래그(`capabilities`)와 자원·목록 필드로 구동한다.

- `capabilities`: `has_cards`(손패 `CardHand` 표시), `can_end_turn`(수동 턴 종료 버튼 표시), `uses_mana_movement`(마나 기반 행마 안내), `uses_move_rights`(행마권 표시), `has_inventory`(소모품 사용 여부).
- `resources.mana`와 `moves[].mana_cost`: 활성화된 마나량·회복 정책(`CombatResources.tsx`)과 합법 행마별 마나 비용(`data-mana-cost`)을 렌더링한다.
- `inventory`: [`InventoryPanel.tsx`](../../web/src/components/InventoryPanel.tsx)가 전투·지도·보상 등 허용 단계에서 소모품 보유량과 대상 풀을 표시하고 `use_item` 명령을 전송한다.
- `reward_offers`: [`BattleRewards.tsx`](../../web/src/BattleRewards.tsx)가 카드·유물·모드 전용(`custom`) 보상 후보의 수령 상태와 가용 여부를 렌더링하고 `claim_reward_offer`로 ID를 전달한다. `can_continue_reward`와 `can_claim_upgrade`로 진행·강화 버튼을 제어한다.

복수귀의 카드 상태는 `Snapshot.mode_state.cards`에 들어간다. `Snapshot.mode_state.custom`은 부대 전용 영구 상태 또는 모드 정의의 `snapshot_view`가 계산한 조회값을 담는다. 전용 조회 상태가 없는 모드는 `mode_state`를 생략한다. 기존 최상위 `mana`와 `mode_state.cards.mana`는 같은 전투 자원의 호환용 조회 값이다. [Rust 스냅샷](../../crates/chesslayer/src/game/snapshot.rs) · [TypeScript 타입](../../web/src/types.ts)

모드 전용 명령은 공용 `dispatch`에 `{ type: "mode", game_mode: "avenger", command: { type: "play_card", id: 1 } }`처럼 전달한다. Rust가 활성 모드와 요청의 식별자를 대조하고 해당 모드의 처리기가 내부 명령을 검증한다. 기존 복수귀 UI와 저장 이력은 최상위 `play_card` 등 기존 형식으로도 동작한다. 신규 부대 UI는 `mode_state.custom`과 TypeScript `ModeCommand` 타입을 통해 같은 경로를 사용할 수 있다. [명령 디스패치](../../crates/chesslayer/src/game.rs)

기물·능력의 표시 메타데이터는 Rust([`content/pieces/presentation.rs`](../../crates/chesslayer/src/content/pieces/presentation.rs))가 단일 진실 원천(SSOT)이다. 과거 프론트엔드 중복 카탈로그(`pieceAbilityCatalog.ts`)는 제거되었으며, [`pieceInfo.ts`](../../web/src/components/pieceInfo.ts), [`pieceInspectionData.ts`](../../web/src/components/pieceInspectionData.ts), [`PieceInspector.tsx`](../../web/src/components/PieceInspector.tsx), [`Compendium.tsx`](../../web/src/Compendium.tsx)는 모두 스냅샷·도감 응답의 `presentation`, `active_ability_info`, `movement_override`, `rolled_movement`를 그대로 표시한다.

`pieces[].kind`와 `key`는 기물의 종류를 식별하고 `layer`는 현재 형태를 나타낸다. 전투판과 테스트장은 `image_key`와 진영을 `PieceImage`에 전달해 SVG를 선택한다. `movement`는 레이어의 Chesssembly 소스를 제공하며 명시적 네이티브 레이어는 `null`을 반환한다. `can_act`는 레이어와 행동 불능 상태를 반영한다. 합법 이동 및 능력 대상은 엔진이 계산한 `moves`와 `abilities`를 사용한다. `next_battle_pieces`는 새 전투의 초기 레이어를 표시한다. 신성의 알 카운트다운은 `hatch_turns_remaining`을 읽는다. [기물 이미지](../../web/src/PieceImage.tsx)

브라우저 슬롯은 정규 원정과 무한 원정에 하나씩 있다. v32 저장에는 `game_mode`, 원정 형식 `mode`, 모드가 선언한 경우 `mode_revision`이 기록된다. 브라우저는 `WebGame.can_resume`과 `WebGame.resume_problem`으로 재개 가능 여부와 안내 문구를 받아 온다. 성공적으로 이어한 v23–31 복수귀 저장은 v32로 갱신한다. 도감과 테스트장에는 등록된 모드와 전역 기물 레지스트리 조회 경로가 제공된다. [저장 슬롯](../../web/src/game/useRunStorage.ts) · [저장 호환](ARCHITECTURE.md#저장과-호환성)

## 입력 상태

`InputState`는 `idle`, `piece`, `enemy`, `ability`, `card`, `item`, `promotion`, `rest`의 판별 유니언이다. 기물 선택 모드는 엔진의 `moves`를 이동 대상으로 사용한다. 카드 모드 안에 선택 순서, 복수 대상, 기물별 강화 경로와 현재 강화 대상을 보존하고, 능력 모드 안에 대상 목록과 hover를, 소모품 모드(`item`) 안에 선택한 소모품 ID를 보존한다. 모드 전환 시 다른 모드의 데이터가 남지 않는다.

`useGameInput`은 클릭·확인·취소와 드롭 의도를 해석한다. `useBoardDrag`는 포인터 위치, 대상 표시, 잘못된 드롭의 복귀 등 시각 처리를 소유한다. 대상과 이동의 합법성은 엔진의 `moves`, `targets`, `abilities`, `effect_choice`를 사용하며, 전투 판정을 재구현하지 않는다. 엔진이 명령을 거절하면 오류를 표시하고 선택을 유지한다. 명령 성공, 워커 응답, 새 원정과 복원 시 선택을 초기화한다.

`inputPolicy`는 모달·표시 대기·승격·턴·엔진 효과 선택에 따른 입력 허용을 결정한다. 적 턴에는 기존의 적 기물 정보 조회를 허용하되 플레이어 명령은 차단한다. 원정 현황을 닫으면 선택을 보존하며, 일반 Esc는 선택을 취소한다. 보상 강화에서 Esc는 보상 화면으로 돌아간다. 원정 지도·결과 화면의 명령도 `GameScreen`에서 모달과 표시 대기를 확인한다.

## 표시 계층과 애니메이션

- `useGameSession`이 엔진에서 확정한 `snapshot`을 보관한다.
- `useGamePresentation`은 층 전환이나 전투 애니메이션 동안 `displayState`의 반영 시점을 조절한다. `presentationBusy`는 이 동안 사용자 입력을 제한한다.
- [`combatPlan.ts`](../../web/src/game/combatPlan.ts)가 `action_resolved`, `shotgun`, `chain_pull`을 화면 재생 단계로 변환한다. 명중·가호·효과 범위는 엔진에서 확정한 값이다. 연이어 갈고리 이동이 발생하면 이벤트 순서대로 화면 전용 기물 배치를 구성하고 마지막에 확정 스냅샷을 표시한다.
- [`statusVisuals.ts`](../../web/src/game/statusVisuals.ts)는 상태 ID·중첩량의 변화와 `status_triggered` 이벤트를 표시한다. `TargetPreview.tsx`는 칸 효과 ID·잔여 라운드를 사용한다. `ChessBoard`가 칸 → 경로 → 기물 → 주석 → 효과 슬롯 순서로 그린다.

저장 슬롯에는 명령 실행 직후의 엔진 기록을 사용한다. 화면 재생 단계와 애니메이션은 입력 및 적 Worker 시작을 지연할 수 있으며, 접근성의 동작 감소 설정을 존중한다. [세션과 저장](../../web/src/game/useGameSession.ts) · [적 Worker](AI_SEARCH.md#worker와-재생)

## 은신비숍의 공개 상태

엔진은 현재 보드에서 플레이어 기물의 기본 행마로 시야를 계산한다. 슬라이더는 첫 점유 칸까지, 점프는 착지 칸, 폰은 전방 대각선 두 칸을 본다. 이 범위는 양쪽 턴에 적용되며 이동이나 점유 변경 직후 다시 계산된다. 특수능력의 대상·효과 범위와 행동권은 시야 계산에서 제외한다. [시야 계산](../../crates/chesslayer/src/battle/fog.rs)

`Snapshot.pieces`의 `stealth_bishop`는 일반 적 기물로 렌더링하고 같은 `cell`로 `inspect_enemy(cell)`을 호출할 수 있다. 가려진 비숍의 동일한 `id`는 좌표 없는 `concealed_enemies`에 나타난다. 공개·재은신은 연속 스냅샷의 목록을 비교해 처리한다. 경계를 넘는 행동은 확정 스냅샷으로 표시하며, 보이는 피격 결과가 있으면 `concealed_impact`를 재생할 수 있다. 양쪽 끝과 경로가 보이는 이동은 기존 `action_resolved`로 재생한다. [스냅샷과 조회](../../crates/chesslayer/src/game/snapshot.rs)

Worker와 저장 이력은 공개 상태와 무관하게 은신비숍 이동에 `enemy_piece_step_selected`의 `piece_id`와 `index`를 사용할 수 있다. 좌표 기반의 이전 명령도 재생된다. Rust에서는 `cargo test --locked -p chesslayer --test simulator stealth_bishop`로 가림·공개, 착지·폰 시야, 재은신과 피격 이벤트를 확인한다. 브라우저 검증에서는 `npm run wasm --prefix web`으로 엔진을 반영한 뒤 복수귀 전투 시뮬레이터에서 `e8 → b5 → d3 → b5` 순으로 이동시켜 은신·공개·재은신과 칸 조회를 확인한다. [적 턴 명령](../../crates/chesslayer/src/game/enemy_turn.rs)

## 적 행동 예고

스냅샷의 최상위 `enemy_intents`는 남은 적 행동 예고를 실행 순서대로 담는 배열이다. 전투 밖에서는 빈 배열을 반환한다. 원정, 전투 시뮬레이터, 원정 디버거에서 같은 스냅샷을 사용한다. `WebGame.snapshot()`과 성공한 `WebGame.dispatch()`는 Rust의 `Game::snapshot()`을 JSON으로 반환한다. [WASM 어댑터](../../crates/chesslayer-web/src/lib.rs) · [TypeScript 타입](../../web/src/types.ts)

```ts
type EnemyIntent =
  | { type: "move" }
  | { type: "ability"; ability: string; name: string }
  | { type: "wait" };
```

| `type` | 표시할 내용 |
| --- | --- |
| `move` | 일반 행마 |
| `ability` | 능력 표시 이름 `name`. `ability`는 `boss_shot`처럼 능동 능력 명령에 쓰는 식별자다. |
| `wait` | 대기 |

예고의 공개 범위는 행동 유형과 능력 식별자·표시 이름이다. 실제 행마와 능력 사용이 끝나면 실행된 기물, 도착 칸, 포획·능력 대상, 경로와 효과 범위를 `combat_events`에서 확인할 수 있다. 기존 `boss.plan`과 `boss.plans` 호환 필드에는 각각 `null`과 `[]`가 전달된다.

플레이어에게 표시할 목록은 애니메이션과 상태 갱신이 맞도록 `displayState.enemy_intents`에서 읽는다. 목록 순서대로 렌더링하고, `ability` 항목의 이름은 엔진이 보낸 `name`을 표시한다. 첫 전투 스냅샷부터 받을 수 있으며 새 플레이어 턴이 열릴 때 갱신된다. 같은 플레이어 턴 안에서는 이동, 카드 사용 등으로 새 스냅샷이 도착해도 예고 값이 유지된다. 적이 슬롯을 처리하면 그 슬롯이 배열에서 빠진다. 마지막 슬롯에 이어지는 효과 선택이 남아 있는 동안에는 전투 중에도 빈 배열이 올 수 있다. [화면 상태 반영](../../web/src/game/useGamePresentation.ts)

적 턴에는 Worker가 저장 기록을 복원한 뒤 `recommend_enemy_battle()`을 호출한다. 이때 현재 상태에서 실행할 수 있는 예고 슬롯의 명령을 받는다. 실행할 행동이 없으면 추천이 `null`이고, 기존 `enemy_step_selected`의 빈 선택을 보내면 엔진이 그 슬롯을 처리한다. [Worker](../../web/src/enemyWorker.ts) · [적 턴 인계](../../web/src/game/useEnemyTurn.ts)

## CSS

`style.css`의 import 순서가 cascade의 일부다. 공통 반응형 규칙과 각 화면의 후속 규칙을 수정할 때 같은 선택자가 적용되는 순서를 확인한다.

## 검증

입력, 드래그, 전투 애니메이션이나 상태 표시를 수정하면 해당 웹 테스트와 화면을 확인한다. 카드 없는 마나 모드에서 `capabilities`, `resources.mana`, `moves[].mana_cost`, `inventory`(`InventoryPanel.tsx`), `reward_offers`의 공용 화면 동작은 [`web/tests/mode-capabilities.spec.ts`](../../web/tests/mode-capabilities.spec.ts)로 검증한다. 전체 실행 범위는 [테스트 정책](../development/TESTING.md)을 따른다. [UI 구조 개편 당시의 검증 기록](../archive/REFACTOR_VALIDATION.md#ui-구조-개편-당시의-검증-기록)
