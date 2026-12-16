# Chesslayer · v1.0.0

[문서 인덱스](docs/README.md) · [빌드·배포와 테스터 접근 설정](docs/development/experimental-deployment.md)

Rust/WASM과 React로 만든 체스 로그라이크입니다. 메인 허브에서 영구 인벤토리와 시작 포지션을 정비한 뒤 **오프닝**, **폴리**, **모노** 기본 던전 또는 세 던전을 연속으로 공략하는 **크로니클**에 입장할 수 있습니다. 전투에서는 마나를 써서 행마하고 턴 종료 버튼으로 적에게 차례를 넘기며, 포획한 적은 전투 후 영입하고 진화석으로 원정 로스터를 강화합니다.

도감에서 기물의 행마·능력과 강화 경로, 던전별 몬스터 편성과 상태이상을 확인할 수 있습니다.

## 실행

[로컬 빌드 준비](docs/development/experimental-deployment.md#로컬-빌드)를 마친 뒤 저장소 루트에서 실행합니다.

```sh
npm run dev --prefix web
```

브라우저에서 **http://127.0.0.1:5173**을 엽니다. `메인 허브 입장`에서 시작 포지션을 확인·편집한 뒤 `던전 선택` 화면에서 던전이나 크로니클에 입장합니다. 영구 프로필(`chesslayer.profile.v1`)과 진행 중인 원정(`chesslayer.run.v2`)은 브라우저에 분리 저장됩니다. 종료하려면 서버 터미널에서 Ctrl+C를 누릅니다.

### 로컬 전투 시뮬레이터

`npm run dev --prefix web`을 실행하고 **http://127.0.0.1:5173/battle-simulator.html**을 엽니다. 시작 기물의 강화 단계와 전투 상대를 지정해 원정의 전투 규칙을 시험합니다.

전투 화면의 `전투 재시작`은 저장된 초기 상태에서 전투를 다시 시작합니다. `설정으로 돌아가기`와 `전투 상대 변경`은 편집 중인 플레이어 구성을 유지합니다. 승패는 원정과 같은 Rust 엔진에서 판정하지만 보상·해금·원정 저장은 발생하지 않습니다. 적 AI는 Web Worker에서 요청에 담긴 전투 상태를 복원해 다음 행동을 추천합니다. 시뮬레이터 설정과 전투의 초기·현재 상태는 원정과 별도 브라우저 키에 저장되며, `저장된 전투 이어하기`로 재개할 수 있습니다.

정적 빌드에는 `web/dist/battle-simulator.html`과 JS/CSS/WASM 파일이 함께 생성됩니다. `npm run build --prefix web` 후 `npm run preview --prefix web`을 실행해 표시된 주소의 `/battle-simulator.html`로 접속하거나, `web/dist`에서 `python3 -m http.server 8000`을 실행한 뒤 `http://127.0.0.1:8000/battle-simulator.html`을 엽니다. WASM 로딩 때문에 `file://` 방식은 지원하지 않습니다. 별도 백엔드나 데이터베이스는 필요하지 않습니다.

### 로컬 원정 진행 디버거

같은 WASM 빌드와 개발 서버를 실행한 뒤 **http://127.0.0.1:5173/expedition-debugger.html**을 엽니다. 정적 빌드에도 `web/dist/expedition-debugger.html`이 포함됩니다. 전투 시뮬레이터와 독립된 페이지이며, 원정 설정·자동 저장은 `chesslayer.expedition-debugger.*` 브라우저 키에만 기록됩니다. 일반 원정 저장과 해금 기록은 쓰지 않습니다.

기물의 편성·상태, 층·노드, 골드·인벤토리·시드를 정해 시작합니다. 중앙의 게임 화면은 기존 원정 화면과 명령 처리를 사용합니다. `다음 노드 (정상)`과 보상·휴식·상점 선택은 원래 명령을 사용하며, `강제`가 붙은 이동·승패 버튼은 별도 디버그 조작입니다. 강제 승패도 실제 전투 종료 함수로 보상·패배를 처리합니다. 오른쪽에서 엔진 원정·로스터·전투 상태를 읽고, 아래에서 전이 전후 차이와 엔진 처리 순서·검증 결과를 확인합니다.

`JSON 내보내기`에는 설정, 재생 가능한 명령 기록, 전이 스냅샷이 포함됩니다. `JSON 불러오기` 또는 `선택 전이 직전 복원` 후 다른 행동을 수행할 수 있습니다. `반복 실행`은 같은 시드·명령 기록을 재생하고 검증 실패 시 해당 전이의 스냅샷을 내려받게 합니다. 검사기가 구조화된 근거를 얻지 못한 효과 수명과 발동 주체는 미검증 또는 `—`로 표시합니다.

- 지도 아래쪽에 표시된 시작점 중 하나를 선택합니다. 초록색 노드만 이동할 수 있습니다.
- 백 기물 클릭 → 표시된 합법적인 칸 클릭으로 이동합니다.
- 전투 중 적 기물 클릭 → 현재 보드에서 가능한 행마와 기물 정보를 조회합니다. 파란 원은 빈 도착 칸, 빨간 테두리는 포획 대상, 점선은 계산 과정에서 확인된 경유 경로입니다. 다시 클릭하거나 빈 칸·Esc를 누르면 닫힙니다. 조회는 행동이나 저장 기록을 변경하지 않습니다.
- 사격/제물은 기물을 선택한 뒤 특수 능력 버튼으로 사용합니다. 시체 포획과 후속 대상 선택은 보드에서 처리합니다.
- 일반 이동 후에는 `턴 종료`를 눌러 적 차례로 넘깁니다. 캐슬링처럼 턴을 종료하는 효과는 즉시 적 차례로 넘어갑니다.
- 전투 보상에서는 강화 재료를 받고 포획한 기물의 영입을 결정합니다. 휴식에서는 기물을 강화·부활시키거나 영입해 진형을 정비합니다.
- 우측 상단 `원정 현황`에서 다음 전투 진입 배치와 보유 유물을 확인할 수 있습니다. 보유 소모품과 다음 전투 진형도 확인할 수 있습니다. 배치된 기물을 선택하면 강화 내역이 표시됩니다.
- 진행은 이 브라우저에 자동 저장됩니다. 새로고침 후 `저장된 원정 이어하기`로 재개합니다. 이전 스키마/규칙의 원정 저장과 영구 프로필 저장은 덮어쓰지 않고 브라우저에 원본을 보존한 채 안내를 표시합니다.

엔진·WASM 어댑터 또는 빌드 의존성이 바뀌면 `npm run wasm --prefix web`으로 갱신하세요. UI 작업과 Rust 테스트 전용 변경에는 기존 WASM을 사용합니다. React/CSS는 Vite가 즉시 반영합니다. WASM 생성물은 Git에 포함하지 않습니다.

웹 화면의 버전은 `web/package.json`에서 읽습니다. 이후 작은 변경사항을 반영할 때는 `cd web && npm version patch --no-git-tag-version`으로 패치 버전을 올리면 잠금 파일과 화면 표시가 함께 갱신됩니다. 게임 저장 데이터 버전은 별도로 관리합니다.

적 기물 조회는 `Game::inspect_enemy`와 WASM의 `WebGame.inspect_enemy`가 현재 보드를 읽어 반환합니다. 이동 실행은 계속 `Battle::legal_actions`의 턴 검증을 거칩니다. 점선은 Chesssembly가 실제로 기록한 착지점 중 반복 점프나 방향 전환이 확인된 경로에만 표시하며, 순간이동처럼 경유 경로가 없는 행동에는 그리지 않습니다.

적 조회의 규칙은 `cargo test -p chesslayer --test variants enemy_preview`로, 화면의 조회·상세 정보는 `npm run test:e2e --prefix web -- --grep '적 로얄 조회'`로 확인합니다.

프로덕션 빌드에는 준비한 WASM을 사용합니다.

```sh
npm run build --prefix web
npm run preview --prefix web
```

정적 배포 산출물은 `web/dist/`입니다. HTTP 서버를 통해 확인하세요. 첫 WASM 빌드에는 wasm-bindgen CLI 다운로드가 필요할 수 있습니다. 이미 설치한 CLI를 사용한다면 `Cargo.lock`의 `wasm-bindgen` 버전과 일치해야 합니다.

## 구현 범위

공통 명중률과 사격, 약화, 시체·식재료·황충의 축복·허기·광기·죄책감, 탄약과 창고 폭발 같은 기물·적 관련 규칙은 엔진에 유지합니다. 관련 정의는 [유물, 상태이상과 칸 효과](docs/game-design/relics-and-statuses.md)와 [전투 처리](docs/architecture/BATTLE_ENGINE.md)에서 확인할 수 있습니다.

## 코드와 문서

| 경로 | 역할 |
| --- | --- |
| `crates/chessembly` | 기존 DSL 파서·행마 계산과 공통 보드·액션 구현 |
| `crates/chesslayer` | 통합 게임 엔진: 전투, 성장, 유물, AI, 분기 맵·런·보상·휴식 |
| `crates/chesslayer-web` | JSON 명령/스냅샷을 노출하는 얇은 WASM 어댑터 |
| `web` | React + TypeScript + Vite UI와 Playwright E2E |

- [전체 아키텍처와 엔진 상태 흐름](docs/architecture/ARCHITECTURE.md)
- [콘텐츠 정의와 추가 가이드](docs/game-design/README.md)
- [체섬블리 원문](docs/reference/CHESSEMBLY.md)과 [구현 대조 기록](docs/reference/CHESSEMBLY-NOTES.md)
- [공통 개발 지침](AGENTS.md)과 [AI 온보딩](docs/development/AI_ONBOARDING.md)
- [이전 버전의 구현과 검증 기록](docs/archive/README.md)

## 검증

UI·CSS를 수정하면 웹 빌드와 해당 화면을 확인합니다. 핵심 플레이 연결은 `npm run test:smoke --prefix web`으로, 엔진 수정은 관련 Cargo 테스트로 확인합니다. 정식 출시의 전체 검증은 GitHub Actions의 **Rust engine → Run workflow**에서 실행할 수 있습니다. [작업별 검증 및 로컬 실행](docs/development/TESTING.md)
