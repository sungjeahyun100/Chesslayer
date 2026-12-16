# Rust 전투 엔진과 효과 처리

## 후보 생성과 실행

1. [`battle/movement.rs`](../../crates/chesslayer/src/battle/movement.rs)가 활성 레이어의 행마를 선택해 `chessembly::Program`이나 등록된 네이티브 함수로 실행하고 전투 조건을 적용한다. 프로그램은 종류별 기본 행마와 각 레이어의 재정의별로 파싱하고 전투 복제 간에 공유한다. `BattleAction`은 `Move(DefaultAction)` 또는 `Ability(AbilityAction)`이다.
2. [`battle/active_abilities.rs`](../../crates/chesslayer/src/battle/active_abilities.rs)가 능력의 발동 조건, 비용, 대상 그룹과 미리보기를 계산한다. 화면은 대상 풀 안에서 선택하고, AI의 복수 대상 능력 후보는 같은 풀의 앞쪽에서 최소 수량을 선택한다. `GeneratedBattleAction`은 생성한 `Battle`에 빌려 있으므로 살아 있는 후보를 다른 상태의 실행에 재사용할 수 없다.
3. 이동은 포획 가호와 영향받는 칸을 확인하고 [이동·포획 처리기](../../crates/chesslayer/src/battle/effects.rs)를 호출한다. 여러 동작으로 이루어진 이동은 가호, 살아남은 피격자, 포획자의 사망 등으로 일찍 끝날 수 있다. 능력은 현 상태에서 다시 검증한 뒤 전용 효과 처리기로 실행한다. 제자리 사격은 [`ShotProfile`](../../crates/chesslayer/src/battle/shooting_profile.rs)의 경로·사거리·기본 명중률·탄약·장애물·피해 범위와 [전투 보정](../../crates/chesslayer/src/battle/mechanics/shooting.rs)을 사용한다.
4. 성공한 행동의 실제 접촉·이동·피해를 기록하고 비용과 후속 선택을 처리한다. 한 번의 명령이 연이어 여러 구조화된 이벤트를 만들 수 있다. `Battle::complete_action`은 행마권, 마나 기반 행마, 공통 행동 예산 및 보스 슬롯을 구분한다.
5. `Game::perform_action`과 카드 처리기가 전투 결과, 다음 플레이어 턴의 카드 준비 및 원정 전이를 연결한다. 효과가 뒷순서의 선택을 요구하면 [`battle/mechanics/choices.rs`](../../crates/chesslayer/src/battle/mechanics/choices.rs)의 큐 순서로 처리한다.

플레이어와 적의 후보는 현재 엔진 상태에서 검증한다. 적 이동 명령의 인덱스도 현재 후보에서 해석한다. 독재자가 예고한 행동을 실행할 수 없으면 해당 슬롯을 소모한다. [적 턴 처리](../../crates/chesslayer/src/game/enemy_turn.rs) [AI 정책과 탐색](AI_SEARCH.md)

