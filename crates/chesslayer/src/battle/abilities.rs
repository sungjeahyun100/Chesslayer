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
    /// A piece arrived at a resolved cell-effect checkpoint.
    CellEntered { piece: Piece, at: Position },
    /// A piece left at a resolved cell-effect checkpoint.
    CellExited { piece: Piece, at: Position },
    /// An occupant was on the board at the start of its side's turn-end effects.
    CellOccupantTurnEnded { piece: Piece, at: Position },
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
    pub(super) fn resolve_battle_event(&mut self, event: BattleEvent) -> Result<(), Error> {
        self.dispatch_battle_event(event, None)
    }

    pub(super) fn resolve_cell_event_for(
        &mut self,
        event: BattleEvent,
        ids: &[CellEffectId],
    ) -> Result<(), Error> {
        self.dispatch_battle_event(event, Some(ids))
    }

    fn dispatch_battle_event(
        &mut self,
        event: BattleEvent,
        eligible_cell_effects: Option<&[CellEffectId]>,
    ) -> Result<(), Error> {
        let (trigger, actor, at) = match event {
            BattleEvent::PieceActionResolved { actor, at, .. } => {
                (AbilityTrigger::AfterPieceAction, actor, at)
            }
            BattleEvent::CorpseCaptured { captor, at } => {
                (AbilityTrigger::AfterCorpseCapture, captor, at)
            }
            BattleEvent::CellEntered { .. }
            | BattleEvent::CellExited { .. }
            | BattleEvent::CellOccupantTurnEnded { .. } => {
                return self.resolve_cell_event(event, eligible_cell_effects);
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

            self.resolve_ability_targets(ability, actor, at)?;
            // The invitation spends its use on the capture, even with no eligible target.
            if limited {
                self.used_abilities.insert(usage);
            }
        }
        Ok(())
    }

    fn resolve_ability_targets(
        &mut self,
        ability: &'static AbilityDefinition,
        actor: Piece,
        at: Position,
    ) -> Result<(), Error> {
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
                    self.is_ability_opponent(actor, *piece)
                        && range.is_none_or(|range| mechanics::distance(*position, at) <= range)
                });
                if actor.owner == PLAYER {
                    let targets = candidates.map(|(_, piece)| piece.id).collect();
                    self.enqueue(
                        player_prompt,
                        targets,
                        mechanics::ChoiceEffect::Ability { actor, ability },
                        false,
                    );
                    return Ok(());
                }
                let chosen = match enemy_order {
                    AutomaticTargetOrder::Board => candidates.next(),
                    AutomaticTargetOrder::Nearest => candidates.min_by_key(|(position, piece)| {
                        (mechanics::distance(*position, at), piece.id)
                    }),
                };
                let Some((_, piece)) = chosen else {
                    return Ok(());
                };
                piece.id
            }
        };
        self.resolve_ability_target(actor, ability, target)
    }

    fn is_ability_opponent(&self, actor: Piece, target: Piece) -> bool {
        target.owner == if actor.owner == PLAYER { ENEMY } else { PLAYER }
            && target.kind != pieces::CORPSE
            && !self.is_royal_piece(target.id)
    }

    pub(super) fn resolve_ability_target(
        &mut self,
        actor: Piece,
        ability: &AbilityDefinition,
        target: PieceId,
    ) -> Result<(), Error> {
        // Range and ordering were determined at the trigger. A queued target may
        // since have vanished or ceased to be an eligible enemy.
        let Some((_, piece)) = self.piece_position(target) else {
            return Ok(());
        };
        if matches!(ability.target, AbilityTargeting::EnemyNonroyal { .. })
            && !self.is_ability_opponent(actor, piece)
        {
            return Ok(());
        }
        let command = match ability.effect {
            AbilityEffect::GrantMoveRights(count) => {
                // The corpse reward historically cannot grant rights after victory.
                if self.phase != Phase::Active {
                    return Ok(());
                }
                EffectCommand::GrantMoveRights { target, count }
            }
            AbilityEffect::RemovePiece => EffectCommand::RemoveWithReactions { target },
            AbilityEffect::WorsenHunger => EffectCommand::ChangeStatus {
                target,
                change: StatusChange::WorsenHunger,
            },
        };
        self.execute_effect_follow_up(command)?;
        Ok(())
    }
}
