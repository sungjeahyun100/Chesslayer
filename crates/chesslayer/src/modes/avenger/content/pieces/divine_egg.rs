use super::PieceDefinition;
use crate::PieceType;

pub const DIVINE_EGG: PieceType = 103;
pub(crate) const STATS: (i32, i32) = (2, 0);
pub(crate) const HATCH_TURNS: u8 = 2;
pub(crate) const HATCH_DAMAGE: i32 = 1;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    can_act: false,
    starting_stats: Some(STATS),
    description: "행동할 수 없습니다. 적 턴이 두 번 끝나면 상하좌우에 피해를 1 주고 신성 불사조로 부화합니다.",
    ..PieceDefinition::new(DIVINE_EGG, "divine_egg", "신성의 알", movement)
};

fn movement() -> String {
    "false".into()
}
