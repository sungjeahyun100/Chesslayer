use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::PieceType;

pub const BOUNCING_PAWN: PieceType = 13;
pub(super) const PROMOTIONS: &[PieceType] = &[
    super::BOUNCING_ROOK,
    super::BOUNCING_BISHOP,
    super::BOUNCING_QUEEN,
];

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("앞으로 한 칸 이동하고 앞 대각선 한 칸을 포획합니다. 초기 랭크 첫 이동에서는 두 칸 전진할 수 있습니다."),
        quick_movement: Some("폰"),
        quick_special: Some("아군 바운싱 기물 반사"),
        passive_abilities: &[
            PassivePresentation::new(
                "bounce_wall",
                "↺",
                "반사 거울",
                "아군 바운싱 기물이 이 기물 직전에서 반사하며, 적군 바운싱 기물은 이 폰을 포획할 수 있습니다.",
                Some("상시"),
            ),
        ],
        ..PiecePresentation::new("바운싱 폰")
    },
    pawn: true,
    combat_profile: Some((crate::PieceClass::Pawn, 1)),
    value: 20,
    description: "일반 폰처럼 전진·대각 포획합니다. 이동 전 초기 랭크에서는 두 칸 전진합니다. 아군 바운싱 기물은 이 폰 앞에서 반사하며 적군 바운싱 기물은 포획할 수 있습니다.",
    initial_double_step: true,
    promotions: PROMOTIONS,
    ..PieceDefinition::new(BOUNCING_PAWN, "bouncing_pawn", "바운싱 폰", movement)
};

pub(super) fn movement() -> String {
    "move(0,1); enemy(-1,1) take(-1,1); enemy(1,1) take(1,1)".into()
}
