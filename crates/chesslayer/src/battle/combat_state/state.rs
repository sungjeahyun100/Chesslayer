use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatsSave {
    pub health: i32,
    pub max_health: i32,
    pub attack: i32,
    pub move_rights: u32,
    pub disarmed: bool,
    #[serde(deserialize_with = "crate::save::required")]
    pub name: Option<String>,
    pub score_bonus: i32,
    pub score_multiplier: i32,
    pub temporary_health: i32,
    pub temporary_attack: i32,
    pub dies_next_turn: bool,
}

use super::CombatStats;

impl CombatStats {
    pub(in crate::battle) fn export_state(&self) -> StatsSave {
        StatsSave {
            health: self.health,
            max_health: self.max_health,
            attack: self.attack,
            move_rights: self.move_rights,
            disarmed: self.disarmed,
            name: self.name.clone(),
            score_bonus: self.score_bonus,
            score_multiplier: self.score_multiplier,
            temporary_health: self.temporary_health,
            temporary_attack: self.temporary_attack,
            dies_next_turn: self.dies_next_turn,
        }
    }

    pub(in crate::battle) fn restore_state(state: StatsSave) -> Self {
        Self {
            health: state.health,
            max_health: state.max_health,
            attack: state.attack,
            move_rights: state.move_rights,
            disarmed: state.disarmed,
            name: state.name,
            score_bonus: state.score_bonus,
            score_multiplier: state.score_multiplier,
            temporary_health: state.temporary_health,
            temporary_attack: state.temporary_attack,
            dies_next_turn: state.dies_next_turn,
        }
    }
}
