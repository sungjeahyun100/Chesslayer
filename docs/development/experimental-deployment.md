# Chesslayer 빌드와 배포

## 로컬 빌드

Rust 1.85 이상, Node.js 20.19+ 또는 22.12+, npm을 준비한다. CI의 웹 준비 단계는 Node.js 24와 stable Rust를 사용한다. 저장소 루트에서 실행한다. [Cargo 작업공간](../../Cargo.toml) · [웹 스크립트](../../web/package.json) · [CI 준비 액션](../../.github/actions/prepare-web/action.yml)

```sh
rustup target add wasm32-unknown-unknown
# wasm-pack을 아직 준비하지 않은 개발 환경에서 한 번 실행한다.
cargo install wasm-pack --version 0.14.0 --locked
npm ci --prefix web
npm run wasm --prefix web
npm run build --prefix web
npm run preview --prefix web
```

`npm run wasm`은 Rust 어댑터를 `web/src/wasm/`에 생성하고, `npm run build`는 TypeScript 검사 후 Vite로 `web/dist/`에 세 진입점을 번들링한다. 로컬 개발은 `npm run dev --prefix web`으로 실행한다. 개발 서버는 기본 `127.0.0.1:5173`이고 프로덕션 확인은 preview가 안내하는 주소를 사용한다. 최초 빌드에서는 wasm-bindgen CLI 다운로드가 필요할 수 있다. 기존 CLI를 쓰는 경우 `Cargo.lock`의 wasm-bindgen 버전과 일치해야 한다.

## 배포 경로

| 브랜치 | 워크플로 | 배포 대상 |
| --- | --- | --- |
| `develop` | [Deploy Chesslayer](../../.github/workflows/pages.yml) | 공개 GitHub Pages |
| `version/v*`, `hotfix/**` | [Deploy Chesslayer experiment](../../.github/workflows/experimental.yml) | Cloudflare Pages 프로젝트 `chesslayer-test` |

