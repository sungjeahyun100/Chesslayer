//! Authored plain and Arbiter formations.
use super::{DungeonDefinition, DungeonSettings};
use crate::content::encounters::{EncounterDefinition, ENCOUNTERS};

pub const ID: &str = "poly";

const NORMALS: [EncounterDefinition; 5] = [
    ENCOUNTERS[37],
    ENCOUNTERS[38],
    ENCOUNTERS[39],
    ENCOUNTERS[40],
    ENCOUNTERS[41],
];

const ELITES: [EncounterDefinition; 10] = [
    ENCOUNTERS[42],
    ENCOUNTERS[43],
    ENCOUNTERS[44],
    ENCOUNTERS[45],
    ENCOUNTERS[46],
    ENCOUNTERS[47],
    ENCOUNTERS[48],
    ENCOUNTERS[49],
    ENCOUNTERS[50],
    ENCOUNTERS[51],
];

const BOSSES: [EncounterDefinition; 1] = [ENCOUNTERS[52]];

pub const DEFINITION: DungeonDefinition = DungeonDefinition {
    id: ID,
    normal_encounters: &NORMALS,
    elite_encounters: &ELITES,
    boss_encounters: &BOSSES,
    settings: DungeonSettings {
        arbiter: true,
    },
};
