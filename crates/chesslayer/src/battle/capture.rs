//! Capture rules and provenance shared by movement and battle effects.
use super::*;
use crate::content::pieces::LayerId;

#[derive(Clone, Copy, Debug, Default)]
pub enum CaptureCondition {
    #[default]
    Default,
    Custom(fn(&CaptureContext<'_>) -> bool),
}

/// Read-only facts at the point of a proposed defeat, before removal.
pub struct CaptureContext<'a> {
    battle: &'a Battle,
    pub at: Position,
    pub victim: Piece,
    pub victim_layer: LayerId,
    /// Direct removal supplies zero as its effective final health.
    pub health_after: i32,
    pub became_corpse: bool,
    pub cause: CaptureCause,
    pub captor_id: Option<PieceId>,
    pub captor_owner: Option<PlayerId>,
}

impl CaptureContext<'_> {
    pub fn board(&self) -> &Board {
        &self.battle.board
    }

    pub fn stats(&self, id: PieceId) -> CombatStats {
        self.battle.stats(id)
    }

    pub fn status(&self, id: PieceId) -> PieceStatus {
        self.battle.status(id)
    }

    pub fn is_royal(&self, id: PieceId) -> bool {
        self.battle.is_royal_piece(id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureCause {
    Movement,
    Ability,
    FollowUp,
    Status,
    Environment,
    SelfDestruct,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct CaptureRecord {
    pub victim_id: PieceId,
    pub victim_kind: PieceType,
    pub victim_layer: LayerId,
    pub victim_owner: PlayerId,
    pub captor_id: Option<PieceId>,
    pub captor_owner: Option<PlayerId>,
    pub cause: CaptureCause,
}

#[derive(Clone, Copy)]
pub(crate) struct CaptureOrigin {
    pub(super) cause: CaptureCause,
    pub(super) id: Option<PieceId>,
    owner: Option<PlayerId>,
    // A promoting capture has already changed the actor's board kind by record_capture.
    kind: Option<PieceType>,
}

impl CaptureOrigin {
    pub(crate) fn unattributed(cause: CaptureCause) -> Self {
        Self {
            cause,
            id: None,
            owner: None,
            kind: None,
        }
    }

    pub(crate) fn from_piece(cause: CaptureCause, piece: Piece) -> Self {
        Self {
            cause,
            id: Some(piece.id),
            owner: Some(piece.owner),
            kind: Some(piece.kind),
        }
    }

    pub(super) fn from_cell(source: CellEffectSource) -> Self {
        Self {
            cause: CaptureCause::Environment,
            id: source.piece_id,
            owner: Some(source.owner),
            kind: None,
        }
    }

    pub(super) fn cell_source(self, owner: PlayerId) -> CellEffectSource {
        CellEffectSource { piece_id: self.id, owner: self.owner.unwrap_or(owner) }
    }
}

impl Battle {
    /// Confirmed captures in deterministic resolution order for this battle.
    pub fn capture_records(&self) -> &[CaptureRecord] {
        &self.capture_records
    }

    pub(crate) fn with_capture_origin<T>(
        &mut self,
        origin: CaptureOrigin,
        apply: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = self.capture_origin.replace(origin);
        let result = apply(self);
        self.capture_origin = previous;
        result
    }

    pub(super) fn capture_origin_or(&self, cause: CaptureCause) -> CaptureOrigin {
        self.capture_origin
            .unwrap_or_else(|| CaptureOrigin::unattributed(cause))
    }

    pub(super) fn can_resolve_capture(
        &mut self,
        at: Position,
        victim: Piece,
        health_after: i32,
        became_corpse: bool,
        origin: CaptureOrigin,
    ) -> Result<bool, Error> {
        if victim.kind == pieces::CORPSE {
            return Ok(true);
        }
        let layer = self.active_layer(victim);
        if let Some(reaction) = self
            .layer_defeat_reaction(victim)
            .filter(|_| health_after <= 0 || became_corpse)
        {
            reaction(self, victim, at)?;
            if self.board.piece_at(at)? != Some(victim) || self.active_layer(victim) != layer {
                return Ok(false);
            }
        }
        Ok(match self.active_capture_condition(victim) {
            CaptureCondition::Default => health_after <= 0 || became_corpse,
            CaptureCondition::Custom(check) => check(&CaptureContext {
                battle: self,
                at,
                victim,
                victim_layer: layer,
                health_after,
                became_corpse,
                cause: origin.cause,
                captor_id: origin.id,
                captor_owner: origin.owner,
            }),
        })
    }

    pub(super) fn movement_capture_origin(&self, captor: Piece) -> CaptureOrigin {
        CaptureOrigin::from_piece(self.capture_origin_or(CaptureCause::Movement).cause, captor)
    }

    /// Call after the board mutation succeeds, before following defeat effects.
    pub(super) fn record_capture(
        &mut self,
        victim: Piece,
        at: Position,
        origin: CaptureOrigin,
    ) -> Result<(), Error> {
        let kind = self
            .copied_piece_kind
            .filter(|(id, _)| *id == victim.id)
            .map_or(victim.kind, |(_, original)| original);
        let victim = Piece { kind, ..victim };
        if victim.kind != pieces::CORPSE {
            let layer = self.active_layer(victim);
            self.capture_records.push(CaptureRecord {
                victim_id: victim.id,
                victim_kind: victim.kind,
                victim_layer: layer,
                victim_owner: victim.owner,
                captor_id: origin.id,
                captor_owner: origin.owner,
                cause: origin.cause,
            });
            self.active_layers.remove(&victim.id);
            let state = &mut self.mechanics.relic_state;
            state.ambush_paths.remove(&victim.id);
            state.frenzy.remove(&victim.id);
            state.leap_discount.remove(&victim.id);
            if state.free_rook == Some(victim.id) {
                state.free_rook = None;
            }
            if let Some((_, captor)) = origin.id.and_then(|id| self.piece_position(id)) {
                if captor.owner != victim.owner && origin.owner == Some(captor.owner) {
                    self.resolve_battle_event(BattleEvent::PieceCaptured {
                        captor, victim: victim.id, at,
                    })?;
                    self.resolve_reinforcement_capture(
                        Piece { kind: origin.kind.unwrap_or(captor.kind), ..captor },
                        victim,
                        at,
                        origin.cause,
                    )?;
                }
            }
            self.mechanics.relic_state.banner_pawns.remove(&victim.id);
            self.resolve_battle_event(BattleEvent::PieceDefeated {
                piece: victim, at, layer, source: origin.id,
            })?;
        }
        Ok(())
    }
}

pub(crate) mod state;
