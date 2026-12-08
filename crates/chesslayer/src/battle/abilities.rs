//! Synchronous reactions to resolved battle events.
use super::*;
use crate::content::statuses::StatusId;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
pub struct AbilityId(pub &'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbilityTrigger {
    AfterPieceAction,
    AfterCorpseCapture,
    AfterAlliedCorpseCapture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbilityCondition {
    Always,
    AtLastRank,
    WithinSourceRange(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutomaticTargetOrder {
    Board,
    Nearest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbilityTargeting {
    /// The piece that performed the action, even when an allied observer owns the ability.
    Actor,
    RandomAlly,
    Ally {
        player_prompt: &'static str,
    },
    EnemyNonroyal {
        range: Option<i32>,
        player_prompt: &'static str,
        enemy_order: AutomaticTargetOrder,
        recheck_on_choice: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbilityEffect {
    GrantMoveRights(u32),
    RemovePiece,
    GrantStatus(StatusId, u8),
    ReduceStatus(StatusId, u8),
    PlayerResources { draw: u32, mana: i32 },
    CurrentPlayerResource(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbilityLimit {
    Unlimited,
    OncePerTurn,
    OncePerBattle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbilityDefinition {
    /// Stable across kinds that explicitly inherit this ability.
    pub id: AbilityId,
    pub trigger: AbilityTrigger,
    pub condition: AbilityCondition,
    pub target: AbilityTargeting,
    pub effects: &'static [AbilityEffect],
    pub limit: AbilityLimit,
}

/// A relic is owned once by the expedition. Piece abilities are owned by the
/// individual actor, including when another kind supplies its active ability.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum AbilityUse {
    Piece(PieceId, AbilityId),
    Active(PieceId, ActiveAbilityId),
    Relic(crate::content::Relic, AbilityId),
}

impl AbilityUse {
    pub(super) fn belongs_to(self, piece: PieceId) -> bool {
        matches!(self, Self::Piece(id, _) | Self::Active(id, _) if id == piece)
    }
}

impl AbilityDefinition {
    pub const fn corpse(
        id: &'static str,
        target: AbilityTargeting,
        effects: &'static [AbilityEffect],
    ) -> Self {
        Self {
            id: AbilityId(id),
            trigger: AbilityTrigger::AfterCorpseCapture,
            condition: AbilityCondition::Always,
            target,
            effects,
            limit: AbilityLimit::Unlimited,
        }
    }
}

impl Battle {
    fn record_ability_use(&mut self, usage: AbilityUse, limit: AbilityLimit) -> bool {
        match limit {
            AbilityLimit::Unlimited => true,
            AbilityLimit::OncePerTurn => self.mechanics.turn_used.insert(usage),
            AbilityLimit::OncePerBattle => self.mechanics.used.insert(usage),
        }
    }

    pub(crate) fn use_piece_ability(
        &mut self,
        piece: PieceId,
        ability: AbilityId,
        limit: AbilityLimit,
    ) -> bool {
        self.record_ability_use(AbilityUse::Piece(piece, ability), limit)
    }

    pub(crate) fn use_relic_ability(
        &mut self,
        relic: crate::content::Relic,
        id: AbilityId,
        limit: AbilityLimit,
    ) -> bool {
        self.record_ability_use(AbilityUse::Relic(relic, id), limit)
    }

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
        self.resolve_piece_abilities(trigger, actor, at, actor, at)?;
        if trigger == AbilityTrigger::AfterCorpseCapture {
            // Apply the captor's own reactions first. Then visit allied observers on the
            // resulting board in row order, using the original captor side after defection.
            for (source_at, source) in self.living(actor.owner) {
                self.resolve_piece_abilities(
                    AbilityTrigger::AfterAlliedCorpseCapture,
                    source,
                    source_at,
                    actor,
                    at,
                )?;
            }
        }
        Ok(())
    }

    fn resolve_piece_abilities(
        &mut self,
        trigger: AbilityTrigger,
        source: Piece,
        source_at: Position,
        actor: Piece,
        at: Position,
    ) -> Result<(), Error> {
        let Some(definition) = self.piece_definition(source.kind) else {
            return Ok(());
        };
        for ability in definition
            .abilities
            .iter()
            .filter(|ability| ability.trigger == trigger)
        {
            let eligible = match ability.condition {
                AbilityCondition::Always => true,
                AbilityCondition::AtLastRank => {
                    at.rank == if actor.owner == PLAYER { 0 } else { 7 }
                }
                AbilityCondition::WithinSourceRange(range) => {
                    mechanics::distance(source_at, at) <= range
                }
            };
            if eligible && self.use_piece_ability(source.id, ability.id, ability.limit) {
                // Uses are spent on the triggering event, including an empty choice.
                let origin = CaptureOrigin::from_piece(CaptureCause::FollowUp, source);
                self.with_capture_origin(origin, |battle| {
                    battle.resolve_ability_targets(ability, source, actor, at)
                })?;
            }
        }
        Ok(())
    }

    fn resolve_ability_targets(
        &mut self,
        ability: &'static AbilityDefinition,
        source: Piece,
        actor: Piece,
        at: Position,
    ) -> Result<(), Error> {
        let target = match ability.target {
            AbilityTargeting::Actor => actor.id,
            AbilityTargeting::RandomAlly => {
                let candidates = self.living(actor.owner);
                if candidates.is_empty() {
                    return Ok(());
                }
                candidates[self.mechanics.rng.index(candidates.len())].1.id
            }
            AbilityTargeting::Ally { player_prompt } => {
                let candidates = self.living(actor.owner);
                if actor.owner == PLAYER {
                    self.enqueue(
                        player_prompt,
                        candidates.into_iter().map(|(_, p)| p.id).collect(),
                        mechanics::ChoiceEffect::Ability { actor, source, ability },
                        false,
                    );
                    return Ok(());
                }
                let Some((_, ally)) = candidates.first() else {
                    return Ok(());
                };
                ally.id
            }
            AbilityTargeting::EnemyNonroyal {
                range,
                player_prompt,
                enemy_order,
                ..
            } => {
                let opponent = if actor.owner == PLAYER { ENEMY } else { PLAYER };
                let living = self.living(opponent);
                let mut candidates = living.into_iter().filter(|(position, piece)| {
                    self.board.contains_base(*position)
                        && self.is_ability_opponent(actor, *piece)
                        && range.is_none_or(|range| mechanics::distance(*position, at) <= range)
                });
                if actor.owner == PLAYER {
                    let targets = candidates.map(|(_, piece)| piece.id).collect();
                    self.enqueue(
                        player_prompt,
                        targets,
                        mechanics::ChoiceEffect::Ability { actor, source, ability },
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
        self.apply_ability_effects(actor.owner, ability.effects, target, false)
    }

    fn is_ability_opponent(&self, actor: Piece, target: Piece) -> bool {
        target.owner == if actor.owner == PLAYER { ENEMY } else { PLAYER }
            && target.kind != pieces::CORPSE
            && !self.is_royal_piece(target.id)
    }

    pub(super) fn resolve_queued_ability_target(
        &mut self,
        actor: Piece,
        source: Piece,
        ability: &AbilityDefinition,
        target: PieceId,
    ) -> Result<(), Error> {
        if self
            .piece_position(target)
            .is_some_and(|(at, piece)| piece.owner != actor.owner && !self.board.contains_base(at))
        {
            return Ok(());
        }
        if matches!(
            ability.target,
            AbilityTargeting::EnemyNonroyal {
                recheck_on_choice: true,
                ..
            }
        ) && !self
            .piece_position(target)
            .is_some_and(|(_, piece)| self.is_ability_opponent(actor, piece))
        {
            return Ok(());
        }
        let origin = CaptureOrigin::from_piece(CaptureCause::FollowUp, source);
        self.with_capture_origin(origin, |battle| {
            battle.apply_ability_effects(actor.owner, ability.effects, target, true)
        })
    }

    pub(super) fn apply_ability_effects(
        &mut self,
        owner: PlayerId,
        effects: &[AbilityEffect],
        target: PieceId,
        queued: bool,
    ) -> Result<(), Error> {
        let status_effect = |change| {
            if queued {
                EffectCommand::ChangeSelectedStatus { target, change }
            } else {
                EffectCommand::ChangeStatus { target, change }
            }
        };
        for &effect in effects {
            let command = match effect {
                AbilityEffect::GrantMoveRights(count) => {
                    if !queued && self.phase != Phase::Active {
                        continue;
                    }
                    EffectCommand::GrantMoveRights { target, count }
                }
                AbilityEffect::RemovePiece => EffectCommand::RemoveWithReactions { target },
                AbilityEffect::GrantStatus(id, n) => status_effect(StatusChange::Grant(id, n)),
                AbilityEffect::ReduceStatus(id, n) => status_effect(StatusChange::Reduce(id, n)),
                AbilityEffect::CurrentPlayerResource(amount) => {
                    if owner != PLAYER {
                        continue;
                    }
                    let (mana, ammo) = if self.mechanics.player_artillery {
                        (0, amount)
                    } else {
                        (amount, 0)
                    };
                    EffectCommand::GrantResources {
                        draw: 0,
                        mana,
                        ammo,
                    }
                }
                AbilityEffect::PlayerResources { draw, mana } => {
                    if owner != PLAYER {
                        continue;
                    }
                    EffectCommand::GrantResources {
                        draw,
                        mana,
                        ammo: 0,
                    }
                }
            };
            self.execute_effect_follow_up(command)?;
        }
        Ok(())
    }
}
