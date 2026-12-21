//! Mono dungeon: formerly Floor 3 (monopiece monsters).
use super::{DungeonDefinition, DungeonRewardRules, DungeonSettings, MapGenerationRules};
use crate::content::encounters::{EncounterDefinition, ENCOUNTERS};
use crate::game::EventKind;

pub const ID: &str = "mono";

const NORMALS: [EncounterDefinition; 8] = [
    ENCOUNTERS[63],
    ENCOUNTERS[64],
    ENCOUNTERS[65],
    ENCOUNTERS[66],
    ENCOUNTERS[67],
    ENCOUNTERS[68],
    ENCOUNTERS[69],
    ENCOUNTERS[70],
];

const ELITES: [EncounterDefinition; 9] = [
    ENCOUNTERS[53],
    ENCOUNTERS[54],
    ENCOUNTERS[55],
    ENCOUNTERS[56],
    ENCOUNTERS[57],
    ENCOUNTERS[58],
    ENCOUNTERS[59],
    ENCOUNTERS[60],
    ENCOUNTERS[61],
];

const BOSSES: [EncounterDefinition; 1] = [ENCOUNTERS[62]];

pub const DEFINITION: DungeonDefinition = DungeonDefinition {
    id: ID,
    name: "모노",
    description: "단독 보스형 괴수들이 도사리는 던전입니다.",
    map: MapGenerationRules::STANDARD,
    normal_encounters: &NORMALS,
    elite_encounters: &ELITES,
    boss_encounters: &BOSSES,
    events: EventKind::ALL,
    rewards: DungeonRewardRules::for_tier(3),
    settings: DungeonSettings {
        arbiter: false,
        economy_tier: 3,
    },
};
