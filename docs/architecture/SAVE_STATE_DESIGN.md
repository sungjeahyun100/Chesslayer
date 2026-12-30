# 상태 기반 저장의 Rust 타입과 복원 계약

## 공개 API와 형식

`Game::export_state`와 `Game::restore_state`가 원정·디버거·시뮬레이터 저장을 처리하고, `Profile::export_state`와 `Profile::restore_state`가 계정 단위 영구 프로필 저장을 독립적으로 처리한다. WASM의 `export_state`, `restore_state`, `restore_slot`, `resume_problem` 및 `WebProfile` API가 같은 상태를 JSON으로 교환한다. 전투는 `BattleSave`로도 독립 저장·복원할 수 있다. [공통 저장 접점](../../crates/chesslayer/src/save.rs) · [원정 저장](../../crates/chesslayer/src/game/state.rs) · [프로필 저장](../../crates/chesslayer/src/profile/state.rs) · [전투 저장](../../crates/chesslayer/src/battle/state.rs)

### 형식과 호환성 판정

현재 원정·전투 헤더는 `schema_version: 14`, `ruleset_id: "chesslayer-r22"`와 진단용 `game_version`을 기록한다. 영구 프로필 헤더는 독립 스키마 버전 `PROFILE_SCHEMA_VERSION = 6`을 사용하며, v3~5의 프로필은 복원 시 마이그레이션한다. JSON 입력에서는 버전부터 확인하고, 이후 현재 타입으로 파싱해 하위 상태의 정의·참조·일관성을 검증한다. 중첩된 전투도 같은 버전 검사를 받는다.

직렬화 계약이 바뀌면 해당 `schema_version`을 올린다. 원정 상태의 해석·복원이나 이후 명령 결과가 달라지면 `ruleset_id`를 갱신한다. 이전 버전이나 손상된 JSON은 호환 불가로 안내한다. 영구 프로필(`chesslayer.profile.v1`), 일반 원정(`chesslayer.run.v2`), 디버거와 시뮬레이터는 별도 브라우저 키를 사용하며, 손상·불일치 원본은 덮어쓰지 않고 보존한다(`useProfileStorage`는 `corruptedRef`로 덮어쓰기를 차단하고, 저장 실패 시 직전 직렬화 상태로 롤백한다).

### 개발 책임과 별도 설계

저장값의 타입과 경계 검사는 해당 상태의 소유 모듈에 둔다. `RestoreContext`는 전역 정의·던전 레지스트리와 오류 경로를 제공한다. 외부 계약에는 정의의 안정 문자열 키(`PieceKey`, `DungeonId`, `Relic` 등)를 기록하며, `CORPSE` 같은 비전투 기물의 영구 프로필 등록·복원과 `recruited_pieces` 중복 ID는 복원 검증 단계에서 거부한다. 런타임 조우 번호는 복원 시 현재 등록부에서 다시 찾는다. `applied_transactions` 집합과 원정별 영수증은 `ProfileSave`에 영속화되어 같은 원정의 M과 발견 기록이 중복 지급되지 않게 한다. 리플레이와 클라우드 저장은 별도 설계 범위다. [영구 성장 저장 분리](../game-design/permanent-growth.md#저장-분리-및-불일치중복-방지-계약)

## 원정과 노드의 상태

| 파일 | 저장 책임 |
| --- | --- |
| `game/state.rs`와 `map/state.rs` | 세션, 현재 층과 해당 층의 지도, 자원, 인벤토리, RNG 및 하위 소유자의 저장값 조합 |
| `game/progression/state.rs` | 현재 층의 경로와 완료 지점, 원정 전체의 완료 지점 수와 보스 처치 수, 이전 층들의 정예 처치 수 |
| `game/nodes/state.rs` | 현재 보상·상점·휴식·이벤트 및 앰부쉬 임시 결투의 원정 원본 |
| `game/nodes/event/state.rs`와 `game/nodes/rest/state.rs` | 방문 ID, 리비전, 선택지, 결과 및 휴식 영입 후보 |
| `game/rewards/state.rs`와 `game/shop/state.rs` | 확정된 보상 및 재고, 수령·구매 여부와 발급 커서 |
| `game/debugger/state.rs` | 커스텀 지도, 상태 오버라이드와 디버그 진단. 노드 진입 체크포인트는 `GameSave`에 포함 |

전투가 끝나면 포획 기록과 생존·영구 강화 정보가 로스터에 남는다. 결투 진행 중에는 임시 전투와 복귀할 원정 전투를 모두 저장하고, 현재 이벤트 방문 ID와의 일치를 검사한다. 조회나 복원이 새 후보 추첨이나 지급을 실행하면 안 된다.

## 전투, 적 탐색 및 복원

`BattleSave`는 보드, 로스터, 행동 예산, 마나, 상태와 칸 효과, 기물 능력별 남은 쿨타임(`ability_cooldowns`), 포획 기록, RNG 및 대기 중인 선택을 보관한다. 활성 연출은 재생하지 않는다. `BattleSearchRequest`는 전투 사본, 탐색 티어, 세션 티켓, 보스 승리 시 부활 여부를 전달한다. `remaining_intents`는 모노피스 전투의 남은 내부 슬롯을 담으며 자유 탐색에서는 `null`이다. Worker는 복원한 판에서 추천을 계산하고 실제 명령은 현재 세션에서 다시 검사한다.

### 왕복 검증

저장 직후 스냅샷과 같은 다음 명령을 적용한 뒤의 저장값을 비교한다. 현재 선택 단계, 고정 보상, 앰부쉬 양쪽 판, 보스 전환 및 디버거 체크포인트를 포함한다. [원정 저장 테스트](../../crates/chesslayer/tests/save_state.rs) · [검증 정책](../development/TESTING.md#저장-변경의-왕복-검증)
