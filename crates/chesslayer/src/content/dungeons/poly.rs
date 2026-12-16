//! Poly dungeon: formerly Floor 2 (plain/arbiter formations).
use super::{DungeonDefinition, DungeonRewardRules, DungeonSettings, MapGenerationRules};
use crate::content::encounters::{EncounterDefinition, ENCOUNTERS};
use crate::game::EventKind;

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
    name: "폴리",
    description: "아비터 규칙 아래 진형 대결을 펼치는 던전입니다.",
    map: MapGenerationRules::STANDARD,
    normal_encounters: &NORMALS,
    elite_encounters: &ELITES,
    boss_encounters: &BOSSES,
    events: EventKind::ALL,
    rewards: DungeonRewardRules::for_tier(2),
    settings: DungeonSettings {
        arbiter: true,
        economy_tier: 2,
    },
};
