# 몬스터 편성과 출현 경로

모드별 몬스터 등록부는 층별 편성과 최종 결전을 포함한다. 각 편성 파일의 `EncounterDefinition`에 표시 이름, 층과 등급, 적 기물 배치, 로얄 선정 방식과 시작 규칙을 둔다. [공용 조우 정의와 `FloorPool`](../../crates/chesslayer/src/content/encounters/mod.rs) · [복수귀 몬스터 등록부](../../crates/chesslayer/src/modes/avenger/content/encounters/mod.rs)

## 몬스터 + 조우 추가 최소 수정 체크리스트

- [ ] **몬스터 기물 등록 (신규 기물일 때)**: `crates/chesslayer/src/content/pieces/<monster>.rs`에 `monster_only: true`와 `presentation`을 작성하고 같은 폴더 `mod.rs`의 전역 레지스트리에 등록한다. 새 이미지 키를 사용하면 `web/src/assets/pieces/<image_key>-white.svg`·`<image_key>-black.svg`와 `provenance.json`을 추가한다. 기존 몬스터를 재사용하면 이 단계를 생략한다. [기물과 이미지 등록](adding-pieces.md)
- [ ] **조우 정의 파일 작성**: `crates/chesslayer/src/modes/<squad>/content/encounters/<의미_있는_이름>.rs`에 `EncounterDefinition`을 작성한다. 기존 복수귀의 `floor1/encounter_00.rs` 등은 과거 번호 체계이며, **신규 조우는 진형이나 기믹이 드러나는 의미 있는 파일명**(예: `iron_wall.rs`, `bone_bridge.rs`)을 권장한다. 고유한 `index`와 `id`, 대상 `floor`, `tier: EncounterTier::{Normal, Elite, Boss}`, `placements`와 로얄 설정을 지정한다. 복수귀에서는 기존 인덱스 뒤의 다음 번호를 사용한다.
- [ ] **조우 목록 끝에 등록**: 같은 폴더의 `mod.rs`에 모듈을 선언하고, 모드가 사용하는 `ENCOUNTERS` 슬라이스 **끝**에 `<모듈>::DEFINITION`을 추가한다. `(floor, tier)` 기반 [`FloorPool::for_floor`](../../crates/chesslayer/src/content/encounters/mod.rs)가 새 캠페인의 층별 일반·엘리트·보스 풀을 자동으로 구성한다(2·3층 복수귀 엠부쉬도 해당 층의 엘리트 풀을 사용한다).
- [ ] **계약 검증**: `cargo test -p chesslayer --test content_contracts`로 층별 풀 완전성·인덱스/ID 유일성·적 기물 등록·SVG 존재를 확인하고, 전투 진입은 `cargo test -p chesslayer --test simulator`로 확인한다.

새 캠페인 저장은 원정 시작 시의 조우 목록 길이를 기록한다. 출시된 `index`와 목록 순서, 편성 배치 순서를 유지하고 새 정의를 목록 끝에 추가한다. 별도 `finale`에 연결한 `StartRule::FinalBoss` 조우는 `FloorPool::for_floor`의 층별 보스 후보에서 자동 제외된다.

## 현행 원정과 무한 모드

| 층 | 현재 캠페인 보스 | 편성 정의 |
| --- | --- | --- |
| 1층 | 선봉대 (`1F-B02`) | [floor1](../../crates/chesslayer/src/modes/avenger/content/encounters/floor1) |
| 2층 | 최종진화체 | [플레인형](../../crates/chesslayer/src/modes/avenger/content/encounters/plain.rs) |
| 3층 | 신성 불사조 | [모노피스형](../../crates/chesslayer/src/modes/avenger/content/encounters/monopiece.rs) |
| 최종 결전 | 부족의 독재자 (`FINAL-B01`) | [최종 결전 규칙](final-boss.md) |

