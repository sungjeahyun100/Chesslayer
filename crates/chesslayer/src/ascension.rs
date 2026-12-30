use serde::Serialize;

pub const MAX_ASCENSION: u8 = 3;
const BATTLE_TIME_LIMIT_MS: u32 = 180_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AscensionRules {
    pub level: u8,
    pub battle_time_limit_ms: Option<u32>,
}

impl AscensionRules {
    pub fn for_level(level: u8) -> Self {
        Self {
            level,
            battle_time_limit_ms: (level >= 1).then_some(BATTLE_TIME_LIMIT_MS),
        }
    }
}
