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
