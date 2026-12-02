# Rust 전투 엔진과 효과 처리

## 후보 생성과 실행

1. [`battle/movement.rs`](../../crates/chesslayer/src/battle/movement.rs)가 기물의 등록 행마를 `chessembly::Program`으로 실행하고 전투 조건을 적용한다. 같은 종류의 파싱 결과는 전투 복제 간 공유한다. `BattleAction`은 `Move(DefaultAction)` 또는 `Ability(AbilityAction)`이다.
2. [`battle/active_abilities.rs`](../../crates/chesslayer/src/battle/active_abilities.rs)가 능력의 발동 조건, 비용, 대상 그룹과 미리보기를 계산한다. 화면은 대상 풀 안에서 선택하고, AI의 복수 대상 능력 후보는 같은 풀의 앞쪽에서 최소 수량을 선택한다. `GeneratedBattleAction`은 생성한 `Battle`에 빌려 있으므로 살아 있는 후보를 다른 상태의 실행에 재사용할 수 없다.
3. 이동은 포획 가호와 영향받는 칸을 확인하고 [이동·포획 처리기](../../crates/chesslayer/src/battle/effects.rs)를 호출한다. 여러 동작으로 이루어진 이동은 가호, 살아남은 피격자, 포획자의 사망 등으로 일찍 끝날 수 있다. 능력은 현 상태에서 다시 검증한 뒤 전용 효과 처리기로 실행한다. 제자리 사격은 [`ShotProfile`](../../crates/chesslayer/src/battle/shooting_profile.rs)의 경로·사거리·기본 명중률·탄약·장애물·피해 범위와 [전투 보정](../../crates/chesslayer/src/battle/mechanics/shooting.rs)을 사용한다.
4. 성공한 행동의 실제 접촉·이동·피해를 기록하고 행동권과 후속 선택을 처리한다. 한 번의 명령이 연이어 여러 구조화된 이벤트를 만들 수 있다. `Battle::complete_action`은 복수귀 플레이어 턴의 기물별 이동권과 수동 종료, 다른 경우의 공통 행동 예산 및 보스 슬롯을 구분한다.
5. `Game::perform_action`과 카드 처리기가 전투 결과, 다음 플레이어 턴의 카드 준비 및 원정 전이를 연결한다. 효과가 뒷순서의 선택을 요구하면 [`battle/mechanics/choices.rs`](../../crates/chesslayer/src/battle/mechanics/choices.rs)의 큐 순서로 처리한다.

플레이어와 적의 후보는 현재 엔진 상태에서 검증한다. 적이 옛 후보 인덱스를 사용한 저장 기록에는 호환 경로가 있다. 독재자의 예고는 현재 보드에서 검증하며, 불가능해진 슬롯에는 [별도 실패 처리](../../crates/chesslayer/src/game/dictator_turn.rs)가 적용된다. [AI 정책과 탐색](AI_SEARCH.md)

## 콘텐츠 정의와 실행 경계