마나의 원본은 [`Battle`](../../crates/chesslayer/src/battle/mana.rs)에 있다. 카드 비용과 마나 가감 효과, 마나 기반 행마(`PlayerMovement::Mana`), 아군 능동 능력의 추가 마나 비용(`BattleRules.ability_mana_cost`) 조회·실행이 이 상태를 사용한다. 마나 기반 행마나 마나 비용이 붙은 능동 능력은 비용이 부족하면 합법 후보에서 제외되고 성공한 실행에서 한 번 차감된다. 마나 소진 후에도 수동으로 턴을 마칠 수 있으며 강제 종료 효과는 기존 순서에 적용된다. [부대별 자원 등록](../game-design/adding-characters.md#마나-기반-행마)

## 콘텐츠 정의와 실행 경계

| 콘텐츠 | 정의와 실행 위치 |
| --- | --- |
| 기물과 테크트리 | [`content/pieces/`](../../crates/chesslayer/src/content/pieces/mod.rs) 전역 레지스트리의 `PieceDefinition`에 행마·분류·가치·승격·레이어·능력과 표시 메타데이터([`presentation.rs`](../../crates/chesslayer/src/content/pieces/presentation.rs))를 1회 등록한다(`PieceDefinition`은 `upgrades`·`required_owned`를 갖지 않는다). 부대별 영구 강화 연결도는 각 모드의 `ModeDefinition.tech_tree`([`modes/tech_tree.rs`](../../crates/chesslayer/src/modes/tech_tree.rs), [`modes/avenger/tech_tree.rs`](../../crates/chesslayer/src/modes/avenger/tech_tree.rs))에 `UpgradeEdge`로 선언한다. 반응 능력은 [`AbilityDefinition`](../../crates/chesslayer/src/battle/abilities.rs)의 발동 시점·조건·대상·효과·사용 한도를 조합하고, 능동 능력은 `ActiveAbilityDefinition`과 안정적인 `ActiveAbilityId`를 사용한다. |
| 카드 | [`content/cards/`](../../crates/chesslayer/src/content/cards/mod.rs)의 `CardKind`와 각 부대 카드 정의(예: [`modes/avenger/content/cards.rs`](../../crates/chesslayer/src/modes/avenger/content/cards.rs))에 선택 모드, 후보, 검증과 효과 함수를 둔다. [`resolve_selection`](../../crates/chesslayer/src/cards.rs)이 손패·대상·비용·사용 한도를 확인하고 효과를 적용한다. 원정과 테스트장은 준비된 복제 상태에서 플레이와 후처리를 해결한 뒤, 성공한 경우에 카드·자원·전투 결과를 함께 확정한다. |
| 유물 | [`content/relics.rs`](../../crates/chesslayer/src/content/relics.rs)의 `Relic::effects()`가 시작 진형·전투 설정·반응·이월 효과를 연결한다. `RelicOpening`은 전투 시작 설정을 묶는다. [`RelicEvent`](../../crates/chesslayer/src/battle/mechanics/relics.rs)는 시체 포식·일반 병력 손실·아군 사격 명중 시점의 반응을 등록 순서대로 처리한다. 탄약·골드·보상처럼 원정이 소유하는 값은 원정 경계에서 적용한다. |
| 상태 | [`content/statuses.rs`](../../crates/chesslayer/src/content/statuses.rs)의 순서 있는 등록 목록이 `StatusId`, 중첩 방식·상한, 만료, 발동, 정화, 전투·층 이월과 저장 키를 정의한다. 실제 수치는 [`battle/mechanics/statuses.rs`](../../crates/chesslayer/src/battle/mechanics/statuses.rs)와 각 실행 지점에서 처리하며, 공개 표시는 [`status_view.rs`](../../crates/chesslayer/src/battle/mechanics/status_view.rs)가 만든다. |
| 칸 효과 | [`content/cell_effects.rs`](../../crates/chesslayer/src/content/cell_effects.rs)에 칸 효과의 지속·중첩·반응을 연결한다. [`battle/cell_effects.rs`](../../crates/chesslayer/src/battle/cell_effects.rs)가 개별 효과를 저장하고 진입·이탈·해당 진영의 턴 종료 반응을 실행한다. |
| 몬스터 | [`content/encounters/`](../../crates/chesslayer/src/content/encounters/mod.rs)의 `EncounterDefinition`이 층·등급·편성·로얄 목록과 추첨·전투 시작 규칙을 지정한다. 편성 순서가 기물 ID를 결정하며, 신규 모드는 `(floor, tier)` 기반 [`FloorPool::for_floor`](../../crates/chesslayer/src/content/encounters/mod.rs)로 층별 후보를 자동 구성한다. |

범용 반응 능력은 [`battle/abilities.rs`](../../crates/chesslayer/src/battle/abilities.rs)의 `AbilityTrigger`(`AfterPieceAction`, `AfterCorpseCapture`, `AfterAlliedCorpseCapture`, `OnMove`, `OnCapture`, `OnDamaged`, `OnTurnStart`, `OnTurnEnd`, `OnDefeat`), `AbilityTargeting`(`Actor`, `Other`, `RandomAlly`, `Ally`, `EnemyNonroyal`), `AbilityEffect`(`GrantMoveRights`, `RemovePiece`, `GrantStatus`, `ReduceStatus`, `PlayerResources`, `CurrentPlayerResource`, `Damage`, `Heal`, `Summon`, `ApplyCellEffect`, `TransitionLayer`, `Resources`) 블록과 공용 [`EffectCommand`](../../crates/chesslayer/src/battle/effect_command.rs)로 조합한다. 포획·강제 제거·시체화는 피해·가호·승패·반응의 처리 계약이 각각 있으므로 기존 엔진 경계를 사용한다.

보드 구조·턴 규칙·기물이나 보스의 고유 상태 자체를 바꾸는 예외적이고 무거운 기믹은 공용 엔진에 섞지 않고 [`battle/specials/`](../../crates/chesslayer/src/battle/specials/mod.rs) 아래에 격리한다.

| 격리 모듈 | 담당 기믹 |
| --- | --- |
| [`battle/specials/avenger.rs`](../../crates/chesslayer/src/battle/specials/avenger.rs) | 복수귀 카드의 일시 강화·임시 소환 등 부대 고유 전투 처리 |
| [`battle/specials/boss.rs`](../../crates/chesslayer/src/battle/specials/boss.rs) | 부족의 독재자(`BossState`) HP·탄창·샷건·갈고리·능력 습득·이동/특수 슬롯 |
| [`battle/specials/phoenix.rs`](../../crates/chesslayer/src/battle/specials/phoenix.rs) | 신성 불사조의 알 전환, 부화 카운트다운과 부화 폭발 반응 |
| [`battle/specials/monopiece.rs`](../../crates/chesslayer/src/battle/specials/monopiece.rs) | 모노피스형 몬스터의 위치 교환·소용돌이·공간 팽창·시간정지·소멸 등 전용 능동 효과 |

[콘텐츠 개발 가이드](../game-design/README.md)

## 4차원 게릴라의 공간 팽창

[공간 팽창](../../crates/chesslayer/src/battle/timed_effects.rs)은 한 행동을 쓰고 8×8 보드의 외곽 36칸을 연다. 기존 칸 ID 0–63은 유지하고 좌표 −1부터 8까지의 외곽을 행 우선으로 64–99에 대응시킨다. 시전자만 확장된 보드에서 킹과 나이트의 행마를 사용한다. 상대의 행마·포획·카드·능력은 외곽에 닿지 않는다.

시전 턴을 제외하고 시전자 진영의 턴이 끝날 때마다 남은 수가 2에서 1, 0으로 줄어든다. 첫 수에 진입하면 상대 턴을 아공간에서 보낸 뒤 둘째 수에 외곽에서 움직이거나 일반 칸으로 돌아올 수 있다. 붕괴 시 외곽에 남아 있으면 킹 거리 기준으로 가장 가까운 빈 칸으로 돌아오며 동률이면 시전자 진영의 방향에 맞춘 칸 순서로 결정한다. 적 시전자는 기존 칸 ID 순서를 사용하고 플레이어 시전자는 그 역순을 사용한다. 유효한 빈 칸이 없으면 기물을 유지하고 다음 턴 종료에 다시 확인한다. [전투 회귀 테스트](../../crates/chesslayer/tests/timed_monsters.rs)

## 기물 레이어와 확정 포획

`PieceDefinition`의 `layers`에 형태별 재정의를 등록하고 `initial_layer`로 새 인스턴스의 형태를 선택한다. 레이어 ID는 해당 종류 안에서 유일하며 기본 레이어 0은 별도 등록 없이 사용할 수 있다. `PieceLayer`는 `image_key`, `name`, `description`, `presentation`, `movement`(`LayerMovement::Program`·`Native`), `can_act`, `starting_stats`, `capture_condition`, `on_defeat`, `on_turn_end`뿐 아니라 형태별 능력(`active_abilities`, `abilities`, `passive_abilities`)도 재정의할 수 있다(빈 슬라이스 `Some(&[])`는 해당 형태에서 기본 능력을 제거한다). `on_turn_end`는 `advance_turn_end_layers(owner)`를 통해 아군과 적군 양 진영의 턴 종료에 모두 동작하며, 로얄 목표 잠금(`locks_royal_objective`)과 보호 판정은 주 로얄과 `additional_royal_ids`를 포함한 다중 로얄에 일반화되어 있다.

`Battle::transition_piece_layer(at, layer)`는 같은 기물에 새 레이어를 적용한다. 진입 체력·공격력이 정의된 경우 해당 능력치와 직접 관련된 임시 수정치를 초기화한다. 활성 레이어는 AI의 전투 상태 해시에도 반영된다. [레이어 API](../../crates/chesslayer/src/battle/layers.rs) · [기물 등록 예시](../game-design/adding-pieces.md#레이어와-포획조건)

`CaptureCondition::Default`는 체력이 0 이하이거나 시체화되는 기물을 포획으로 판정한다. 즉시 제거 효과는 판정에 사용할 유효 체력 0을 전달한다. 레이어나 기물 정의의 `CaptureCondition::Custom`은 `CaptureContext`로 피격자·칸·활성 레이어·예정 체력·시체화 여부·포획 원인과 귀속 정보를 읽는다. `board()`, `stats(id)`, `status(id)`, `is_royal(id)`로 전투 상태도 조회할 수 있다. 쓰러진 기물을 같은 칸에서 전환하는 레이어의 `on_defeat`는 포획 확정 전에 실행된다. 가호로 공격이 막히거나 피격자가 생존하거나 기존 시체를 처리하면 새 포획 기록이 생기지 않는다. [포획 판정과 기록](../../crates/chesslayer/src/battle/capture.rs)

`CaptureRecord`는 `victim_id`, `victim_kind`, `victim_layer`, `victim_owner`, 선택적인 `captor_id`와 `captor_owner`, `cause`를 담는다. 원인은 일반 행마, 능력, 후속 효과, 상태, 환경, 자폭, 기타 제거로 구분된다. 포획은 상태 변경이 성공한 시점에 기록하며 연쇄 효과와 승패 판정을 거치기 전에 순서대로 누적한다. 전투와 AI는 같은 판정과 전환을 사용하며 AI는 복제본에서 기록한다. `Battle::capture_records()`는 전투 중과 전투 완료 후에 조회할 수 있다.

## 규칙 사건과 실행 순서

- `BattleEvent`는 기물 행동 해결, 시체 포획과 칸 효과 등 규칙이 동기적으로 처리되는 사건이다. 시체 포획은 포획 시점의 진영을 기준으로 허기·광기·죄책감 등을 처리하고, 포획자 능력, 보드 순서의 아군 관찰자, 영원한 주빈 보너스, 유물 순으로 진행한다. 축복받은 포획자는 허기를 해소하고 광기와 죄책감을 얻지 않는다. 플레이어는 즉시 마나 1을 얻고, 적은 턴당 한 번 다음 적 턴의 행마 예고 3개를 예약한다. 영원한 주빈의 진영은 전투 중 첫 세 포획마다 플레이어 마나 1 또는 다음 적 턴 행마 예고 1개를 추가로 얻는다. 예약은 진영에 귀속되며 부족의 독재자 전투는 고유 2슬롯을 사용한다. 사용 한도는 효과를 소유한 기물 또는 유물과 능력의 ID로 추적한다.
- 이동 처리 전후에 감시할 칸의 점유 기물 ID를 비교한다. 효과가 있는 칸에서 이탈을 처리한 뒤 진입을 처리하며, 연쇄 행마의 경유지와 같은 ID가 남은 칸은 진입·이탈 대상에 포함되지 않는다. 강제 재배치·캐슬링은 출발 칸을 모두 비운 뒤 최종 진입을 처리한다. 최초 진형·테스트장 편집·전투 종료 후 시작 칸 복귀는 이동 사건의 범위 밖이다.
- 턴 종료 시 능력치 정리, 칸 점유 반응과 승패 검사, 상태 발동과 해당 수명 만료를 차례로 적용한다. 페스트는 턴 종료 시 감염자와 수치를 먼저 기록해 그 턴의 전염이 예정된 진행·사망에 영향을 주지 않도록 한다. 낙진은 해당 칸 점유 기물의 턴 종료에 발동한다. 발동 중 전투가 끝나면 이후 단계는 실행 조건을 다시 확인한다.

[`CombatEvent`](../../crates/chesslayer/src/battle/presentation.rs)는 화면 데이터다. `action_resolved`, `shotgun`, `chain_pull`, `status_triggered`는 확정된 대상·실제 경로·접촉·효과 범위·명중·피격 등을 기록한다. 명칭과 전투 로그는 표시용이다. 개명과 태풍 조정은 이름 자체가 기믹에 포함된 기존 예외다. [프론트엔드의 표시 경계](FRONTEND-ARCHITECTURE.md)
