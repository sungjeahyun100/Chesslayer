# 원정 이벤트와 UI 계약

이 문서는 복수귀 부대의 이벤트를 다룬다. 영웅 부대의 전용 서비스와 특수 전투는 [영웅 이벤트와 UI 연동](HERO_EVENTS.md)을 참조한다.

WASM의 `Snapshot.event`가 이벤트 화면에 필요한 데이터 원본이다. 화면은 `kind`와 `subtype`으로 분기하고, 클릭한 `choices[].id`를 엔진에 전달한다. Rust가 추첨과 효과 적용을 끝낸 뒤 스냅샷을 반환한다. 프론트엔드는 반환된 후보와 확정 결과로 추첨, 효과 적용, 결과 확인을 연출한다.

## 등장 조건과 효과

이벤트 노드에 진입하면 해당 시점에 등장 가능한 종류를 같은 확률로 추첨한다. 직전에 나온 이벤트 **종류**는 제외한다. 히든의 하위 유형들은 연속 등장 제한에서 모두 같은 종류로 취급한다.

| 이벤트 ID | 표시명 | 추가 등장 조건 | 선택지 ID와 효과 |
| --- | --- | --- | --- |
| `ambush` | 엠부쉬 | 이번 원정에 아직 등장하지 않았고 부대 카드 풀에 영웅 이상 카드가 있음 | `fight`로 이미 확정된 적과 전투. 승리하면 45골드와 영웅 이상 카드 보상. `bypass`는 지도에서 해당 노드를 바로 완료하며 전투, 보상, 불이익 없이 지나간다. |
| `roulette` | 룰렛 | 생존 비로얄과 강화 가능한 생존 아군이 각각 있음 | `spin`은 50% 실패로 무작위 생존 비로얄 제거, 50% 성공으로 무작위 생존 아군 영구 강화. 제거된 기물은 휴식방이나 보스 격파로 부활할 수 있다. |
| `lucky_day` | 운수 좋은 날 | 공통 조건 | 진입 시 희귀도 가중치 없이 서로 다른 카드 최대 15종 추첨. 선택지 ID는 추첨 순서의 0부터 시작하는 문자열. 선택한 카드 한 장을 덱에 추가한다. |
| `unlucky_day` | 운수 나쁜 날 | 다음 손실 중 하나 이상 선택 가능 | `gold`는 현재 골드가 양수일 때 절반을 올림해 잃는다. `threshold`는 표식이 없는 생존 비로얄 중 무작위 하나에 죽음의 문턱을 부여해 다음 전투에서 즉사시킨다. `penalty`는 예약된 초기 자원 페널티가 없을 때 다음 전투의 초기 마나와 첫 손패를 각각 1 줄인다. |
| `hidden` | 히든 | 공통 조건. 조건을 충족하는 하위 유형 중 하나를 균등 추첨 | `accept`로 하위 유형의 효과를 적용하거나 `leave`로 효과 없이 결과를 확인한다. |
| `supplies` | 보급품 상자 | 공통 조건 | `open`은 30골드, 부대 풀에서 무작위 카드 한 장, 미보유 유물 하나 중 가능한 보상 유형을 같은 확률로 선택한다. 미보유 유물이 없으면 골드와 카드만 추첨한다. |
| `disposal` | 폐기물 처리장 | 덱에 카드가 있음 | 선택한 카드 인스턴스 한 장을 무료로 영구 소각한다. 선택지 ID는 인스턴스 ID를 문자열로 표현한 값이다. |
| `random_burn` | 무작위 카드 소각 | 덱에 카드가 있음 | 진입 시 덱의 인스턴스 중 한 장을 균등 추첨해 무료로 영구 소각한다. `continue`로 결과를 확인하고 나간다. |
| `double_burn` | 선택 카드 2장 소각 | 덱에 카드가 있음 | 서로 다른 카드 인스턴스 두 장을 골라 마지막 선택 때 함께 무료로 영구 소각한다. 덱에 한 장이 있으면 한 장을 골라 완료한다. 선택지 ID는 인스턴스 ID의 문자열이다. |
| `restaurant` | 작은 식당 | 공통 조건 | `eat`는 아군 로스터 전체의 지속 허기와 허기 악화 표식을 제거한다. `leave`는 효과 없이 결과를 확인한다. |

