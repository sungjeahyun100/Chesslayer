//! Cell-effect rules supplied by Chesslayer content.
use crate::battle::{
    piece_name, Battle, CellEffectDefinition, CellEffectDuration, CellEffectId, CellEffectStacking,
    CellEffectTrigger, EffectCommand, StatusChange, StatusId,
};
use crate::Position;

pub(crate) const FALLOUT: CellEffectId = FALLOUT_DEFINITION.id;
pub(crate) const PLAGUE: CellEffectId = PLAGUE_DEFINITION.id;

const FALLOUT_DEFINITION: CellEffectDefinition = CellEffectDefinition {
    id: CellEffectId("fallout"),
    trigger: CellEffectTrigger::OccupantTurnEnd,
    apply_to_current_occupant: false,
    duration: CellEffectDuration {
        rounds: 2,
        skip_creation_round_boundary: true,
    },
    stacking: CellEffectStacking::KeepLongest,
    remove_on: None,
    condition: |_, _, piece, _| piece.kind != super::pieces::CORPSE,
    effect: |battle, _, piece, at| {
        battle.execute_effect_follow_up(EffectCommand::RemoveOccupantWithReactions {
            at,
            leave_ingredient_corpse: false,
        })?;
        battle
            .events
            .push(format!("방사성 낙진: {} 제거.", piece_name(piece.kind)));
        Ok(())
    },
};

const PLAGUE_DEFINITION: CellEffectDefinition = CellEffectDefinition {
    id: CellEffectId("plague"),
    trigger: CellEffectTrigger::Enter,
    apply_to_current_occupant: true,
    duration: CellEffectDuration {
        rounds: 2,
        skip_creation_round_boundary: true,
    },
    stacking: CellEffectStacking::Replace,
    remove_on: None,
    condition: |_, _, piece, _| piece.kind != super::pieces::CORPSE,
    effect: |battle, _, piece, _| {
        for change in [
            StatusChange::Grant(StatusId::Ingredient, 1),
            StatusChange::Grant(StatusId::Pest, 3),
        ] {
            battle.execute_effect_follow_up(EffectCommand::ChangeStatus {
                target: piece.id,
                change,
            })?;
        }
        if !battle.fog_of_war().hides_piece(piece.id) {
            battle.events.push(format!(
                "역병: {}에 식재료와 페스트 3.",
                piece_name(piece.kind)
            ));
        }
        Ok(())
    },
};

pub(crate) fn definition(id: CellEffectId) -> Option<&'static CellEffectDefinition> {
    definition_for_key(id.0)
}

pub(crate) fn definition_for_key(key: &str) -> Option<&'static CellEffectDefinition> {
    [&FALLOUT_DEFINITION, &PLAGUE_DEFINITION]
        .into_iter()
        .find(|def| def.id.0 == key)
}

impl Battle {
    /// Compatibility projection for the fallout board overlay.
    pub fn fallout_cells(&self) -> Vec<(Position, u32)> {
        self.cell_effect_durations(FALLOUT).collect()
    }

    pub fn fallout_remaining(&self, at: Position) -> u32 {
        self.cell_effects_at(at)
            .find_map(|(effect, remaining)| (effect.id == FALLOUT).then_some(remaining))
            .unwrap_or(0)
    }

    /// Compatibility projection for the plague board overlay.
    pub fn plague_cells(&self) -> Vec<(Position, u32)> {
        self.cell_effect_durations(PLAGUE).collect()
    }

    fn cell_effect_durations(&self, id: CellEffectId) -> impl Iterator<Item = (Position, u32)> + '_ {
        let width = self.board.width();
        self.cell_effects()
            .filter(move |(_, effect, _)| effect.id == id)
            .map(move |(index, _, remaining)| {
                (
                    Position::new((index % width) as i32, (index / width) as i32),
                    remaining,
                )
            })
    }
}
