//! Shared encounter definitions and deployment.
use super::endless::{self, Scaling};
use super::Relic;
use crate::map::{ActMap, NodeKind};
use crate::{content::Rng, Encounter, EnemyPiece, Position};

mod definition;
pub use definition::{EncounterDefinition, EncounterTier, Placement, RoyalSelection, StartRule};

// Compatibility for the original Avenger content API.
pub use crate::modes::avenger::content::encounters::*;

pub(crate) const FIRST_ENCOUNTER_PIECE_ID: crate::PieceId = 100;

pub(crate) struct FloorEncounters {
    pub normals: &'static [usize],
    pub elites: &'static [usize],
    pub boss: usize,
}

/// Encounter IDs in catalog order. A separately routed finale is excluded from floor pools.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct FloorPool {
    pub normals: Vec<usize>,
    pub elites: Vec<usize>,
    pub bosses: Vec<usize>,
}

impl FloorPool {
    pub fn from_encounters(encounters: &[EncounterDefinition], floor: u8) -> Self {
        Self::for_floor(encounters.iter(), floor)
    }

    pub(crate) fn for_floor<'a>(
        encounters: impl IntoIterator<Item = &'a EncounterDefinition>,
        floor: u8,
    ) -> Self {
        Self::from_definitions(encounters.into_iter().filter(|encounter| {
            encounter.floor == floor && !encounter.has_start_rule(StartRule::FinalBoss)
        }))
    }

    pub(crate) fn from_definitions<'a>(
        encounters: impl IntoIterator<Item = &'a EncounterDefinition>,
    ) -> Self {
        let mut pool = Self::default();
        for encounter in encounters {
            match encounter.tier {
                EncounterTier::Normal => &mut pool.normals,
                EncounterTier::Elite => &mut pool.elites,
                EncounterTier::Boss => &mut pool.bosses,
            }
            .push(encounter.index);
        }
        pool
    }

    pub(crate) fn validate(&self, floor: u8) -> Result<(), String> {
        if self.normals.is_empty() || self.elites.is_empty() || self.bosses.is_empty() {
            return Err(format!("{floor}층에 일반·엘리트·보스 조우가 모두 필요합니다."));
        }
        Ok(())
    }

    pub(crate) fn generate(&self, seed: u32, floor: u8, relics: &[Relic]) -> Result<ActMap, String> {
        self.validate(floor)?;
        let mut boss_rng = Rng::new(seed ^ 0x3fac_2701 ^ u32::from(floor));
        Ok(ActMap::generate_floor(
            seed,
            floor,
            |kind, _, rng, elite_rng| match kind {
                NodeKind::Combat => Some(self.normals[rng.index(self.normals.len())]),
                NodeKind::Elite => Some(self.elites[elite_rng.index(self.elites.len())]),
                _ => None,
            },
            self.bosses[boss_rng.index(self.bosses.len())],
            relics,
        ))
    }
}

impl EncounterDefinition {
    pub fn encounter(&self) -> Encounter {
        Encounter {
            enemies: self
                .placements
                .iter()
                .enumerate()
                .map(|(offset, p)| EnemyPiece {
                    id: FIRST_ENCOUNTER_PIECE_ID + offset as u32,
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
