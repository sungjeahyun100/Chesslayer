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

일반전에서 `AuthoredFormation`이 없으면 아군 배치를 고려해 방어 배치를 적용한다. `EnemyInitiative`는 적 선공을 요청하고, `Arbiter`는 양측에 아비터를 적용한다. 아비터가 있는 진영은 성공한 행마의 후속 효과와 필수 선택을 마치면 턴을 넘긴다. 조우 등급과 주 로얄의 정책을 읽어 AI 탐색과 행동 예고를 결정한다. [전투 AI](../architecture/AI_SEARCH.md)

등록과 층별 후보는 `cargo test -p chesslayer --test content_contracts`, 실제 전투 진입은 `cargo test -p chesslayer --test simulator`, 지도 선택 경로는 `cargo test -p chesslayer --test act_map`으로 확인한다. [테스트 정책](../development/TESTING.md)
