//! Synchronous reactions to resolved battle events.
use super::*;

/// A rules event at a resolution point in a piece action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BattleEvent {
    /// The actor survived resolution. `actor` records its pre-action kind and side,
    /// and `at` records its actual position after the action.
    PieceActionResolved {
        actor: Piece,
        from: Position,
        at: Position,
    },
    /// A piece captured a corpse. The captor and its square are recorded before
    /// the consequences of the meal, which may include switching sides.
    CorpseCaptured { captor: Piece, at: Position },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AbilityId(pub &'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbilityTrigger {
    AfterPieceAction,
    AfterCorpseCapture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbilityCondition {
    Always,
    AtLastRank,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutomaticTargetOrder {
    Board,
    Nearest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbilityTargeting {
    Actor,
    EnemyNonroyal {
        range: Option<i32>,
        player_prompt: &'static str,
        enemy_order: AutomaticTargetOrder,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbilityEffect {
    GrantMoveRights(u32),
    RemovePiece,
    WorsenHunger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbilityLimit {
    Unlimited,
    OncePerBattle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbilityDefinition {
    /// Stable across kinds that explicitly inherit this ability.
    pub id: AbilityId,
    pub trigger: AbilityTrigger,
    pub condition: AbilityCondition,
    pub target: AbilityTargeting,
    pub effect: AbilityEffect,
    pub limit: AbilityLimit,
}

impl Battle {
    pub(super) fn resolve_abilities(&mut self, event: BattleEvent) -> Result<(), Error> {
        let (trigger, actor, at) = match event {
            BattleEvent::PieceActionResolved { actor, at, .. } => {
                (AbilityTrigger::AfterPieceAction, actor, at)
            }
            BattleEvent::CorpseCaptured { captor, at } => {
                (AbilityTrigger::AfterCorpseCapture, captor, at)
            }
        };
        let Some(definition) = pieces::definition(actor.kind) else {
            return Ok(());
        };

        // Each event resolves at its call site. Within an event, earlier definitions
        // can affect the board seen by later ones. Player choices retain FIFO order.
        for ability in definition.abilities {
            let usage = (actor.id, ability.id);
            let limited = ability.limit == AbilityLimit::OncePerBattle;
            if ability.trigger != trigger
                || (limited && self.used_abilities.contains(&usage))
                || (ability.condition == AbilityCondition::AtLastRank
                    && at.rank != if actor.owner == PLAYER { 0 } else { 7 })
            {
                continue;
            }

            if let Some(command) = self.ability_command(ability, actor, at) {
                self.execute_effect(EffectSource::Piece(actor.id), command)?;
            }
            // The invitation spends its use on the capture, even with no eligible target.
            if limited {
                self.used_abilities.insert(usage);
            }
        }
        Ok(())
    }

    fn ability_command(
        &self,
        ability: &AbilityDefinition,
        actor: Piece,
        at: Position,
    ) -> Option<EffectCommand<'static>> {
        let effect = ability.effect;
        let target = match ability.target {
            AbilityTargeting::Actor => actor.id,
            AbilityTargeting::EnemyNonroyal {
                range,
                player_prompt,
                enemy_order,
            } => {
                let opponent = if actor.owner == PLAYER { ENEMY } else { PLAYER };
                let living = self.living(opponent);
                let mut candidates = living.into_iter().filter(|(position, piece)| {
                    !self.is_royal_piece(piece.id)
                        && range.is_none_or(|range| mechanics::distance(*position, at) <= range)
                });
                if actor.owner == PLAYER {
                    let targets = candidates.map(|(_, piece)| piece.id).collect();
                    return Some(EffectCommand::ChoosePiece {
                        prompt: player_prompt,
                        targets,
                        effect,
                    });
                }
                let (_, piece) = match enemy_order {
                    AutomaticTargetOrder::Board => candidates.next(),
                    AutomaticTargetOrder::Nearest => candidates.min_by_key(|(position, piece)| {
                        (mechanics::distance(*position, at), piece.id)
                    }),
                }?;
                piece.id
            }
        };
        Some(EffectCommand::ApplyPieceEffect { target, effect })
    }
}
