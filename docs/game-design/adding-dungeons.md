# 던전 정의와 크로니클 추가 가이드

Chesslayer의 원정 콘텐츠는 공용 원정 엔진(`Game`), 지도 생성기(`ActMap`), 전투 엔진(`Battle`), 저장 계층(`GameSave`)과 분리된 독립 `DungeonDefinition` 단위로 정의한다. [던전 레지스트리](../../crates/chesslayer/src/content/dungeons/mod.rs)

## 1. 기본 던전 구조 (`DungeonDefinition`)

각 기본 던전은 `crates/chesslayer/src/content/dungeons/<dungeon>.rs`에 `pub const DEFINITION: DungeonDefinition`으로 선언한다.

| 필드 | 타입 | 역할 |
| --- | --- | --- |
| `id` | `&'static str` | 저장과 API에 사용하는 고유 문자열 키 (`""`, `"chronicle"` 예약어 금지) |
| `name` | `&'static str` | UI·도감·원정 현황에 표시할 던전 이름 |
| `description` | `&'static str` | 던전 선택 및 지도 헤더에 표시할 설명 |
| `map` | `MapGenerationRules` | `grid_rows`, `lanes`(1~7), `path_count`, `fixed_rows`, `weights`, `relic_pool` (표준은 `MapGenerationRules::STANDARD`) |
| `normal_encounters` | `&'static [EncounterDefinition]` | 일반 전투 노드의 조우 풀 (`EncounterTier::Normal`, 1개 이상) |
| `elite_encounters` | `&'static [EncounterDefinition]` | 엘리트 노드의 조우 풀 (`EncounterTier::Elite`, 1개 이상) |
| `boss_encounters` | `&'static [EncounterDefinition]` | 보스 노드의 조우 풀 (`EncounterTier::Boss`, 1개 이상) |
| `events` | `&'static [EventKind]` | 이벤트 노드에서 출현 가능한 이벤트 목록 (`EventNode`가 공용 처리) |
| `rewards` | `DungeonRewardRules` | 일반·엘리트·보스 전투 금화(`combat_gold`, `elite_gold`, `boss_gold`)와 드랍 아이템 규칙(`DungeonRewardRules::for_tier` 재사용 가능) |
| `settings` | `DungeonSettings` | 던전 고유 설정 (`arbiter`, `economy_tier`) |

현행 기본 던전은 다음과 같다.

| 던전 | ID | 조우 출처 | 고유 설정 |
| --- | --- | --- | --- |
| 오프닝 | `opening` | [opening.rs](../../crates/chesslayer/src/content/dungeons/opening.rs) | `arbiter: false`, `economy_tier: 1` |
| 폴리 | `poly` | [poly.rs](../../crates/chesslayer/src/content/dungeons/poly.rs) | `arbiter: true`, `economy_tier: 2` |
| 모노 | `mono` | [mono.rs](../../crates/chesslayer/src/content/dungeons/mono.rs) | `arbiter: false`, `economy_tier: 3` |

## 2. 새 기본 던전 추가 절차

새 기본 던전을 출시할 때 공용 원정 엔진(`game/`), 저장 계층(`save.rs`), 전투 엔진(`battle/`), UI 컴포넌트를 수정할 필요가 없다.

1. **조우 정의 준비**: 신규 몬스터·조우가 필요하면 [기물 추가 가이드](adding-pieces.md)와 [몬스터 편성 가이드](encounters.md)에 따라 고유한 `index`와 `id`를 가진 `EncounterDefinition`을 작성한다.
2. **던전 모듈 작성**: `crates/chesslayer/src/content/dungeons/<new_dungeon>.rs` 파일을 만들고 `ID`와 `DEFINITION: DungeonDefinition`을 정의한다.
3. **레지스트리 등록**: `crates/chesslayer/src/content/dungeons/mod.rs`에 `mod <new_dungeon>;`를 선언하고 `BASIC_DUNGEONS` 슬라이스에 `<new_dungeon>::DEFINITION`을 추가한다.
   - `DungeonRegistry::try_new`가 중복 던전 ID, 빈 풀, 등급 불일치, 지도 범위, 미등록 보상 아이템, 조우 ID/인덱스 충돌을 자동 검증한다.
   - `dungeon_catalog()`, `encounter_catalog()`, `Game::new_dungeon`, `Game::new_chronicle`이 `BASIC_DUNGEONS`에서 자동으로 새 던전을 읽는다.

## 3. 크로니클 편입과 진행 중 원정 보존

- **단일 진실 원천**: 크로니클(`ExpeditionKind::Chronicle`)은 별도의 몬스터나 노드 정의를 복제하지 않고, 시작 시점 `DungeonRegistry::chronicle_ids()`의 기본 던전 목록을 그대로 연결한다.
- **경로 보존 계약**: 원정 시작 시 확정된 던전 목록(`ExpeditionRoute.dungeons`)과 현재 위치(`cursor`)는 `GameSave.current.route`에 저장된다.
- 새 기본 던전을 `BASIC_DUNGEONS` 끝에 추가하더라도:
  - 이전에 저장해 진행 중인 크로니클 원정은 시작 당시의 던전 목록을 유지하며 기존 마지막 던전 보스 처치로 정상 클리어된다.
  - 새로 시작하는 크로니클 원정부터 신규 던전이 포함된다.

## 4. 저장 호환성 및 검증

- 기존 던전 목록에 단순히 신규 던전을 추가하는 변경만으로는 저장 형식이 깨지지 않지만, 기존 던전의 조우·보상·규칙 해석이나 직렬화 형식을 변경할 때는 `SCHEMA_VERSION` / `RULESET_ID` 갱신 기준을 따른다. [저장 계약](../architecture/SAVE_STATE_DESIGN.md)
- 던전 추가·변경 후 기본 검증:
  - `cargo test -p chesslayer --test dungeons`
  - `cargo test -p chesslayer --test content_contracts`
  - `cargo test -p chesslayer --test act_map`
  - `cargo test -p chesslayer-web`