엠부쉬 등장 횟수는 **진입 시점**에 소모한다. 3층제 정규 원정의 2·3층에서는 해당 층 엘리트 풀, 그 밖의 모드·층·레거시 경로에서는 1층 선봉대를 사용한다. 전투 수락 후 기존 전투와 보상 흐름을 따른다. 소각 이벤트와 운명의 반전의 카드 소각은 상점 소각 가격을 올리지 않는다.

강화는 먼저 강화 가능한 생존 기물을 균등하게 뽑고, 이어 그 기물의 유효한 강화 경로를 균등하게 뽑는다. 보유 기물 조건과 잠긴 콘텐츠를 Rust가 판정한다.

### 히든 하위 유형

| 하위 유형 ID | 표시명 | 추첨 조건 | `accept` 효과 |
| --- | --- | --- | --- |
| `hidden_warehouse` | 숨겨진 창고 | 미보유 유물이 있음 | 미보유 유물 중 하나를 균등 추첨해 획득한다. |
| `suspicious_contract` | 수상한 계약 | 생존 비로얄과 영웅 이상 미보유 유물이 있음 | 무작위 생존 비로얄 하나를 제거하고, 무작위 영웅 이상 미보유 유물 하나를 얻는다. 제거된 기물은 부활할 수 있다. |
| `secret_weapon` | 비밀 병기 | 강화 가능한 생존 아군이 있음 | 무작위 아군 하나를 한 단계 영구 강화한다. |
| `twist_of_fate` | 운명의 반전 | 항상 후보에 포함 | 골드·덱·부대 중 하나를 균등 추첨한 뒤 아래 규칙을 적용한다. |

- **골드**는 25 손실과 50 획득 중 각각 50%다. 손실로 골드가 0 미만이 되지 않는다.
- **덱**에 카드가 있으면 각각 50%로 무작위 카드 한 장 소각 또는 부대 카드 풀에서 무작위 카드 한 장 획득이다. 덱이 비었으면 카드 획득이다.
- **부대**에 생존 비로얄이 있으면 50%로 무작위 생존 비로얄 하나를 제거한다. 제거 분기에 들어가지 않았으면 강화 후보가 있을 때 무작위 아군을 영구 강화하고, 후보가 없을 때 25골드를 얻는다.

## 스냅샷과 명령

