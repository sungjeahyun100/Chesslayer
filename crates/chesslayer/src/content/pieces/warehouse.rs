use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::PieceType;

pub const WAREHOUSE: PieceType = 69;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("이동 및 일반 행동을 할 수 없습니다."),
        quick_special: Some("파괴 시 인접 상하좌우 폭발 · 포병대 보급·목표"),
        passive_abilities: &[
            PassivePresentation::new(
                "warehouse_supply",
                "▣",
                "탄약 보급 · 파괴 자폭",
                "파괴 시 상하좌우 기물이 폭사합니다. 포병대에서는 창고마다 탄약 한계 +200, 파괴 시 탄약 200 감소, 목표 창고를 모두 잃으면 패배합니다.",
                Some("상시 / 파괴 시"),
            ),
        ],
        ..PiecePresentation::new("이동 불가")
    },
    monster_only: true,
    can_act: false,
    on_defeat: Some(explode),
    value: 100,
    description: "이동 불가. 파괴 시 상하좌우 기물이 폭사합니다. 포병대에서는 창고마다 탄약 한계 +200, 파괴 시 탄약 200 감소, 목표 창고를 모두 잃으면 패배합니다.",
    ..PieceDefinition::new(WAREHOUSE, "warehouse", "창고", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "false".into()
}

fn explode(
    battle: &mut crate::Battle,
    piece: crate::Piece,
    at: crate::Position,
) -> Result<(), crate::Error> {
    use crate::battle::EffectCommand;
    let stock_changed = battle.adjust_ammunition_stock(piece.owner, -200)?;
    battle.events.push(format!(
        "{} 창고 폭발: 상하좌우 기물 소멸{}.",
        crate::square(at),
        if stock_changed { ", 탄약 -200" } else { "" }
    ));
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let neighbor = crate::Position::new(at.file + dx, at.rank + dy);
        if battle.board.contains_base(neighbor) {
            battle.execute_effect_follow_up(EffectCommand::RemoveOccupantWithReactions {
                at: neighbor,
                leave_ingredient_corpse: true,
            })?;
        }
    }
    Ok(())
}
