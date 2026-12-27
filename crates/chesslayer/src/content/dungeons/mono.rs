//! Mono dungeon: formerly Floor 3 (monopiece monsters).
use super::{DungeonDefinition, DungeonRewardRules, DungeonSettings, MapGenerationRules};
use crate::content::encounters::{monopiece::CAMPAIGN, EncounterDefinition};
use crate::game::EventKind;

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
