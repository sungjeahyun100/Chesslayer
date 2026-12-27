use super::{movement, PieceDefinition};
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::PieceType;

pub const GAMBLER: PieceType = 92;
pub(super) const MOVEMENT_DIE: super::RolledMovement = super::RolledMovement {
    faces: &[
        super::PAWN,
        super::KNIGHT,
        super::BISHOP,
        super::ROOK,
        super::QUEEN,
        super::KING,
    ],
    additional: None,
};

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("매 전투 시작과 자신의 턴 시작에 굴린 주사위 눈(1~6)에 해당하는 기물의 행마를 사용합니다."),
        quick_special: Some("매 자신의 턴 주사위를 굴림"),
        passive_abilities: &[
            PassivePresentation::new(
                "gambler_dice",
                "🎲",
                "운명의 주사위",
                "매 전투 시작과 자신의 턴 시작에 주사위를 굴려 1 폰·2 나이트·3 비숍·4 룩·5 퀸·6 킹 행마를 얻습니다.",
                Some("전투·턴 시작 시"),
            ),
        ],
        ..PiecePresentation::new("주사위 행마")
    },
    combat_profile: Some((crate::PieceClass::Other, 0)),
    rolled_movement: Some(MOVEMENT_DIE),
    value: 10,
    description: "매 전투 시작과 자신의 턴 시작에 주사위를 굴립니다. 1 폰, 2 나이트, 3 비숍, 4 룩, 5 퀸, 6 킹 행마를 그 턴에 사용합니다.",
    ..PieceDefinition::new(GAMBLER, "gambler", "도박꾼", movement)
};

fn movement() -> String {
    movement::steps(&movement::all_directions())
}
