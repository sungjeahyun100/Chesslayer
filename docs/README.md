# Chesslayer 문서

프로젝트가 처음이면 [게임 소개와 로컬 실행](../README.md), [공통 개발 지침](../AGENTS.md), [AI 온보딩](development/AI_ONBOARDING.md) 순서로 읽는다. 아래 인덱스는 현재 브랜치에서 확인할 기술 설명과 작업 이력을 연결한다.

| 디렉터리 | 역할 | 주요 문서 |
| --- | --- | --- |
| `architecture/` | 엔진·전투·웹·AI의 책임과 실행 흐름 | [전체 및 Rust 구조](architecture/ARCHITECTURE.md), [게임 모드와 영웅 모드 접점](architecture/ARCHITECTURE.md#게임-모드와-원정-형식), [전투 행동과 효과](architecture/BATTLE_ENGINE.md), [프론트엔드](architecture/FRONTEND-ARCHITECTURE.md), [AI 탐색](architecture/AI_SEARCH.md) |
| `reference/` | 체섬블리 문법과 구현 대조, 행마 예제, 에셋 출처 | [체섬블리](reference/CHESSEMBLY.md), [구현 대조](reference/CHESSEMBLY-NOTES.md), [고급 행마 예제 기록](reference/ADVANCED_MOVEMENT.md), [에셋과 출처](reference/ASSETS.md) |
| `game-design/` | 현행 게임 규칙, 등록 소스와 콘텐츠 개발 진입점 | [콘텐츠 인덱스](game-design/README.md), [원정 지도](game-design/ACT_MAP.md), [영웅 이벤트와 UI 연동](game-design/HERO_EVENTS.md), [기물](game-design/adding-pieces.md), [카드](game-design/adding-cards.md), [부대](game-design/adding-characters.md), [유물과 상태이상](game-design/relics-and-statuses.md), [몬스터 편성](game-design/encounters.md), [최종 결전](game-design/final-boss.md) |
| `development/` | 개발·검증·빌드·배포 절차와 온보딩 | [테스트 정책](development/TESTING.md), [빌드와 배포](development/experimental-deployment.md), [AI 온보딩과 주요 결정](development/AI_ONBOARDING.md) |
| `roadmap/` | 개편 계약 현황과 검토 중인 설계 | [정규 원정 개편 기준](roadmap/FLOOR_MONSTER_TEMPLATE.md#정규-원정-개편-기준), [2층 상세 명세](roadmap/FLOOR_TWO_MONSTER_CONTRACT.md), [1층 리워크 베타 계약](roadmap/FLOOR_ONE_BETA_CONTRACT.md), [저장 의존성 조사](roadmap/SAVE_STATE_AUDIT.md), [상태 저장 타입과 복원 계약](roadmap/SAVE_STATE_DESIGN.md), [저장과 명령 리플레이 분리 제안](roadmap/SAVE_AND_REPLAY_DESIGN.md) |
| `archive/` | 완료된 작업, 이전 규칙과 폐기된 플레이어 콘텐츠, 당시 검증 기록 | [아카이브 목록과 분류](archive/README.md) |

Codex와 Antigravity CLI(`agy`)에서 작업하는 네온은 `AGENTS.md`의 공통 개발 지침을 따른다. 네온의 역할과 리뷰 방식은 `GEMINI.md`에 있으며, `agy` 실행과 지침 인식 확인 절차는 AI 온보딩에 있다. [공통 개발 지침](../AGENTS.md) · [네온 지침](../GEMINI.md) · [Antigravity CLI 시작](development/AI_ONBOARDING.md#antigravity-cli-시작)

시험 명령, 로컬 빌드 및 사이트 배포 절차는 위 개발 문서를 기준으로 삼는다. [유물 문서의 이전 경로](RELICS.md)는 소스에 남은 참조를 이력 좌표표로 연결한다.

## 구현과 계획 상태

- **구현됨**은 현재 브랜치의 등록과 실행 경로에서 확인한 내용이다. 정규 3층 원정(1층 선봉대 → 2층 플레인형+아비터 → 3층 모노피스형+신성 불사조 → 최종 결전), 전역 기물 레지스트리·부대별 테크트리 분리, `battle/specials/` 격리, Rust `presentation.rs` SSOT와 `capabilities` 기반 공용 UI가 이에 해당한다. 현행 규칙·데이터는 기술 문서에서 연결한 코드를 기준으로 읽는다.
- **설계 확정 · 미구현**인 [상태 저장 계약](roadmap/SAVE_STATE_DESIGN.md)은 원정 복원과 전투 탐색 입력을 구분한다. 현행 저장은 v32 명령 재생이다.
- **제안 · 보류**는 설계 검토 중이거나 세부 조정이 보류된 항목이다. 독립 리플레이와 정규 2·3층의 단계별 비균등 출현 가중치가 이 상태다.
- **이력**은 완료된 구현·검증이나 이후 바뀐 규칙의 당시 기록이다. 이력에 나온 미래 작업이나 임시 밸런스를 현행 계획으로 승격하려면 별도의 결정이 필요하다.
