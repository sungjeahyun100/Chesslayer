use super::PieceDefinition;
use crate::PieceType;

pub const BOUNCING_PAWN: PieceType = 13;
pub(super) const PROMOTIONS: &[PieceType] = &[
    super::BOUNCING_ROOK,
    super::BOUNCING_BISHOP,
    super::BOUNCING_QUEEN,
];

pub const DEFINITION: PieceDefinition = PieceDefinition {
    pawn: true,
    combat_profile: Some((crate::PieceClass::Pawn, 1)),
    value: 20,
    description: "일반 폰처럼 전진·대각 포획합니다. 이동 전 초기 랭크에서는 두 칸 전진합니다. 아군 바운싱 기물은 이 폰 앞에서 반사하며 적군 바운싱 기물은 포획할 수 있습니다.",
    upgrades: &[super::UpgradeDefinition {
        target: super::ELASTIC_BODY,
        key: "elastic_body",
        effect: super::elastic_body::DEFINITION.description,
        requirement: "살아 있는 바운싱 폰 · 쉼터 행동 1회",
    }],
    initial_double_step: true,
    promotions: PROMOTIONS,
    ..PieceDefinition::new(BOUNCING_PAWN, "bouncing_pawn", "바운싱 폰", movement)
};

pub(super) fn movement() -> String {
    "move(0,1); enemy(-1,1) take(-1,1); enemy(1,1) take(1,1)".into()
}
