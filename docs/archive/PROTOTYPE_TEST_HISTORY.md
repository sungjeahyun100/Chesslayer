# 프로토타입 검증 기록

> 이 문서는 당시 사용한 명령, 기보와 결과를 보존한다. 현재 실행 절차는 [테스트 정책](../development/TESTING.md)을 따른다.

당시 유물 검증은 [신규 유물 5종·좌표·저장 v13 검증](RELICS.md)을 참고하세요. 앞 단계의 검증은 [빈 덱·손패 유지·혼합 보상](DECK_REWARDS.md)에 있습니다. 전투 경계의 검증은 [시작 칸 복귀·호신용품](BATTLE_BOUNDARIES.md)에 있습니다. 이전 절의 기보 경로·명령 수·저장 버전은 당시 기록입니다.

2026-10-23 1차 폴리싱 후 Rust 35개·브라우저 7개를 검증했습니다. 추가한 행마·부활 회귀 2개와 보드 기반 휴식 E2E 2개의 목적·방식·실행 방법은 [폴리싱 검증](POLISHING.md#검증)에 있습니다. 아래 프로토타입/콘텐츠 분리 기록은 이전 작업의 검증 내역입니다.

테스트는 실제 플레이에 영향을 주는 연결 지점에 집중했습니다. 함수별 테스트를 추가하지 않았습니다. **기존 23개 중 제거된 `RuleModule` 연결 테스트 1개를 정리하고 나머지 22개를 유지**, 첫 프로토타입의 핵심 Rust 시나리오 8개를 유지했습니다. 이번 분기 맵 변경에서는 Rust 맵 시나리오 2개를 추가하고 기존 완주 테스트를 새 경로로 갱신했습니다. 브라우저 테스트는 총 5개입니다. 정식 UI에는 테스트 전용 몬스터 선택·상태 변경 도구가 없습니다.

## 실행 순서

저장소 루트에서 아래 순서로 실행합니다. 최초에는 README의 개발 환경 준비와 `npm ci --prefix web`을 완료하세요.

```sh
# 1. 소스 형식과 정적 검사
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings

# 2. 네이티브 Rust 규칙과 원정 연결
cargo test --workspace

# 3. 브라우저용 컴파일과 실제 WASM 생성
cargo check --workspace --target wasm32-unknown-unknown
npm run wasm --prefix web

# 4. TypeScript 검사 및 프로덕션 번들
npm run build --prefix web

# 5. 첫 실행에서만 브라우저 설치 (네트워크 필요)
cd web
npx playwright install chromium
npm run test:e2e
```

설치된 Chrome을 사용할 때는 브라우저 다운로드 대신 다음과 같이 실행할 수 있습니다.

```sh
CHESSLAYER_CHROME=/usr/bin/google-chrome npm run test:e2e --prefix web
```

Playwright가 `127.0.0.1:5173`의 Vite 서버를 자동으로 시작합니다. 해당 포트에서 이 프로젝트가 실행 중이면 재사용합니다. 다른 앱이 같은 포트를 사용하고 있으면 먼저 정리해야 합니다. 네트워크 격리 환경에서는 localhost와 브라우저 실행 권한이 필요합니다. 이 작업 환경에서는 해당 실행 권한을 사용했습니다.

Rust만 빨리 다시 검증하려면 `cargo test -p chesslayer --test prototype`을 실행합니다. 개별 테스트 이름을 명령 끝에 붙이면 해당 시나리오만 실행합니다. Rust 테스트는 독립적이므로 실행 순서에 의존하지 않으며 기본적으로 병렬 실행합니다. 브라우저 테스트는 1 worker로 파일 순서대로 실행하고 매번 새 페이지와 새 원정을 사용합니다.

## 기존 핵심 Rust 테스트 8개

파일: `crates/chesslayer/tests/prototype.rs`. 표의 순서는 읽는 순서이며 테스트 간 데이터를 공유하지 않습니다.

| 이름 / 목적 | 입력과 초기 상태 | 진행·검증 기능 | 예상 결과와 통과 조건 |
| --- | --- | --- | --- |
| `initial_position_moves_ai_and_seed_replay` | 선봉대, 시드 2026으로 동일한 원정 2개와 시작 킹 노드 선택 | 표준 16기 및 e2→e4 합법 후보 확인. e2→e4, d2→d4, 적 2행동을 양쪽에 동일 적용 | 첫 이동 뒤 백 턴, 두 번째 뒤 흑 턴. 적이 실제 이동하고 백 2턴 시작. 양쪽 스냅샷 완전 일치, 가속 발동 기록 존재 |
| `card_cost_validation_ward_and_royal_protection` | 가호 5장과 마나 3인 원정. 별도 보드에 백 킹·룩과 흑 로얄 나이트 | 가호 사용, 마나 소진 후 재사용 거부. 로얄 가호 방어, 해결된 카드 포획 시도, 비포획 양측 로얄 제거 시도, 실제 직접 포획 | 사용마다 마나 1 감소, 턴·행동 유지. 부족 시 스냅샷 불변. 가호는 포획을 막고 소모. 카드의 로얄 제거는 원자적으로 거부, 일반 직접 포획만 승리 |
| `piles_reshuffle_keywords_and_hand_limit` | 시작 덱, 시드 3. 보존·휘발·일반 카드가 있는 별도 손패 | 선천성 첫 손패, 소멸 사용, 턴 종료 키워드, 드로우가 빈 상태의 버림 재셔플, 손패 9장에서 드로우, 새 전투 초기화 | 첫 5장에 청바지. 소멸 재셔플 안 됨. 총 보존/찰나 소멸/가호 버림. 버림에서 다시 드로우. 손패 10장 상한. 새 전투에 영구 덱 10장 복구 |
| `gun_formation_and_non_capture_removal_are_validated` | d5/d4 룩·d3 퀸, d8 적 로얄 퀸, c7 폰·e6 비숍·h8 룩, 총/청바지 손패 | 잘못된 후방 룩 지정 거부 → 앞 룩으로 총 사용 → 청바지 사용 | 거부 시 비용 없음. 총은 마나 3, 턴 유지, c/e 범위 제거, h8 유지. 청바지로 비로얄 메이저 제거. 양측 로얄 생존, 전투 계속 |
| `reward_persistence_counterattack_and_relics` | 수호자 원정, e7 아군 룩/e8 적 로얄 나이트/a4 가호 폰. 별도 비로얄 충돌 | 나이트 포획 → 가호 보상 → 다음 전투. 비로얄 충돌의 호신용품 | 보상 덱 11장과 a4 위치·가호 계승. e8 룩은 다음 적과 역습으로 사망, 적 로얄 유지. 호신용품은 비로얄 적도 제거하고 기록 |
| `rest_upgrade_revive_and_occupied_origin_rejection` | 휴식과 연결된 시작 전투, 죽은 a1 룩/c1 비숍, a1은 아군 나이트가 점유, 일반 폰 생존 | 전투 승리·보상 후 쉼터 진입. a1 룩 부활 거부. 복제 상태에서 폰 강화와 다음 전투, 원래 상태에서 c1 비숍 부활 | 점유된 칸 거부 시 휴식 선택권 유지. 폰 종류가 템페스트로 바뀌고 계승. 빈 초기 위치 c1에 비숍 복원. 선택 후 휴식 종료 |
| `king_death_ends_run_and_no_moves_does_not_win` | e1 백 킹/e8 적 룩 보드, a1 흑 로얄 폰이 전진할 수 없는 별도 보드, 시작 배치 킹 충돌 | 적에게 턴을 넘겨 킹 포획. 막힌 적의 턴 넘김. 킹 역습 충돌 | 킹 포획은 원정 패배·후속 카드 거부. 합법 수 없음은 백 턴으로 전환하며 전투 계속. 역습 사망 이유는 `Counterattack` |
| `seeded_full_run_reaches_boss_victory` | 가짜 상태 없이 선봉대·2026의 정상 새 게임, `fixtures/winning-run.json` | 노드 선택·이동·카드·보상·보물·휴식 명령 26개. 각 흑 턴에 정상 AI 행동 | 보스 전 3승 이상, 덱 13장 이상, 역습 기록, 템페스트 계승, 7개 노드 완료와 보스 직접 포획으로 원정 승리 |

통과 출력은 각 이름 뒤 `ok`, 최종 `8 passed; 0 failed`입니다. 스냅샷 비교 실패는 같은 입력에 다른 상태가 나온다는 뜻이며, 실패 위치의 assert는 해당 표의 통과 조건과 연결됩니다.

기존 `battle.rs`의 6개는 비킹 로얄 승리, 체크와 승패 분리, 킹 사망, 카드 효과의 턴 유지, 역습과 지속 상태를 유지 검증합니다. 이전 킹 역습 테스트의 기대 종료 이유는 새로 구분한 `Counterattack`으로 바꿨습니다. Chesssembly/보드/액션의 기존 16개는 이동 문법, 입력 순수성, 실행 제한, 롤백, 결과 스냅샷을 검증합니다.

## 이번에 추가한 Rust 맵 테스트 2개

파일: `crates/chesslayer/tests/act_map.rs`. 프레임워크 추가 없이 기존 Rust 테스트 러너를 사용합니다. 실행 명령은 `cargo test -p chesslayer --test act_map`입니다. 두 테스트는 독립적이며 순서에 의존하지 않습니다.

| 이름 / 목적 | 입력과 초기 상태 | 순서·검증 기능 | 예상 결과와 통과 조건 |
| --- | --- | --- | --- |
| `seeded_maps_have_branches_merges_and_no_stranded_nodes` | 시드 0~127, 각 시드로 새 ActMap 생성 | 같은 시드 재생성 비교 → 노드별 입출구·다음 단계 연결 검사 → 시작점부터 전체 탐색 → 보스에서 역방향 도달 검사 → 다른 시드 비교 | 시작점 3개에 각각 다음 노드 2개, 보스 1개, 분기 5곳 이상·합류 2곳 이상, 고립/막다른 노드 없음, 모든 노드에서 보스 도달, 휴식·보물·엘리트 존재. 같은 시드 지도 동일, 128개 중 120개 초과가 서로 다름 |
| `traversal_is_validated_and_rewards_preserve_the_generated_map` | 선봉대·2026의 새 원정. 전투 종료만 빠르게 격리하도록 퀸을 로얄 바로 앞에 둔 Rust 테스트 보드 | 먼 노드/잘못된 단계 명령 거부 → 시작 선택 → 전투·보상 중 이동 거부 → 실제 로얄 포획·보상 → 두 갈래를 복제 상태에서 각각 선택 → 보물 수령 → 재수령/옆 경로 거부 | 거부 명령은 스냅샷 불변, 맵 원본 불변, 덱과 생존 위치 유지, 경로 선택에 따라 기록 달라짐, 유물 또는 중복 대체 카드 1개 획득, 현재 완료 노드의 직접 후속 노드만 활성화 |

성공 시 `2 passed; 0 failed`와 종료 코드 0입니다. 첫 테스트의 실패는 생성 그래프의 연결 보장 또는 재현성에 문제가 있다는 뜻입니다. 두 번째 실패는 경로 유효성·노드 완료·보상 수령·맵 유지 중 해당 assert의 조건을 확인해야 한다는 뜻입니다. 이 테스트의 짧은 포획 보드는 테스트 코드 안에서만 생성하며, 아래 완주 테스트는 표준 초기 상태부터 실제 플레이합니다.

## 브라우저 E2E 5개

파일: `web/tests/game.spec.ts`. 실제 Chrome/Chromium에서 실제 WASM을 로드하고 사용자와 같은 버튼·보드 칸을 클릭합니다. 네트워크 응답을 가로채거나 게임 상태를 주입하지 않습니다. 재현용 4개 테스트에서는 브라우저의 새 시드 생성값만 2026으로 고정합니다. 지도 생성·카드·AI는 실제 Rust 엔진을 실행합니다. 별도 무작위 맵 테스트에서는 이 고정도 하지 않습니다.

| 이름 / 목적 | 초기 상태와 순서 | 통과 조건 |
| --- | --- | --- |
| `실제 WASM: 초기 진형, 합법 수, 카드 사용, 적 행동` | 데스크톱 1440×1000. 새 게임 → 선봉대 → 시작 킹 노드 선택 → 가호를 e1 킹에 사용 → e2/e4 이동 표시 확인 → e4, d4로 이동 → 적 행동 대기 | 아군 16기·적 로얄 표시, 손패 5장, 마나 3→2, 행동 2회 유지, 합법 수 표시와 실제 이동, 적 행동 후 백 턴과 마나 3. 브라우저 JS 예외 없음 |
| `모바일 보드와 카드가 화면 안에서 조작된다` | 390×844. 새 게임 → 수호자 → 시작 킹 노드 선택 → e2 선택 | e3 합법 이동 표시. 페이지 전체의 가로 넘침 없음. 손패 내부의 가로 스크롤은 허용 |
| `생성된 맵을 유지하며 분기·합류·보물·엘리트·휴식·보스까지 완주` | 정상 새 게임 → `winning-run.json` 26개 명령을 UI 클릭으로 재생. 매 지도 복귀 시 전체 노드·연결 비교. 첫 전투 중 지도 열기·닫기도 실행 | 시작점 3개, 그래프 불변, 현재 노드 표시·후속 노드만 활성화·재방문 불가, 분기 선택 2회 이상·합류 2회 이상, 5개 유형 모두 실제 방문, 총 7노드 완료·역습 기록·보스 승리, JS 예외 없음 |
| `새 원정마다 다른 전체 맵과 모바일 경로 선택` | 390×844, 실제 무작위 시드로 수호자 원정 2회 시작, 두 전체 맵 비교 후 시작점 클릭 | 두 맵이 서로 다름. 보스 1개, 가로 넘침 없음, 모바일에서 시작 노드 선택 후 실제 전투 진입 |
| `킹 포획 시 패배하고 새 원정을 시작할 수 있다` | 정상 새 게임 → 시작 킹 노드 선택 → `losing-run.json`에 있는 합법적인 6수로 킹 전진 → 적의 실제 포획 대기 → 새 원정 버튼 | `defeat` 상태와 패배 문구, 턴 종료 불가, 새 캐릭터 선택 화면으로 복귀 |

`winning-run.json`과 `losing-run.json`은 명령 입력만 저장한 재현용 기보입니다. 승리 기보는 7개 노드 선택, 11수 이동, 카드 2회, 카드 보상 3회, 보물 2회, 강화 1회입니다. 시드 2026의 `일반전 → 보물 → 엘리트 → 휴식 → 엘리트 → 보물 → 보스` 경로를 사용합니다. 게임 보드나 엔진 결과를 바꾸지 않습니다. 규칙이나 시드를 변경하면 기보가 합법적이지 않게 될 수 있으며, 이때 실패는 기보와 새 규칙을 함께 검토하라는 신호입니다.

브라우저 테스트는 성공 시 `5 passed`와 종료 코드 0을 출력합니다. `web/test-results/`에 지도·전투의 데스크톱·모바일·승리 스크린샷을 남깁니다. 실패하면 해당 테스트의 스크린샷·trace도 저장합니다. 테스트 결과와 생성 자산은 Git에서 제외합니다.

## 요구 시나리오 대응

| 원래 요구 번호 | 검증 |
| --- | --- |
| 1 초기 포지션, 2 합법 수, 3 적 행동 | 초기 진형 Rust + 기본 브라우저 E2E |
| 4 로얄 나이트 포획, 5 위치 계승, 6 역습 | 보상/역습 Rust + 완주 Rust/E2E |
| 7 마나와 턴, 8 부족한 마나 거부 | 카드 검증 Rust + 기본 E2E |
| 9 재셔플 | 더미/키워드 Rust |
| 10 유물 발동과 기록 | 초기 진형·보상/유물 Rust + 기본/완주 E2E |
| 11 보상 카드 계승 | 보상 Rust + 완주 E2E |
| 12 킹 사망 종료 | 킹 사망 Rust + 패배 E2E |
| 13 비포획 제거의 로얄 우회 방지 | 가호/로얄 보호 Rust + 총/청바지 Rust |

## 실제 실행 결과 — 2026-10-22

| 검사 | 결과 |
| --- | --- |
| 분기 맵 작업 전 Rust 테스트 | 30개 통과 |
| `cargo fmt --all --check` | 통과 |
| `cargo clippy --workspace --all-targets -- -D warnings` | 통과 |
| `cargo test --workspace` | 32개 통과: 기존 22 + 핵심 8 + 맵 2 |
| `cargo check --workspace --target wasm32-unknown-unknown` | 통과 |
| `npm run wasm --prefix web` | release WASM 생성 성공 |
| `npm run build --prefix web` | TypeScript 검사와 Vite 프로덕션 빌드 통과 |
| Chrome E2E | 5개 통과, 약 26초. 지도 생성·분기·합류·전체 원정 승리와 실제 킹 포획 패배 검증 |

WASM 빌드 도구의 선택 메타데이터/라이선스 파일 안내와 테스트 런너의 `NO_COLOR` 환경 경고는 테스트 실패가 아닙니다. 이 환경의 읽기 전용 도구 캐시 때문에 wasm-bindgen CLI를 `/tmp`에 설치해 빌드했습니다. 패키지 자체는 일반 wasm-pack 빌드 흐름이며 `wasm-opt` 추가 다운로드는 비활성화했습니다. 런타임 UI는 외부 폰트·이미지·서비스 요청 없이 동작합니다.

## 템페스트·바운싱 검증 — 2026-10-23

이 단계의 검증은 **Rust 39개, 실제 Chrome E2E 10개**다. 후속 일반 기물 테크트리 확장 검증은 문서 마지막에 기록한다. 이전 절의 수량과 임시 템페스트 규칙은 당시 기록이며, 이번 변경에서는 기존 테스트를 유지·수정하고 핵심 Rust 시나리오 4개 및 브라우저 시나리오 3개만 추가했다. 구현 해석은 [VARIANTS.md](VARIANTS.md)에 있다.

### 추가 Rust 시나리오 4개

파일: `crates/chesslayer/tests/variants.rs`. 외부 테스트 프레임워크 없이 `cargo test -p chesslayer --test variants`로 실행한다. 테스트 함수끼리는 상태를 공유하지 않는다. 작은 고정 보드는 Rust 테스트 안에서만 만들며 제품에는 상태 주입 API나 디버그 UI가 없다.

| 테스트 / 목적 | 입력과 실행 방법 | 기대 결과 |
| --- | --- | --- |
| `tempest_paths_capture_and_block_for_both_colors` / 원본 복합 단계 보존 | 백·흑의 중앙 보드에서 폰의 앞/옆 빈칸, 뒤/빈 대각/빈 두 칸 거부를 검사. 전방 한 칸을 아군으로 막고 두 칸 적 포획 실행. 룩·비숍·나이트의 경유 칸을 빈칸/아군/적 순으로 바꾸고 먼 목적지와 경유 포획 실행. 퀸 결과는 룩+비숍 합집합과 비교 | 옆 포획/후진/두 칸 빈 이동 없음, `take(0,2)`는 중간 점유와 무관. 경유 아군은 차단, 경유 적은 포획 후 종료. 나이트 직교 3칸과 경유 뒤 추가 도약은 원본처럼 해당 단계의 중간 칸 무시. 양측 퀸도 실제 포획 성공 |
| `bouncing_walls_blockers_captures_and_finite_paths` / 반사의 경계와 차단 | 백·흑 × 폰 소유 진영 조합에서 룩/비숍의 아군 반사 및 적군 포획 확인. 반사 경로를 아군/일반 적/두 번째 바운싱 폰으로 차단. 보드 끝 반사와 퀸 합집합·폰 벽 확인. 일반 룩의 폰 포획 실행. `wall-piece` 설정 뒤 세미콜론과 기존 `edge` 동작 확인. 3종×2진영×64개 시작 칸의 유한 스캔 | 아군 벽 폰은 진입·포획 불가, 적군 벽 폰과 일반 적은 포획하고 이후 정지. 정상 기물은 폰 포획 가능. 체인 밖으로 설정이 새지 않고 `edge`는 폰을 경계로 오인하지 않음. 모든 후보가 보드 안이고 중복·원점 재진입 없이 최대 63개, 생성된 모든 후보를 `apply_piece_action`으로 실행 가능 |
| `pawn_start_rules_and_all_promotions_preserve_instances` / 폰 규칙과 승격 계승 | 두 계열×백·흑에서 초기 랭크 두 칸 확인, 바운싱 중간 차단 및 이동 후 시작점 복귀 검사. 두 계열의 7개 승격 대상을 양측에서 각각 선택. transition을 제거한 위조 액션 거부 후 정상 실행. 가호·강화 이력·moved가 있는 아군을 다음 Battle로 전달 | 템페스트는 처음에도 두 칸 빈 이동 불가. 바운싱만 양 칸이 비고 아직 이동하지 않았을 때 두 칸 가능. 승격 선택 없는 최종 랭크 액션 거부. 모든 승격이 ID·위치·moved·강화 이력·persistent·가호를 유지하고 다음 전투에서 동일 |
| `real_rest_branches_promotion_validation_and_enemy_ai` / 실제 획득·명령 검증·AI | 선봉대/2026 새 원정에서 두 `*-promotion.json` 기보를 재생하고 적 턴은 정상 AI 실행. 쉼터에서 잘못된 상위 강화 대상들을 시도. 최종 랭크에서 대상 누락·일반 퀸·다른 계열·알 수 없는 ID를 시도. 별도 고정 보드에서 적 강화 폰이 킹을 포획하며 승격하도록 AI 실행. 가호를 준 복제 보드에서도 같은 액션 실행 | 일반 폰의 휴식 경로는 두 개이며 오류 명령은 스냅샷 불변. 실제 승격·새 행마 이동·전투 승리 뒤 다음 전투까지 생존. 쉼터 밖 강화 거부. 적도 같은 합법 후보로 승격하며 로얄 포획 판정 유지. 가호 취소 시 적 폰은 원래 종류·위치에 남고 킹 생존 |

성공 출력은 `4 passed; 0 failed`다. 경계 스캔은 무작위 테스트가 아니라 8×8 보드의 고정된 시작 칸 검사이며, 반사 횟수 제한을 제품 규칙에 추가하지 않고 종료를 검증한다.

### 수정한 기존 테스트

- `tests/content.rs`: 단일 `upgrade` 검사에서 `upgrades` 목록 검사로 변경하고 `promotions`의 대상 등록·자기 참조도 검사한다. 모든 등록 종류의 양측 SVG 존재·고유 ID/key·합법 수 생성과 DSL 기물의 파싱을 계속 검증한다.
- `tests/prototype.rs::amazon_movement_and_capture_work_for_both_sides`: 기존 `variant_movement_and_capture_work_for_both_sides`의 아마존 검증을 유지했다. 더 이상 맞지 않는 템페스트 옆 포획/후진/첫 두 칸 기대값은 위 새 4개 시나리오의 확정 규칙 검증으로 대체했다.
- `tests/prototype.rs::revived_upgrade_keeps_identity_history_and_ward_immediately`: 기존 템페스트 폰뿐 아니라 템페스트 퀸·바운싱 퀸도 같은 시나리오로 검사한다. 사망 기물을 실제 휴식에서 되살리고 ID·현재 종류·강화 이력·가호·moved·초기 위치 및 다음 전투를 비교한다. 두 번째 부활은 거부되어야 한다.
- 기존 Rust `Move` 생성자에 `promotion: None`, 휴식 강화에 `target`을 명시했다. `act_map.rs`의 변화는 이 명령 스키마 대응뿐이다.
- `winning-run.json`: `rest_upgrade.target=8` 추가. 마지막 옆 포획을 `d4→d5`, `g7→b2`로 교체했다. 임시 폰 규칙에 기대지 않고 기존 승리/맵/카드/부활 검증을 유지한다. 현재 27명령(이동 12회)이다.
- `web/tests/rest.spec.ts`: 테크트리의 선택 가능한 경로가 두 개임을 기대하도록 수정했다. 기존 취소·Esc·부활·보드 고정·저장 복원 검사는 유지한다.

### 추가 브라우저 시나리오 3개

파일: `web/tests/variants.spec.ts`. 실제 Chrome에서 실제 WASM과 React를 사용한다. 정상 시작부터 휴식까지의 성공한 명령으로만 저장을 준비한 뒤, **분기 강화·승격 7가지 선택·새 행마 이동·다음 전투 진입은 모두 UI를 클릭**한다. HTTP 응답 가로채기나 보드 스냅샷 주입은 없다.

| 테스트 / 목적 | 방법 | 기대 결과 |
| --- | --- | --- |
| `tempest: 정상 원정에서 분기 강화·모든 승격 선택·이동·저장·다음 전투` | 1440×1000. 정상 휴식 저장 복원 → a2 선택 → 두 경로 전환 → 템페스트 확정 → 재시작/이어하기 → 최종 랭크까지 기보 클릭. 승격 직전의 동일한 실제 명령 저장을 사용해 룩·비숍·나이트·퀸 각각 선택, 이동·복원 검사. 퀸으로 전투를 끝내고 다음 전투 진입 | 선택한 경로만 강조. 4개 SVG 선택지, Esc는 원본 저장 불변. `promotion` 명시 저장, 4종 실제 이동, 전투 승리 후 퀸/ID 9/`tempest` 이력 생존. 이미지 누락·JS 오류·가로 넘침 없음 |
| `bouncing: 정상 원정에서 분기 강화·모든 승격 선택·이동·저장·다음 전투` | 같은 방식, 390×844. 바운싱 폰 강화 후 초기 두 칸 포함 정상 전진. 룩·비숍·퀸의 3개 선택과 하이라이트된 합법 이동을 실제 클릭. 퀸으로 승리 후 다음 전투/복원 | 반사벽 폰과 상위 3종 전용 SVG, 보드 내 간결한 승격 UI. 모든 선택이 Rust가 제공한 합법 수로 실행되고 명시 저장. 다음 전투에서 퀸/ID 9/`bouncing` 이력 생존, 모바일 가로 넘침 없음 |
| `이전 저장 버전은 설명을 표시하고 원본 기록을 보존한다` | 버전 1 저장(JSON, 옛 `rest_upgrade` 포함)을 localStorage에 두고 실제 이어하기 클릭 | 누락 target 파싱 오류 대신 규칙 변경과 새 원정 필요 안내. 실패 후 저장 문자열이 원본과 정확히 같음 |

`tempest-promotion.json`과 `bouncing-promotion.json`은 표준 새 게임의 명령 기록이다. 전자는 전방 두 칸 포획으로 c8에서 승격하고, 후자는 a8에서 전진 승격한다. 두 기보 모두 선봉대/2026, 기존 휴식 경로, 두 계열 퀸의 실제 이동·포획, 보상과 보물, 다음 보스 노드 18까지 포함한다. 테스트의 기보 준비 도구는 제품에 남기지 않았다.

승격 직전 저장을 다시 읽어 7개 선택을 비교하는 것은 같은 합법적인 명령을 반복 재생하는 방식이다. 테스트가 임의로 종류·위치·턴·행동·AI를 변경하지 않는다. 승격 확정 전은 미리보기이므로 취소/새로고침 시 이동 전의 실제 보드로 돌아간다.

스크린샷은 `web/test-results/tempest-tree.png`, `bouncing-tree.png`, `tempest-promotion.png`, `bouncing-promotion.png`에 생성한다. 기존 전투·지도·부활 스크린샷도 유지한다. 실제 데스크톱/모바일 이미지를 열어 글자·SVG·보드·선택 창 배치를 확인했다.

### 실행 명령과 결과

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace --target wasm32-unknown-unknown
npm run wasm --prefix web
npm run build --prefix web
CHESSLAYER_CHROME=/usr/bin/google-chrome npm run test:e2e --prefix web
```

이 환경의 `npm run wasm`은 release Rust 컴파일 후 읽기 전용 wasm-pack 도구 캐시에서 바인딩 도구 설치가 막혔다. 이미 설치된 Cargo.lock과 같은 버전의 wasm-bindgen CLI를 사용해 다음 동등한 빌드를 실행했다. 새 도구 설치나 저장소 빌드 설정 변경은 하지 않았다.

```sh
cargo build -p chesslayer-web --target wasm32-unknown-unknown --release
/tmp/chesslayer-tools/bin/wasm-bindgen --target web --out-dir web/src/wasm \
  target/wasm32-unknown-unknown/release/chesslayer_web.wasm
npm run build --prefix web
```

이 대체 경로로 만든 **최신 실제 WASM**을 Chrome 테스트가 로드했다. 브라우저와 localhost 서버는 실행 환경의 샌드박스 외 실행 권한으로 구동했다. 결과는 fmt/Clippy/wasm32 검사·release WASM 바인딩·TypeScript/Vite 빌드 통과, Rust 39개·Chrome 10개 통과다. E2E 전체는 약 1분이며, 기존 7개는 전부 유지했다. `NO_COLOR` 환경 경고는 테스트 실패가 아니다.


## 후속 일반 기물 테크트리 연결 — 2026-10-23

일반 룩·비숍·퀸 → 각 템페스트/바운싱 기물, 일반 나이트 → 템페스트 나이트의 7개 휴식 경로를 추가했다. 기존 폰 경로 2개와 합쳐 총 9개다. 승격 규칙과 저장 버전 2는 유지한다. 검증은 기존 테스트를 활용하고 아래 통합 시나리오를 Rust 1개·브라우저 1개씩 추가한다.

| 테스트 | 목적·방법 | 기대 결과 |
| --- | --- | --- |
| `variants.rs::standard_piece_rest_branches_preserve_state_and_reject_other_paths` | 선봉대/2026의 정상 완주 기보로 쉼터까지 진행. 동일 쉼터의 복제본에서 룩 2개·비숍 2개·나이트 1개·퀸 2개 경로를 각각 실행한다. 먼저 바운싱 폰·자기 종류·킹·적 ID 등 잘못된 강화를 시도하고 스냅샷을 비교한다. 강화 후 다음 전투에 진입한다. | 정의/스냅샷의 분기가 일치하고 잘못된 선택은 상태 불변. ID·위치·moved·지속 효과·기존 강화 이력을 보존하고 계열 이력만 추가. 로그는 실제 원래/목표 기물 이름을 표시. 쉼터 행동은 한 번만 가능. 강화된 폰에서 상위 기물로의 휴식 경로와 킹/아마존 경로는 생기지 않음 |
| `rest.spec.ts::휴식: 룩·비숍·나이트·퀸의 7개 분기 강화와 저장·진형 계승` | 실제 WASM 명령으로 만든 정상 쉼터 저장에서 a1 룩·g7 비숍·b1 나이트·d3 퀸을 UI로 선택한다. 7개 경로를 각각 미리보기·확정하고 새로고침/이어하기 후 다음 전투로 진입한다. 명령의 target, 현재 종류, 가호/위치/이력, 합법 칸 표시를 비교한다. | 기물별 선택지 2/2/1/2개, 보드·상세 SVG가 선택한 결과로 일치, 확정 전 저장 불변. 저장 복원/다음 전투에 새 종류와 지속 상태가 유지. 합법 칸 수는 Rust 후보의 중복 없는 목적지 수와 정확히 같음(아군으로 막힌 기물의 0칸도 정상). JS 오류·이미지 누락 없음 |

기존 `real_rest_branches_promotion_validation_and_enemy_ai`의 경로 수 검사는 전체 경로가 아니라 **일반 폰의 경로가 두 개인지** 확인하도록 바꿨다. 폰의 상위 종류 직접 강화 거부는 계속 검증한다. 새 게임 규칙·상태 조작 화면·테스트 전용 API는 추가하지 않았다.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace --target wasm32-unknown-unknown
cargo build -p chesslayer-web --target wasm32-unknown-unknown --release
/tmp/chesslayer-tools/bin/wasm-bindgen --target web --out-dir web/src/wasm \
  target/wasm32-unknown-unknown/release/chesslayer_web.wasm
npm run build --prefix web
CHESSLAYER_CHROME=/usr/bin/google-chrome npm run test:e2e --prefix web
```

WASM 생성은 위 절의 캐시 제약에 따라 설치된 동일 버전 CLI를 사용한다. 브라우저는 최신 빌드를 로드한다. 새 퀸 테크트리 스크린샷은 `web/test-results/rest-queen-branches.png`에 남긴다.

실행 결과: Rust 40개·Chrome 11개 모두 통과했다. fmt·Clippy·wasm32 검사, release WASM 바인딩, TypeScript/Vite 빌드도 통과했다. Chrome 전체 실행은 약 1분 20초였으며, 추가한 7개 경로의 실제 UI 선택·강화·저장 복원·다음 전투 계승을 모두 확인했다. 퀸 테크트리 스크린샷을 직접 열어 두 분기의 SVG·설명·선택 표시와 확정 버튼 배치도 확인했다.

## 그래프형 강화 트리 UI — 2026-10-23

휴식 강화 화면을 실제 `upgrade_paths`로 생성하는 노드·연결선 그래프로 교체했다. Rust 강화 정의, 비용, 선행 조건, 명령 및 저장 형식은 변경하지 않았다. 현재 콘텐츠는 일반 기물에서 갈라지는 9개 경로이며 후속 단계는 아직 없다. UI를 채우기 위한 강화는 추가하지 않았다.

`web/src/upgradeTree.ts`는 현재 기물이 속한 연결 성분 전체(기본 기물·형제 분기·선조·후손)를 수집한다. 선행 순서에 따라 깊이를 배정하고 같은 단계의 노드를 떨어뜨려 배치한다. 여러 부모가 있는 목적지는 하나의 노드로 합치고, 긴 연결에는 보이지 않는 경유 공간을 예약한다. 여러 선행 관계를 연결선으로 표시하되, 현재 엔진의 `from → to`는 각각 선택 가능한 전환 경로이므로 이를 임의의 AND 조건으로 바꾸지 않는다. 조건 문구도 원본을 표시한다.

획득 경로는 기존 저장 명령의 `rest_upgrade` 기록으로 판단한다. 전투 승격으로 현재 종류가 바뀌었다는 이유만으로 일반 기물에서 그 종류로의 쉼터 강화를 획득했다고 표시하지 않는다. 강화 확정 시 기존 엔진은 즉시 행동을 소비하고 맵 단계로 이동·저장한다. UI만 갱신된 트리를 남겨 성공한 경로를 보여주며, 맵으로 돌아가기·닫기·Esc로 결과 화면을 닫는다. 재확정 버튼은 사라지고 새로고침하면 정상 맵을 복원한다.

### 검증 범위

기존 브라우저 시나리오 11개는 유지하고 기존 선택자를 새 노드 UI에 맞게 수정했다. 제품에 테스트 도구나 가짜 강화 데이터를 추가하지 않았다. 새로운 테스트는 아래 배치 회귀 1개뿐이다.

| 파일 / 시나리오 | 목적 및 방법 | 통과 조건 |
| --- | --- | --- |
| `rest.spec.ts`의 기존 보드 기반 강화 시나리오 | 실제 WASM 명령으로 정상 쉼터를 복원하고 폰 트리를 탐색·취소·확정한다. 획득 직후 잠긴 형제와 현재 노드를 각각 클릭한다. | 기본 노드 1개와 서로 다른 방향의 자식 2개, 연결선 2개. 탐색은 저장 불변. 확정 후 획득선 1개와 잠금선 1개, 잠금 사유·비용·선행 조건·현재 능력 표시. 재구매 불가. 맵 복귀·저장 복원·다음 전투 계승 |
| `rest.spec.ts`의 기존 부활/일반 기물 시나리오 | 모바일 부활 흐름과 룩·비숍·나이트·퀸의 7개 강화 경로를 기존 방식으로 실행한다. | 부활 UI·고정 보드·취소 동작 유지. 각 강화의 SVG, 실제 명령 target, 위치·가호·강화 이력·다음 전투 합법 이동 일치 |
| `variants.spec.ts`의 기존 바운싱 시나리오 | 390×844에서 노드 선택 후 확대와 전체 보기를 사용하고 기존 강화·승격·저장 시나리오를 진행한다. | 배율 증가 및 맞춤 배율 복원, 문서 가로 넘침 없음. 기존 승격·이동·계승 검증 통과 |
| `upgrade-tree.spec.ts`의 신규 배치 회귀 | 게임에 포함되지 않는 작은 합성 DAG로 후속 단계, 다중 부모 합류, 단계를 건너뛰는 연결, 무관한 성분을 검사한다. 브라우저 없이 Playwright 러너에서 순수 배치 함수를 실행한다. | 관계 누락 없음, 합류 노드 중복 없음, 후속 깊이 증가, 같은 단계 노드 간 간격 확보, 모든 노드가 캔버스 안에 위치, 긴 선의 경유점 생성, 동일 입력의 결정적 배치 |

### 실행

기존 WASM과 npm 의존성이 준비된 저장소 루트에서 실행한다. 이 변경에는 Rust/WASM 재생성이 필요하지 않다.

```sh
npm run build --prefix web
# 강화·부활 및 배치만 확인
CHESSLAYER_CHROME=/usr/bin/google-chrome npm run test:e2e --prefix web -- rest.spec.ts upgrade-tree.spec.ts
# 기존 원정·전투·승격을 포함한 전체 회귀
CHESSLAYER_CHROME=/usr/bin/google-chrome npm run test:e2e --prefix web
git diff --check
```

설치된 Playwright Chromium을 쓸 때는 `CHESSLAYER_CHROME` 환경 변수를 생략한다. localhost 서버와 Chrome 실행 권한이 필요하다. 새 외부 라이브러리는 없다.

화면 확인 파일은 `web/test-results/rest-queen-branches.png`(데스크톱 분기 탐색), `rest-tree-acquired.png`(획득선 활성화와 잠긴 형제), `bouncing-tree.png`(모바일 탐색), `rest-revive-mobile.png`(기존 부활)다.

검증 결과: TypeScript/Vite 프로덕션 빌드 및 `git diff --check` 통과. 집중 검증 4개와 전체 검증 **12개(기존 실제 Chrome 시나리오 11개 + 신규 배치 회귀 1개)** 모두 통과했다. 전체 실행은 약 1분 12초였다. 데스크톱 분기/획득 화면과 390px 모바일 트리 이미지를 직접 열어 노드·선·문구·확정 버튼 및 화면 넘침 여부를 확인했다. Rust 및 WASM 소스는 변경하지 않았다.

## 1층 엘리트 4종과 구행 보스 — 2026-10-23

현재 등록은 일반 4종, 엘리트 마하라자·호드·건어물·런던, 단일 보스 구행이다. ID와 모든 좌표는 [1층 몬스터 편성](ENCOUNTER_HISTORY.md)에 정리했다. 임시 `왕관의 근위대`는 제거했다. 구행은 독립 기물 `hook`(종류 ID 17)이며 기존 Chesssembly 분기·반복을 사용한다. Rust 엔진·DSL 실행기·공통 AI·전투 종료 및 보상 구현은 바꾸지 않았다.

### 집중 검증과 예상 결과

신규 Rust 테스트는 `crates/chesslayer/tests/encounters.rs`의 3개뿐이다. 기존 맵 테스트 1개에 출현 풀 검사를 더하고, 기존 기보 및 UI 선택자에서 바뀐 편성에 의존하는 부분만 수정했다. 제품용 디버그 API, 적 선택 UI, 별도 AI, 범용 몬스터 프레임워크는 추가하지 않았다.

| 테스트 | 입력·방법 | 예상 결과 |
| --- | --- | --- |
| `floor_one_formations_have_exact_squares_kinds_and_royals` | 실제 카탈로그의 9개 편성을 불러와 종류와 체스 좌표 집합을 비교하고 표준 아군과 Battle 생성 | 콘텐츠 ID·적 인스턴스 ID 중복 없음. 일반 4종 기존 배치 유지. 마하라자 1기, 호드 36기(5~8랭크 전체+b4/c4/f4/g4), 건어물·런던 각각 16기, 구행 1기. 런던은 명세의 16칸과 정확히 일치. 로얄 ID 100은 모두 e8이며 편성별 지정 종류. 적은 모두 흑, 초기 전투는 진행 중 |
| `hook_turns_once_only_on_empty_squares_and_stops_at_blockers` | 양 진영 각각 구행 d4, 아군 c4/d3/f4, 적 d5/e5/e2의 고정 보드. 이후 장애물을 없앤 보드도 검사 | 첫 보드의 목적지는 정확히 d5/e4/e5/e3/e2. 첫 직선 및 꺾은 직선에서 아군 차단·적 포획 후 정지. d5 포획 후 c5로 꺾기, 두 번째 회전으로 f3 진입, 중간 기물 통과 모두 불가. 빈 보드는 d8 직선과 h1의 퀸으로 갈 수 없는 목적지를 포함한 63개 후보, 중복·원점 복귀 없음. 모든 후보가 공통 액션 적용기로 실행 가능 |
| `hook_uses_shared_ai_ward_royal_capture_and_counterattack` | 같은 장애물 보드에서 e2를 아군 킹으로 바꿈. 가호를 준 복제 보드에서 d4→e4→e2 경로 포획 시도, 원본에서 공통 EnemyStep. 별도 e7 룩/e8 구행 포획 및 e8 아군 역습 충돌 | 가호 소모 시 구행은 d4에 남고 킹 생존. 공통 AI는 꺾어서 킹을 포획하고 패배 판정. 아군 룩의 구행 직접 포획은 `RoyalCaptured` 승리. 다음 배치에서 e8 아군은 역습 사망하고 로얄 구행 생존 |
| 기존 `seeded_maps_have_branches_merges_and_no_stranded_nodes` 확장 | 시드 0~127의 맵을 같은 시드로 재생성하고 기존 연결·도달 검사를 그대로 수행 | 엘리트는 네 등록 종류만 사용하고 128개 시드 전체에서 네 종류 모두 등장. 엘리트 유물과 카드 보상 설명 유지. 보스는 항상 구행, 일반전은 기존 인덱스 0~3. 같은 시드의 지도·편성 동일 |
| 기존 `catalog_entries_are_unique_and_connected` | 기존 전체 등록 검사가 구행도 순회 | hook ID/key 중복 없음, 양측 SVG 존재, DSL 기물의 파싱·후보 생성·보드 카탈로그 및 표시 이름 연결 |
| 기존 `seeded_full_run_reaches_boss_victory` / 브라우저 완주 | 선봉대·2026의 정상 새 게임에서 갱신한 `winning-run.json`을 재생. 적 턴은 항상 실제 공통 AI | 마하라자·호드·구행을 거쳐 7개 노드 완료. 카드·유물 수령, 역습, 폰 강화 계승, 보스 직접 포획과 원정 승리. Chrome에서 보스 제목 `구행`, 로얄 이미지 key `hook`, 승리 안내의 현재 보스 이름 확인 |
| 기존 휴식·승격 회귀 | 정상 명령으로 쉼터를 준비하고 실제 WASM/React에서 강화·부활·승격·재시작·다음 전투를 수행 | 일반 기물 7개 분기와 폰 2개 분기, 승격 7개 선택 유지. ID·가호·강화 이력·진형 계승, 잘못된 선택 거부 유지. 데스크톱/390px 모바일 이미지 누락·JS 오류·가로 넘침 없음 |
| 기존 이전 저장 버전 회귀 확장 | payload 버전 1(옛 target 없는 명령)과 2(target 있는 명령)를 같은 localStorage 키에 각각 저장하고 실제 이어하기 클릭 | 명령 재생 전에 `1층 엘리트·보스 편성` 변경과 새 원정 필요 안내. 실패 후 저장 문자열은 원본과 동일. 새 payload 버전 3은 기존 휴식·승격 E2E에서 저장/복원 성공 |

테스트 함수 간 순서 의존성은 없다. 짧은 고정 보드는 Rust 규칙 검증에서만 사용하고, 완주 및 브라우저 기보는 표준 초기 진형에서 시작한다.

### 기보 변경 이유와 현재 경로

기존 `왕관의 근위대`의 이동·포획을 전제로 했던 수는 새 편성에서 불법이거나 다른 결과를 만들었다. 임시 로컬 도구로 정상 `Game::dispatch`와 공통 AI를 재생해 명령 기록만 갱신했다. 준비 도구는 저장소/제품에 포함하지 않았다. `losing-run.json`은 일반전에서 끝나므로 변경하지 않았다.

- `winning-run.json`: 28명령. 이동 13회, 카드 사용 2회, 카드 보상 3회, 보물 2회, 강화 1회, 노드 선택 7회. 경로는 기존과 같은 `2→6→8→10→14→17→18`, 즉 일반전→보물→마하라자→쉼터→호드→보물→구행이다. 새 적의 정상 행동을 거쳐 킹으로 구행을 직접 포획한다.
- `tempest-promotion.json`, `bouncing-promotion.json`: 각각 28명령. 같은 마하라자 승리 후 쉼터 10에서 a2 폰을 강화한다. 이후 일반전 13(쌍둥이 주교)에서 a8 승격, 해당 계열 퀸으로 실제 이동 및 적 로얄 포획을 수행하고 보상 후 다음 일반전 15까지 진형을 계승한다. 기존처럼 다음 전투 진입·저장 복원을 검사하며 보스 완주는 별도의 승리 기보가 담당한다.
- `rest.spec.ts`, `variants.rs`: 현재 쉼터의 킹 f1·비숍 c5·퀸 d1 위치를 반영한다. 강화 후 위치 계승 검사는 노드 13으로 진행한다. 노드 14의 새 호드는 c5도 점유하므로 그 경로에서는 기존 역습 규칙상 비숍이 사망하는 것이 정상이다. 해당 충돌은 완주 기보에 남겨 검증한다.
- 모바일 부활 테스트는 같은 명령 경로에서 첫 엘리트 이동 직전 청바지를 실제 사용한다. 원래의 퀸 이동 대체는 더 이상 필요 없어 제거했다.

### 저장 기록 호환성

저장은 `character + seed + commands`를 처음부터 재생한다. 엘리트와 보스가 바뀌면 과거 명령의 합법성뿐 아니라 AI·카드 난수 진행과 보드 결과도 달라질 수 있으므로 버전 2를 자동 재생하지 않는다. 새 버전은 **3**이다. localStorage 키는 `chesslayer.run.v1` 그대로 유지하여 이전 기록을 읽고 설명할 수 있다. 이전 저장은 사용자가 새 원정을 시작하기 전까지 보존되며 자동 이관은 없다. 버전 1도 같은 방식으로 안내한다.

### 실행 방법과 확인 결과

저장소 루트에서 실행한다. 런타임·의존성 준비는 이 문서 앞의 실행 순서를 따른다.

```sh
# 새 편성과 구행, 지도 연결만 빠르게 확인
cargo test -p chesslayer --test encounters --test act_map --test content

# 전체 Rust 및 WASM 검사
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace --target wasm32-unknown-unknown

# 기존 환경에 설치된 동일 버전 바인딩 CLI 사용
cargo build -p chesslayer-web --target wasm32-unknown-unknown --release
/tmp/chesslayer-tools/bin/wasm-bindgen --target web --out-dir web/src/wasm \
  target/wasm32-unknown-unknown/release/chesslayer_web.wasm
npm run build --prefix web

# 실제 WASM/React와 저장 기록 검증
CHESSLAYER_CHROME=/usr/bin/google-chrome npm run test:e2e --prefix web
git diff --check
```

다른 개발 환경에서는 `npm run wasm --prefix web`으로 동일한 WASM을 생성할 수 있다. 이 환경은 앞 절에 기록된 wasm-pack 캐시 제약을 피해 이미 설치된 wasm-bindgen을 사용했다. Chrome 실행은 localhost 서버와 브라우저 실행이 허용되는 환경이 필요하다.

검증 결과: **Rust 43개, Playwright 12개(실제 Chrome 11개 + 트리 배치 1개) 모두 통과**. fmt, Clippy, wasm32 검사, release WASM 바인딩 생성, TypeScript/Vite 프로덕션 빌드도 통과했다. 전체 브라우저 실행은 약 1분 12초였다. 신규 Rust 시나리오는 3개이며 브라우저 테스트 수는 늘리지 않았다. 지도와 완주 화면 스크린샷을 직접 확인했으며, 승리 문구에서 발견한 옛 보스 이름은 현재 전투명을 표시하도록 수정한 뒤 빌드와 완주 E2E를 재검증했다.

확인 범위 밖: 건어물·런던은 정확한 배치와 시드 출현을 Rust에서 검증했지만 각각을 상대로 한 브라우저 완주 기보는 추가하지 않았다. 모든 시드·캐릭터의 난이도 균형과 장기 플레이는 평가하지 않았다. 구행 이미지는 후속 요청으로 지정된 decoded-svg/149 원본을 사용한다. 아군은 위, 적군은 아래를 향하며 색은 동일하다. 원본과 변환은 [ASSETS.md](../reference/ASSETS.md)에 기록했다.


### 구행 원본 SVG 적용 후속 검증

사용자가 지정한 decoded-svg/149 구행 SVG로 임시 룩을 교체했다. 원본에 포함된 그림과 색을 유지하고, 아군용은 위를 향하게, 적군용은 180도 회전하여 아래를 향하게 했다. 같은 45×45 프레임과 크기를 사용한다.

`cargo test -p chesslayer --test content`로 양 진영 에셋 등록을 확인하고 `npm run build --prefix web`으로 실제 번들을 생성한다. 기존 완주 E2E는 구행 보스의 SVG 로딩과 초기 배치 화면도 확인한다. 같은 원본의 양 진영 비교 화면과 실제 보스 화면을 열어 방향·글자 회전·색·잘림 여부를 확인한다. 새 테스트나 디버그 UI는 추가하지 않는다.

후속 실행 결과: 콘텐츠 등록 Rust 테스트, TypeScript/Vite 빌드, 실제 Chrome 완주 E2E와 `git diff --check` 모두 통과했다. 양 진영 SVG의 내부 그림이 같고 바깥 변환만 0도/180도인지 XML로 확인했다. 비교 렌더와 `web/test-results/hook-boss.png`를 직접 열어 아군 위·적군 아래 방향, 같은 색, 반사되지 않은 글자와 보드 안의 정상 표시를 확인했다.

### 전투 보상 회수 검증

`crates/chesslayer/tests/rewards.rs`의 `elite_reward_can_be_skipped_reopened_and_claimed_once`는 엘리트 보상을 받지 않고 진행한 뒤 마지막 노드에서 같은 보상 목록을 재확인하고, 기물 강화와 카드 선택을 각각 한 번만 받는지 확인한다. `boss_upgrade_can_be_revisited_before_advancing_floor`는 보스 강화를 건너뛴 뒤 층 이동 전에 재방문하여 강화하는 흐름을 검증한다. 보상 창 재방문이 경로와 클리어 기록을 바꾸지 않는지, 다른 노드를 클리어하면 이전 노드의 재확인이 닫히는지도 검증한다. 실행: `cargo test -p chesslayer --test rewards`.

`crates/chesslayer/tests/act_map.rs`의 기존 경로 테스트는 마지막 클리어 노드의 보상 재확인을 허용하면서 다음 경로 선택이 유지되는지 확인한다. 실행: `cargo test -p chesslayer --test act_map`. `web/tests/rewards.spec.ts`의 엘리트 시나리오는 카드 전용 선택지, 미수령 진행, 지도 알림, 재방문, 강화 확정, 저장 복구, 중복 수령 차단을 검증한다. `web/tests/game.spec.ts`는 전투 전 적 정체 비공개와 전투 중 지도 오버레이의 저장 상태 불변을 검증한다. 실행: `npm run wasm --prefix web && npm run test:e2e --prefix web`.

보상 오버레이 표시 검증은 같은 엘리트 브라우저 시나리오에 포함된다. 최초 승리 시 보드가 남아 있는지, 재방문 시 맵이 남아 있는지, 모달이 열리면 배경 앱이 `inert` 상태인지, 재방문 버튼이 `맵으로 돌아가기`인지, 닫으면 배경 조작이 복구되는지 확인한다.
