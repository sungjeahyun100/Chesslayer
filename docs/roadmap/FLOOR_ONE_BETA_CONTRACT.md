# 1층 리워크 베타 · 네온 연동 계약

## 시작과 이어하기

기존 `WebGame.start_run_with_mode("avenger", seed, 1, "{}", "floor_one_beta")`로 시작한다. 세션에서는 `start("avenger", 1, "floor_one_beta")`, `resume("floor_one_beta")`, `storage.hasBetaSave`를 사용한다. WASM 명령, 적 Worker, `save()`, `restore(saved)`는 기존 원정과 같다. 브라우저는 베타 이력과 개발자 실행 여부를 `chesslayer.floor_one_beta.run.v1`에 함께 저장한다.

새 베타 원정은 같은 시드의 정규 1층과 동일한 7열 × 15단계 지도와 별도 보스 노드를 사용한다. 경로, 방 유형과 유물 배정을 공유하고, 전투 상대는 별도 난수로 정한다. 일반전마다 일반 몬스터 5종에서, 엘리트전마다 엘리트 4종에서 같은 확률로 한 종을 뽑는다. 엠부쉬 이벤트도 베타 엘리트 4종 중 하나와 싸우며 승리하면 엠부쉬 보상을 받는다. [지도 규칙](../game-design/ACT_MAP.md#1층-리워크-베타)

지도에서 선택할 노드는 `snapshot.map.nodes`의 `available`과 `id`로 읽는다. 조우 ID와 번호는 시드에 관계없이 고정이며, 전투 시뮬레이터는 `simulator_catalog().encounters`에서 같은 번호를 쓴다. 킬러 퀸은 `beta-1F-N02`(1000)이며 마지막 보스는 신성 불사조 `beta-1F-B01`(1001)로 고정이다. 신성의 알을 파괴해 승리한 명령의 응답부터 `mode === "floor_one_beta" && phase === "victory"`이며 `floor`는 1이다.

v28부터 생성형 지도로 시작한 베타 원정은 `"floor_one_beta_map":"generated"`를 기록한다. 이 필드가 없는 기존 베타 저장은 복원 시 시연용 지도를 사용한다. 구형 기록의 0번 킬러 퀸과 1번 신성 불사조처럼 명령에 기록된 노드 번호가 같은 전투를 가리키도록 유지한다.

## 보드 상태

좌표는 `rank * 8 + file`이다. a8은 0, d8은 3이다. 기물의 `id`는 이동·변환 후에도 같다. 아래는 `snapshot.pieces[]`에서 이 기능에 쓰는 필드만 발췌한 예다.

```json
{"id":12,"cell":51,"statuses":[{"id":"explosive","stacks":1,"label":"폭발물"}]}
```

```json
{"id":100,"key":"divine_egg","cell":56,"royal":true,"hatch_turns_remaining":1,"stats":{"health":2,"attack":0}}
```

`key`는 본체일 때 `nova_phoenix`, 알일 때 `divine_egg`다. 알의 `hatch_turns_remaining`은 앞으로 끝나야 하는 적 턴 수다. 첫 적 턴 종료 후 1이 되며, 두 번째 종료 때 부화한 본체의 체력은 2다. 다른 기물에는 카운트 필드가 없다. 표식은 기물의 `statuses`에 있으므로 이동 후에도 기물 ID를 따라간다.

### 은신비숍

`stealth_bishop`의 투명 효과 ID는 `conceal_position`이다. 전투에 있는 적 은신비숍의 이름과 설명은 `snapshot.concealed_enemies[]`로 읽는다. 표시용 보드의 `pieces[]`에는 해당 기물이 빠지며, `inspect_enemy`에서 해당 칸을 조회하면 빈 칸과 같은 응답을 받는다. 조용히 이동한 명령은 위치나 경로를 사건과 로그에 남기지 않는다. 플레이어는 공개 행마 후보로 빈 칸처럼 보이는 위치를 공격할 수 있고, 직접 명중하거나 포획하면 해당 명령의 결과를 받는다.

시드 19의 시뮬레이터에서 이동 후 받은 `snapshot.concealed_enemies`와 `combat_events` 발췌다.

```json
{"concealed_enemies":[{"id":100,"kind":107,"key":"stealth_bishop","name":"은신비숍","description":"킹과 비숍의 행마를 사용하며 움직임이 보이지 않습니다.","royal":true,"effect_id":"conceal_position"}],"combat_events":[]}
```

은신비숍이 e2의 폰을 포획했을 때 `concealed_impact`는 폰의 피격 및 제거만 전달한다. 가호로 막히면 `result`는 `ward`이며 체력이 그대로라면 `hits`를 생략한다.

```json
{"kind":"concealed_impact","targets":[{"cell":52,"piece_id":13}],"result":"hit","hits":[{"cell":52,"piece_id":13,"hp_before":1,"hp_after":0}],"removals":[{"piece_id":13,"cell":52}]}
```

적 Worker는 기존처럼 `recommend_enemy_battle()`의 응답을 그대로 실행한다. 은신비숍의 이동 추천은 `{"type":"enemy_piece_step_selected","piece_id":100,"index":3}`처럼 기물 ID와 후보 인덱스를 전달한다. 엔진이 실행 및 저장 복원 시 실제 출발 칸을 찾는다. 디버거 진단과 저장 재생은 엔진 내부 상태를 다룬다. 공개된 포획 결과와 합법 행마로부터 위치를 추론할 수 있다.

## 미리보기

`WebGame.inspect_enemy(cell)`은 현재 위치에서 표식을 붙일 수 있는 인접 기물, 현재 표식의 점화 중심과 범위, 알의 부화 범위를 `effects`로 제공한다. 표시할 효과가 없으면 필드를 생략한다. `targets`는 대상 칸 번호, `area`는 보드 안의 영향 칸 번호다. 아래는 시드 19에서 d3(43)의 킬러 퀸이 d2(51)에 폭발물을 설치한 직후 조회한 `effects`다.

```json
[
  {"effect_id":"ignite_explosives","targets":[51],"area":[43,50,51,52,59]},
  {"effect_id":"plant_explosive","targets":[50,52],"area":[]}
]
```

조회는 게임 상태를 바꾸지 않는다. 적 Worker가 선택한 명령은 기존 `recommend_enemy_battle()` 경로로 따로 전달된다. 점화 명령의 대상은 능력을 쓰는 퀸의 칸이며, 실제로 폭발한 중심은 아래 이벤트의 `targets`에서 읽는다.

## 확정 사건

`snapshot.combat_events`는 직전 명령에서 발생한 사건을 엔진 순서대로 담는다. 화면은 새로 성공한 명령의 응답에서 이 배열을 한 번 소비한다. 조회·이어하기로 스냅샷을 다시 표시할 때는 지속 상태를 읽는다.

| effect_id | action_id | targets | area와 hits |
| --- | --- | --- | --- |
| `plant_explosive` | `plant_explosive` | 표식을 붙이는 대상 | 직접 부여 |
| `ignite_explosives` | `ignite_explosives` | 점화 직전의 모든 중심과 원래 점유 기물 ID | 중심 포함 십자 합집합과 실제 피격 |
| `nova_phoenix_to_egg` | `reaction` | 변환한 로얄과 변환 칸 | 같은 칸에서 즉시 알 생성 |
| `divine_egg_hatch` | `reaction` | 부화한 로얄과 부화 칸 | 중심을 제외한 상하좌우와 실제 피격 |
| `divine_egg_blast` | `reaction` | 폭발을 시작한 알 | 폭발의 연쇄 반응으로 알까지 제거됐을 때의 범위와 피격. `destination`은 null |

기존 `kind: "action_resolved"`를 사용한다. `actor_id`는 효과 주체이며 `destination`은 효과가 끝난 뒤 그 주체의 칸이다. 주체가 사라지면 null이다. `hits[]`의 `cell`, `piece_id`는 피격 시점의 칸과 기물이다. `hp_before`, `hp_after`는 해당 피해로 바뀐 체력이며 치명타는 0으로 표시한다. 빈 피격 목록은 생략한다. 화면은 피해나 사망을 보드 차이로 다시 계산할 필요가 없다.

### 시드 19에서 관측한 명령별 JSON

첫 설치 명령의 `combat_events`다.

```json
[{"kind":"action_resolved","action_id":"plant_explosive","effect_id":"plant_explosive","actor_id":100,"from":43,"targets":[{"cell":51,"piece_id":12}],"destination":43,"result":"none","path":[43],"area":[]}]
```

다음 적 턴에 점화하면 퀸 자신도 피해를 입는다. 이 명령의 최종 스냅샷은 이미 보상 단계이며 피격 정보는 그대로 전달된다.

```json
[{
  "kind":"action_resolved","action_id":"ignite_explosives","effect_id":"ignite_explosives","actor_id":100,
  "from":43,"targets":[{"cell":51,"piece_id":12}],"destination":null,"result":"hit","path":[43],
  "area":[43,50,51,52,59],
  "hits":[
    {"cell":43,"piece_id":100,"hp_before":3,"hp_after":0},
    {"cell":50,"piece_id":11,"hp_before":1,"hp_after":0},
    {"cell":51,"piece_id":12,"hp_before":1,"hp_after":0},
    {"cell":52,"piece_id":13,"hp_before":1,"hp_after":0},
    {"cell":59,"piece_id":4,"hp_before":1,"hp_after":0}
  ]
}]
```

보스전에서 불사조가 호신용품을 지닌 a1 룩을 잡으면, 반격으로 일어난 변환이 먼저 기록되고 이어서 이동 결과가 기록된다. 변환 직후 카운트는 2이며 이 명령으로 적 턴도 끝나므로 반환된 알의 카운트는 1이다. 플레이어 턴 중에 변환되면 다음 적 턴이 끝날 때까지 2를 유지한다.

```json
[
  {"kind":"action_resolved","action_id":"reaction","effect_id":"nova_phoenix_to_egg","actor_id":100,"from":56,"targets":[{"cell":56,"piece_id":100}],"destination":56,"result":"none","path":[56],"area":[]},
  {"kind":"action_resolved","action_id":"move","effect_id":"take_move","actor_id":100,"from":48,"targets":[{"cell":56,"piece_id":1}],"destination":56,"result":"hit","path":[48,56],"area":[]}
]
```

다음 적 턴에 알은 합법 행동이 없어 기존 턴 넘김 명령으로 종료한다. 엔진이 b1의 나이트에 피해를 준 뒤 a1에서 부화하며 한 건의 결과를 돌려준다. 알을 먼저 파괴하면 그 명령의 결과와 베타 승리 상태에서 끝난다.

```json
[{"kind":"action_resolved","action_id":"reaction","effect_id":"divine_egg_hatch","actor_id":100,"from":56,"targets":[{"cell":56,"piece_id":100}],"destination":56,"result":"none","path":[56],"area":[57,48],"hits":[{"cell":57,"piece_id":2,"hp_before":1,"hp_after":0}]}]
```

## 추가 몬스터와 능력

신규 전투는 모두 e8(4)의 적 로얄 ID 100 하나로 시작한다. 능동 능력은 적 턴을 소모한다. 아래 기물과 조우의 식별자는 베타와 전투 시뮬레이터에서 공통으로 사용한다.

| 등급 | 조우 ID / 번호 | 기물 key | 체력 / 공격력 | ability_id 및 effect_id |
| --- | --- | --- | --- | --- |
| 일반 | `beta-1F-N01` / 1002 | `teleporter` | 4 / 1 | `position_shift` |
| 일반 | `beta-1F-N03` / 1003 | `pregnant_ghost` | 3 / 1 | `unequal_exchange` |
| 일반 | `beta-1F-N04` / 1004 | `vampire` | 3 / 1 | `vampirism` |
| 일반 | `beta-1F-N05` / 1005 | `stealth_bishop` | 1 / 1 | 상시 효과 `conceal_position` |
| 엘리트 | `beta-1F-E01` / 1006 | `typhoon` | 5 / 2 | `whirlwind`, `escort` |
| 엘리트 | `beta-1F-E02` / 1007 | `dimensional_guerrilla` | 4 / 3 | `space_expansion` |
| 엘리트 | `beta-1F-E03` / 1008 | `the_world` | 5 / 2 | `time_stop` |
| 엘리트 | `beta-1F-E04` / 1009 | `the_hand` | 3 / 1 | `space_erasure`, `annihilation` |

`inspect_enemy(cell).effects[]`에는 사용 가능한 신규 능력의 `ability_id`, `effect_id`, `min_targets`, `max_targets`, `targets`, `area`가 담긴다. 아래 선택 배열을 그대로 `enemy_ability_selected`의 `targets`에 보낸다. `from`은 시전자 칸이고 `ability`는 능력 ID다. Worker는 이를 기존 `recommend_enemy_battle()` 응답으로 돌려준다.

| 선택 수 | 인카운터 능력 | 선택 및 미리보기 |
| --- | --- | --- |
| 1 | 위치 쉬프트, 흡혈 | `targets`에서 대상 칸 하나를 선택한다. |
| 2 | 연행, 공간 삭제 | `ordered_targets`의 `[대상 기물의 칸, 인접 빈 도착 칸]` 한 쌍을 사용한다. `area`는 도착 후보 칸이다. |
| 0 | 불평등 교환, 소용돌이, 공간 팽창, 시간정지, 소멸 | `targets: []`를 사용한다. `area`는 각각 소모할 시체, 섞일 기물, 열리는 외곽, 빈 배열, 인접 8칸 중 유효한 칸이다. |

불평등 교환의 `possible_hits`에는 무작위 피해 후보 칸이 담긴다. 명령이 적용된 뒤 실제로 피해를 입은 기물은 `hits`에서 읽는다.

아래는 시드 19에서 20번 칸으로 이동한 유령 임산부의 `inspect_enemy(20).effects` 응답이다.

```json
[{"effect_id":"unequal_exchange","ability_id":"unequal_exchange","min_targets":0,"max_targets":0,"targets":[],"area":[4],"possible_hits":[48,49,50,51,52,53,54,55,56,57,58,59,61,62,63]}]
```

`action_resolved.targets`는 빈 배열일 수 있다. 대상 칸에 기물이 없던 경우 대상의 `piece_id`는 null이다. `relocations[]`는 실제로 옮겨진 기물의 `{piece_id, from, to}`를 담는다. `corpse_changes[]`는 `{piece_id, cell, change}`를 담고 `change`는 `created` 또는 `consumed`다. `removals[]`는 실제로 제거된 기물의 `{piece_id, cell}`을 담는다. 강제 제거가 다른 형태로 바뀌는 반응을 일으키면 그 기물 ID는 유지된다. 빈 결과 목록은 생략한다. `hits[]`에서 체력이 감소한 항목은 피해, 증가한 항목은 회복이다.

### 재배치

위치 쉬프트는 진영과 로얄 여부에 관계없이 다른 기물 하나와 위치를 교환한다. 소용돌이는 태풍과 상대 로얄을 제외하고 참여 기물의 기존 칸들을 섞는다. 두 능력 모두 기물 ID와 기물별 상태를 유지하며 재배치는 한 번에 확정된다. 연행은 상대 비로얄, 공간 삭제는 시전자 외 기물이 대상이다. 두 능력 모두 유효한 인접 빈 칸을 함께 선택한다.

다음은 시드 19의 시뮬레이터에서 받은 위치 쉬프트, 연행, 공간 삭제 응답의 `combat_events`다.

```json
[[{"kind":"action_resolved","action_id":"position_shift","effect_id":"position_shift","actor_id":100,"from":4,"targets":[{"cell":60,"piece_id":5}],"destination":60,"result":"none","path":[4],"area":[],"relocations":[{"piece_id":100,"from":4,"to":60},{"piece_id":5,"from":60,"to":4}]}],
 [{"kind":"action_resolved","action_id":"escort","effect_id":"escort","actor_id":100,"from":4,"targets":[{"cell":48,"piece_id":14},{"cell":12,"piece_id":null}],"destination":4,"result":"none","path":[4],"area":[],"relocations":[{"piece_id":14,"from":48,"to":12}]}],
 [{"kind":"action_resolved","action_id":"space_erasure","effect_id":"space_erasure","actor_id":100,"from":4,"targets":[{"cell":60,"piece_id":5},{"cell":12,"piece_id":null}],"destination":4,"result":"none","path":[4],"area":[],"relocations":[{"piece_id":5,"from":60,"to":12}]}]]
```

소용돌이 응답에서 확정된 대상의 이동 목록을 순서대로 재생한다.

```json
[{"kind":"action_resolved","action_id":"whirlwind","effect_id":"whirlwind","actor_id":100,"from":4,"targets":[],"destination":4,"result":"none","path":[4],"area":[48,49,50,51,52,53,54,55,56,57,58,59,61,62,63],"relocations":[{"piece_id":14,"from":53,"to":48},{"piece_id":6,"from":61,"to":49},{"piece_id":7,"from":62,"to":50},{"piece_id":11,"from":50,"to":52},{"piece_id":1,"from":56,"to":53},{"piece_id":16,"from":55,"to":54},{"piece_id":9,"from":48,"to":55},{"piece_id":8,"from":63,"to":56},{"piece_id":13,"from":52,"to":57},{"piece_id":2,"from":57,"to":58},{"piece_id":15,"from":54,"to":59},{"piece_id":4,"from":59,"to":61},{"piece_id":10,"from":49,"to":62},{"piece_id":3,"from":58,"to":63}]}]
```

### 시체, 흡혈, 강제 제거

유령 임산부의 두 단계 행마는 한 행동으로 처리한다. 시체는 그 행동의 출발 칸에만 남는다. 불평등 교환은 보드 위 시체를 모두 소모한다. 상대 비로얄 중 소모한 수와 남은 대상 수의 작은 값을 사용해 중복 없이 무작위로 뽑고, 각각 체력을 1 줄인다.

흡혈은 킹과 나이트의 행마 범위 안에 있는 기물의 체력을 2 줄인다. 발동 결과로 혈귀의 체력은 초기 체력을 넘어 2 증가할 수 있다. 대상의 가호가 발동하면 피해와 회복 대신 `result: "ward"`가 기록된다. 소멸은 주변 기물을 체력과 무관하게 강제 제거하며 로얄도 범위에 포함된다. 제거한 기물에 등록된 사망 반응을 처리한 뒤 전투 결과를 확정한다.

다음은 시체 생성, 불평등 교환, 흡혈, 소멸의 WASM `combat_events`다.

```json
[[{"kind":"action_resolved","action_id":"move","effect_id":"take_move","actor_id":100,"from":4,"targets":[{"cell":20,"piece_id":null}],"destination":20,"result":"none","path":[4,12,20],"area":[],"corpse_changes":[{"piece_id":2000000,"cell":4,"change":"created"}]}],
 [{"kind":"action_resolved","action_id":"unequal_exchange","effect_id":"unequal_exchange","actor_id":100,"from":20,"targets":[],"destination":20,"result":"hit","path":[20],"area":[4],"hits":[{"cell":58,"piece_id":3,"hp_before":1,"hp_after":0}],"corpse_changes":[{"piece_id":2000000,"cell":4,"change":"consumed"}],"removals":[{"piece_id":3,"cell":58}]}],
 [{"kind":"action_resolved","action_id":"vampirism","effect_id":"vampirism","actor_id":100,"from":36,"targets":[{"cell":51,"piece_id":12}],"destination":36,"result":"hit","path":[36],"area":[],"hits":[{"cell":51,"piece_id":12,"hp_before":1,"hp_after":0},{"cell":36,"piece_id":100,"hp_before":3,"hp_after":5}],"removals":[{"piece_id":12,"cell":51}]}],
 [{"kind":"action_resolved","action_id":"annihilation","effect_id":"annihilation","actor_id":100,"from":4,"targets":[],"destination":4,"result":"hit","path":[4],"area":[11,13,3,5,12],"removals":[{"piece_id":5,"cell":12}]}]]
```

### 아공간과 시간정지

기존 보드 칸은 계속 0–63을 쓴다. 아공간의 36칸은 64–99를 쓰며 rank -1에서 8까지, 각 줄에서 file -1에서 8까지 외곽 칸을 순서대로 배정한다. 열린 동안 `snapshot.subspace = { actor_id, remaining, cells }`이고 `cells[]`는 `{ cell, file, rank }`다. `snapshot.pieces[].cell`과 게릴라의 이동 및 이벤트에도 같은 칸 ID를 사용한다. 게릴라는 아공간에 진입하거나 그곳에서 움직이고 원래 보드에 나올 수 있다. 상대의 이동과 포획, 사격, 카드, 범위 효과는 외곽에 닿지 않는다.

공간 팽창은 시전 턴을 제외한 양측 턴 종료 두 번 뒤 붕괴한다. 붕괴 시 외곽에 있는 게릴라는 가장 가까운 빈 보드 칸으로 돌아온다. 거리가 같으면 칸 ID가 작은 쪽을 사용한다. 복귀 좌표는 `space_expansion` 종료 사건의 `relocations`에 들어간다. 기본 1행동 전투에서 게릴라가 시전 다음 적 턴에 아공간으로 들어가면 진입과 붕괴가 같은 응답에 담긴다. 아래 WASM 예제에서는 69번 칸에 들어갔다가 3번 칸으로 복귀한다. 첫 예제의 `ring_excerpt`는 실제 `subspace.cells`의 앞부분을 뽑은 것이다.

```json
{"event":[{"kind":"space_expansion","actor_id":100,"remaining":2,"phase":"started"},{"kind":"action_resolved","action_id":"space_expansion","effect_id":"space_expansion","actor_id":100,"from":4,"targets":[],"destination":4,"result":"none","path":[4],"area":[64,65,66,67,68,69,70,71,72,73,74,75,76,77,78,79,80,81,82,83,84,85,86,87,88,89,90,91,92,93,94,95,96,97,98,99]}],"actor_id":100,"remaining":2,"ring_excerpt":[{"cell":64,"file":-1,"rank":-1},{"cell":65,"file":0,"rank":-1},{"cell":66,"file":1,"rank":-1},{"cell":67,"file":2,"rank":-1},{"cell":68,"file":3,"rank":-1},{"cell":69,"file":4,"rank":-1},{"cell":70,"file":5,"rank":-1}]}
```

```json
[{"kind":"action_resolved","action_id":"move","effect_id":"take_move","actor_id":100,"from":4,"targets":[{"cell":69,"piece_id":null}],"destination":69,"result":"none","path":[4,69],"area":[]},{"kind":"space_expansion","actor_id":100,"remaining":0,"phase":"ended","relocations":[{"piece_id":100,"from":69,"to":3}]}]
```

시간정지가 활성화되면 `snapshot.time_stop = { actor_id, remaining }`이 제공된다. 시전 직후 3이며 플레이어 턴 종료마다 하나씩 차감한다. 이 기간에 플레이어는 `end_turn`만 실행할 수 있고 손패는 보존된다. 정상적인 드로우와 턴 종료 손패 처리는 시간정지가 끝난 다음 플레이어 턴부터 재개한다. 정상 플레이어 턴을 한 번 마치면 더 월드가 다시 시전할 수 있다. 상태가 종료되면 해당 스냅샷 필드가 생략되고 `phase: "ended"`, `remaining: 0` 사건이 생긴다.

```json
{"event":[{"kind":"time_stop","actor_id":100,"remaining":3,"phase":"started"},{"kind":"action_resolved","action_id":"time_stop","effect_id":"time_stop","actor_id":100,"from":4,"targets":[],"destination":4,"result":"none","path":[4],"area":[]}],"time_stop":{"actor_id":100,"remaining":3}}
```

```json
[{"kind":"time_stop","actor_id":100,"remaining":0,"phase":"ended"}]
```

## 베타에 적용한 선택

킬러 퀸은 d8의 단독 로얄이다. 점화는 겹친 칸에도 한 번만 피해 4를 주고 점화한 표식을 소모한다. 불사조는 d8에서 비숍과 킹을 합친 행마를 사용한다. 호신용품을 포함한 강제 제거도 본체를 알로 바꾸며 부화 횟수에 한도를 두지 않는다. 이 선택은 1차 베타에 적용한다.

킬러 퀸은 일반 탐색 예산을 쓰고, 신성 불사조는 기존 엘리트 예산을 쓴다. 신규 능력도 공통 AI가 실전 전투 규칙으로 평가한다. 무작위 선택은 작은 경우의 수를 분기해 평가하고, 경우의 수가 많으면 실전 시드와 독립적인 표본으로 기대값을 근사한다. 정식 1층의 출현 단계·가중치, 콘텐츠 점수와 몬스터별 AI 튜닝은 미정이다.

## 추가 구현 변경 파일

| 영역 | 주요 파일 |
| --- | --- |
| 기물과 편성 | `content/pieces/floor_one_beta.rs`, `content/encounters/floor_one_beta.rs`, 각 레지스트리 |
| 능력과 효과 | `battle/active_abilities.rs`, `battle/specials/monopiece.rs`, `battle/effect_command.rs`, `battle/combat_state.rs` |
| 지속 상태와 전투 제한 | `battle/timed_effects.rs`, `battle.rs`, `game.rs`, `game/battle_flow.rs`, `cards.rs`, 체섬블리 보드 |
| 탐색과 명령 | `ai.rs`, `ai/analysis.rs`, `ai/evaluation.rs`, `game/enemy_turn.rs` |
| WASM과 화면 계약 | `battle/presentation.rs`, `game/snapshot.rs`, `crates/chesslayer-web/src/lib.rs`, `web/src/types.ts`, `web/src/game/combatPlan.ts` |
| 베타 접근 | `game/progression.rs`, `web/src/ActMap.tsx`, 시뮬레이터 카탈로그 |
| 회귀 검증 | `crates/chesslayer/tests/timed_monsters.rs`, `crates/chesslayer/tests/simulator.rs`, 전투·편성·저장 테스트 |

## 초기 구현 변경 파일

| 디렉터리 | 파일 |
| --- | --- |
| `crates/chesslayer/src/content/encounters/` | `floor_one_beta.rs`, `mod.rs` |
| `crates/chesslayer/src/content/pieces/` | `killer_queen.rs`, `nova_phoenix.rs`, `divine_egg.rs`, `queen.rs`, `mod.rs` |
| `crates/chesslayer/src/content/` | `statuses.rs`, `cards/avenger.rs` |
| `crates/chesslayer/src/` | `game.rs`, `game/battle_flow.rs`, `game/progression.rs`, `game/snapshot.rs`, `map.rs`, `battle.rs` |
| `crates/chesslayer/src/battle/` | `phoenix.rs`, `active_abilities.rs`, `combat_state.rs`, `effect_command.rs`, `effects.rs`, `mechanics.rs`, `presentation.rs` |
| `crates/chesslayer/src/battle/mechanics/` | `combat.rs`, `shooting.rs`, `statuses.rs`, `status_view.rs` |
| `crates/chesslayer/src/ai/` | `evaluation.rs`, `tests.rs` |
| `crates/chesslayer-web/src/` | `lib.rs` |
| `web/src/` | `game/useRunStorage.ts`, `types.ts` |
| `docs/roadmap/` | `FLOOR_ONE_BETA_CONTRACT.md` |