| 타입 또는 필드 | 계약 |
| --- | --- |
| `Snapshot.event` | 이벤트 데이터가 없으면 `null`. 현재 노드의 결과는 지도 복귀 직후에도 남고 다음 노드에 들어갈 때 지워진다. |
| `EventView` | `kind`는 이벤트 종류, `instance_id`는 원정 내 이벤트 방문의 순번이다. `subtype`은 히든에서만 채워진다. `stage`는 `choosing`, `resolved`, `completed` 중 하나다. `title`, `description`, `grade`는 표시용이다. |
| `EventChoiceView` | `id`, `label`, `disabled`, `card`, `card_id`, `offers`를 제공한다. `card`는 표시용 카드 정의다. `card_id`는 덱 카드 인스턴스를 선택하는 경우에 채워진다. 운수 좋은 날의 카드 선택지는 아직 발급된 인스턴스가 없다. |
| `EventOffer[]` | 선택지의 보상과 불이익, 그리고 추첨할 수 있는 대상과 강화 경로다. `conditional: true`는 그 **효과의 발생** 자체가 추첨 분기임을 나타낸다. `false`여도 대상은 무작위일 수 있다. 예를 들어 수상한 계약의 기물 제거와 유물 획득은 둘 다 발생하고, 각 대상은 추첨한다. |
| `EventEntryDraw` | 진입 때 확정된 추첨. `cards`는 카드 종류 후보와 뽑힌 목록, `hidden_subtype`은 가능한 하위 유형과 확정 유형, `card_burn`은 소각 전 인스턴스 목록과 뽑힌 인스턴스를 담는다. 해당 추첨이 없으면 `null`. |
| `EventResult` | 확정한 `choice_id`, 표시용 `message`, 확정 직전의 `offers`, 적용 순서대로 정렬된 `effects`, 룰렛의 `roulette` 판정을 제공한다. 진입 시 소각한 경우 `choice_id`는 `null`이다. 효과 없는 선택은 `effects: []`다. |
| `EventEffect` | `kind`로 분기한다. 골드는 `before`·`after` 잔액과 `requested_delta`를 제공한다. 기물 제거·강화는 양쪽 기물 상태를 보존하며 `cell: null`은 보드에서 제거된 상태다. 상태 효과는 대상과 적용 전후 스택 수를 담는다. 카드는 추가·제거된 인스턴스와 정의, 유물은 획득한 유물 상세를 담는다. 초기 자원 페널티는 예약 전후와 마나·손패 변화량을 담는다. |
| `EventBattleView` | 확정된 몬스터의 등록 ID, 인덱스, 이름, 설명, 원본 층·등급과 승리 골드·카드 희귀도 하한·최대 옵션 수. 전투 진입 전에는 `event.battle`의 정보를 사용한다. |
| `EventView.burn` | 2장 소각에서만 채워진다. `selected`는 인스턴스 ID와 카드 정의의 배열이고 `remaining`은 추가로 고를 장수다. 마지막 선택까지 덱은 유지된다. |

선택과 결과 확인은 같은 명령을 사용한다. 화면에 현재 표시된 선택지의 ID와 이벤트 방문 식별자를 그대로 넣는다.

```json
{"type": "event_choice", "instance_id": 1, "choice": "spin"}
```

보통 효과 적용 뒤에는 `choice: "continue"`를 보내 지도로 돌아간다. 엠부쉬의 `fight`는 즉시 전투에 진입하고, 승리 후에는 기존 보상 화면에서 `continue_reward`로 노드를 완료한다. `bypass`는 명령 하나로 해결과 완료를 처리한다.

| 입력 | Rust 상태와 반환 스냅샷 |
| --- | --- |
| 일반 이벤트 진입 | `phase: "event"`, `stage: "choosing"`. 운수 좋은 날과 히든은 `entry_draw`도 즉시 확정된다. |
| 무작위 소각 진입 | `phase: "event"`, `stage: "resolved"`. 덱이 갱신되고 `entry_draw`와 `result.effects`에 소각 전후 연출에 필요한 기록이 남는다. |
| 2장 소각 첫 선택, 덱에 2장 이상 | `stage: "choosing"`. `burn.selected`에 카드가 추가되고 해당 선택지는 비활성화된다. |
| 일반 선택 완료 | 효과가 적용되고 `stage: "resolved"`와 `result`가 반환된다. 활성 선택지는 `continue`다. |
| `continue` 또는 엠부쉬 우회 | `phase: "map"`, `stage: "completed"`, `choices: []`. 지도에서 해당 노드를 완료한다. |
| 엠부쉬 전투 수락 | `stage: "resolved"`와 `battle_started` 효과. 노드 완료는 전투와 보상 흐름을 따른다. 전투에서 패배하면 완료되지 않는다. |

## 저장, 중복 입력과 연출

