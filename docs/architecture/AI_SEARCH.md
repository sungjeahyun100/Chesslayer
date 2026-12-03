# 몬스터와 전투 AI

## 몬스터 편성과 전투 목표

[`EncounterDefinition`](../../crates/chesslayer/src/content/encounters/definition.rs)은 몬스터별 등급·배치·로얄·시작 규칙을 관리한다. 편성 배열은 기물 ID 100부터 순서대로 할당한다. [`encounter(index)`](../../crates/chesslayer/src/content/encounters/mod.rs)는 기본 편성을 만들고 `Game::start_battle`이 시드 기반 로얄 추첨과 실제 배치를 적용한다. 몬스터 도감은 복수귀 기본 배치를 기준으로 전투 시작 진형과 가능한 로얄별 구성을 미리 보여 준다. [몬스터 도감](../../web/src/EncounterCompendium.tsx)

로얄 제거로 이기는 전투는 적 진영에 로얄이 남아 있지 않으면 승리한다. 쌍둥이 신, 포병대대와 보급기지에는 두 로얄이 지정된다. 랍스타와 템페스트 폰의 로얄은 전투 진입 때 한 기를 추첨한다. 플레이어 로얄이 사라지면 일반적으로 패배하며, 창고 목표나 레이싱 킹은 별도 패배 조건을 사용한다. 최종 결전의 편성은 부족의 독재자 한 기다. [승패 확인](../../crates/chesslayer/src/battle/effects.rs) · [최종 결전 정의](../../crates/chesslayer/src/content/encounters/final_boss.rs)

사격 기본 명중률은 기물별 `ShotProfile`에서 가져온다. 권총 보병은 인접 칸 기본 100%에서 추가 한 칸마다 5%p 감소하고 사거리는 7칸이다. 소총수는 인접 칸 기본 95%에서 추가 한 칸마다 5%p 감소하며 사거리 6칸이다. 실제 명중률은 전투 조건에 따라 보정된다. [권총 보병](../../crates/chesslayer/src/content/pieces/pistol_infantry.rs) · [소총수](../../crates/chesslayer/src/content/pieces/rifleman.rs) · [사격 처리](../../crates/chesslayer/src/battle/mechanics/shooting.rs)

## 적 행동 정책

[`EnemyPolicy::for_encounter`](../../crates/chesslayer/src/ai.rs)는 기본 로얄 기물 정의의 전용 정책을 먼저 확인한다. 일반 정책의 예산과 성향은 노드 등급으로 결정한다. 무한 원정에서 전술 교리가 적용되면 보스 등급을 선택한다.

| 전투 | 정책 | 노드 상한 | 최대 턴 깊이 |
| --- | --- | ---: | ---: |
| 일반 | 원정 소모전 | 90 | 2 |
| 엘리트 | 원정 소모전 | 280 | 3 |
| 보스 | 원정 소모전 | 800 | 4 |
| 부족의 독재자 | 전용 예고 정책 | 두 슬롯 합계 800 | 4 |

[`ai/evaluation.rs`](../../crates/chesslayer/src/ai/evaluation.rs)는 몬스터 관점에서 플레이어 순손실과 몬스터 잔존 전력에 각각 1.00과 0.40을 적용한다. 양쪽의 기물 가치를 탐색 시작 시 더 큰 진영의 전력으로 나눈다. 기물이 살아 있는 동안에는 최대 체력 대비 손실 비율이 커질수록 피해 한 점의 가치가 커진다. 전투 종료 점수에는 원정에 남는 기물·체력 손실만 남고, 몬스터 승리에는 별도 보너스를 더한다. 보스 보상 뒤 부활하는 로스터 기물은 해당 플레이어 승리에서 복구된다. 행동 선택이 기록되지 않은 과거 명령은 탐색 당시의 방어형·공격형 평가로 재생한다.

[`ai/analysis.rs`](../../crates/chesslayer/src/ai/analysis.rs)는 양쪽의 합법 행동과 표본 전이를 사용해 실제 공격 기회(0.30), 접근(0.15), 방어·기동(0.10), 공간(0.05), 추가 피해 기회를 잃을 위험(−0.30)을 계산한다. 실현 가능한 공격은 체력·가호·반격·변신을 반영하며, 추가 행동권이 있는 경우 한 차례의 연속 공격도 표본으로 확인한다. 같은 행동권을 놓고 경쟁하는 공격은 최선의 기회와 보조 위협으로 평가한다. 플레이어의 카드로 얻을 수 있는 이동권은 복제 상태에서 응수를 추정하는 데 사용한다. 레이싱 전투의 목표 접근은 실제 목표 랭크로 평가한다.