두 워크플로는 배포 입력이 바뀐 Push 또는 수동 실행에서 `web/dist/`를 배포한다. 준비 액션은 컴파일러, 빌드 명령, Rust 소스·의존성의 캐시 키가 일치하면 WASM을 재사용한다. 출시에 필요한 범위와 수동 검증은 [테스트 정책](TESTING.md#ci와-정식-출시)에 있다.

## 실험 배포의 구조와 주소

- Cloudflare 워크플로는 `web/dist`를 Pages에 Direct Upload한다.
- 지정된 production branch(기본값 `version/v1.0.0`)의 배포 전에 Cloudflare API로 프로젝트에 해당 브랜치를 설정한다. 배포된 사이트에서 `/`는 게임, `/battle-simulator.html`은 시뮬레이터, `/expedition-debugger.html`은 원정 디버거를 연다. 기본 호스트명은 `chesslayer-test.pages.dev`다.
- 다른 `version/v*` 또는 `hotfix/**` 브랜치에서 배포를 실행하면 같은 프로젝트에 preview가 생긴다. 실제 preview URL은 Pages의 Deployments 화면에서 확인한다.
- 빌드 정보 표시에 쓰이는 값은 GitHub Actions가 설정하는 `VITE_BUILD_BRANCH`, `VITE_BUILD_SHA`와 `web/package.json`의 버전으로 표시된다. 실험 사이트의 브라우저 저장소는 기존 GitHub Pages 사이트와 출처가 달라 서로 분리된다.

## 최초 설정 순서

1. 기존 Cloudflare 계정에서 **Direct Upload** Pages 프로젝트 `chesslayer-test`를 생성한다. Wrangler CLI를 사용하면 `npx wrangler login` 후 `npx wrangler pages project create chesslayer-test --production-branch=version/v1.0.0`이다. 프로젝트의 기존 production branch가 다르더라도 워크플로가 배포 전에 변경한다. Git 연동 프로젝트를 함께 만들지 않는다. GitHub Actions가 빌드와 업로드를 담당한다.
2. Cloudflare Zero Trust의 무료 플랜을 선택한다. Zero Trust > Integrations > Identity providers에서 **One-time PIN**을 추가한다. 테스트에 허용할 이메일 주소를 Access의 Allow 정책에 등록한다. 테스터는 이메일로 받은 코드로 로그인하며 ChatGPT 계정은 필요하지 않다.
3. **첫 게임 배포 전에** Pages 프로젝트 Settings > General에서 `Enable access policy`를 켜고, 생성된 Access 애플리케이션의 Public hostname에서 와일드카드 `*`를 제거해 `chesslayer-test.pages.dev` 원 도메인을 보호한다. 다시 Pages Settings > General에서 `Enable access policy`를 켜 preview 주소 `*.chesslayer-test.pages.dev`도 보호한다. 두 Access 애플리케이션 모두 허용 이메일 정책을 확인한다. 기본 Pages 주소와 preview 주소는 각각 별도로 보호해야 한다.
4. Cloudflare API Tokens에서 이 계정에 대해 **Account > Cloudflare Pages > Edit** 권한을 가진 토큰을 생성한다. 저장소 GitHub Settings > Secrets and variables > Actions에 repository secret `CLOUDFLARE_API_TOKEN`(토큰 값), `CLOUDFLARE_ACCOUNT_ID`(Cloudflare 계정 ID)를 등록한다. 토큰 값은 저장소 파일에 넣지 않는다.
5. 이 변경을 `version/v1.0.0`에 Push한다. GitHub Actions의 **Deploy Chesslayer experiment** 실행에서 `Set Pages production branch`와 `Deploy to Cloudflare Pages`가 성공했는지 확인한다. 로그인하지 않은 브라우저에서 전체 게임, 시뮬레이터, preview 주소가 Access 인증을 요구하는지 확인하고, 허용된 이메일로 로그인해 게임과 전투를 실행한다. 인증 전 게임 파일이나 `.wasm` 파일에 직접 접근할 수 없어야 한다.
6. 실제 URL을 확인한 뒤 [게임 테스트 센터](https://chatgpt.com/space/page_8f7592d6930c8191bff5e8970add253f)의 게임 실행 섹션에 전체 게임과 시뮬레이터 링크를 등록한다. Space 페이지의 접근 권한은 Pages Access 권한과 별도로 관리한다.

Cloudflare의 Direct Upload, Access 설정 절차는 [Pages CI 안내](https://developers.cloudflare.com/pages/how-to/use-direct-upload-with-continuous-integration/), [Pages Access 주의사항](https://developers.cloudflare.com/pages/platform/known-issues/#enable-access-on-your-pagesdev-domain), [One-time PIN 안내](https://developers.cloudflare.com/cloudflare-one/integrations/identity-providers/one-time-pin/)를 따른다.

## 다음 버전 또는 hotfix로 전환

새 브랜치에서 배포를 실행하면 먼저 Access로 보호되는 preview URL에서 검증할 수 있다. 이 preview를 기본 `chesslayer-test.pages.dev` 주소로 올릴 때는 GitHub 저장소의 **Settings > Secrets and variables > Actions > Variables**에 `CHESSLAYER_TEST_PRODUCTION_BRANCH`를 새 브랜치 이름(`version/vX.X.X` 또는 `hotfix/이름`)으로 설정한 후 해당 브랜치에 빌드 입력 변경을 Push하거나 워크플로를 수동 실행한다. 워크플로가 [Update Project API](https://developers.cloudflare.com/pages/configuration/branch-build-controls/#production-branch-control)로 production branch를 바꾼 후 배포한다. 변수를 등록하지 않으면 `version/v1.0.0`이 기본값이다. 이전 브랜치의 preview는 Cloudflare의 배포 보존 기간 내에 별도 URL에서 확인할 수 있다. 테스트 센터의 기본 실행 링크는 도메인이 같으므로 유지된다.

## 배포 방식 선택 당시 검토

실험 배포를 설계할 당시 Space는 링크와 테스트 기록을 공유하는 용도로 검토했다. 다중 파일 Vite/WASM 결과물을 Page 자체에서 실행하거나 GitHub Actions Push를 Sites 배포로 연결하는 절차는 당시 확인되지 않았다. 이 실험 환경은 외부 Pages에서 실행하고 Space에서는 실행 링크와 테스트 기록을 제공한다. [Sites 프로젝트 안내](https://learn.chatgpt.com/docs/sites/creating-a-site), [Space Page 안내](https://learn.chatgpt.com/docs/space/pages)
