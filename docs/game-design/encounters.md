# 몬스터 편성과 출현 경로

몬스터 등록부는 층별 편성과 최종 결전을 포함한다. 각 편성 파일의 `EncounterDefinition`에 표시 이름, 층과 등급, 적 기물 배치, 로얄 선정 방식과 시작 규칙을 둔다. [몬스터 등록부](../../crates/chesslayer/src/content/encounters/mod.rs)

## 현행 원정과 무한 모드

| 층 | 원정 지도 보스 | 편성 정의 |
| --- | --- | --- |
| 1층 | 선봉대 (`1F-B02`) | [floor1](../../crates/chesslayer/src/content/encounters/floor1) |
| 2층 | 이단 부대 · 영원한 주빈 (`2F-B03`) | [floor2](../../crates/chesslayer/src/content/encounters/floor2) |
| 3층 | 포병대대 (`3F-B01`) | [floor3](../../crates/chesslayer/src/content/encounters/floor3) |
| 4층 | 특수부대 (`4F-B01`) | [floor4](../../crates/chesslayer/src/content/encounters/floor4) |
| 최종 결전 | 부족의 독재자 (`FINAL-B01`) | [최종 결전 규칙](final-boss.md) |

1층 첫 단계의 일반전 후보는 홀로 선 왕과 왕관을 쓴 기사다. 이후 일반전 후보는 왕관을 쓴 기사, 쌍둥이 주교, 폰의 성벽이다. 1층 엘리트 후보는 마하라자·건어물·런던이다. 2~4층은 각 층의 일반·엘리트 후보를 사용한다. 구행, 군세, 쌍둥이 신 등 이전 원정 보스도 등록부에 있다. 무한 모드의 지도는 등록부의 편성을 콘텐츠 ID 등급별로 뽑고 진행도에 따라 전투 보정을 적용한다. [무한 모드 전투 규칙](../../crates/chesslayer/src/content/endless.rs) · [원정 지도](ACT_MAP.md)

## 정규 원정 편성 계획

정규 1층은 현행 편성을 유지한다. 정규 2·3층의 개편 편성은 확정 기획이며 구현 예정이다. [전체 층 순서와 최종 결전 진입](ACT_MAP.md#정규-원정-개편-계획)

- 정규 2층은 표준·변형 체스 진형의 플레인형으로, 일반 5종·엘리트 10종·보스 최종진화체로 구성한다. 전투 시작 시 양측 모든 기물에 아비터를 부여하며, 전투 중 새로 생성·소환되는 기물도 적용 대상이다. 일반·포획 행마에 성공하면 후속 효과와 필수 선택을 처리한 뒤 남은 행마권과 무관하게 행마한 기물의 진영 턴을 종료한다. [2층 상세 명세](../roadmap/FLOOR_TWO_MONSTER_CONTRACT.md)
- 정규 3층은 1층 리워크 베타에서 개발한 모노피스형 일반 5종·엘리트 4종·보스 신성 불사조를 재사용한다. 1층 리워크 베타는 전용 조우 ID와 저장·재생 계약을 사용하는 별도 모드다. [1층 리워크 베타 계약](../roadmap/FLOOR_ONE_BETA_CONTRACT.md)

## 등록과 전투 진입

1. 해당 층의 `encounter_*.rs`에 `index`, 콘텐츠 `id`, `floor`, `tier`, `placements`를 지정하고 층 모듈과 `ENCOUNTERS`에 연결한다. 원정 지도에 출현시킬 경우 해당 층 후보 또는 보스 연결도 확인한다.
2. `placements`의 순서대로 적 인스턴스 ID를 100부터 할당한다. `Fixed`는 `royal_id`와 `additional_royal_ids`를 사용한다. `UniformDeployed`는 전투 진입 때 난수 한 번으로 주 로얄을 뽑는다. 복수 로얄은 쌍둥이 신과 창고 목표 전투 정의에서 확인할 수 있다. 좌표는 a8이 `(0, 0)`, h1이 `(7, 7)`이다.
3. `Game::start_battle`은 아군 시작 진형을 조립한 뒤 일반전의 방어 배치와 무한 모드의 배치 보정을 적용한다. `StartRule::EnemyInitiative`는 전투 시작 옵션으로 전달한다. 다른 시작 규칙의 실제 처리와 기물 능력은 `Battle`과 해당 정의에서 확인한다. 기본 편성, 실행 중 배치, 도감의 전투 시작 미리보기는 각 호출부의 조건을 확인한다.
4. 적 탐색 정책은 `EnemyPolicy::for_encounter`가 결정한다. 지정된 주 로얄의 정책이 있으면 그 정책을 사용한다. 나머지는 전투 등급을 따르며 무한 모드의 `TacticalDoctrine` 보정은 보스 등급의 정책을 선택한다. 주 로얄 정의의 `enemy_intents`는 행동 유형 예고를 따로 지정한다. [전투 AI](../architecture/AI_SEARCH.md) · [적 행동 예고 표](adding-pieces.md#적-행동-예고-표)

기존 인덱스와 배치 순서를 유지한다. 콘텐츠의 신규 등록은 `cargo test -p chesslayer --test encounters`로 검사한다. 지도 후보를 변경했으면 `act_map`, 화면 미리보기를 변경했으면 `tests/compendium-monsters.spec.ts` 중 관련 사례를 확인한다. [테스트 정책](../development/TESTING.md)

초기 1·2층의 편성, 구행 도입 및 당시 저장 계약은 [편성 이력](../archive/ENCOUNTER_HISTORY.md)에 있다.
