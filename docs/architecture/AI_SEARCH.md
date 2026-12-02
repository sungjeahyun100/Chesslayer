# 몬스터와 전투 AI

## 몬스터 편성과 전투 목표

[`EncounterDefinition`](../../crates/chesslayer/src/content/encounters/definition.rs)은 몬스터별 등급·배치·로얄·시작 규칙을 관리한다. 편성 배열은 기물 ID 100부터 순서대로 할당한다. [`encounter(index)`](../../crates/chesslayer/src/content/encounters/mod.rs)는 기본 편성을 만들고 `Game::start_battle`이 시드 기반 로얄 추첨과 실제 배치를 적용한다. 몬스터 도감은 복수귀 기본 배치를 기준으로 전투 시작 진형과 가능한 로얄별 구성을 미리 보여 준다. [몬스터 도감](../../web/src/EncounterCompendium.tsx)

로얄 제거로 이기는 전투는 적 진영에 로얄이 남아 있지 않으면 승리한다. 쌍둥이 신, 포병대대와 보급기지에는 두 로얄이 지정된다. 랍스타와 템페스트 폰의 로얄은 전투 진입 때 한 기를 추첨한다. 플레이어 로얄이 사라지면 일반적으로 패배하며, 창고 목표나 레이싱 킹은 별도 패배 조건을 사용한다. 최종 결전의 편성은 부족의 독재자 한 기다. [승패 확인](../../crates/chesslayer/src/battle/effects.rs) · [최종 결전 정의](../../crates/chesslayer/src/content/encounters/final_boss.rs)

사격 기본 명중률은 기물별 `ShotProfile`에서 가져온다. 권총 보병은 인접 칸 기본 100%에서 추가 한 칸마다 5%p 감소하고 사거리는 7칸이다. 소총수는 인접 칸 기본 95%에서 추가 한 칸마다 5%p 감소하며 사거리 6칸이다. 실제 명중률은 전투 조건에 따라 보정된다. [권총 보병](../../crates/chesslayer/src/content/pieces/pistol_infantry.rs) · [소총수](../../crates/chesslayer/src/content/pieces/rifleman.rs) · [사격 처리](../../crates/chesslayer/src/battle/mechanics/shooting.rs)

## 적 행동 정책

[`EnemyPolicy::for_encounter`](../../crates/chesslayer/src/ai.rs)는 기본 로얄 기물 정의의 전용 정책을 먼저 확인한다. 일반 정책의 예산과 성향은 노드 등급으로 결정한다. 무한 원정에서 전술 교리가 적용되면 보스 등급을 선택한다.

| 전투 | 정책 | 노드 상한 | 최대 턴 깊이 |
| --- | --- | ---: | ---: |
| 일반 | 방어형 | 90 | 2 |
| 엘리트 | 공격형 | 280 | 3 |
| 보스 | 방어형 | 800 | 4 |
| 부족의 독재자 | 전용 예고 정책 | 두 슬롯 합계 800 | 4 |

[`ai/evaluation.rs`](../../crates/chesslayer/src/ai/evaluation.rs)는 로얄 생존과 호위, 기물 가치·체력·공격력, 중앙 활동과 접근 압력, 민첩·축복·가호·전투불능·약화 등을 평가한다. 방어형은 기물 가치·호위와 적 로얄 생존을, 공격형은 활동과 접근을 더 강하게 반영한다. 레이싱 목표는 별도 평가 항목이다. Elo 값은 측정된 기록이 없다. [과거 편성에서의 비교 기록](../archive/REFACTOR_VALIDATION.md#몬스터-성향과-초기-진형-점검-2026-10-30)

## 탐색과 공통 규칙

- [`ai/search.rs`](../../crates/chesslayer/src/ai/search.rs)는 반복 심화, Alpha-Beta, PVS, 상태 해시 기반 전이표, 전이표 수와 포획 가치의 후보 정렬, 전술 연장 탐색을 사용한다. 실제 턴이 바뀔 때 Negamax의 부호와 턴 깊이를 바꾸며 같은 턴의 연속 행동은 행동 수 상한으로 제한한다. 표준 정책은 완주한 마지막 깊이의 수를 사용하고, 첫 깊이를 완주하지 못하면 정렬 최상위를 사용한다.
- `Battle`이 생성한 이동·능력 후보를 사용한다. [`GeneratedBattleAction::project`](../../crates/chesslayer/src/battle.rs)는 현재 전투를 복제하고 확률 결과만 별도로 지정한 뒤 실전과 같은 행동 실행기를 호출한다. 탐색 범위는 전투의 이동·능력이며 플레이어의 카드 턴을 포함하지 않는다.
- [`ai/standard.rs`](../../crates/chesslayer/src/ai/standard.rs)는 명중과 빗나감의 확률 가중 기대값을 계산한다. 시체 반응과 종소리의 선택지는 세 개까지 모두 계산하고, 더 많으면 처음·중간·마지막 선택지를 표본으로 사용한다.
- [`ai/dictator.rs`](../../crates/chesslayer/src/ai/dictator.rs)는 독재자의 체력·탄약·흡수 능력과 접근을 평가하며, 이동과 특수 행동을 공유 예산 안에서 최대 두 슬롯까지 예고한다. 샷건 탄도별 확률을 반영하고 후속 슬롯은 전투가 지속되는 가장 가능성 높은 분기를 사용한다. [`game/dictator_turn.rs`](../../crates/chesslayer/src/game/dictator_turn.rs)는 예고를 현재 보드에서 다시 검증하고 불가능해진 슬롯의 실패를 처리한다.

## Worker와 재생

[`enemyWorker.ts`](../../web/src/enemyWorker.ts)는 브라우저 어댑터의 저장 JSON을 복원해 추천만 반환한다. [`useEnemyTurn.ts`](../../web/src/game/useEnemyTurn.ts)는 현재 Worker와 저장 상태가 응답 요청 당시와 일치할 때만 엔진으로 전송한다. 추천 이동은 출발 칸과 인덱스, 추천 능력은 능력 ID·대상·복제 종류로 전달한다. [`game/enemy_turn.rs`](../../crates/chesslayer/src/game/enemy_turn.rs)는 현재 합법 수를 검증하고 예고의 경우 실행된 선택을 저장용으로 확정한다. 구형 인덱스와 선택값 없는 명령은 해당 이력의 호환 경로를 사용한다.

## 검증

AI 선택과 예산은 `cargo test -p chesslayer --lib ai::`, 편성·로얄·전투 결과는 `cargo test -p chesslayer --test encounters`, 화면의 적 턴 인계는 `npm run test:e2e --prefix web -- tests/enemy-worker.spec.ts`에서 영향받는 사례를 확인한다. [테스트 정책](../development/TESTING.md)