1층 첫 단계의 일반전 후보는 홀로 선 왕과 왕관을 쓴 기사다. 이후 일반전 후보는 왕관을 쓴 기사, 쌍둥이 주교, 폰의 성벽이다. 이 배분은 `OpeningOnly`와 `OpeningEligible`로 지정한다. 1층 엘리트 후보는 마하라자·건어물·런던이며 마하라자의 추첨 가중치는 두 배다. 저장의 `legacy` 경로는 2층 이단 부대, 3층 포병대대, 4층 특수부대 편성을 사용한다. `three_floors` 경로는 기존 3층 캠페인 후보를 재생한다. 무한 형식은 기존 등록 37개에서 지도 방 등급별로 편성을 뽑고 진행도에 따라 전투 보정을 적용한다. [무한 전투 규칙](../../crates/chesslayer/src/content/endless.rs) · [복수귀 지도 후보](../../crates/chesslayer/src/modes/avenger/floors.rs)

## 현재 캠페인의 층 규칙

- 정규 2층은 표준·변형 체스 진형의 플레인형으로, 일반 5종·엘리트 10종·보스 최종진화체로 구성한다. 같은 규칙을 따르는 새 편성의 `start_rules`에 `AuthoredFormation`과 `Arbiter`를 지정한다. 전투 시작 시 양측 모든 기물에 아비터를 부여하며, 전투 중 새로 생성·소환되는 기물도 적용 대상이다. 일반·포획 행마에 성공하면 후속 효과와 필수 선택을 처리한 뒤 해당 진영의 턴을 종료한다. [2층 상세 명세](../roadmap/FLOOR_TWO_MONSTER_CONTRACT.md)
- 정규 3층은 이전 1층 리워크 베타에서 개발한 모노피스형 일반 5종·엘리트 4종·보스 신성 불사조를 재사용한다. [1층 리워크 베타 계약](../roadmap/FLOOR_ONE_BETA_CONTRACT.md)

## 등록과 전투 진입

1. `placements`의 순서대로 적 인스턴스 ID를 100부터 할당한다. `Fixed`는 `royal_id`와 `additional_royal_ids`를 사용한다. `UniformDeployed`는 전투 진입 때 난수 한 번으로 주 로얄을 뽑는다. 복수 로얄은 쌍둥이 신과 창고 목표 전투 정의에서 확인할 수 있다. 좌표는 a8이 `(0, 0)`, h1이 `(7, 7)`이다.
2. `Game::start_battle`은 아군 시작 진형을 조립한 뒤 모드의 배치 정책을 적용한다. 복수귀는 일반전의 방어 배치와 무한 모드의 배치 보정을 적용하며, `AuthoredFormation` 조우의 배치는 정의대로 유지한다. `StartRule::EnemyInitiative`는 전투 시작 옵션으로 전달한다.
3. 적 탐색 정책은 `EnemyPolicy::for_encounter`가 결정한다. 지정된 주 로얄의 정책이 있으면 그 정책을 사용한다. 나머지는 전투 등급을 따르며 무한 모드의 `TacticalDoctrine` 보정은 보스 등급의 정책을 선택한다. 주 로얄 정의의 `enemy_intents`는 행동 유형 예고를 따로 지정한다. [전투 AI](../architecture/AI_SEARCH.md) · [적 행동 예고 표](adding-pieces.md#적-행동-예고-표)

`cargo test -p chesslayer --test content_contracts`로 각 층의 일반·엘리트·보스 후보와 적 기물 등록을 확인한다. 편성의 전투 진입은 `cargo test -p chesslayer --test simulator`로 검사한다. 지도 후보를 변경했으면 `act_map`, 화면 미리보기를 변경했으면 `tests/compendium-monsters.spec.ts` 중 관련 사례를 확인한다. [테스트 정책](../development/TESTING.md)

초기 1·2층의 편성, 구행 도입 및 당시 저장 계약은 [편성 이력](../archive/ENCOUNTER_HISTORY.md)에 있다.
