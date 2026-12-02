# 초기 원정 몬스터 편성 이력

이 문서는 1·2층 구현 당시의 편성과 저장 기록을 보존한다. 현재 원정의 출현 경로와 검증은 [몬스터 편성](../game-design/encounters.md)에서 확인한다.

기존 몬스터는 원래 편성을 유지한다. 마하라자·구행·제왕은 단독 로얄이고, 템페스트 건어물은 16기 전체 진형, 몽골군은 켄타우로스와 나이트 15기다. 3·4층 엘리트와 보스도 처음 정의된 병종과 기물 수를 사용한다. 쌍둥이 신과 두 창고를 목표로 하는 전투의 복수 로얄은 원래 규칙대로 유지한다. 이후 추가할 몬스터의 설계 기준은 기존 편성에 소급 적용하지 않는다. 실제 전투 편성의 기준은 `crates/chesslayer/src/content/encounters/mod.rs`다.

현재 편성의 등록과 로얄 참조는 `cargo test -p chesslayer --test encounters`로 확인한다. [검증 정책](../development/TESTING.md)

## 2층 편성 구현 당시 기록 (2026-10-25)

1층 보스 보상을 선택하면 같은 로스터·덱·유물을 가지고 2층 지도로 이동한다. 기존 지도 형태의 일반·엘리트·보스 노드를 사용하며, 2층 보스 보상 뒤 원정 승리로 끝난다. 미정인 `2F-E04`, `2F-E05`, `2F-B03`은 등장 목록에 없다.

| 종류 | 등장 목록 | 전투 설정 |
| --- | --- | --- |
| 일반 | `2F-N01` 아마존, `2F-N02` 유니콘, `2F-N03` 랍스타, `2F-N04` 템페스트 폰 | N03·N04는 전투 시작마다 기존 난수 흐름에서 로얄 1기를 선정하고 기존 로얄 표식을 사용한다. |
| 엘리트 | `2F-E01` 템페스트 건어물, `2F-E02` 제왕, `2F-E03` 몽골군 | 제왕의 선공권은 아군 선공권 유물과 상쇄된다. |
| 보스 | `2F-B01` 군세, `2F-B02` 쌍둥이 신 | 군세는 1층 호드 배치를 재사용한다. 쌍둥이 신은 두 로얄 모두 포획해야 승리한다. |

1층 엘리트 후보에서는 호드를 제외했다. 보상·휴식·전투 종료는 기존 흐름을 사용한다. 제왕이 포획한 기물의 행마는 그 전투 동안 제왕 인스턴스에 누적된다.

> 기록 작성 당시 브라우저 저장 payload 버전은 **9**였다. 아래 버전 3은 초기 1층 편성 변경 당시의 기록이다.

`crates/chesslayer/src/content/encounters/mod.rs`의 `ENCOUNTERS`가 ID·명칭·설명을 관리하고 `encounter(index)`가 초기 편성을 만든다. 기존 지도는 숫자 인덱스를 유지한다. 다음은 실제 등록 목록이며 일반전 네 종류의 좌표·종류·인스턴스 ID 순서는 이전과 같다.

| 인덱스 | 콘텐츠 ID | 이름 | 기본 초기 배치 | 로얄 |
| --- | --- | --- | --- | --- |
| 0 | 1F-N01 | 홀로 선 왕 | 킹 e8 | 킹 e8 |
| 1 | 1F-N02 | 왕관을 쓴 기사 | 나이트 e8 | 나이트 e8 |
| 2 | 1F-N03 | 쌍둥이 주교 | 킹 e8, 비숍 c8·f8 | 킹 e8 |
| 3 | 1F-N04 | 폰의 성벽 | 킹 e8, 폰 a7~h7 | 킹 e8 |
| 4 | 1F-E01 | 마하라자 | 아마존 e8 한 기 | 아마존 e8 |
| 5 | 1F-E02 | 호드 | 5~8랭크 전체 32칸과 b4·c4·f4·g4의 폰, 총 36기 | 폰 e8 |
| 6 | 1F-E03 | 건어물 | 흑 표준 초기 배치 16기 | 킹 e8 |
| 7 | 1F-E04 | 런던 | 아래 고정 좌표 16기 | 킹 e8 |
| 8 | 1F-B01 | 구행 | 구행 e8 한 기 | 구행 e8 |

런던은 킹 e8, 퀸 d8, 룩 a8·h8, 비숍 d6·f5, 나이트 d7·f6, 폰 a7·b7·c6·d5·e6·f7·g7·h7이다. 파일을 유지하고 랭크만 뒤집은 고정 좌표이며 포지션 생성 알고리즘은 없다. 모든 편성의 로얄 인스턴스 ID는 100이다. `왕관의 근위대`는 등록 및 출현 풀에서 제거했다.

`ActMap::generate(seed)`는 현재 호드를 제외한 `ELITES` 세 종류를 별도의 결정적 난수 흐름으로 선택한다. 같은 시드에는 같은 엘리트가 배정되며, 기존 지도 그래프·일반 몬스터·유물의 난수 흐름을 소비하지 않는다. 보스는 `HOOK_BOSS` 한 종류다. 카드 선택과 유물/중복 유물 대체 카드, 공통 AI, 로얄 직접 포획, 가호, 역습 및 종료 규칙은 유지한다. 위 좌표는 기본 편성이며, 역습/호신용품은 계승된 아군과 겹치는 칸을 처리한다.

