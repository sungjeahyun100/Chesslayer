# 원정 이벤트와 휴식

이벤트 노드가 진입하면 `game/nodes/event.rs`는 현재 로스터에 적합한 이벤트를 고르고 방문 상태를 만든다. 직전 이벤트는 다음 후보에서 제외된다. 디버거의 고정 이벤트도 같은 노드 진입 규칙과 대상 검사를 사용한다.

| 이벤트 | 서비스 |
| --- | --- |
| 구조 | 후보 중 하나를 영입하고 배치한다. 지정 로얄의 자리는 교체할 수 없다. |
| 강화의 방 | 진화석을 지급하고 현재 방문에서 강화를 제공한다. |
| 기도의 방 | 부활 가능한 기물에 무료 부활을 제공한다. |
| 상점 | 원정 상점과 동일한 재고 및 명령을 사용한다. |
| 제물방 | 선택한 아군을 로스터에서 제거하고 강화 재료를 지급한다. |
| 대장장이의 방 | 소모품과 진화석을 사용해 강화한다. |
| 앰부쉬 | 비로얄 아군 한 기로 임시 결투에 진입하고 결과를 원정에 반영한다. |
| 지뢰밭 | 선택된 비로얄 아군을 사망 처리한다. |

## 명령과 표시

`Snapshot.event`의 `kind`, `stage`, `instance_id`, `revision`, `service` 및 서비스별 대상이 화면을 구동한다. `event_action`은 방문 ID, 현재 리비전과 구조·부활·강화·소모품·제물 입력을 제출한다. 방문 종료는 엔진이 제공한 `event_choice`를 사용한다. 브라우저 연출은 처리 결과를 표시한다.

휴식 노드는 방문별 영입 상태를 `Snapshot.rest`로, 진화·변환·추출 조건을 `Snapshot.growth`로 제공한다. `rest_recruit`, `rest_skip_recruit`, `rest_clear_slot`, `rest_revive`, `evolve`, `use_item`을 실행한 후 `rest_skip`으로 나간다. 전투 포획 영입과 휴식·구조 배치는 같은 로스터 검증을 사용한다.

[이벤트 정의](../../crates/chesslayer/src/game/nodes/event.rs) · [이벤트 명령](../../crates/chesslayer/src/game/nodes/event/choices.rs) · [휴식](../../crates/chesslayer/src/game/nodes/rest.rs) · [성장](../../crates/chesslayer/src/game/growth.rs)

## 새로운 이벤트 추가 방법

1. **식별자 및 선택지 정의**: [`game/nodes/event.rs`](../../crates/chesslayer/src/game/nodes/event.rs)의 `EventKind`에 새 이벤트 변형을 추가하고, 출현 가능 조건·초기 방문 상태·선택지(`choices`) 생성을 구현한다.
2. **명령·서비스 처리 연결**: 고유 입력이나 서비스(영입·강화·제물·소모품·결투 등)가 필요하면 [`game/nodes/event/choices.rs`](../../crates/chesslayer/src/game/nodes/event/choices.rs)의 명령 실행기와 완료 후처리에 분기를 추가하고, 로스터/보상/전투 규칙은 공용 엔진 API(`game/roster.rs`, `game/growth.rs`, `battle_flow.rs`)를 재사용한다.
3. **스냅샷·저장·디버거 등록**:
   - [`game/nodes/event/state.rs`](../../crates/chesslayer/src/game/nodes/event/state.rs)에서 저장·복원 계약을 유지하고, [`game/snapshot.rs`](../../crates/chesslayer/src/game/snapshot.rs)의 `EventView` 및 [`web/src/types.ts`](../../web/src/types.ts)와 맞춘다.
   - [`game/debugger/catalog.rs`](../../crates/chesslayer/src/game/debugger/catalog.rs)의 이벤트 목록에 새 `EventKind`를 등록한다.
4. **던전 출현 연결 및 UI**:
   - 출현할 던전 정의([`content/dungeons/`](../../crates/chesslayer/src/content/dungeons/mod.rs))의 `DungeonDefinition.events` 슬라이스에 추가한다(기본 공용 이벤트 목록과 던전별 이벤트 풀로 제어).
   - UI가 필요하면 [`web/src/expedition/EventScreen.tsx`](../../web/src/expedition/EventScreen.tsx)에 서비스/선택지 UI를 추가한다.
5. **검증**: `cargo test -p chesslayer events_tests`, `cargo test -p chesslayer --test save_state`, `npm run test:e2e --prefix web -- tests/events.spec.ts`로 상태 전이·왕복 저장을 확인한다.
