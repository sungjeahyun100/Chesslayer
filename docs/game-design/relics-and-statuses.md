# 유물, 상태이상과 칸 효과

## 유물

유물 정의에는 `Relic`의 저장 ID, 표시 정보, 희귀도, 보상 풀, `effects()`로 연결되는 규칙이 있다. 획득 경로는 부대의 `ModeDefinition.rewards.relics`(`relic_reward_pool()`), 시작 유물과 지도 보상에서 확인한다. 현재 복수귀는 호신용품으로 시작하고, 부대의 보물 노드는 복수귀 유물 풀을 사용한다. 복수귀의 일반 전투 선택 보상은 카드 후보를 사용하며 유물 획득과 중복 유물 대체 지급은 원정 보상부가 처리한다. [유물 정의](../../crates/chesslayer/src/content/relics.rs) · [원정 보상 처리](../../crates/chesslayer/src/game/rewards.rs)

| 규칙 | 정의와 처리 |
| --- | --- |
| 시작 진형 | `Formation`이 로스터 인스턴스 ID에 시작 좌표를 대응한다. 생존 아군에게 가장 최근에 얻은 진형 유물을 적용한다. [전투 시작 준비](../../crates/chesslayer/src/game/battle_flow.rs) |
| 시작 효과 | `RelicOpening::from_relics`가 선공권, 시작 마나, 드로우, 행마권, 공격력과 점수 등의 값을 조합한다. 전투 시작 상태 부여와 사격 보정은 전투 유물 적용 경로를 사용한다. [전투 유물 처리](../../crates/chesslayer/src/battle/mechanics/relics.rs) |
| 전투 반응 | `Reaction(RelicAbility)`에 트리거, 제한, 보상을 둔다. 빈 술잔은 시체 섭취 뒤 턴당 한 번 마나를 지급한다. 탄약 보급선은 한 턴의 아군 명중이 기준에 도달하면 자원을 지급한다. 횟수는 유물과 능력 ID 쌍으로 추적한다. |
| 원정 또는 턴 계승 | `RunRule`을 설정한다. 딸기맛·블루베리맛 아이스크림은 생존 아군의 체력·공격력을 다음 전투에 이어준다. 뽕따맛 아이스크림은 지정 기물의 남은 행마권을 턴 경계에 유지한다. |
| 기존 기록 호환 | `PopulationMobilization`은 시뮬레이터·재생 호환용 ID와 당시 부활 반응 설명을 보존한다. 현재 `effects()`는 빈 목록이다. |

유물의 저장 키와 선택 후보 순서는 기존 원정의 복원과 함께 검토한다. 시작 진형의 예전 좌표표와 유물 도입 경과는 [아카이브](../archive/README.md)에서 찾을 수 있다.

## 기물 상태이상

상태 정의는 `StatusId`마다 중첩, 만료 조건, 발동 시점, 계승 키, 해제 여부를 지정한다. 전투별 수량과 부여 시점은 `PieceStatus`가 갖는다. 전투 엔진이 부여와 만료, 발동을 처리하고 UI용 정보를 제공한다. [상태 정의](../../crates/chesslayer/src/content/statuses.rs) · [상태 처리](../../crates/chesslayer/src/battle/mechanics/statuses.rs) · [상태 표시](../../crates/chesslayer/src/battle/mechanics/status_view.rs)

- 가호(`Ward`)는 고유 상태로 들어오는 피격을 방어할 때 소비되며 일반 상태 정화에서 제외된다.
- 행동불능(`Incapacitated`)은 대상 턴의 만료 규칙을 쓰고 같은 층의 전투 사이에서 계승된다. 층 변경에서 만료한다.
- 황충의 축복·허기·광기·죄책감·죽음의 문턱에는 원정용 저장 키가 있다. 허기의 중첩은 3으로 제한된다.
- 페스트(`Pest`)는 부여 시 3으로 갱신되고 턴 종료 처리에서 감소한다. 페스트와 역병은 각각 기물 상태와 칸 효과다.

기존 상태를 부여·차감하는 콘텐츠는 전투 엔진의 `EffectCommand::ChangeStatus`와 `StatusChange`를 사용한다. 새 상태를 설계할 때는 발동 시점의 선후 관계, 부여한 턴의 차감 여부, 전투 종료와 층 전환에서의 계승을 각 경계에서 확인한다. [전투와 효과 실행 구조](../architecture/BATTLE_ENGINE.md)

## 칸 효과

칸 효과 정의에 안정적인 ID, 트리거, 지속 라운드, 중첩, 제거 조건과 실행 함수를 둔다. 실행부는 효과의 출처와 만료 라운드를 저장하고 기물의 진입·이탈·턴 종료 체크포인트에서 실행한다. [칸 효과 정의](../../crates/chesslayer/src/content/cell_effects.rs) · [칸 효과 실행부](../../crates/chesslayer/src/battle/cell_effects.rs)

| 효과 | 발동 | 지속과 갱신 |
| --- | --- | --- |
| 방사성 낙진 (`fallout`) | 점유 기물의 진영 턴 종료에 시체 이외의 점유자를 제거 반응으로 처리한다. | 2라운드, 같은 효과에서 더 긴 만료를 유지 |
| 역병 (`plague`) | 시체 이외의 기물이 진입할 때 식재료와 페스트 3을 부여한다. | 2라운드, 같은 효과를 새 인스턴스로 교체 |

라운드 수는 적 턴이 끝날 때 증가한다. 적 턴에 생성하면 두 효과 모두 그 턴의 라운드 경계에서 차감하지 않는다. 적용할 때는 `ApplyCellEffect`에 위치·효과 ID·출처를 넘긴다. 연쇄 효과에서 발생한 제거·상태 변경은 전투 효과 명령으로 실행한다. 관련 규칙을 바꾼 경우 `relics`, `follower_abilities`, `battle` 또는 `battle::cell_effects`의 기존 사례 중 변경에 해당하는 것을 선택한다. [테스트 정책](../development/TESTING.md)
