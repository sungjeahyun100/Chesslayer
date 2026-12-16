use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BossSave {
    pub hp: i32,
    pub max_health: i32,
    pub ammo: u8,
    #[serde(deserialize_with = "crate::save::required")]
    pub hook: Option<PieceId>,
    pub movement_used: bool,
    pub special_used: bool,
}

use super::BossState;

impl BossState {
    pub(in crate::battle) fn export_state(&self) -> BossSave {
        BossSave {
            hp: self.hp,
            max_health: self.max_health,
            ammo: self.ammo,
            hook: self.hook,
            movement_used: self.movement_used,
            special_used: self.special_used,
        }
    }

    pub(in crate::battle) fn restore_state(state: BossSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
        if state.max_health < 1 || state.hp > state.max_health {
            return Err(ctx.field("hp").invalid("invalid boss health"));
        }
        if state.ammo > crate::content::pieces::tribal_dictator::MAGAZINE {
            return Err(ctx.field("ammo").invalid("invalid boss ammunition"));
        }
        Ok(Self {
            hp: state.hp,
            max_health: state.max_health,
            ammo: state.ammo,
            hook: state.hook,
            movement_used: state.movement_used,
            special_used: state.special_used,
        })
    }
}