- 저장은 현행 v32 명령 이력 형식을 사용한다. 기존 v23–31 이력에서 `instance_id`가 없는 `event_choice`도 읽는다. 라이브 WASM 명령에는 `instance_id`가 필수다. 동일한 시드와 이력으로 복원하면 방문 ID, 추첨, 적용 효과와 소각 선택 진행 상황도 재현된다.
- 엠부쉬는 진입 때 상대를 확정한다. 수락 시 기존 이력과 동일한 난수 위치에서 전투를 시작해 편성 준비와 보상 추첨을 재현한다. 우회 시에는 전투를 위한 난수 소비가 반영되지 않는다.
- 결과가 해결되면 원래 선택은 거부된다. 2장 소각의 첫 카드, 이전 이벤트 방문 ID, 완료된 이벤트 명령도 거부된다. 성공한 명령만 이력에 기록한다. 애니메이션 재생이나 스킵은 명령 이력에 기록할 필요가 없다.
- 추첨과 적용 사이에 추가 명령을 보내지 않는다. 선택 전에는 `choices[].offers`, 선택 후에는 같은 후보가 보존된 `result.offers`를 쓴다. 진입 시 확정된 추첨은 `entry_draw`에서 후보와 확정값을 읽는다. `effects`를 배열 순서대로 연출한 뒤 확인 버튼을 활성화할 수 있다.
- 실제 덱, 골드, 로스터와 유물은 명령 응답에서 이미 갱신되어 있다. 애니메이션 중에는 프론트엔드에서 이전 표시 스냅샷을 유지한다. 복원이나 화면 재진입에 이전 스냅샷이 없으면 `entry_draw`, `result.offers`, `result.effects`의 기록으로 연출하거나 즉시 확정 화면을 연다.
- `phase`로 원정 화면을 결정하고 `event.stage`로 이벤트의 상태를 판단한다. 완료 결과가 지도 스냅샷에도 남는다. 기물에는 `id`, 카드에는 인스턴스 `id`, 카드 종류와 유물에는 등록 ID를 사용한다. 이름, 라벨과 결과 문구는 화면에 표시한다.
- 새 유물 획득 후 `ppongtta_options`가 생기면 기존 `choose_ppongtta_piece` 흐름을 먼저 완료한다. 유물 대상 선택이 끝나면 이벤트의 `continue`로 복귀한다.

## 이벤트별 스냅샷 예시

아래는 `Snapshot.event`에서 각 화면이 읽는 필드를 발췌한 예시다. 카드·유물 객체는 식별에 필요한 필드만 표시하고, 긴 후보 배열은 일부만 표시한다.

### 엠부쉬

```json
{
  "instance_id": 1,
  "kind": "ambush",
  "stage": "choosing",
  "battle": {
    "id": "plain-2F-E05",
    "index": 46,
    "name": "템페스트 고슴도치",
    "description": "고슴도치의 배치에서 모든 기물이 템페스트형으로 바뀝니다.",
    "floor": 2,
    "tier": "elite",
    "victory_gold": 45,
    "card_min_rarity": "epic",
    "max_card_offers": 3
  },
  "choices": [
    {"id": "fight", "disabled": false, "offers": [{"conditional": false, "kind": "battle"}]},
    {"id": "bypass", "disabled": false, "offers": []}
  ]
}
```

`fight`가 확정되면 `result.effects`에 `{"kind":"battle_started","encounter_id":"plain-2F-E05"}`가 남는다.

### 룰렛

```json
{
  "instance_id": 1,
  "kind": "roulette",
  "stage": "resolved",
  "result": {
    "choice_id": "spin",
    "roulette": "success",
    "effects": [
      {
        "kind": "piece_upgrade",
        "before": {"id": 1, "kind": 4, "key": "rook", "name": "룩", "cell": 56},
        "after": {"id": 1, "kind": 73, "key": "tank", "name": "전차", "cell": 56}
      }
    ],
    "offers": [
      {
        "conditional": true,
        "kind": "piece_loss",
        "pieces": [{"id": 1, "kind": 4, "key": "rook", "name": "룩", "cell": 56}]
      },
      {
        "conditional": true,
        "kind": "piece_upgrade",
        "pieces": [
          {
            "piece": {"id": 1, "kind": 4, "key": "rook", "name": "룩", "cell": 56},
            "upgrades": [
              {"kind": 9, "key": "tempest_rook", "name": "템페스트 룩"},
              {"kind": 14, "key": "bouncing_rook", "name": "바운싱 룩"},
              {"kind": 73, "key": "tank", "name": "전차"},
              {"kind": 51, "key": "butcher_cart", "name": "도살 수레"}
            ]
          }
        ]
      }
    ]
  }
}
```

