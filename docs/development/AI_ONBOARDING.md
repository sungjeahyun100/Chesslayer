# Chesslayer AI 온보딩

Chesslayer는 체스 행마와 덱 구성, 기물 강화, 분기 원정을 결합한 로그라이크다. 초기 프로토타입에서 여러 부대를 검증한 뒤 v1.0.0 플레이어 콘텐츠를 복수귀 부대로 정리했다. 이전 부대의 플레이어 카드 풀을 제거한 뒤에도 기물 정의·능력·강화와 몬스터의 참조는 유지한다. v1.0.0 개발 브랜치에는 도감, 전투 시뮬레이터, 원정 진행 디버거, 콘텐츠·전투·AI·표시 책임을 나눈 리팩토링이 포함된다. [현재 플레이 범위](../../README.md) · [개발 이력](../archive/README.md)

## 설계 결정

| 결정 | 작업에 미치는 영향 |
| --- | --- |
| Rust가 전투와 원정의 규칙·표시 메타데이터를 소유한다 | 플레이어·AI·시뮬레이터가 같은 명령 경로를 공유한다. 기물·능력 표시 정보도 [`content/pieces/presentation.rs`](../../crates/chesslayer/src/content/pieces/presentation.rs)가 단일 진실 원천(SSOT)이다. WASM은 명령·조회·저장 경계이고 React는 `capabilities`·자원·목록 기반으로 입력과 표현을 담당한다. |
| 체섬블리와 게임 규칙 사이에 경계를 둔다 | 행마 표현식, 공통 보드와 액션은 체섬블리가 담당한다. 비용, 상태, 승패, 보상 및 콘텐츠 고유 효과는 Chesslayer에서 다룬다. |
| 전역 기물 레지스트리와 부대 테크트리를 분리한다 | 모든 기물은 [`content/pieces/`](../../crates/chesslayer/src/content/pieces/mod.rs)에 1회 정의한다(`PieceDefinition`은 `upgrades`·`required_owned`를 갖지 않음). 부대별 시작 로스터·강화 테크트리(`tech_tree.rs`)·조우·전투·상점·보상 규칙은 [`modes/`](../../crates/chesslayer/src/modes/mod.rs)에서 독립 선언한다. |
| 예외적 무거운 기믹만 `battle/specials/`에 격리한다 | 일반 능력은 선언형 `AbilityDefinition`과 공용 엔진 API로 조합한다. 보드 구조·턴 규칙·고유 상태를 건드리는 예외 기믹만 [`battle/specials/`](../../crates/chesslayer/src/battle/specials/mod.rs)(`avenger.rs`, `boss.rs`, `phoenix.rs`, `monopiece.rs`)에 둔다. |
| 상태·효과를 구조화해 UI에 전달한다 | 전투 이벤트, 상태 ID, 칸 효과, 소모품(`InventoryPanel.tsx`), 보상 후보와 대상 설명은 스냅샷을 통해 조회한다. 표시 문자열은 명시된 이름 기믹에서만 규칙 입력으로 쓰인다. |
| 저장에 시작 조건과 성공 명령 열을 기록한다 | 현행 저장 형식은 v32(`game_mode` 명시, v23–31 호환 유지)다. 순서·식별자·난수 소비의 변경은 재개와 AI Worker 복원에 영향을 준다. 저장과 리플레이 분리는 검토 중인 별도 설계다. |

[엔진과 상태 흐름](../architecture/ARCHITECTURE.md) · [프론트엔드](../architecture/FRONTEND-ARCHITECTURE.md) · [AI 탐색](../architecture/AI_SEARCH.md) · [계약 테스트와 검증](TESTING.md) · [저장 설계 제안](../roadmap/SAVE_AND_REPLAY_DESIGN.md)

구현 여부는 현재 브랜치의 등록 경로와 실제 실행 코드를 함께 확인한다. 사용자가 확정한 미구현 항목은 결정 근거를 연결한다. 아카이브의 미정 항목과 후속 작업은 당시 맥락으로 읽고, 새 작업으로 채택할 때 사용자 결정을 확인한다.

## Antigravity CLI 시작

Chesslayer에서 네온(Neon)은 Antigravity CLI `1.5.22`와 Gemini 4 Neon (High)을 사용한다. 아래 절차는 이 환경을 기준으로 한다.

1. 저장소 루트의 셸에서 현재 브랜치와 변경, 최근 이력, CLI 버전과 도움말을 확인한다.

   ```sh
   git status --short --branch
   git log -8 --oneline
   agy --version
   agy --help
   ```

