//! Opening dungeon: formerly Floor 1.
use super::{DungeonDefinition, DungeonRewardRules, DungeonSettings, MapGenerationRules};
use crate::content::encounters::{
    EncounterDefinition, ENCOUNTERS, LONDON, MAHARAJA, STOCKFISH, VANGUARD_BOSS,
};
use crate::game::EventKind;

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
    name: "오프닝",
    description: "체스 왕국의 초입. 선봉대가 길을 막아섭니다.",
    map: MapGenerationRules::STANDARD,
    normal_encounters: &NORMALS,
    elite_encounters: &ELITES,
    boss_encounters: &BOSSES,
    events: EventKind::ALL,
    rewards: DungeonRewardRules::for_tier(1),
    settings: DungeonSettings {
        arbiter: false,
        economy_tier: 1,
    },
};
