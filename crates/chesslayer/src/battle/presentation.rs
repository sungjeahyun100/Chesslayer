//! Transient presentation records. BattleEvent in abilities.rs dispatches synchronous rules.
use super::*;

/// Resolved presentation data. These records never participate in battle rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CombatEvent {
    SpaceExpansion {
        actor_id: PieceId,
        remaining: u8,
        return_move: Option<(Position, Position)>,
    },
    TimeStop {
        actor_id: PieceId,
        remaining: u8,
    },
    /// A primary action after its effects resolve, before automatic turn-end effects.
    ActionResolved {
        action_id: ActionId,
        effect_id: &'static str,
        actor_id: PieceId,
        from: Position,
        /// Ordered contacts (or selected squares for abilities), with the original occupant.
        /// A jump can contact a different square from the landing.
        targets: Vec<(Position, Option<PieceId>)>,
        /// The actor's actual square, or None when the action removed the actor.
        destination: Option<Position>,
        result: ActionResult,
        /// Known movement waypoints or projectile endpoints, including the origin.
        path: Vec<Position>,
        /// Resolved effect cells. A blocked or missed shot has no secondary area.
        area: Vec<Position>,
        /// Health changes observed while this effect was applied, in resolution order.
        hits: Vec<EffectHit>,
        relocations: Vec<PieceRelocation>,
        corpse_changes: Vec<CorpseChange>,
        removals: Vec<PieceRemoval>,
    },
    ConcealedImpact {
        targets: Vec<(Position, Option<PieceId>)>,
        result: ActionResult,
        hits: Vec<EffectHit>,
        removals: Vec<PieceRemoval>,
    },
    Shotgun {
        actor_id: PieceId,
        from: Position,
        toward: Position,
        rays: Vec<ShotgunRay>,
        hits: Vec<ShotgunHit>,
    },
    ChainPull {
        boss_id: PieceId,
        boss_at: Position,
        piece_id: PieceId,
        from: Position,
        to: Position,
    },
    StatusTriggered {
        piece_id: PieceId,
        at: Position,
        status: StatusId,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionId {
    Move,
    Reaction,
    #[serde(untagged)]
    Ability(ActiveAbilityId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectHit {
    pub at: Position,
    pub piece_id: PieceId,
    pub hp_before: i32,
    pub hp_after: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceRelocation {
    pub piece_id: PieceId,
    pub from: Position,
    pub to: Position,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpseChange {
    pub piece_id: PieceId,
    pub at: Position,
    pub change: CorpseChangeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CorpseChangeKind {
    Created,
    Consumed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceRemoval {
    pub piece_id: PieceId,
    pub at: Position,
}

pub(crate) fn conceals_enemy_position(piece: Piece) -> bool {
    piece.owner == ENEMY
        && pieces::definition(piece.kind).is_some_and(|definition| definition.conceals_position)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionResult {
    None,
    Hit,
    Miss,
    Ward,
    Corpse,
}

/// The portion of the presentation record that depends on resolving the effect.
pub(super) struct ActionImpact {
    pub(super) result: ActionResult,
    pub(super) area: Vec<Position>,
    pub(super) targets: Option<Vec<(Position, Option<PieceId>)>>,
    pub(super) hits: Vec<EffectHit>,
    pub(super) relocations: Vec<PieceRelocation>,
    pub(super) corpse_changes: Vec<CorpseChange>,
    pub(super) removals: Vec<PieceRemoval>,
}

impl ActionImpact {
    pub(super) fn new(result: ActionResult) -> Self {
        Self {
            result,
            area: vec![],
            targets: None,
            hits: vec![],
            relocations: vec![],
            corpse_changes: vec![],
            removals: vec![],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShotgunRay {
    pub direction: (i32, i32),
    /// Traversed cells, including the first blocker and never extending past it.
    pub cells: Vec<Position>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShotgunHit {
    pub at: Position,
    pub piece_id: PieceId,
    pub result: ShotgunResult,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ShotgunResult {
    Hit,
    Miss,
    Ward,
    Corpse,
}

/// The actual contacts and landings of a resolved move. A ward, a surviving
/// victim, or a captor's death may stop the remaining Chesssembly steps.
#[derive(Default)]
pub(super) struct MoveResolution {
    record: bool,
    targets: Vec<(Position, Option<PieceId>)>,
    landings: Vec<Position>,
    result: Option<ActionResult>,
    pub(super) last_landing: Option<Position>,
    pub(super) corpse_changes: Vec<CorpseChange>,
    hits: Vec<EffectHit>,
}

impl MoveResolution {
    pub(super) fn new(record: bool) -> Self {
        Self {
            record,
            ..Self::default()
        }
    }

    pub(super) fn contact(&mut self, at: Position, piece: Piece, result: ActionResult) {
        if self.record {
            self.targets.push((at, Some(piece.id)));
            self.result.get_or_insert(result);
        }
    }

    pub(super) fn landed(&mut self, at: Position) {
        self.last_landing = Some(at);
        if self.record {
            self.landings.push(at);
        }
    }

    pub(super) fn damage_from_concealed_actor(&mut self, actor: Piece, hit: EffectHit) {
        if self.record && conceals_enemy_position(actor) {
            self.hits.push(hit);
        }
    }

    pub(super) fn record(mut self, battle: &mut Battle, action: &DefaultAction, actor: Piece) {
        if !self.record {
            return;
        }
        if conceals_enemy_position(actor) {
            if !self.targets.is_empty() {
                let removals = self.targets.iter().filter_map(|&(at, id)| {
                    let piece_id = id?;
                    battle.piece_position(piece_id).is_none().then_some(PieceRemoval { at, piece_id })
                }).collect();
                battle.combat_events.push(CombatEvent::ConcealedImpact {
                    targets: self.targets,
                    result: self.result.unwrap_or(ActionResult::None),
                    hits: self.hits,
                    removals,
                });
            }
            return;
        }
        let from = action.first.from;
        let landed = self.landings.last().copied().unwrap_or(from);
        if self.targets.is_empty() {
            self.targets.push((landed, None));
        }
        let path = if self.landings.is_empty() {
            vec![from]
        } else if let Some(route) = &action.route {
            // DSL routes carry intermediate ray/reflection points beyond the step landings.
            let last = route.iter().rposition(|&cell| cell == landed);
            last.map(|last| route[..=last].to_vec())
                .unwrap_or_else(|| vec![from, landed])
        } else {
            std::iter::once(from).chain(self.landings).collect()
        };
        battle.combat_events.push(CombatEvent::ActionResolved {
            action_id: ActionId::Move,
            effect_id: match action.first.effect {
                crate::Effect::Move => "move",
                crate::Effect::Take => "take",
                crate::Effect::TakeMove => "take_move",
                crate::Effect::TakeJump => "take_jump",
                crate::Effect::Catch => "catch",
                crate::Effect::Shift => "shift",
            },
            actor_id: actor.id,
            from,
            targets: self.targets,
            destination: battle.piece_position(actor.id).map(|(at, _)| at),
            result: self.result.unwrap_or(ActionResult::None),
            path,
            area: vec![],
            hits: vec![],
            relocations: vec![],
            corpse_changes: self.corpse_changes,
            removals: vec![],
        });
    }
}
