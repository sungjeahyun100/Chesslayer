use super::{movement, PieceDefinition};
use crate::ai::{EnemyPolicy, StandardTier};
use crate::PieceType;

pub const NOVA_PHOENIX: PieceType = 102;
pub(crate) const REVIVED_HEALTH: i32 = 2;
pub(crate) const ATTACK: i32 = 1;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    starting_stats: Some((3, ATTACK)),
    enemy_policy: Some(EnemyPolicy::Standard(StandardTier::Elite)),
    description: "쓰러지면 같은 칸에서 신성의 알로 변합니다. 알이 부화하면 주변에 피해를 주며 체력 2로 되살아납니다.",
    ..PieceDefinition::new(NOVA_PHOENIX, "nova_phoenix", "신성 불사조", movement)
};

// The first-floor beta uses the bishop + king candidate.
fn movement() -> String {
    format!(
        "{};{}",
        movement::slides(movement::DIAGONAL),
        movement::steps(movement::ORTHOGONAL)
    )
}