구행은 `content/pieces/hook.rs`에 종류 ID 17, key `hook`으로 독립 등록했다. 각 직교 방향의 `do … while`은 직선 경로를 진행하고, 매 빈 칸의 두 자식 블록은 수직 방향으로 `take-move … repeat(1)`을 실행한다. 자식 블록을 마치면 부모 좌표로 복귀하므로 추가 회전은 생기지 않는다. `take-move`가 적을 포획하거나 아군에 막히면 해당 경로가 끝나며, 포획한 지점에서는 분기하지 않는다. 엔진이나 Chesssembly 문법, WASM 인터페이스, 공통 AI의 변경은 없다. 별도 페이즈·호위·기믹도 없다. 이미지는 사용자가 지정한 쇼기 구행 SVG를 사용하며, 아군은 위·적군은 아래를 향하도록 같은 그림을 180도 회전한다. 색은 그대로 유지한다. [에셋 안내](../reference/ASSETS.md)에 원본과 방향을 기록했다.

브라우저 저장은 상태 스냅샷이 아닌 명령 재생이므로 같은 시드라도 이전 엘리트/보스에서의 명령은 다른 결과를 만들 수 있다. 저장 payload 버전을 2에서 3으로 올렸고 기존 localStorage 키 `chesslayer.run.v1`은 유지한다. 버전 1·2는 명령 역직렬화와 재생 전에 새 원정 필요 안내를 표시한다. 이어하기 실패만으로 원본 저장을 덮어쓰지 않으며, 사용자가 새 원정을 시작할 때 교체한다. 기존 기록의 자동 이관은 지원하지 않는다. 새 버전 저장/복원은 정상 명령 재생으로 검증한다.

1층 편성 구현 당시의 실행 결과와 기보는 [프로토타입 검증 기록](PROTOTYPE_TEST_HISTORY.md)에 있다.

## 당시 변경 파일 목록

- **엔진 연결 및 콘텐츠 소스 (7개)**: [crates/chesslayer-web/src/lib.rs](../../crates/chesslayer-web/src/lib.rs), [crates/chesslayer/src/content/mod.rs](../../crates/chesslayer/src/content/mod.rs), [crates/chesslayer/src/content/pieces/mod.rs](../../crates/chesslayer/src/content/pieces/mod.rs), [crates/chesslayer/src/game.rs](../../crates/chesslayer/src/game.rs), [crates/chesslayer/src/map.rs](../../crates/chesslayer/src/map.rs), `crates/chesslayer/src/content/encounters.rs`, [crates/chesslayer/src/content/pieces/hook.rs](../../crates/chesslayer/src/content/pieces/hook.rs).
- **React 및 이미지 (5개)**: [web/src/ActMap.tsx](../../web/src/ActMap.tsx), [web/src/assets/pieces/provenance.json](../../web/src/assets/pieces/provenance.json), [web/src/main.tsx](../../web/src/main.tsx), [web/src/assets/pieces/hook-black.svg](../../web/src/assets/pieces/hook-black.svg), [web/src/assets/pieces/hook-white.svg](../../web/src/assets/pieces/hook-white.svg).
- **테스트 및 기보 (10개)**: [crates/chesslayer/tests/act_map.rs](../../crates/chesslayer/tests/act_map.rs), `crates/chesslayer/tests/fixtures/bouncing-promotion.json`, `crates/chesslayer/tests/fixtures/tempest-promotion.json`, `crates/chesslayer/tests/fixtures/winning-run.json`, `crates/chesslayer/tests/prototype.rs`, [crates/chesslayer/tests/variants.rs](../../crates/chesslayer/tests/variants.rs), [web/tests/game.spec.ts](../../web/tests/game.spec.ts), [web/tests/rest.spec.ts](../../web/tests/rest.spec.ts), `web/tests/variants.spec.ts`, [crates/chesslayer/tests/encounters.rs](../../crates/chesslayer/tests/encounters.rs).
- **문서 (10개)**: [README.md](../../README.md), [docs/ACT_MAP.md](../game-design/ACT_MAP.md), [docs/ASSETS.md](../reference/ASSETS.md), [docs/POLISHING.md](POLISHING.md), [docs/PROTOTYPE.md](PROTOTYPE.md), [docs/TESTING.md](../development/TESTING.md), [docs/VARIANTS.md](VARIANTS.md), [docs/content/README.md](../game-design/README.md), [docs/content/adding-pieces.md](../game-design/adding-pieces.md), [docs/content/encounters.md](ENCOUNTER_HISTORY.md).

## 최종 결전의 행동 예고와 재생 이력

독재자의 초기 탐색은 일반 탐색을 우회하는 `plan_boss` 점수표를 사용했다. 샷건 후보 평가는 목표의 가치나 로얄 여부 없이 명중률을 더하고 아군 피격에도 점수를 부여했다. 전투 복제본에서 HP, 회복, 습득, 갈고리, 승패와 남은 행동을 평가하는 탐색으로 변경됐다.

저장 버전 20 도입 당시 버전 19의 명령 구간은 보스 1행동 규칙으로 재생한 뒤 새 두 슬롯 규칙을 적용했다. 저장이 능력 대상 선택 도중 끊긴 경우에는 해당 선택을 마친 뒤 새 계획을 만들었다. 당시 버전 17·18은 편성과 로얄 수 규칙이 달라 자동으로 이어받지 않았다. 현재 저장 계약은 [엔진 아키텍처](../architecture/ARCHITECTURE.md), 보스 규칙은 [최종 결전](../game-design/final-boss.md)에서 확인한다.
