use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatsSave {
    pub health: i32,
    pub max_health: i32,
    pub attack: i32,
    pub move_rights: u32,
    pub free_moves: u8,
    pub disarmed: bool,
    #[serde(deserialize_with = "crate::save::required")]
    pub name: Option<String>,
    pub score_bonus: i32,
}

use super::CombatStats;

impl CombatStats {
    pub(in crate::battle) fn export_state(&self) -> StatsSave {
        StatsSave {
            health: self.health,
            max_health: self.max_health,
            attack: self.attack,
            move_rights: self.move_rights,
            free_moves: self.free_moves,
            disarmed: self.disarmed,
            name: self.name.clone(),
            score_bonus: self.score_bonus,
        }
    }

    pub(in crate::battle) fn restore_state(state: StatsSave) -> Self {
        Self {
            health: state.health,
            max_health: state.max_health,
            attack: state.attack,
            move_rights: state.move_rights,
            free_moves: state.free_moves,
            disarmed: state.disarmed,
            name: state.name,
            score_bonus: state.score_bonus,
        }
    }
}
