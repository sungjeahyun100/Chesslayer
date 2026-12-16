use super::{centaur, double_king, king, movement, nova_phoenix, typhoon_rook, PieceDefinition};
use crate::ai::{intent::WeightedIntent, EnemyIntent, IntentPolicy};
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::{ActiveAbilityDefinition, ActiveAbilityId, Battle, BattleAction, Error, Piece, PieceType};

pub const TELEPORTER: PieceType = 104;
pub const PREGNANT_GHOST: PieceType = 105;
pub const VAMPIRE: PieceType = 106;
pub const STEALTH_BISHOP: PieceType = 107;
pub const TYPHOON: PieceType = 108;
pub const DIMENSIONAL_GUERRILLA: PieceType = 109;
pub const THE_WORLD: PieceType = 110;
pub const THE_HAND: PieceType = 111;

pub const TELEPORTER_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        ..PiecePresentation::new("킹")
    },
    starting_stats: Some((4, 1)),
    active_abilities: &[ActiveAbilityDefinition::POSITION_SHIFT],
    description: "보드 위의 다른 기물과 서로 자리를 바꿉니다.",
    ..PieceDefinition::new(
        TELEPORTER,
        "teleporter",
        "순간이동자",
        king::DEFINITION.movement,
    )
};

pub const PREGNANT_GHOST_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("한 행동으로 킹 이동을 최대 2단계 수행합니다(직진 또는 좌우 45도 전환, 포획 시 정지)."),
        quick_movement: Some("한 행동으로 킹 이동 최대 2단계"),
        quick_special_from_description: true,
        passive_abilities: &[
            PassivePresentation::new(
                "leaves_corpse_on_move",
                "☠",
                "산후 잔류",
                "이동할 때 원래 서 있던 자리에 시체를 남깁니다.",
                Some("이동 시"),
            ),
        ],
        ..PiecePresentation::new("연속 킹 (최대 2단계)")
    },
    starting_stats: Some((3, 1)),
    leaves_corpse_on_move: true,
    active_abilities: &[ActiveAbilityDefinition::UNEQUAL_EXCHANGE],
    description: "이동할 때 시체를 남깁니다. 시체를 소모해 상대 비로얄 기물의 체력을 깎습니다.",
    ..PieceDefinition::new(
        PREGNANT_GHOST,
        "pregnant_ghost",
        "유령 임산부",
        double_king::DEFINITION.movement,
    )
};

pub const VAMPIRE_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        ..PiecePresentation::new("킹 + 나이트")
    },
    starting_stats: Some((3, 1)),
    active_abilities: &[ActiveAbilityDefinition::VAMPIRISM],
    description: "킹과 나이트의 행마 범위에 있는 기물의 체력을 흡수합니다.",
    ..PieceDefinition::new(VAMPIRE, "vampire", "혈귀", centaur::DEFINITION.movement)
};

pub const STEALTH_BISHOP_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            PassivePresentation::new(
                "conceals_position",
                "◍",
                "안개 은신",
                "상대 기물의 행마 시야 밖에 있는 동안 위치와 이동 경로가 숨겨집니다.",
                Some("시야 밖 상시"),
            ),
        ],
        ..PiecePresentation::new("킹 + 비숍")
    },
    starting_stats: Some((1, 1)),
    conceals_position: true,
    description: "킹과 비숍의 행마를 사용합니다. 상대 기물의 시야에 들어오면 모습을 드러냅니다.",
    ..PieceDefinition::new(
        STEALTH_BISHOP,
        "stealth_bishop",
        "은신비숍",
        nova_phoenix::DEFINITION.movement,
    )
};

pub const TYPHOON_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        ..PiecePresentation::new("태풍 룩 (템페스트 룩 + 룩)")
    },
    starting_stats: Some((5, 2)),
    active_abilities: &[
        ActiveAbilityDefinition::WHIRLWIND,
        ActiveAbilityDefinition::ESCORT,
    ],
    description: "기물의 위치를 뒤섞거나 상대 비로얄 기물을 곁으로 끌어옵니다.",
    ..PieceDefinition::new(TYPHOON, "typhoon", "태풍", typhoon_rook::movement)
};

