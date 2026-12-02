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
    PieceInspector.tsx        선택한 기물의 정보와 능력 버튼
    pieceInfo.ts              기존 행마·능력 설명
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

## 입력 상태

`InputState`는 `idle`, `piece`, `enemy`, `ability`, `card`, `promotion`, `rest`의 판별 유니언이다. 기물 선택 모드는 엔진의 `moves`를 이동 대상으로 사용한다. 카드 모드 안에 선택 순서, 복수 대상, 기물별 강화 경로와 현재 강화 대상을 보존하고, 능력 모드 안에 대상 목록과 hover를 보존한다. 모드 전환 시 다른 모드의 데이터가 남지 않는다.

`useGameInput`은 클릭·확인·취소와 드롭 의도를 해석한다. `useBoardDrag`는 포인터 위치, 대상 표시, 잘못된 드롭의 복귀 등 시각 처리를 소유한다. 대상과 이동의 합법성은 엔진의 `moves`, `targets`, `abilities`, `effect_choice`를 사용하며, 전투 판정을 재구현하지 않는다. 엔진이 명령을 거절하면 오류를 표시하고 선택을 유지한다. 명령 성공, 워커 응답, 새 원정과 복원 시 선택을 초기화한다.

`inputPolicy`는 모달·표시 대기·승격·턴·엔진 효과 선택에 따른 입력 허용을 결정한다. 적 턴에는 기존의 적 기물 정보 조회를 허용하되 플레이어 명령은 차단한다. 원정 현황을 닫으면 선택을 보존하며, 일반 Esc는 선택을 취소한다. 보상 강화에서 Esc는 보상 화면으로 돌아간다. 원정 지도·결과 화면의 명령도 `GameScreen`에서 모달과 표시 대기를 확인한다.

## 표시 계층과 애니메이션

- `useGameSession`이 엔진에서 확정한 `snapshot`을 보관한다.
- `useGamePresentation`은 층 전환이나 전투 애니메이션 동안 `displayState`의 반영 시점을 조절한다. `presentationBusy`는 이 동안 사용자 입력을 제한한다.
- [`combatPlan.ts`](../../web/src/game/combatPlan.ts)가 `action_resolved`, `shotgun`, `chain_pull`을 화면 재생 단계로 변환한다. 명중·가호·효과 범위는 엔진에서 확정한 값이다. 연이어 갈고리 이동이 발생하면 이벤트 순서대로 화면 전용 기물 배치를 구성하고 마지막에 확정 스냅샷을 표시한다.
- [`statusVisuals.ts`](../../web/src/game/statusVisuals.ts)는 상태 ID·중첩량의 변화와 `status_triggered` 이벤트를 표시한다. `TargetPreview.tsx`는 칸 효과 ID·잔여 라운드를 사용한다. `ChessBoard`가 칸 → 경로 → 기물 → 주석 → 효과 슬롯 순서로 그린다.

저장 슬롯에는 명령 실행 직후의 엔진 기록을 사용한다. 화면 재생 단계와 애니메이션은 입력 및 적 Worker 시작을 지연할 수 있으며, 접근성의 동작 감소 설정을 존중한다. [세션과 저장](../../web/src/game/useGameSession.ts) · [적 Worker](AI_SEARCH.md#worker와-재생)

## CSS

`style.css`의 import 순서가 cascade의 일부다. 공통 반응형 규칙과 각 화면의 후속 규칙을 수정할 때 같은 선택자가 적용되는 순서를 확인한다.

## 검증

입력, 드래그, 전투 애니메이션이나 상태 표시를 수정하면 해당 웹 테스트와 화면을 확인한다. 전체 실행 범위는 [테스트 정책](../development/TESTING.md)을 따른다. [UI 구조 개편 당시의 검증 기록](../archive/REFACTOR_VALIDATION.md#ui-구조-개편-당시의-검증-기록)