## 탐색과 공통 규칙

- [`ai/search.rs`](../../crates/chesslayer/src/ai/search.rs)는 반복 심화, Alpha-Beta, PVS와 상태 해시 기반 전이표를 사용한다. 실제 턴이 바뀔 때 Negamax의 부호와 턴 깊이를 바꾸며 같은 턴의 연속 행동은 행동 수 상한으로 제한한다. 범용 정책의 탐색 끝에서는 위치 분석 점수를 캐시한다. 루트에서는 실제 전이로 확인한 즉시 승리와 플레이어 피해를 먼저 정렬하고, 후보 일부는 전이 이후의 대응 위험과 공격 접근성도 비교한다. 마지막 완주 깊이의 수를 사용하며 첫 깊이의 예산이 부족하면 루트 정렬 최상위를 사용한다.
- `Battle`이 생성한 이동·능력 후보를 사용한다. [`GeneratedBattleAction::project`](../../crates/chesslayer/src/battle.rs)는 현재 전투를 복제하고 확률 결과만 별도로 지정한 뒤 실전과 같은 행동 실행기를 호출한다. 탐색 범위는 전투의 이동·능력이며 플레이어의 카드 턴을 포함하지 않는다.
- [`ai/standard.rs`](../../crates/chesslayer/src/ai/standard.rs)는 명중과 빗나감의 확률 가중 기대값을 계산한다. 시체 반응과 종소리의 선택지는 세 개까지 모두 계산하고, 더 많으면 처음·중간·마지막 선택지를 표본으로 사용한다. 승리하지 않는 분기가 있거나 일부 확률 결과만 확인한 경우에는 승리 보너스를 낮춘 뒤 기대값을 낸다.
- [`ai/dictator.rs`](../../crates/chesslayer/src/ai/dictator.rs)는 독재자의 체력·탄약·흡수 능력과 접근을 평가하며, 이동과 특수 행동을 공유 예산 안에서 최대 두 슬롯까지 예고한다. 샷건 탄도별 확률을 반영하고 후속 슬롯은 전투가 지속되는 가장 가능성 높은 분기를 사용한다. [`game/dictator_turn.rs`](../../crates/chesslayer/src/game/dictator_turn.rs)는 예고를 현재 보드에서 다시 검증하고 불가능해진 슬롯의 실패를 처리한다.

## Worker와 재생

[`enemyWorker.ts`](../../web/src/enemyWorker.ts)는 브라우저 어댑터의 저장 JSON을 복원해 추천만 반환한다. [`useEnemyTurn.ts`](../../web/src/game/useEnemyTurn.ts)는 현재 Worker와 저장 상태가 응답 요청 당시와 일치할 때만 엔진으로 전송한다. 추천 이동은 출발 칸과 인덱스, 추천 능력은 능력 ID·대상·복제 종류로 전달한다. [`game/enemy_turn.rs`](../../crates/chesslayer/src/game/enemy_turn.rs)는 현재 합법 수를 검증하고 예고의 경우 실행된 선택을 저장용으로 확정한다. 구형 인덱스와 선택값 없는 명령은 해당 이력의 호환 경로를 사용한다.

## 검증

원정 디버거에서 적 턴 또는 해당 턴의 저장된 상태 전이를 선택하고 **적 AI 탐색 진단 받기**를 누르면 추천 행동, 주요 후보 점수, 입력 포지션의 항목별 점수, 탐색 깊이·노드·시간, 예산 소진 및 대체 행동 사용 여부가 JSON으로 내려받아진다. 후보 점수에 `upper_bound`가 표시되면 탐색에서 확인한 점수 상한이다.

AI 선택과 예산은 `cargo test -p chesslayer --lib ai::`, 편성·로얄·전투 결과는 `cargo test -p chesslayer --test encounters`, 화면의 적 턴 인계는 `npm run test:e2e --prefix web -- tests/enemy-worker.spec.ts`에서 영향받는 사례를 확인한다. [테스트 정책](../development/TESTING.md)
