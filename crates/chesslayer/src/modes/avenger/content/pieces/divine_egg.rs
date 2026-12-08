use super::PieceDefinition;
use crate::{Battle, PieceType};

pub const DIVINE_EGG: PieceType = 103;
pub(crate) const KEY: &str = "divine_egg";
pub(crate) const NAME: &str = "신성의 알";
pub(crate) const DESCRIPTION: &str =
    "행동할 수 없습니다. 적 턴이 두 번 끝나면 상하좌우에 피해를 1 주고 신성 불사조로 부화합니다.";
pub(crate) const STATS: (i32, i32) = (2, 0);
pub(crate) const HATCH_TURNS: u8 = 2;
pub(crate) const HATCH_DAMAGE: i32 = 1;

/// The legacy kind stays registered for explicit placements and the compendium.
pub const DEFINITION: PieceDefinition = PieceDefinition {
    can_act: false,
    starting_stats: Some(STATS),
    locks_royal_objective: true,
    resolves_zero_health_immediately: true,
    on_enemy_turn_end: Some(Battle::hatch_divine_egg),
    description: DESCRIPTION,
    ..PieceDefinition::new(DIVINE_EGG, KEY, NAME, movement)
};

pub(crate) fn movement() -> String {
    "false".into()
}
