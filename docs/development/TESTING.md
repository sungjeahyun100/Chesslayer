# Chesslayer 테스트 정책

## 변경 범위에 맞는 검증

| 작업 | 기본 검증 |
| --- | --- |
| 문서·AI 개발 환경 수정 | 변경 내용, 상대 경로·앵커, 설정 문법과 스킬 구조 확인 |
| UI·CSS 수정 | 웹 프로덕션 빌드와 해당 화면 직접 확인 |
| 콘텐츠 추가·밸런스 수정 | 등록 정합성과 영향받는 규칙의 대표 사례 확인 |
| 엔진 버그 수정 | 버그를 재현하고 관련 Rust 테스트 실행 |
| 공통 엔진 구조 변경 | 해당 공통 경로를 사용하는 Rust 회귀 테스트 실행 |
| 저장 상태·형식 변경 | 영향받는 상태의 왕복 테스트 추가 또는 보강, 호환성 경계 확인 |
| 대규모 리팩토링 | 영향받는 계층을 함께 실행해 연결 확인 |
| 정식 출시 | Rust 전체 테스트·Clippy, 프로덕션 빌드, 전체 웹 테스트 |

문서·AI 개발 환경만 바뀐 경우 실행 파일이 있는 환경에서 관련 CLI 동작을 확인할 수 있다. 네온의 지침 인식과 저장소 분석은 AI 온보딩의 읽기 전용 검증 절차를 참고한다. 변경과 무관한 게임 빌드와 테스트는 생략한다. [Antigravity CLI 검증 절차](AI_ONBOARDING.md#읽기-전용-검증)

결과가 유효한 검증은 재사용한다. 마지막 검증 이후 입력 코드·의존성·설정이 바뀐 범위만 다시 확인한다. 성능 벤치마크는 성능 변경을 비교하거나 성능 회귀를 조사할 때 실행한다.

## 무엇을 어디서 검증하는가

- **Rust**에서 Chesssembly 문법과 행마, 전투 승패, 카드·유물·기물 효과, 상태이상의 발동과 만료, 비용·실패 명령의 원자성, 전투·층 전환, 저장 복원과 콘텐츠 등록을 검증한다. 같은 실행 경로는 공통 불변식과 대표 사례로 확인한다.
- **웹**에서 입력이 엔진 명령으로 이어지는지, WASM 상태가 화면에 반영되는지, 화면 전환·애니메이션 중 입력 잠금·Worker 응답·저장 재개가 동작하는지 확인한다. 규칙별 수치와 경우의 수는 Rust에서 다룬다. 문구·배치·스타일은 영향받는 화면과 화면 크기에서 직접 확인한다.
- **상태 준비**에는 전투 시뮬레이터의 덱·유물·상대 설정과 원정 디버거의 노드·보상·로스터 설정을 사용한다. 일반 원정 시작·저장·재개 자체를 검사할 때는 게임 메뉴로 진입한다. 웹 테스트는 같은 제품 UI와 엔진 명령을 사용한다.

기존 테스트로 확인할 수 있는 변경은 그 테스트를 먼저 사용한다. 새 테스트는 새로운 핵심 규칙, 재발 가능성이 높거나 재현이 어려운 버그, 저장 손상·진행 불능 위험, 여러 시스템이 공유하는 로직, 또는 반복 수동 확인 비용이 유지 비용보다 큰 경우에 추가한다. 밸런스 수치·편성표·카드 설명을 그대로 복사해 기대값으로 삼지 않는다. 폐기된 부대의 테스트는 삭제하거나 기능별로 통합하되, 현행 기물의 행마·능력과 상태 저장 왕복 검증은 유지한다.

## 저장 변경의 왕복 검증

저장 필드·태그·상태를 추가하거나 바꿀 때는 해당 값이 실제로 설정된 상태를 기존 테스트에 추가하거나 새 사례로 작성한다. 엔진 명령이나 디버거 API로 상태 `G`를 만든 뒤 쓰기 형식으로 내보내고 복원한 `G′`의 재수출 값과 스냅샷을 비교한다. 그 상태에 유효한 다음 명령 `a`를 양쪽에 적용해 `T(G, a) ≡ T(G′, a)`를 확인한다. 영향받는 난수, 대기 선택 및 예고의 순서와 커서까지 확인하고, 거부 경로가 바뀌면 같은 오류와 상태 불변도 검사한다. 직전 연출에만 쓰는 상태는 비교에서 제외한다. [엔진 저장 테스트](../../crates/chesslayer/tests/save_state.rs) · [왕복 검증 계약](../roadmap/SAVE_STATE_DESIGN.md#왕복-검증)

형식 계약은 `schema_version`, 같은 상태의 해석·복원과 이후 명령 결과는 `ruleset_id`를 기준으로 검토한다. 상수를 변경하면 불일치한 헤더가 거부되는지 확인한다. 슬롯 처리나 복원 오류가 바뀌면 브라우저에서 안내, 원본 슬롯 보존, 계정 진행도·최고 기록의 독립 보존을 확인한다. 과거 명령 이력을 재생하는 검증은 신규 콘텐츠 개발에 요구하지 않는다. [형식과 호환성 판정](../roadmap/SAVE_STATE_DESIGN.md#형식과-호환성-판정)

## 로컬 실행

모든 명령은 저장소 루트 기준이다. Rust 대상과 테스트 이름으로 실행 범위를 좁힐 수 있다.

| 확인할 변경 | 명령 예시 |
| --- | --- |
| Chesssembly 문법·행마 계산 | `cargo test -p chessembly` |
| 전역 기물·SVG·부대 테크트리·층 풀 계약 | `cargo test -p chesslayer --test content_contracts` |
| 콘텐츠 등록·DSL 파싱·도감 연결 | `cargo test -p chesslayer --test content` |
| 편성과 적 로얄 선정 | `cargo test -p chesslayer --test encounters` |
| 비용 부족과 실패 시 원상 보존 | `cargo test -p chesslayer --test avenger resources_exhaustion_and_failure_rollback` |
| 엔진 저장 상태와 다음 행동의 동등성 | `cargo test -p chesslayer --test save_state` |
| 웹 어댑터의 상태 저장·복원 | `cargo test -p chesslayer-web --lib save_tests` |
| 브라우저 저장 호환성과 계정 진행도·최고 기록 보존 | `npm run test:e2e --prefix web -- tests/save-compatibility.spec.ts` |
| 적 AI Worker와 메인 스레드의 탐색 일치 | `npm run test:e2e --prefix web -- tests/enemy-worker.spec.ts` |
| 부대 능력 플래그(`capabilities`)·마나·소모품·보상 UI 계약 | `npm run test:e2e --prefix web -- tests/mode-capabilities.spec.ts` |
| 카드 드래그 입력 | `npm run test:e2e --prefix web -- tests/drag-drop.spec.ts` |
| 게임·시뮬레이터·원정 디버거 스모크 | `npm run test:smoke --prefix web` |

### 콘텐츠·UI 계약 테스트

- [`crates/chesslayer/tests/content_contracts.rs`](../../crates/chesslayer/tests/content_contracts.rs): 전역 기물 레지스트리의 ID·키 유일성과 모든 모드의 레지스트리 공유, 부대별 `tech_tree` 비순환성과 시작 로스터 도달 가능성, 모든 캠페인 층의 일반·엘리트·보스 풀과 적 기물 등록 여부, 전역 기물·레이어 `image_key`별 SVG 파일 존재 여부를 검증한다. 기물·테크트리·조우·부대를 추가하거나 수정했을 때 가장 먼저 실행한다.
- [`web/tests/mode-capabilities.spec.ts`](../../web/tests/mode-capabilities.spec.ts): 카드 없는 마나 기반 모드에서 공용 화면이 부대 ID 하드코딩 없이 `capabilities`, `resources.mana`, `moves[].mana_cost`, `inventory`([`InventoryPanel.tsx`](../../web/src/components/InventoryPanel.tsx)), `reward_offers`만으로 동작하는지 검증한다. 공용 전투·보상·인벤토리 UI나 스냅샷 능력 계약을 바꿨을 때 실행한다.

웹 패키지와 WASM의 최초 준비는 [빌드와 배포](experimental-deployment.md#로컬-빌드)를 따른다. Playwright용 Chromium은 `(cd web && npx playwright install chromium)`으로 설치한다. 설치된 Chrome을 쓰려면 `CHESSLAYER_CHROME=/usr/bin/google-chrome`을 테스트 명령 앞에 붙인다. 테스트는 로컬 HTTP 서버와 브라우저를 실행한다.

`web/src/wasm/`의 바인딩과 WASM이 없거나 그 생성에 쓰인 Rust 라이브러리·의존성·도구 체인·빌드 설정이 바뀌었을 때 `npm run wasm --prefix web`으로 갱신한다. 웹 전용 변경과 Rust 테스트만 바꾼 경우에는 유효한 기존 생성물을 사용한다. `npm run build --prefix web`은 TypeScript 검사와 Vite 프로덕션 빌드를 수행한다.

스모크는 새 원정의 전투 진입·저장 재개, 시뮬레이터의 카드 사용·이동·적 Worker 응답, 디버거의 보상·지도 전환과 전투 상태 복원을 확인한다. 프로덕션 빌드 직후에는 `CHESSLAYER_PREVIEW=1 npm run test:smoke --prefix web`으로 실제 배포 번들을 확인할 수 있다. 전체 웹 테스트는 소스 모듈을 직접 검사하는 사례도 포함하므로 기본 개발 서버에서 실행한다.

## CI와 정식 출시

저장소 문서와 AI 개발 환경 파일만 바뀌면 워크플로의 자동 빌드·테스트·배포 경로 필터에 걸리지 않는다. Rust 코드·매니페스트·의존성이 바뀌면 PR과 배포 브랜치 Push에서 네이티브 Rust 테스트를 실행한다. 웹 또는 웹에 들어가는 엔진이 바뀐 PR에서는 프로덕션 빌드와 스모크를 실행한다. 웹 준비 단계는 정확히 일치하는 WASM 패키지를 복원하고, 캐시가 없을 때만 실제 WASM과 바인딩을 빌드한다.

정식 출시 검증은 GitHub Actions의 **Rust engine → Run workflow**에서 실행한다. Rust 전체 테스트·Clippy와 웹 프로덕션 빌드·전체 Playwright가 실행된다. 스모크는 배포 번들에서, 나머지 웹 테스트는 개발 서버에서 한 번씩 실행한다. 작업공간 전체의 포맷 확인은 선택할 수 있다. 로컬에서는 위 웹 준비 후 다음 명령을 사용한다.

```sh
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
npm run build --prefix web
CHESSLAYER_PREVIEW=1 npm run test:smoke --prefix web
npm run test:e2e --prefix web -- --grep-invert @smoke
```

`develop`은 공개 GitHub Pages, `version/v*`·`hotfix/**`는 Cloudflare Pages에 배포한다. 수동 출시 검증과 사이트 배포는 독립적으로 실행한다. [빌드·배포와 테스터 접근 설정](experimental-deployment.md)

프로토타입 시절의 기보, 명령, 실행 결과는 별도 기록에서 확인할 수 있다. [프로토타입 검증 기록](../archive/PROTOTYPE_TEST_HISTORY.md)
