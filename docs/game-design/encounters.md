# 몬스터 편성과 출현 경로

각 `EncounterDefinition`은 표시 이름, 층과 등급, 적 배치, 로얄 선정 방식, 전투 시작 규칙을 정의한다. 원정 지도와 몬스터 도감은 `campaign_definitions()`에서 현행 편성을 읽고, 전투 시뮬레이터와 원정 디버거는 공용 레지스트리에서 이전 편성도 열 수 있다. [조우 레지스트리](../../crates/chesslayer/src/content/encounters/mod.rs)

## 몬스터와 조우 등록

1. 새 기물은 `content/pieces/`에 `monster_only: true`와 표시 정보를 정의하고 레지스트리에 추가한다. 새 이미지 키에는 양 진영 SVG와 출처를 등록한다. [기물 추가 가이드](adding-pieces.md)
2. `content/encounters/` 아래 진형이나 기믹을 나타내는 파일에 새 조우를 정의한다. 고유한 `index`와 `id`, 대상 `floor`, `tier`, `placements`, 로얄을 지정한다.
3. `ENCOUNTERS` 슬라이스 끝에 추가한 뒤, 해당 던전 모듈(`content/dungeons/`)의 등급별 조우 풀에 연결한다. `campaign_definitions()`는 등록된 기본 던전(`DungeonRegistry`)의 전체 조우를 노출한다. [던전 추가 가이드](adding-dungeons.md)

적 인스턴스 ID는 배치 순서대로 100부터 할당한다. `Fixed`는 `royal_id`와 `additional_royal_ids`를 읽고, `UniformDeployed`는 전투 진입 시 로얄을 한 기 뽑는다. 좌표 a8은 `(0, 0)`, h1은 `(7, 7)`이다.

## 기본 던전

| 던전 | 편성 |
| --- | --- |
| 오프닝 (`opening`) | [기본 편성](../../crates/chesslayer/src/content/encounters/floor1) |
| 폴리 (`poly`) | [플레인형](../../crates/chesslayer/src/content/encounters/plain.rs) |
| 모노 (`mono`) | [모노피스형](../../crates/chesslayer/src/content/encounters/monopiece.rs) |

일반전에서 `AuthoredFormation`이 없으면 아군 배치를 고려해 방어 배치를 적용한다. `EnemyInitiative`는 적 선공을 요청하고, `Arbiter`는 양측에 아비터를 적용한다. 아비터가 있는 진영은 성공한 행마의 후속 효과와 필수 선택을 마치면 턴을 넘긴다. 조우 등급과 주 로얄의 정책을 읽어 탐색 예산과 평가 방식을 결정한다. 모노피스 전투는 내부 의도 슬롯도 사용한다. [전투 AI](../architecture/AI_SEARCH.md)

등록과 층별 후보는 `cargo test -p chesslayer --test content_contracts`, 실제 전투 진입은 `cargo test -p chesslayer --test simulator`, 지도 선택 경로는 `cargo test -p chesslayer --test act_map`으로 확인한다. [테스트 정책](../development/TESTING.md)

## 모노 던전

모든 조우는 지정된 로얄 한 기로 시작한다. [모노 던전 풀](../../crates/chesslayer/src/content/dungeons/mono.rs)의 일반전은 구행, 마하라자(아마존), 텐쿠, 명사수, 국무총리, 가드맨, 슬라임, 괴물 8종이다. 순간이동자, 킬러 퀸, 유령 임산부, 혈귀, 은신비숍은 기존 인덱스 53~57을 유지하고 정예 조우 E05~E09로 이동했다. 기존 정예 4종과 신성 불사조 보스는 그대로다.

[신규 기물 정의](../../crates/chesslayer/src/content/pieces/mono_normals.rs)의 턴과 포획 규칙은 양 진영에 동일하게 적용된다.

- 국무총리는 한 행동에 선봉대장처럼 킹 행마를 최대 두 걸음 이어 간다. 진영의 행동 횟수는 늘어나지 않는다.
- 가드맨은 인접한 빈 칸 하나에 중립 방벽을 설치하고 턴을 끝낸다. 방벽은 포획·피해·파괴를 막고 일반 이동 경로를 차단한다. 도약은 원래 행마를 따른다.
- 슬라임은 피해를 받고 생존하면 분열 대기 상태가 된다. 다음 자기 턴 시작에 대기를 해제하고 인접한 빈 칸에 현재 체력·최대 체력·공격력이 같은 임시 슬라임 한 기를 소환한다. 여러 번 맞아도 한 번만 발동하고 빈 칸이 없으면 건너뛴다. 일반 행동은 그대로 남으며 로얄 지정은 원본에 유지된다.
- 괴물은 포획 후 자신의 위치에서 인접한 여덟 칸에 각각 피해 1을 준다. 아군도 피해를 받으며 사망 반응은 일반 전투와 같은 순서로 처리한다.
