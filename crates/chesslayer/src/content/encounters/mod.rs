//! Shared encounter definitions and deployment.
use super::endless::{self, Scaling};
use crate::map::NodeKind;
use crate::{content::Rng, Encounter, EnemyPiece, Position};

mod definition;
pub use definition::{EncounterDefinition, EncounterTier, Placement, RoyalSelection, StartRule};

// Compatibility for the original Avenger content API.
pub use crate::modes::avenger::content::encounters::*;

pub(crate) struct FloorEncounters {
    pub normals: &'static [usize],
    pub elites: &'static [usize],
    pub boss: usize,
}

impl EncounterDefinition {
    pub fn encounter(&self) -> Encounter {
        Encounter {
            enemies: self
                .placements
                .iter()
                .enumerate()
                .map(|(offset, p)| EnemyPiece {
                    id: 100 + offset as u32,
                    kind: p.kind,
                    position: Position::new(p.file, p.rank),
                })
                .collect(),
            royal_id: self.royal_id,
            additional_royal_ids: self.additional_royal_ids.to_vec(),
        }
    }

    pub fn deploy(
        &self,
        encounter: &mut Encounter,
        kind: NodeKind,
        occupied: &[Position],
        scaling: Option<&Scaling>,
    ) {
        if !self.has_start_rule(StartRule::AuthoredFormation) {
            deploy(encounter, kind, occupied, scaling);
        }
    }

    pub(crate) fn choose_random_royal(&self, encounter: &mut Encounter, rng: &mut Rng) {
        if self.royal_selection == RoyalSelection::UniformDeployed {
            encounter.royal_id = encounter.enemies[rng.index(encounter.enemies.len())].id;
        }
    }
}

/// Complete deployment after the royal has been selected and the player's squares are known.
pub fn deploy(
    encounter: &mut Encounter,
    kind: NodeKind,
    occupied: &[Position],
    scaling: Option<&Scaling>,
) {
    if kind == NodeKind::Combat {
        endless::defend_normal(encounter, occupied);
    }
    if let Some(scaling) = scaling {
        scaling.deploy(encounter, occupied);
    }
}