| 콘텐츠 | 정의와 실행 위치 |
| --- | --- |
| 기물과 강화 | [`content/pieces/`](../../crates/chesslayer/src/content/pieces/)의 `PieceDefinition`에 행마·분류·재료값·승격과 강화·능력 등을 등록한다. 지속 능력은 [`AbilityDefinition`](../../crates/chesslayer/src/battle/abilities.rs)의 발동 시점·조건·대상·효과·사용 한도를 연결한다. 능동 능력은 `ActiveAbilityDefinition`과 안정적인 `ActiveAbilityId`를 사용한다. |
| 카드 | [`content/cards/`](../../crates/chesslayer/src/content/cards/)의 `CardDefinition`에 선택 모드, 후보, 검증과 효과 함수를 둔다. [`resolve_selection`](../../crates/chesslayer/src/cards.rs)이 손패·대상·비용·사용 한도를 확인하고 효과를 적용한다. 원정과 테스트장은 준비된 복제 상태에서 플레이와 후처리를 해결한 뒤, 성공한 경우에 카드·자원·전투 결과를 함께 확정한다. |
| 유물 | [`content/relics.rs`](../../crates/chesslayer/src/content/relics.rs)의 `Relic::effects()`가 시작 진형·전투 설정·반응·이월 효과를 연결한다. `RelicOpening`은 전투 시작 설정을 묶는다. [`RelicEvent`](../../crates/chesslayer/src/battle/mechanics/relics.rs)는 시체 포식·일반 병력 손실·아군 사격 명중 시점의 반응을 등록 순서대로 처리한다. 탄약·골드·보상처럼 원정이 소유하는 값은 원정 경계에서 적용한다. |
| 상태 | [`content/statuses.rs`](../../crates/chesslayer/src/content/statuses.rs)의 순서 있는 등록 목록이 `StatusId`, 중첩 방식·상한, 만료, 발동, 정화, 전투·층 이월과 저장 키를 정의한다. 실제 수치는 [`battle/mechanics/statuses.rs`](../../crates/chesslayer/src/battle/mechanics/statuses.rs)와 각 실행 지점에서 처리하며, 공개 표시는 [`status_view.rs`](../../crates/chesslayer/src/battle/mechanics/status_view.rs)가 만든다. |
| 칸 효과 | [`content/cell_effects.rs`](../../crates/chesslayer/src/content/cell_effects.rs)에 칸 효과의 지속·중첩·반응을 연결한다. [`battle/cell_effects.rs`](../../crates/chesslayer/src/battle/cell_effects.rs)가 개별 효과를 저장하고 진입·이탈·해당 진영의 턴 종료 반응을 실행한다. |
| 몬스터 | [`content/encounters/`](../../crates/chesslayer/src/content/encounters/)의 `EncounterDefinition`이 층·등급·편성·로얄 목록과 추첨·전투 시작 규칙을 지정한다. 편성 순서가 기물 ID를 결정한다. 조우 등록과 층별 목록은 별도로 확인한다. |

공용 [`EffectCommand`](../../crates/chesslayer/src/battle/effect_command.rs)로 표현 가능한 효과는 콘텐츠 정의에서 조합한다. 포획·강제 제거·시체화는 피해·가호·승패·반응의 처리 계약이 각각 있으므로 기존 엔진 경계를 사용한다. 고유 규칙은 독재자와 같은 전용 처리기 또는 기존 콘텐츠의 전용 경계에 둔다. [콘텐츠 개발 가이드](../game-design/README.md)

## 규칙 사건과 실행 순서

- `BattleEvent`는 기물 행동 해결, 시체 포획과 칸 효과 등 규칙이 동기적으로 처리되는 사건이다. 시체 포획은 포획 시점의 진영을 기준으로 허기·광기·죄책감 등을 처리하고, 포획자 능력, 보드 순서의 아군 관찰자, 영원한 주빈 보너스, 유물 순으로 진행한다. 축복이 예약한 민첩은 대상 진영의 다음 턴 시작에 지급한다. 사용 한도는 효과를 소유한 기물 또는 유물과 능력의 ID로 추적한다.
- 이동 처리 전후에 감시할 칸의 점유 기물 ID를 비교한다. 효과가 있는 칸에서 이탈을 처리한 뒤 진입을 처리하며, 연쇄 행마의 경유지와 같은 ID가 남은 칸은 진입·이탈 대상에 포함되지 않는다. 강제 재배치·캐슬링은 출발 칸을 모두 비운 뒤 최종 진입을 처리한다. 최초 진형·테스트장 편집·전투 종료 후 시작 칸 복귀는 이동 사건의 범위 밖이다.
- 턴 종료 시 능력치 정리, 칸 점유 반응과 승패 검사, 상태 발동과 해당 수명 만료를 차례로 적용한다. 페스트는 턴 종료 시 감염자와 수치를 먼저 기록해 그 턴의 전염이 예정된 진행·사망에 영향을 주지 않도록 한다. 낙진은 해당 칸 점유 기물의 턴 종료에 발동한다. 발동 중 전투가 끝나면 이후 단계는 실행 조건을 다시 확인한다.

[`CombatEvent`](../../crates/chesslayer/src/battle/presentation.rs)는 화면 데이터다. `action_resolved`, `shotgun`, `chain_pull`, `status_triggered`는 확정된 대상·실제 경로·접촉·효과 범위·명중·피격 등을 기록한다. 명칭과 전투 로그는 표시용이다. 개명과 태풍 조정은 이름 자체가 기믹에 포함된 기존 예외다. [프론트엔드의 표시 경계](FRONTEND-ARCHITECTURE.md)
