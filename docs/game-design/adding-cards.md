# 카드 추가

복수귀 카드의 설명·비용·희귀도·대상·효과는 `content/cards/avenger.rs`의 `definition(kind)`에서 연결한다. `cards.rs`는 카드 인스턴스와 손패·더미, 비용 계산, 사용 검증을 관리한다. 원정과 전투 시뮬레이터는 같은 `resolve_selection()`을 사용한다. [복수귀 카드](../../crates/chesslayer/src/content/cards/avenger.rs) · [공용 카드 처리](../../crates/chesslayer/src/cards.rs)

## 정의와 등록

1. `content/cards/mod.rs`의 `CardKind`에 새 종류를 추가한다. JSON은 `snake_case` 키를 사용한다. 예를 들어 `SteadyWard`의 키는 `steady_ward`다. 출시된 키는 저장과 명령 기록에서 참조한다.
2. `content/cards/avenger.rs`에서 `ALL`에 포함하고 `definition(kind)`의 기존 `card(...)` 생성 방식으로 이름, 비용, 설명, 희귀도, 효과 함수를 등록한다. `CardKind::definition()`이 현재 복수귀 정의를 사용한다.
3. 실제로 획득하게 하려면 복수귀의 `REWARD_POOL` 또는 `content/characters/avenger.rs`의 `SQUAD.starting_deck`을 수정한다. `content::cards::reward_pool`이 복수귀의 보상 풀을 해석하고 원정 보상과 상점에서 사용한다. 시작 덱 순서는 인스턴스 ID 부여 순서를 결정한다. 후보 순서를 바꾸거나 신규 항목을 넣으면 동일 시드의 선택이 달라질 수 있으므로 이전 카드 풀을 사용하는 저장 재생 문맥을 함께 확인한다.

## 선택과 검증

| 선택 | 정의에 지정하는 것 | 명령에서 받는 값 |
| --- | --- | --- |
| 대상 없음 | 기본 `SelectionMode::None` | 선택 필드 생략 |
| 단일 기물 | `.with_targets(candidates)` | `target`에 기물 ID |
| 복수 기물 | `.with_selection(SelectionMode::Multiple, candidates)` | `targets`에 기물 ID 목록 |
| 일시 강화 | `.with_selection(SelectionMode::Upgrade, candidates)` | `upgrades`에 기물 ID와 대상 종류 ID 쌍 |
| 이름을 함께 선택 | 대상 설정과 `requires_name: true` | `name`에 해당 카드가 요구하는 이름 |

`candidates: fn(&Battle) -> Vec<PieceId>`는 화면과 명령 검증에 모두 쓰인다. 공통 검증은 손패, 사용 조건, 선택 형식, 후보 포함 여부, 마나를 확인한다. 정확한 선택 수, 중복 금지, 강화 경로와 이름 값처럼 카드마다 다른 조건은 해당 효과에서 검사한다. 이름 바꾸기는 이름이 게임 효과의 입력인 사례다. 강화 선택의 비용은 선택 쌍 수만큼이며 다른 선택 모드는 정의 비용을 사용한다. 원정 전용 자원이 필요하면 `expedition_only`와 `requirement`에서 사용 조건을 전달한다.

`exhaust`, `retain`, `innate`, `ethereal`은 카드 정의에서 설정한다. 손패·더미 처리에는 부대의 `CardTurnRule`이 적용된다. 예를 들어 복수귀는 `FreshFive`를 사용한다. 사용 횟수 제한과 사용자 턴 종료도 기존 정의의 `once_per_turn`·`ends_turn`을 사용한다. React는 Rust가 공급하는 후보·강화 결과·사용 제한을 화면에 표시한다.

## 효과 구성

캐슬링과 앙파상은 등록된 복수귀 카드에서 `Battle::castle`과 `Battle::en_passant`를 호출하고 턴 종료를 지정한다. 앙파상의 추가 행마 후보도 전투 엔진에서 계산한다.

효과의 시그니처는 `fn(&mut Battle, &CardSelection, &mut CardEffectContext<'_>) -> Result<(), String>`이다. 기존 함수나 `EffectCommand`를 조합한다. 다음 예시는 `avenger.rs`의 기존 import와 `apply()`·`target()`을 사용하는 가호 효과다. 정의에 이 효과와 `.with_targets(allies)`를 연결한다.

```rust
fn steady_ward(
    battle: &mut Battle,
    selection: &CardSelection,
    _: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    apply(
        battle,
        EffectCommand::ChangeStatus {
            target: target(selection)?,
            change: StatusChange::Grant(StatusId::Ward, 1),
        },
    )
}
```

| 동작 | 재사용 경로 |
| --- | --- |
| 가호·행동불능·죽음의 문턱처럼 이미 정의된 상태 부여 | `ChangeStatus`·`StatusId` |
| 행마권 부여·재배치·일시 강화 | `GrantMoveRights`·`Relocate`·`TemporaryUpgrades` |
| 범위 안 기물 제거 | 로얄 보호와 보스 피격 반응이 필요한 `RemoveNonroyals`, 보호를 우회하는 `ForceRemove`, 일반 제거 반응을 실행하는 `RemoveWithReactions` 중 기존 규칙에 맞는 명령 |
| 드로우·손패 비용·원정 자원 | `CardEffectContext.effects`에 기존 `CardResourceEffect` 추가 |

원정과 시뮬레이터는 임시 복제본에서 카드 효과 및 후속 처리를 실행하고 성공한 뒤 상태를 적용한다. 효과는 공통 명령을 통해 상태를 변경하고, 원정의 영구 데이터가 필요한 경우에는 제공된 자원 문맥을 사용한다. 규칙, 비용, 대상은 Rust에 두고 명령 전송 전의 선택 UI 상태는 웹에서 다룬다.

## 확인

등록과 도감 연결은 `cargo test -p chesslayer --test content`로 확인한다. 행마권, 비용, 실패 복구는 `cargo test -p chesslayer --test avenger`에서 변경에 해당하는 사례를 고른다. 입력을 변경한 경우 시뮬레이터에서 선택·취소·사용 결과를 보고 드래그는 `npm run test:e2e --prefix web -- tests/drag-drop.spec.ts`로 확인한다. 카드 ID·후보 순서·명령 처리의 변경은 저장 테스트도 확인한다. [테스트 정책](../development/TESTING.md)