2. 같은 위치에서 대화형 세션을 열고 모델과 추론 수준이 Gemini 4 Neon (High)으로 표시되는지 확인한다. 설치나 로그인 안내가 필요하면 공식 시작 문서를 참고한다. [Antigravity CLI 시작 문서](https://antigravity.google/docs/getting-started?tab=cli) · [CLI 명령 레퍼런스](https://antigravity.google/docs/cli/reference)

   ```sh
   agy
   ```

3. 기본 프롬프트를 입력해 프로젝트 지침 인식을 확인한다. [네온 역할과 공통 개발 규칙 확인](#네온-역할과-공통-개발-규칙)

## 프로젝트 지침과 기술 문서

`agy`는 시작 디렉터리에서 저장소 루트까지 작업공간 지침을 탐색한다. Chesslayer 루트의 두 파일은 기본 탐색 대상이다. `AGENTS.md`는 모든 AI 개발 에이전트의 공통 규칙을, `GEMINI.md`는 네온의 역할과 리뷰 방식을 정의한다. [공통 개발 지침](../../AGENTS.md) · [네온 지침](../../GEMINI.md) · [Antigravity 작업공간 규칙](https://antigravity.google/docs/rules/#antigravity-cli)

상세 기술 내용은 문서 인덱스에서 작업에 맞는 항목을 찾아 읽는다. 엔진의 책임과 실행 흐름은 아키텍처, 로컬 검증 범위는 테스트 정책을 따른다. 행마 작업에서는 체섬블리 원문과 구현 대조 노트를 함께 확인한다. [문서 인덱스](../README.md) · [엔진 아키텍처](../architecture/ARCHITECTURE.md) · [테스트 정책](TESTING.md) · [체섬블리 원문](../reference/CHESSEMBLY.md) · [구현 대조 노트](../reference/CHESSEMBLY-NOTES.md)

인수인계 프롬프트에는 대상 브랜치, 변경 범위, 근거 파일, 수행한 검증과 미결 사항을 함께 적는다.

## 읽기 전용 검증

### 네온 역할과 공통 개발 규칙

> 현재 적용 중인 프로젝트 지침에서 네 역할과 개발 규칙을 각각 하나씩 말해줘. 파일은 수정하지 마.

사용자가 Antigravity CLI `1.5.22`와 Gemini 4 Neon (High) 환경에서 이 검증을 수행해 두 지침이 인식되는 것을 확인했다. 다시 확인할 때는 답변의 역할이 `GEMINI.md`의 네온 역할에 해당하고, 개발 규칙이 `AGENTS.md`의 실제 항목과 일치하는지 대조한다.

### 프로젝트 기술 문서 참조

> `docs/README.md`에서 엔진 아키텍처 문서를 찾아 `chessembly`와 `chesslayer-web`의 책임을 각각 한 문장으로 설명해줘. 실제로 읽은 문서 경로를 적어줘. 파일은 수정하지 마.

응답이 문서 인덱스와 아키텍처 문서 경로를 제시하고, 체섬블리의 행마 처리와 공용 타입, 웹 어댑터의 WASM 명령·조회·저장 경계를 구분하는지 확인한다. [엔진 아키텍처](../architecture/ARCHITECTURE.md)

### 실제 코드 분석

> `web/src/game/useGameSession.ts`의 `send`에서 명령이 Rust 엔진까지 어떻게 전달되는지 현재 브랜치의 코드에서 추적해줘. 실제로 확인한 파일 경로와 함수명을 적어줘. 파일은 수정하지 마.

`send`의 JSON 전달, `WebGame::dispatch`의 디코딩과 `Game::dispatch_for_history`를 거쳐 `Game::dispatch`로 이어지는 경로가 응답에 근거와 함께 나오는지 확인한다. [웹 세션](../../web/src/game/useGameSession.ts) · [WASM 진입점](../../crates/chesslayer-web/src/lib.rs) · [이력용 명령 처리](../../crates/chesslayer/src/game/enemy_turn.rs) · [엔진 명령 처리](../../crates/chesslayer/src/game.rs)

기술 문서 참조와 코드 분석은 추가 확인 항목이다. 이번 문서 개편에서는 저장소에서 경로와 근거를 대조했으며 `agy` 프롬프트 실행 결과는 아직 없다.

## 공용 스킬

Antigravity는 작업공간의 `.agents/skills/<이름>/SKILL.md`를 탐색한다. 공식 명령표의 `/skills`는 대화형 세션에서 로드된 스킬을 확인하는 용도다. 아래 스킬 다섯 개의 파일은 저장소에서 확인했으며 `agy`에서 로드되는지는 별도 확인 항목이다. [Antigravity 스킬 문서](https://antigravity.google/docs/skills#antigravity-cli) · [CLI 명령 레퍼런스](https://antigravity.google/docs/cli/reference)

| 공용 스킬 | 요청 예시 |
| --- | --- |
| [chessembly](../../.agents/skills/chessembly/SKILL.md) | 반사 행마의 체인·후보 경로 검토 |
| [battle-engine](../../.agents/skills/battle-engine/SKILL.md) | 포획 뒤 발동 및 턴 종료 순서 추적 |
| [content-design](../../.agents/skills/content-design/SKILL.md) | 새 기물의 강화·보상·편성 등록 지점 검토 |
| [code-review](../../.agents/skills/code-review/SKILL.md) | 상태 소유권과 규칙·저장 회귀 검토 |
| [game-ai](../../.agents/skills/game-ai/SKILL.md) | 특정 편성의 행동 후보와 평가 분석 |

## 기존 Gemini CLI 설정과 명령

- 루트의 두 지침 파일은 `agy`의 기본 탐색으로 인식된다. 기존 `.gemini/settings.json`의 `context.fileName` 등록은 이 절차에서 생략한다. 해당 설정 키와 `.geminiignore`의 적용 여부는 1.5.22에서 확인이 필요하다. [Antigravity 마이그레이션 안내](https://antigravity.google/docs/cli/gcli-migration)
- 기존 `/memory show`와 `/commands list`는 공식 `agy` 명령표에서 확인되지 않았다. 지침 인식은 위 기본 프롬프트로 확인한다. 기존 `/skills list` 대신 공식 명령표의 `/skills`로 스킬 목록을 연다. [CLI 명령 레퍼런스](https://antigravity.google/docs/cli/reference)
- `.gemini/commands/chess/*.toml`에 정의된 `/chess:*` 명령의 자동 탐색과 인자 전달은 1.5.22에서 확인이 필요하다. 리뷰, 버그 분석, 계획, 기물 검토, 변경 내역 작성은 작업 범위를 지정해 일반 프롬프트로 요청할 수 있다.
