//! Authored monopiece formations.
use super::{DungeonDefinition, DungeonSettings};
use crate::content::encounters::{monopiece::CAMPAIGN, EncounterDefinition};

pub const ID: &str = "mono";

const NORMALS: [EncounterDefinition; 8] = [
    CAMPAIGN[9], CAMPAIGN[10], CAMPAIGN[11], CAMPAIGN[12],
    CAMPAIGN[13], CAMPAIGN[14], CAMPAIGN[15], CAMPAIGN[16],
];

const ELITES: [EncounterDefinition; 8] = [
    CAMPAIGN[0], CAMPAIGN[1], CAMPAIGN[2], CAMPAIGN[3],
    CAMPAIGN[4], CAMPAIGN[5], CAMPAIGN[6], CAMPAIGN[7],
];

const BOSSES: [EncounterDefinition; 1] = [CAMPAIGN[8]];

pub const DEFINITION: DungeonDefinition = DungeonDefinition {
    id: ID,
    normal_encounters: &NORMALS,
    elite_encounters: &ELITES,
    boss_encounters: &BOSSES,
    settings: DungeonSettings {
        arbiter: false,
    },
};