pub const DIMENSIONAL_GUERRILLA_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        ..PiecePresentation::new("킹 + 나이트")
    },
    starting_stats: Some((4, 3)),
    active_abilities: &[ActiveAbilityDefinition::SPACE_EXPANSION],
    enemy_intents: Some(IntentPolicy::Random(&[
        WeightedIntent {
            intent: EnemyIntent::Move,
            weight: 1,
            condition: None,
        },
        WeightedIntent {
            intent: EnemyIntent::Ability {
                ability: ActiveAbilityId::SpaceExpansion,
            },
            weight: 1,
            condition: Some(|battle, _, _| {
                battle.subspace().is_none() && battle.piece_position(battle.royal_id).is_some_and(|(_, actor)| {
                    can_enter_after_expansion(battle, actor).unwrap_or(false)
                })
            }),
        },
    ])),
    preferred_enemy_move: Some(guerrilla_move),
    description: "보드 바깥에 아공간을 열고 그 안으로 들어갈 수 있습니다.",
    ..PieceDefinition::new(
        DIMENSIONAL_GUERRILLA,
        "dimensional_guerrilla",
        "4차원 게릴라",
        centaur::DEFINITION.movement,
    )
};

// Check the actual next move on a copy, including turn effects and movement overrides.
fn can_enter_after_expansion(battle: &Battle, actor: Piece) -> Result<bool, Error> {
    let Some((from, _)) = battle.piece_position(actor.id) else {
        return Ok(false);
    };
    let Some(cast) = battle.generated_battle_actions(from)?.into_iter().find(|candidate| {
        matches!(candidate.action(), BattleAction::Ability(a) if a.id == ActiveAbilityId::SpaceExpansion)
    }) else {
        return Ok(false);
    };
    let mut next = cast.project(None, None, 0)?;
    if next.turn != actor.owner {
        next.end_turn()?;
    }
    let Some((from, _)) = next.piece_position(actor.id).filter(|_| next.turn == actor.owner) else {
        return Ok(false);
    };
    Ok(next.battle_actions(from)?.iter().any(|action| {
        matches!(action, BattleAction::Move(_)) && !next.board.contains_base(action.destination())
    }))
}

fn guerrilla_move(battle: &Battle, action: &BattleAction) -> bool {
    // Use the first move for cover, but keep attacks on the opposing royal.
    // On the final move the regular search can return, capture or stay outside.
    let Some(actor) = battle.board.piece_at(action.from()).ok().flatten() else {
        return false;
    };
    battle.subspace().is_some_and(|space| {
            space.actor_id == actor.id && space.remaining > 1
        })
        && battle.board.contains_base(action.from())
        && (!battle.board.contains_base(action.destination())
            || battle.board.piece_at(action.target()).ok().flatten().is_some_and(|target| {
                target.owner != actor.owner && battle.is_royal_piece(target.id)
            }))
}

pub const THE_WORLD_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_movement: Some("룩 + 킹"),
        quick_special_from_description: true,
        ..PiecePresentation::new("룩 + 대각 1칸")
    },
    starting_stats: Some((5, 2)),
    active_abilities: &[ActiveAbilityDefinition::TIME_STOP],
    description: "상대의 다음 3턴 동안 턴 종료만 허용합니다. 상대가 카드 부대를 운용하면 드로우와 손패 처리도 정지합니다. 상대가 정상 턴을 한 번 마친 뒤 다시 쓸 수 있습니다.",
    ..PieceDefinition::new(THE_WORLD, "the_world", "더 월드", rook_and_king)
};

pub const THE_HAND_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        ..PiecePresentation::new("킹")
    },
    starting_stats: Some((3, 1)),
    active_abilities: &[
        ActiveAbilityDefinition::SPACE_ERASURE,
        ActiveAbilityDefinition::ANNIHILATION,
    ],
    description: "기물을 곁으로 끌어오거나 주변 기물을 체력과 무관하게 제거합니다.",
    ..PieceDefinition::new(THE_HAND, "the_hand", "더 핸드", king::DEFINITION.movement)
};

fn rook_and_king() -> String {
    format!(
        "{};{}",
        movement::slides(movement::ORTHOGONAL),
        movement::steps(movement::DIAGONAL)
    )
}
