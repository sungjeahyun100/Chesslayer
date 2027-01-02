//! Synchronous reactions to resolved battle events.
use super::*;
use crate::content::pieces::{LayerId, PassivePresentation};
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
    PieceCaptured {
        captor: Piece,
        victim: PieceId,
        at: Position,
    },
    PieceDamaged {
        piece: Piece,
        at: Position,
        source: Option<PieceId>,
    },
    PieceDefeated {
        piece: Piece,
        at: Position,
        layer: LayerId,
        source: Option<PieceId>,
    },
    PieceTurnStarted {
        piece: Piece,
        at: Position,
    },
    PieceTurnEnded {
        piece: Piece,
        at: Position,
    },
    /// A piece captured a corpse. The captor and its square are recorded before
    /// the consequences of the meal, which may include switching sides.
    CorpseCaptured {
        captor: Piece,
        at: Position,
    },
    /// A piece arrived at a resolved cell-effect checkpoint.
    CellEntered {
        piece: Piece,
        at: Position,
    },
    /// A piece left at a resolved cell-effect checkpoint.
    CellExited {
        piece: Piece,
        at: Position,
    },
    /// An occupant was on the board at the start of its side's turn-end effects.
    CellOccupantTurnEnded {
        piece: Piece,
        at: Position,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{cell_effects::PLAGUE, pieces::PieceLayer};
    use std::sync::LazyLock;

    #[test]
    fn a_piece_definition_can_supply_the_full_reaction_chain() {
        const MOVER: PieceType = 249;
        const VICTIM: PieceType = 250;
        const MOVER_ID: PieceId = 1;
        const FROM: Position = Position::new(1, 6);
        const TO: Position = Position::new(1, 5);
        const SUMMONED_AT: Position = Position::new(2, 5);
        const ATTACKER_AT: Position = Position::new(1, 0);

        const fn reaction(
            id: &'static str,
            trigger: AbilityTrigger,
            effects: &'static [AbilityEffect],
        ) -> AbilityDefinition {
            AbilityDefinition {
                id: AbilityId(id),
                trigger,
                condition: AbilityCondition::Always,
                target: AbilityTargeting::Actor,
                effects,
                limit: AbilityLimit::Unlimited,
                presentation: None,
            }
        }

        static DEFINITIONS: &[PieceDefinition] = &[
            pieces::king::DEFINITION,
            pieces::pawn::DEFINITION,
            pieces::rook::DEFINITION,
            PieceDefinition {
                key: "reaction_rook",
                kind: MOVER,
                starting_stats: Some((3, 1)),
                layers: &[PieceLayer::new(1)],
                abilities: &[
                    reaction(
                        "awaken",
                        AbilityTrigger::OnTurnStart,
                        &[
                            AbilityEffect::GrantStatus(StatusId::Madness, 1),
                            AbilityEffect::Resources {
                                mana: 2,
                            },
                        ],
                    ),
                    reaction(
                        "shape",
                        AbilityTrigger::OnMove,
                        &[AbilityEffect::TransitionLayer(1)],
                    )
                    .with_presentation(
                        PassivePresentation::new(
                            "shape", "↻", "형태 전환", "행마 후 형태가 바뀝니다.", Some("이동 시"),
                        )
                        .in_compendium(),
                    ),
                    reaction(
                        "marked_capture",
                        AbilityTrigger::OnCapture,
                        &[AbilityEffect::GrantMoveRights(1), AbilityEffect::Damage(1)],
                    ),
                    reaction(
                        "repair",
                        AbilityTrigger::OnDamaged,
                        &[
                            AbilityEffect::Damage(1),
                            AbilityEffect::Heal(2),
                            AbilityEffect::Resources {
                                mana: 1,
                            },
                        ],
                    ),
                    reaction(
                        "settle",
                        AbilityTrigger::OnTurnEnd,
                        &[AbilityEffect::ReduceStatus(StatusId::Madness, 1)],
                    ),
                ],
                ..pieces::rook::DEFINITION
            },
            PieceDefinition {
                key: "reaction_victim",
                kind: VICTIM,
                abilities: &[reaction(
                    "last_gift",
                    AbilityTrigger::OnDefeat,
                    &[
                        AbilityEffect::Summon {
                            kind: PAWN,
                            offset: (1, 0),
                        },
                        AbilityEffect::ApplyCellEffect(PLAGUE),
                    ],
                )],
                ..pieces::pawn::DEFINITION
            },
        ];
        static CATALOG: LazyLock<PieceCatalog> =
            LazyLock::new(|| PieceCatalog::new(DEFINITIONS, &[]));

        let player = |id, kind, origin| PlayerPiece {
            id,
            kind,
            origin,
            position: Some(origin),
            moved: false,
            upgrades: vec![],
            persistent: if id == 2 { [("royal".into(), 1)].into() } else { Default::default() },
            random_abilities: vec![],
        };
        let enemy = |id, kind, position| EnemyPiece { id, kind, position, stats_override: None };
        let mut battle = Battle::with_rules(
            BattleStart {
                players: vec![
                    player(MOVER_ID, MOVER, FROM),
                    player(2, KING, Position::new(7, 7)),
                ],
                encounter: Encounter {
                    enemies: vec![
                        enemy(100, KING, Position::new(7, 0)),
                        enemy(101, VICTIM, TO),
                        enemy(102, ROOK, ATTACKER_AT),
                    ],
                    royal_id: 100,
                    additional_royal_ids: vec![],
                },
            },
            BattleOptions {
                actions_per_turn: 2,
                ..BattleOptions::default()
            },
            &mut crate::content::Rng::new(1),
            &CATALOG,
            crate::content::upgrades::UpgradeTree::EMPTY,
            BattleRules::default(),
        )
        .unwrap();
        assert_eq!(battle.status(MOVER_ID).madness, 1);
        assert_eq!(battle.take_resource_effects(), 2);

        let action = |battle: &Battle, from| {
            battle
                .battle_actions(from)
                .unwrap()
                .into_iter()
                .find(|action| action.destination() == TO)
                .unwrap()
        };
        battle.apply_battle_action(&action(&battle, FROM)).unwrap();
        let mover = battle.board.piece_at(TO).unwrap().unwrap();
        assert_eq!(mover.id, MOVER_ID);
        assert_eq!(battle.active_layer(mover), 1);
        let presentation = CATALOG.definition(MOVER).unwrap().presentation_view(1);
        assert_eq!(presentation.passive_abilities.len(), 1);
        assert_eq!(presentation.passive_abilities[0].id, "shape");
        assert!(presentation.passive_abilities[0].show_in_compendium);
        assert_eq!(battle.stats(MOVER_ID).move_rights, 1);
        assert_eq!(battle.stats(MOVER_ID).health, 3);
        assert_eq!(battle.take_resource_effects(), 1);
        assert!(battle
            .cell_effects_at(TO)
            .any(|(effect, _)| effect.id == PLAGUE));
        let summoned = battle.board.piece_at(SUMMONED_AT).unwrap().unwrap();
        assert_eq!((summoned.kind, summoned.owner), (PAWN, ENEMY));
        assert_eq!(battle.capture_records().last().unwrap().victim_id, 101);

        battle.end_turn().unwrap();
        assert_eq!(battle.status(MOVER_ID).madness, 0);
        battle
            .apply_battle_action(&action(&battle, ATTACKER_AT))
            .unwrap();
        assert_eq!(battle.board.piece_at(TO).unwrap(), Some(mover));
        assert_eq!(battle.stats(MOVER_ID).health, 3);
        assert_eq!(battle.take_resource_effects(), 1);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
pub struct AbilityId(pub &'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbilityTrigger {
    AfterPieceAction,
    AfterCorpseCapture,
    AfterAlliedCorpseCapture,
    OnMove,
    OnCapture,
    OnDamaged,
    OnTurnStart,
    OnTurnEnd,
    OnDefeat,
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
    /// Capture victim or damage/defeat instigator, if it can be identified.
    Other,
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
    GrantFreeMoves(u8),
    RemovePiece,
    GrantStatus(StatusId, u8),
    ReduceStatus(StatusId, u8),
    PlayerResources {
        mana: i32,
    },
    CurrentPlayerResource(i32),
    Damage(i32),
    DamageAdjacent(i32),
    DuplicateAdjacent,
    Heal(i32),
    /// Place a temporary ally relative to the target's current or last known cell.
    Summon {
        kind: PieceType,
        offset: (i32, i32),
    },
    ApplyCellEffect(CellEffectId),
    TransitionLayer(LayerId),
    Resources {
        mana: i32,
    },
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
    pub presentation: Option<PassivePresentation>,
}

#[derive(Clone, Copy)]
struct Reaction {
    source: Piece,
    source_at: Position,
    source_layer: LayerId,
    actor: Piece,
    at: Position,
    other: Option<PieceId>,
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
            presentation: None,
        }
    }

    pub const fn with_presentation(mut self, presentation: PassivePresentation) -> Self {
        self.presentation = Some(presentation);
        self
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
        let (trigger, actor, at, other) = match event {
            BattleEvent::PieceActionResolved { actor, from, at } => {
                self.resolve_piece_abilities(
                    AbilityTrigger::AfterPieceAction,
                    actor,
                    at,
                    actor,
                    at,
                )?;
                if from != at {
                    if let Some((at, current)) = self.piece_position(actor.id) {
                        if self
                            .piece_abilities(current)
                            .iter()
                            .any(|ability| ability.trigger == AbilityTrigger::OnMove)
                        {
                            self.resolve_piece_abilities(
                                AbilityTrigger::OnMove,
                                current,
                                at,
                                current,
                                at,
                            )?;
                            self.sync_players();
                            self.update_result(ResultReason::RoyalCaptured);
                        }
                    }
                }
                return Ok(());
            }
            BattleEvent::CorpseCaptured { captor, at } => {
                (AbilityTrigger::AfterCorpseCapture, captor, at, None)
            }
            BattleEvent::PieceCaptured { captor, victim, at } => {
                (AbilityTrigger::OnCapture, captor, at, Some(victim))
            }
            BattleEvent::PieceDamaged { piece, at, source } => {
                (AbilityTrigger::OnDamaged, piece, at, source)
            }
            BattleEvent::PieceDefeated {
                piece,
                at,
                layer,
                source,
            } => {
                if let Some(definition) = self.piece_definition(piece.kind) {
                    self.resolve_ability_reactions(
                        AbilityTrigger::OnDefeat,
                        definition.abilities_on_layer(layer),
                        Reaction {
                            source: piece,
                            source_at: at,
                            source_layer: layer,
                            actor: piece,
                            at,
                            other: source,
                        },
                    )?;
                }
                return Ok(());
            }
            BattleEvent::PieceTurnStarted { piece, at } => {
                (AbilityTrigger::OnTurnStart, piece, at, None)
            }
            BattleEvent::PieceTurnEnded { piece, at } => {
                (AbilityTrigger::OnTurnEnd, piece, at, None)
            }
            BattleEvent::CellEntered { .. }
            | BattleEvent::CellExited { .. }
            | BattleEvent::CellOccupantTurnEnded { .. } => {
                return self.resolve_cell_event(event, eligible_cell_effects);
            }
        };
        let source_at = if trigger == AbilityTrigger::OnCapture {
            self.piece_position(actor.id)
                .map_or(at, |(position, _)| position)
        } else {
            at
        };
        self.resolve_ability_reactions(
            trigger,
            self.piece_abilities(actor),
            Reaction {
                source: actor,
                source_at,
                source_layer: self.active_layer(actor),
                actor,
                at,
                other,
            },
        )?;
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
        self.resolve_ability_reactions(
            trigger,
            self.piece_abilities(source),
            Reaction {
                source,
                source_at,
                source_layer: self.active_layer(source),
                actor,
                at,
                other: None,
            },
        )
    }

    fn resolve_ability_reactions(
        &mut self,
        trigger: AbilityTrigger,
        abilities: &'static [AbilityDefinition],
        context: Reaction,
    ) -> Result<(), Error> {
        let Reaction {
            source,
            source_at,
            actor,
            at,
            ..
        } = context;
        for ability in abilities
            .iter()
            .filter(|ability| ability.trigger == trigger)
        {
            let eligible = match ability.condition {
                AbilityCondition::Always => true,
                AbilityCondition::AtLastRank => {
                    at.rank == if self.board.direction(actor.owner)? > 0 { 0 } else { self.board.height() as i32 - 1 }
                }
                AbilityCondition::WithinSourceRange(range) => {
                    mechanics::distance(source_at, at) <= range
                }
            };
            // A declaration cannot call itself through chained effects, even
            // if the nested event involves a newly summoned instance.
            let reaction = (source.kind, ability.id);
            if eligible
                && !self.mechanics.reacting.contains(&reaction)
                && self.use_piece_ability(source.id, ability.id, ability.limit)
            {
                // Uses are spent on the triggering event, including an empty choice.
                let origin = CaptureOrigin::from_piece(CaptureCause::FollowUp, source);
                self.mechanics.reacting.insert(reaction);
                let result = self.with_capture_origin(origin, |battle| {
                    battle.resolve_ability_targets(ability, context)
                });
                self.mechanics.reacting.remove(&reaction);
                result?;
            }
        }
        Ok(())
    }

    fn resolve_ability_targets(
        &mut self,
        ability: &'static AbilityDefinition,
        context: Reaction,
    ) -> Result<(), Error> {
        let Reaction {
            source,
            actor,
            at,
            other,
            source_layer,
            ..
        } = context;
        let target = match ability.target {
            AbilityTargeting::Actor => actor.id,
            AbilityTargeting::Other => {
                let Some(other) = other else {
                    return Ok(());
                };
                other
            }
            AbilityTargeting::RandomAlly => {
                let candidates = self.living(actor.owner);
                if candidates.is_empty() {
                    return Ok(());
                }
                candidates[self.mechanics.rng.index(candidates.len())].1.id
            }
            AbilityTargeting::Ally { .. } => {
                let candidates = self.living(actor.owner);
                if actor.owner == PLAYER {
                    self.enqueue(
                        mechanics::ChoicePrompt::Ability,
                        candidates.into_iter().map(|(_, p)| p.id).collect(),
                        mechanics::ChoiceEffect::Ability {
                            actor,
                            source,
                            source_layer,
                            ability,
                        },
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
                        mechanics::ChoicePrompt::Ability,
                        targets,
                        mechanics::ChoiceEffect::Ability {
                            actor,
                            source,
                            source_layer,
                            ability,
                        },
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
        self.apply_effect_blocks(actor.owner, ability.effects, target, Some(at), false)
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
        let reaction = (source.kind, ability.id);
        if !self.mechanics.reacting.insert(reaction) {
            return Ok(());
        }
        let result = self.with_capture_origin(origin, |battle| {
            battle.apply_ability_effects(actor.owner, ability.effects, target, true)
        });
        self.mechanics.reacting.remove(&reaction);
        result
    }

    pub(super) fn apply_ability_effects(
        &mut self,
        owner: PlayerId,
        effects: &[AbilityEffect],
        target: PieceId,
        queued: bool,
    ) -> Result<(), Error> {
        self.apply_effect_blocks(owner, effects, target, None, queued)
    }

    fn apply_effect_blocks(
        &mut self,
        owner: PlayerId,
        effects: &[AbilityEffect],
        target: PieceId,
        event_at: Option<Position>,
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
                AbilityEffect::GrantFreeMoves(count) => {
                    if !queued && self.phase != Phase::Active {
                        continue;
                    }
                    EffectCommand::GrantFreeMoves { target, count }
                }
                AbilityEffect::RemovePiece => EffectCommand::RemoveWithReactions { target },
                AbilityEffect::GrantStatus(id, n) => status_effect(StatusChange::Grant(id, n)),
                AbilityEffect::ReduceStatus(id, n) => status_effect(StatusChange::Reduce(id, n)),
                AbilityEffect::CurrentPlayerResource(amount) => {
                    if owner != PLAYER {
                        continue;
                    }
                    EffectCommand::GrantResources { mana: amount }
                }
                AbilityEffect::PlayerResources { mana } => {
                    if owner != PLAYER {
                        continue;
                    }
                    EffectCommand::GrantResources { mana }
                }
                AbilityEffect::Resources { mana } => {
                    if owner != PLAYER {
                        continue;
                    }
                    EffectCommand::GrantResources { mana }
                }
                AbilityEffect::Damage(amount) => {
                    if amount > 0 {
                        if let Some((at, _)) = self.piece_position(target) {
                            self.damage_area(&[at], amount)?;
                        }
                    }
                    continue;
                }
                AbilityEffect::DamageAdjacent(amount) => {
                    if let Some((at, piece)) = self.piece_position(target) {
                        let cells: Vec<_> = self.reaction_neighbors(at, piece.owner)?.collect();
                        self.damage_area(&cells, amount)?;
                    }
                    continue;
                }
                AbilityEffect::DuplicateAdjacent => {
                    if let Some((at, piece)) = self.piece_position(target) {
                        self.duplicate_adjacent(at, piece)?;
                    }
                    continue;
                }
                AbilityEffect::Heal(amount) => {
                    if self.piece_position(target).is_none() {
                        continue;
                    }
                    let stats = self.stats(target);
                    EffectCommand::SetHealth {
                        target,
                        health: stats
                            .health
                            .saturating_add(amount.max(0))
                            .min(stats.max_health),
                        max_health: stats.max_health,
                    }
                }
                AbilityEffect::Summon {
                    kind,
                    offset: (file, rank),
                } => {
                    let Some(at) = self.piece_position(target).map(|(at, _)| at).or(event_at)
                    else {
                        continue;
                    };
                    let at =
                        Position::new(at.file.saturating_add(file), at.rank.saturating_add(rank));
                    if self.board.contains_base(at) && self.board.piece_at(at)?.is_none() {
                        let id = self.place_temporary_piece(owner, kind, at)?;
                        self.emit_cell_entry(id)?;
                    }
                    continue;
                }
                AbilityEffect::ApplyCellEffect(id) => {
                    let Some(at) = self.piece_position(target).map(|(at, _)| at).or(event_at)
                    else {
                        continue;
                    };
                    if !self.board.contains_base(at) {
                        continue;
                    }
                    let source = self
                        .capture_origin_or(CaptureCause::FollowUp)
                        .cell_source(owner);
                    EffectCommand::ApplyCellEffect { at, id, source }
                }
                AbilityEffect::TransitionLayer(layer) => {
                    let Some((at, piece)) = self.piece_position(target) else {
                        continue;
                    };
                    if self
                        .piece_definition(piece.kind)
                        .is_some_and(|definition| definition.has_layer(layer))
                    {
                        self.transition_piece_layer(at, layer)?;
                    }
                    continue;
                }
            };
            self.execute_effect_follow_up(command)?;
        }
        Ok(())
    }

    // Use the same relative order after rotating the board and exchanging owners.
    fn reaction_neighbors(
        &self,
        from: Position,
        owner: PlayerId,
    ) -> Result<impl Iterator<Item = Position> + '_, Error> {
        let direction = i32::from(self.board.direction(owner)?);
        Ok(pieces::movement::ALL_DIRECTIONS.iter()
            .map(move |&(dx, dy)| Position::new(from.file + dx * direction, from.rank + dy * direction))
            .filter(|&at| self.board.contains_base(at)))
    }

    fn duplicate_adjacent(&mut self, from: Position, piece: Piece) -> Result<(), Error> {
        let stats = self.stats(piece.id);
        if stats.health <= 0 {
            return Ok(());
        }
        let destination = self.reaction_neighbors(from, piece.owner)?
            .find(|&at| self.board.piece_at(at).is_ok_and(|p| p.is_none()));
        if let Some(at) = destination {
            let id = self.place_temporary_piece(piece.owner, piece.kind, at)?;
            self.set_health(id, stats.health, stats.max_health);
            self.set_attack(id, stats.attack);
            self.emit_cell_entry(id)?;
        }
        Ok(())
    }

    pub(super) fn place_temporary_piece(
        &mut self,
        owner: PlayerId,
        kind: PieceType,
        at: Position,
    ) -> Result<PieceId, Error> {
        if !self.board.contains_base(at) || self.board.piece_at(at)?.is_some() {
            return Err(Error::IllegalAction);
        }
        let id = (2_000_000..)
            .find(|id| {
                self.piece_position(*id).is_none()
                    && !self.mechanics.temporary_pieces.contains(id)
                    && !self.mechanics.statuses.contains_key(id)
                    && !self.combat_stats.contains_key(id)
                    && !self.players.iter().any(|piece| piece.id == *id)
            })
            .ok_or(Error::InvalidSetup)?;
        self.place_new_piece(at, Piece { id, kind, owner })?;
        if let Some((health, attack)) = self
            .piece_definition(kind)
            .filter(|definition| definition.layers.is_empty())
            .and_then(PieceDefinition::initial_stats)
        {
            self.apply_layer_entry_stats(id, health, attack);
        }
        self.mechanics.temporary_pieces.insert(id);
        Ok(id)
    }

    pub(super) fn resolve_turn_abilities(&mut self, starts: bool) -> Result<(), Error> {
        let trigger = if starts {
            AbilityTrigger::OnTurnStart
        } else {
            AbilityTrigger::OnTurnEnd
        };
        let pieces: Vec<_> = self
            .living(self.turn)
            .into_iter()
            .filter(|(_, piece)| {
                self.piece_abilities(*piece)
                    .iter()
                    .any(|ability| ability.trigger == trigger)
            })
            .collect();
        if pieces.is_empty() {
            return Ok(());
        }
        for (_, piece) in pieces {
            if self.phase != Phase::Active {
                break;
            }
            let Some((at, current)) = self.piece_position(piece.id) else {
                continue;
            };
            if current.owner != self.turn {
                continue;
            }
            let event = if starts {
                BattleEvent::PieceTurnStarted { piece: current, at }
            } else {
                BattleEvent::PieceTurnEnded { piece: current, at }
            };
            self.resolve_battle_event(event)?;
        }
        self.sync_players();
        self.update_result(ResultReason::RoyalCaptured);
        if starts && self.player_uses_mana_movement() {
            self.settle_mana();
        }
        Ok(())
    }
}
