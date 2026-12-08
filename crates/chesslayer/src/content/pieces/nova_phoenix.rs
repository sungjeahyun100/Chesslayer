use super::{divine_egg, movement, PieceDefinition};
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::ai::{EnemyPolicy, StandardTier};
use crate::content::pieces::{LayerId, LayerMovement, PieceLayer};
use crate::{Battle, CaptureCondition, CaptureContext, PieceType};

pub const NOVA_PHOENIX: PieceType = 102;
pub const NOVA_PHOENIX_BODY_LAYER: LayerId = 0;
pub const NOVA_PHOENIX_EGG_LAYER: LayerId = 1;
pub(crate) const REVIVED_HEALTH: i32 = 2;
pub(crate) const ATTACK: i32 = 1;

const LAYERS: &[PieceLayer] = &[
    PieceLayer {
        starting_stats: Some((REVIVED_HEALTH, ATTACK)),
        capture_condition: Some(CaptureCondition::Custom(body_survives_defeat)),
        on_defeat: Some(Battle::phoenix_to_egg),
        ..PieceLayer::new(NOVA_PHOENIX_BODY_LAYER)
    },
    PieceLayer {
        name: Some(divine_egg::NAME),
        description: Some(divine_egg::DESCRIPTION),
        presentation: Some(divine_egg::PRESENTATION),
        image_key: Some(divine_egg::KEY),
        movement: Some(LayerMovement::Program(divine_egg::movement)),
        can_act: Some(false),
        starting_stats: Some(divine_egg::STATS),
        on_turn_end: Some(Battle::hatch_divine_egg),
        ..PieceLayer::new(NOVA_PHOENIX_EGG_LAYER)
    },
];

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            PassivePresentation::new(
                "phoenix_rebirth",
                "✹",
                "불사조의 알",
                "쓰러지면 같은 칸에서 신성의 알로 변합니다. 알이 부화하면 주변에 피해를 주며 체력 2로 되살아납니다.",
                Some("처치 시"),
            ),
        ],
        ..PiecePresentation::new("비숍 + 킹")
    },
    layers: LAYERS,
    initial_layer: NOVA_PHOENIX_BODY_LAYER,
    starting_stats: Some((3, ATTACK)),
    locks_royal_objective: true,
    resolves_zero_health_immediately: true,
    enemy_policy: Some(EnemyPolicy::Standard(StandardTier::Elite)),
    description: "쓰러지면 같은 칸에서 신성의 알로 변합니다. 알이 부화하면 주변에 피해를 주며 체력 2로 되살아납니다.",
    ..PieceDefinition::new(NOVA_PHOENIX, "nova_phoenix", "신성 불사조", movement)
};

fn body_survives_defeat(_: &CaptureContext<'_>) -> bool {
    false
}

// The first-floor beta uses the bishop + king candidate.
fn movement() -> String {
    format!(
        "{};{}",
        movement::slides(movement::DIAGONAL),
        movement::steps(movement::ORTHOGONAL)
    )
}