### 운수 좋은 날

```json
{
  "instance_id": 1,
  "kind": "lucky_day",
  "stage": "choosing",
  "entry_draw": {
    "kind": "cards",
    "selected": [
      {"kind": "come_here"},
      {"kind": "avenger_limiter"},
      {"kind": "castling"},
      {"kind": "claude_optimize"},
      {"kind": "revolution"},
      {"kind": "alekhine_gun"},
      {"kind": "gambeson"},
      {"kind": "nerve_severance"},
      {"kind": "disarm_all"},
      {"kind": "blood_offering"},
      {"kind": "swap_stats"},
      {"kind": "scp500"},
      {"kind": "baby_rank"},
      {"kind": "pot_of_greed"},
      {"kind": "full_armor"}
    ]
  }
}
```

### 운수 나쁜 날

```json
{
  "instance_id": 1,
  "kind": "unlucky_day",
  "stage": "resolved",
  "result": {
    "choice_id": "threshold",
    "effects": [
      {
        "kind": "piece_status",
        "status": "death_threshold",
        "piece": {"id": 2, "kind": 2, "key": "knight", "name": "나이트", "cell": 57},
        "before": 0,
        "after": 1
      }
    ],
    "offers": [
      {
        "conditional": false,
        "kind": "piece_status",
        "status": "death_threshold",
        "stacks": 1,
        "pieces": [{"id": 1, "kind": 4, "key": "rook", "name": "룩", "cell": 56}]
      }
    ]
  }
}
```

### 히든 · 숨겨진 창고

```json
{
  "instance_id": 1,
  "kind": "hidden",
  "stage": "resolved",
  "subtype": "hidden_warehouse",
  "entry_draw": {
    "kind": "hidden_subtype",
    "candidates": ["twist_of_fate", "hidden_warehouse", "suspicious_contract", "secret_weapon"],
    "selected": "hidden_warehouse"
  },
  "result": {
    "choice_id": "accept",
    "effects": [{"kind": "relic_gain", "relic": {"id": "kings_indian", "rarity": "common", "name": "인디언 킹의 전략책"}}]
  }
}
```

### 히든 · 수상한 계약

```json
{
  "instance_id": 1,
  "kind": "hidden",
  "stage": "resolved",
  "subtype": "suspicious_contract",
  "entry_draw": {
    "kind": "hidden_subtype",
    "candidates": ["twist_of_fate", "hidden_warehouse", "suspicious_contract", "secret_weapon"],
    "selected": "suspicious_contract"
  },
  "result": {
    "choice_id": "accept",
    "effects": [
      {
        "kind": "piece_loss",
        "before": {"id": 13, "kind": 1, "key": "pawn", "name": "폰", "cell": 52},
        "after": {"id": 13, "kind": 1, "key": "pawn", "name": "폰", "cell": null}
      },
      {
        "kind": "relic_gain",
        "relic": {"id": "blueberry_ice_cream", "rarity": "legendary", "name": "블루베리 아이스크림"}
      }
    ]
  }
}
```

### 히든 · 비밀 병기

```json
{
  "instance_id": 1,
  "kind": "hidden",
  "stage": "resolved",
  "subtype": "secret_weapon",
  "entry_draw": {
    "kind": "hidden_subtype",
    "candidates": ["twist_of_fate", "hidden_warehouse", "suspicious_contract", "secret_weapon"],
    "selected": "secret_weapon"
  },
  "result": {
    "choice_id": "accept",
    "effects": [
      {
        "kind": "piece_upgrade",
        "before": {"id": 7, "kind": 2, "key": "knight", "name": "나이트", "cell": 62},
        "after": {"id": 7, "kind": 74, "key": "commando", "name": "돌격 특전대원", "cell": 62}
      }
    ]
  }
}
```

