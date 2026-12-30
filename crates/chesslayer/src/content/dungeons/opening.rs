//! Authored opening formations.
use super::{DungeonDefinition, DungeonSettings};
use crate::content::encounters::{
    EncounterDefinition, ENCOUNTERS, LONDON, MAHARAJA, STOCKFISH, VANGUARD_BOSS,
};

pub const ID: &str = "opening";

const NORMALS: [EncounterDefinition; 4] = [
    ENCOUNTERS[0],
    ENCOUNTERS[1],
    ENCOUNTERS[2],
    ENCOUNTERS[3],
];

const ELITES: [EncounterDefinition; 3] = [
    ENCOUNTERS[MAHARAJA],
    ENCOUNTERS[STOCKFISH],
    ENCOUNTERS[LONDON],
];

const BOSSES: [EncounterDefinition; 1] = [ENCOUNTERS[VANGUARD_BOSS]];

pub const DEFINITION: DungeonDefinition = DungeonDefinition {
    id: ID,
    normal_encounters: &NORMALS,
    elite_encounters: &ELITES,
    boss_encounters: &BOSSES,
    settings: DungeonSettings {
        arbiter: false,
    },
};
