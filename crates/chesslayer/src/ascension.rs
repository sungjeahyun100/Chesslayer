use serde::Serialize;

pub const MAX_ASCENSION: u8 = 3;
const BATTLE_TIME_LIMIT_MS: u32 = 180_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AscensionRules {
    pub level: u8,
    pub enemy_budget_bonus_percent: u32,
    pub shop_markup_percent: u32,
    pub revive_on_floor_change: bool,
    pub battle_time_limit_ms: Option<u32>,
}

impl AscensionRules {
    pub fn for_level(level: u8) -> Self {
        Self {
            level,
            enemy_budget_bonus_percent: if level >= 2 { 15 } else { 0 },
            shop_markup_percent: if level >= 2 { 20 } else { 0 },
            revive_on_floor_change: level < 3,
            battle_time_limit_ms: (level >= 1).then_some(BATTLE_TIME_LIMIT_MS),
        }
    }
}
