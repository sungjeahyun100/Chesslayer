# 1층 리워크 베타 · 네온 연동 계약

## 시작과 이어하기

기존 `WebGame.start_run_with_mode("avenger", seed, 1, "{}", "floor_one_beta")`로 시작한다. 세션에서는 `start("avenger", 1, "floor_one_beta")`, `resume("floor_one_beta")`, `storage.hasBetaSave`를 사용한다. WASM 명령, 적 Worker, `save()`, `restore(saved)`는 기존 원정과 같다. 브라우저는 베타 이력과 개발자 실행 여부를 `chesslayer.floor_one_beta.run.v1`에 함께 저장한다.

지도에서 0번 일반 노드를 선택하면 킬러 퀸(`beta-1F-N02`) 전투가 시작된다. 승리 후 기존 보상을 거쳐 1번 신성 불사조(`beta-1F-B01`) 노드를 선택한다. 알을 파괴해 승리한 명령의 응답부터 `mode === "floor_one_beta" && phase === "victory"`이며 `floor`는 1이다. 이 2노드 경로는 1차 시연용이다.

## 보드 상태

좌표는 `rank * 8 + file`이다. a8은 0, d8은 3이다. 기물의 `id`는 이동·변환 후에도 같다. 아래는 `snapshot.pieces[]`에서 이 기능에 쓰는 필드만 발췌한 예다.

```json
{"id":12,"cell":51,"statuses":[{"id":"explosive","stacks":1,"label":"폭발물"}]}
```

```json
{"id":100,"key":"divine_egg","cell":56,"royal":true,"hatch_turns_remaining":1,"stats":{"health":2,"attack":0}}
```

`key`는 본체일 때 `nova_phoenix`, 알일 때 `divine_egg`다. 알의 `hatch_turns_remaining`은 앞으로 끝나야 하는 적 턴 수다. 첫 적 턴 종료 후 1이 되며, 두 번째 종료 때 부화한 본체의 체력은 2다. 다른 기물에는 카운트 필드가 없다. 표식은 기물의 `statuses`에 있으므로 이동 후에도 기물 ID를 따라간다.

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

## 베타에 적용한 선택

킬러 퀸은 d8의 단독 로얄이다. 점화는 겹친 칸에도 한 번만 피해 4를 주고 점화한 표식을 소모한다. 불사조는 d8에서 비숍과 킹을 합친 행마를 사용한다. 호신용품을 포함한 강제 제거도 본체를 알로 바꾸며 부화 횟수에 한도를 두지 않는다. 이 선택은 1차 베타에 적용한다.

킬러 퀸은 기존 일반 방어형 탐색을 사용하며 표식에 노출된 기물의 체력을 평가에 반영한다. 불사조는 기존 엘리트 공격형 탐색을 사용한다. 기물의 전투 분류와 기본 점수는 엔진 기본값을 따른다. 정식 1층의 출현 단계·가중치, 콘텐츠 점수와 AI 밸런스는 미정이다.

## 변경 파일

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
