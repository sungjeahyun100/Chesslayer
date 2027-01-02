//! Cell effects stored and resolved by Chesslayer's battle engine.
use super::*;
use crate::content::cell_effects as catalog;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct CellEffectId(pub &'static str);

/// Provenance is captured on application so it survives the creator's defeat or side change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct CellEffectSource {
    pub owner: PlayerId,
    pub piece_id: Option<PieceId>,
}

impl From<Piece> for CellEffectSource {
    fn from(piece: Piece) -> Self {
        Self {
            owner: piece.owner,
            piece_id: Some(piece.id),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CellEffectInstance {
    pub id: CellEffectId,
    pub source: CellEffectSource,
    pub expires_at_round: u32,
    #[serde(skip)]
    sequence: u64,
}

impl Hash for CellEffectInstance {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // The sequence identifies callbacks in flight. A battle search starts
        // after resolution, when only the effects and their order matter.
        (self.id, self.source, self.expires_at_round).hash(state);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CellEffectTrigger {
    Enter,
    Exit,
    OccupantTurnEnd,
}

pub(crate) struct CellEffectDuration {
    pub rounds: u32,
    /// The enemy turn advances the round. This preserves the full duration when
    /// an effect is placed before that turn's own boundary.
    pub skip_creation_round_boundary: bool,
}

pub(crate) enum CellEffectStacking {
    /// A new application replaces the previous instance of this ID on the cell.
    Replace,
    /// Keep the current instance on a tie or if it will last longer.
    KeepLongest,
    /// Each application has its own source, activation and expiry.
    #[allow(dead_code, reason = "available to effects that stack independently")]
    Independent,
}

pub(crate) struct CellEffectDefinition {
    pub id: CellEffectId,
    pub trigger: CellEffectTrigger,
    pub apply_to_current_occupant: bool,
    pub duration: CellEffectDuration,
    pub stacking: CellEffectStacking,
    /// Optional event that consumes the instance before the effect runs. Round
    /// expiry applies to all instances.
    pub remove_on: Option<CellEffectTrigger>,
    pub condition: fn(&Battle, CellEffectInstance, Piece, Position) -> bool,
    pub effect: fn(&mut Battle, CellEffectInstance, Piece, Position) -> Result<(), Error>,
}

impl CellEffectDefinition {
    fn observes(&self, trigger: CellEffectTrigger) -> bool {
        self.trigger == trigger || self.remove_on == Some(trigger)
    }
}

impl Battle {
    /// Iterate in board order, then in order of first application on each cell.
    pub fn cell_effects(&self) -> impl Iterator<Item = (usize, &CellEffectInstance, u32)> {
        let round = self.mechanics.rounds;
        self.mechanics
            .cell_effects
            .iter()
            .flat_map(move |(&index, effects)| {
                effects
                    .iter()
                    .map(move |effect| (index, effect, effect.expires_at_round - round))
            })
    }

    pub fn cell_effects_at(
        &self,
        at: Position,
    ) -> impl Iterator<Item = (&CellEffectInstance, u32)> {
        let round = self.mechanics.rounds;
        self.board
            .index(at)
            .and_then(|index| self.mechanics.cell_effects.get(&index))
            .into_iter()
            .flatten()
            .map(move |effect| (effect, effect.expires_at_round - round))
    }

    pub(super) fn apply_cell_effect(
        &mut self,
        at: Position,
        id: CellEffectId,
        source: CellEffectSource,
    ) -> Result<(), Error> {
        if !self.board.contains_base(at) {
            return Err(Error::IllegalAction);
        }
        let index = self.board.index(at).ok_or(Error::IllegalAction)?;
        let definition = catalog::definition(id).ok_or(Error::IllegalAction)?;
        let boundary = definition.duration.skip_creation_round_boundary && self.turn == ENEMY;
        let expires_at_round = self
            .mechanics
            .rounds
            .saturating_add(definition.duration.rounds)
            .saturating_add(u32::from(boundary));
        if expires_at_round <= self.mechanics.rounds {
            return Ok(());
        }
        let instance = CellEffectInstance {
            id,
            source,
            expires_at_round,
            sequence: self.mechanics.next_cell_effect_sequence,
        };
        self.mechanics.next_cell_effect_sequence += 1;
        let effects = self.mechanics.cell_effects.entry(index).or_default();
        match effects.iter_mut().find(|effect| effect.id == id) {
            Some(current) if !matches!(definition.stacking, CellEffectStacking::Independent) => {
                if matches!(definition.stacking, CellEffectStacking::KeepLongest)
                    && current.expires_at_round >= expires_at_round
                {
                    return Ok(());
                }
                *current = instance;
            }
            _ => effects.push(instance),
        }
        // Placement is not movement. Only activate the newly installed instance.
        if definition.apply_to_current_occupant {
            if let Some(piece) = self.board.piece_at(at)? {
                if (definition.condition)(self, instance, piece, at) {
                    self.with_capture_origin(CaptureOrigin::from_cell(source), |battle| {
                        (definition.effect)(battle, instance, piece, at)
                    })?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn remove_cell_effect(
        &mut self,
        at: Position,
        id: CellEffectId,
    ) -> Result<usize, Error> {
        let index = self.board.index(at).ok_or(Error::IllegalAction)?;
        let Some(effects) = self.mechanics.cell_effects.get_mut(&index) else {
            return Ok(0);
        };
        let before = effects.len();
        effects.retain(|effect| effect.id != id);
        let removed = before - effects.len();
        if effects.is_empty() {
            self.mechanics.cell_effects.remove(&index);
        }
        Ok(removed)
    }

    pub(super) fn clear_cell_effects(&mut self) {
        self.mechanics.cell_effects.clear();
        self.mechanics.next_cell_effect_sequence = 0;
    }

    pub(in crate::battle) fn expire_cell_effects(&mut self) {
        self.mechanics.cell_effects.retain(|_, effects| {
            effects.retain(|effect| effect.expires_at_round > self.mechanics.rounds);
            !effects.is_empty()
        });
    }

    /// Freeze the interested cells and effect IDs before a compound action or
    /// turn-end batch. An effect type created during that action is not eligible.
    pub(super) fn cell_effect_positions(
        &self,
        trigger: CellEffectTrigger,
    ) -> Vec<(Position, Vec<CellEffectId>)> {
        self.mechanics
            .cell_effects
            .iter()
            .filter_map(|(&index, effects)| {
                let mut ids = Vec::new();
                for effect in effects {
                    if !ids.contains(&effect.id)
                        && catalog::definition(effect.id).is_some_and(|def| def.observes(trigger))
                    {
                        ids.push(effect.id);
                    }
                }
                let width = self.board.width();
                (!ids.is_empty()).then_some((
                    Position::new((index % width) as i32, (index / width) as i32),
                    ids,
                ))
            })
            .collect()
    }

    pub(in crate::battle) fn emit_cell_entry(&mut self, id: PieceId) -> Result<(), Error> {
        if let Some((at, piece)) = self.piece_position(id) {
            self.resolve_battle_event(BattleEvent::CellEntered { piece, at })?;
        }
        Ok(())
    }

    pub(in crate::battle) fn resolve_cell_occupant_turn_end(&mut self) -> Result<(), Error> {
        let occupants: Vec<_> = self
            .cell_effect_positions(CellEffectTrigger::OccupantTurnEnd)
            .into_iter()
            .filter_map(|(at, ids)| {
                self.board
                    .piece_at(at)
                    .ok()
                    .flatten()
                    .filter(|piece| piece.owner == self.turn)
                    .map(|piece| (BattleEvent::CellOccupantTurnEnded { piece, at }, ids))
            })
            .collect();
        for (event, ids) in occupants {
            self.resolve_cell_event_for(event, &ids)?;
        }
        Ok(())
    }

    pub(super) fn resolve_cell_event(
        &mut self,
        event: BattleEvent,
        eligible: Option<&[CellEffectId]>,
    ) -> Result<(), Error> {
        let (at, piece, trigger) = match event {
            BattleEvent::CellEntered { at, piece } => (at, piece, CellEffectTrigger::Enter),
            BattleEvent::CellExited { at, piece } => (at, piece, CellEffectTrigger::Exit),
            BattleEvent::CellOccupantTurnEnded { at, piece } => {
                (at, piece, CellEffectTrigger::OccupantTurnEnd)
            }
            _ => return Ok(()),
        };
        let index = self.board.index(at).ok_or(Error::IllegalAction)?;
        let Some(instances) = self.mechanics.cell_effects.get(&index).cloned() else {
            return Ok(());
        };
        for instance in instances {
            if eligible.is_some_and(|ids| !ids.contains(&instance.id)) {
                continue;
            }
            let definition =
                catalog::definition(instance.id).expect("applied cell effect has a definition");
            if !definition.observes(trigger) {
                continue;
            }
            let piece = if trigger == CellEffectTrigger::Enter {
                let Some(current) = self.board.piece_at(at)?.filter(|p| p.id == piece.id) else {
                    break;
                };
                current
            } else {
                piece
            };
            let activate =
                definition.trigger == trigger && (definition.condition)(self, instance, piece, at);
            // An earlier effect can consume another instance while dispatch is in progress.
            let Some(effects) = self.mechanics.cell_effects.get_mut(&index) else {
                break;
            };
            let Some(stack) = effects
                .iter()
                .position(|effect| effect.sequence == instance.sequence)
            else {
                continue;
            };
            if definition.remove_on == Some(trigger) {
                effects.remove(stack);
                if effects.is_empty() {
                    self.mechanics.cell_effects.remove(&index);
                }
            }
            if activate {
                self.with_capture_origin(CaptureOrigin::from_cell(instance.source), |battle| {
                    (definition.effect)(battle, instance, piece, at)
                })?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use catalog::{FALLOUT, PLAGUE};

    #[test]
    fn overlapping_effects_refresh_independently_and_hash_their_sources() {
        let mut battle = Battle::sandbox().unwrap();
        let at = Position::new(3, 3);
        let first = CellEffectSource {
            owner: PLAYER,
            piece_id: Some(1),
        };
        let second = CellEffectSource {
            owner: PLAYER,
            piece_id: Some(2),
        };
        let apply = |battle: &mut Battle, id, source| {
            battle
                .execute_effect(EffectCommand::ApplyCellEffect { at, id, source })
                .unwrap();
        };
        for id in [FALLOUT, PLAGUE] {
            apply(&mut battle, id, first);
        }
        let original_hash = battle.search_hash();
        apply(&mut battle, FALLOUT, second);
        assert_eq!(battle.search_hash(), original_hash);
        apply(&mut battle, PLAGUE, second);
        assert_ne!(battle.search_hash(), original_hash);
        let effects = |battle: &Battle| {
            battle
                .cell_effects_at(at)
                .map(|(effect, remaining)| (effect.id, effect.source, remaining))
                .collect::<Vec<_>>()
        };
        assert_eq!(effects(&battle), [(FALLOUT, first, 2), (PLAGUE, second, 2)]);
        assert_eq!(effects(&battle.clone()), effects(&battle));

        assert_eq!(
            battle.execute_effect(EffectCommand::RemoveCellEffect { at, id: FALLOUT }),
            Ok(EffectOutcome::Removed(1))
        );
        assert_eq!(effects(&battle), [(PLAGUE, second, 2)]);
    }
}

pub(crate) mod state;