### 히든 · 운명의 반전

```json
{
  "instance_id": 1,
  "kind": "hidden",
  "stage": "resolved",
  "subtype": "twist_of_fate",
  "entry_draw": {
    "kind": "hidden_subtype",
    "candidates": ["twist_of_fate", "hidden_warehouse", "suspicious_contract", "secret_weapon"],
    "selected": "twist_of_fate"
  },
  "result": {
    "choice_id": "accept",
    "effects": [{"kind": "card_burn", "card": {"id": 1, "definition": {"kind": "pawn_order"}}}]
  }
}
```

### 보급품 상자

```json
{
  "instance_id": 1,
  "kind": "supplies",
  "stage": "resolved",
  "result": {
    "choice_id": "open",
    "effects": [{"kind": "relic_gain", "relic": {"id": "palace_family", "rarity": "epic", "name": "궁궐농밀 아기만들기"}}],
    "offers": [
      {"conditional": true, "kind": "gold", "delta": 30},
      {"conditional": true, "kind": "card_gain", "cards": [{"kind": "divinity"}]},
      {
        "conditional": true,
        "kind": "relic_gain",
        "relics": [{"id": "omnipotence", "rarity": "legendary", "name": "전능"}]
      }
    ]
  }
}
```

### 폐기물 처리장

```json
{
  "instance_id": 1,
  "kind": "disposal",
  "stage": "resolved",
  "result": {
    "choice_id": "1",
    "effects": [{"kind": "card_burn", "card": {"id": 1, "definition": {"kind": "pawn_order"}}}]
  }
}
```

### 무작위 카드 소각

```json
{
  "instance_id": 1,
  "kind": "random_burn",
  "stage": "resolved",
  "entry_draw": {
    "kind": "card_burn",
    "candidates": [
      {"id": 1, "definition": {"kind": "pawn_order"}},
      {"id": 2, "definition": {"kind": "pawn_order"}},
      {"id": 3, "definition": {"kind": "pot_of_greed"}}
    ],
    "selected": {"id": 3, "definition": {"kind": "pot_of_greed"}}
  },
  "result": {
    "choice_id": null,
    "effects": [{"kind": "card_burn", "card": {"id": 3, "definition": {"kind": "pot_of_greed"}}}]
  }
}
```

### 선택 카드 2장 소각

```json
{
  "instance_id": 1,
  "kind": "double_burn",
  "stage": "resolved",
  "burn": {
    "selected": [{"id": 1, "definition": {"kind": "pawn_order"}}, {"id": 2, "definition": {"kind": "pawn_order"}}],
    "remaining": 0
  },
  "result": {
    "choice_id": "2",
    "effects": [
      {"kind": "card_burn", "card": {"id": 1, "definition": {"kind": "pawn_order"}}},
      {"kind": "card_burn", "card": {"id": 2, "definition": {"kind": "pawn_order"}}}
    ]
  }
}
```

첫 선택 직후의 필드 발췌다. 같은 종류의 카드라도 `card_id`가 다른 경우 별도 선택지다.

```json
{
  "stage": "choosing",
  "burn": {"selected": [{"id": 1, "definition": {"kind": "pawn_order"}}], "remaining": 1},
  "choices": [
    {"id": "1", "card_id": 1, "disabled": true},
    {"id": "2", "card_id": 2, "disabled": false},
    {"id": "3", "card_id": 3, "disabled": false}
  ],
  "result": null
}
```

### 작은 식당

```json
{
  "instance_id": 1,
  "kind": "restaurant",
  "stage": "resolved",
  "result": {
    "choice_id": "eat",
    "effects": [],
    "offers": [{"conditional": false, "kind": "hunger_clear", "pieces": []}]
  }
}
```
