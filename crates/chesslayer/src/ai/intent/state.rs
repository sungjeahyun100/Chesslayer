use super::{EnemyIntent, IntentSlot};
use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntentSlotSave {
    pub intent: IntentSave,
    #[serde(deserialize_with = "crate::save::required")]
    pub boss_movement: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum IntentSave {
    Move,
    Ability { ability: ActiveKey },
    Wait,
}

impl IntentSlot {
    pub(crate) fn export_state(&self) -> IntentSlotSave {
        IntentSlotSave {
            intent: match self.intent {
                EnemyIntent::Move => IntentSave::Move,
                EnemyIntent::Wait => IntentSave::Wait,
                EnemyIntent::Ability { ability } => IntentSave::Ability {
                    ability: ActiveKey(enum_key(ability)),
                },
            },
            boss_movement: self.boss_movement,
        }
    }

    pub(crate) fn restore_state(
        slot: IntentSlotSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let intent = match slot.intent {
            IntentSave::Move => EnemyIntent::Move,
            IntentSave::Wait => EnemyIntent::Wait,
            IntentSave::Ability { ability } => EnemyIntent::Ability {
                ability: ctx.field("intent.ability").active(&ability)?,
            },
        };
        if intent == EnemyIntent::Wait && slot.boss_movement.is_some() {
            return Err(ctx
                .field("boss_movement")
                .invalid("a wait intent cannot reserve a boss action"));
        }
        Ok(Self {
            intent,
            boss_movement: slot.boss_movement,
        })
    }
}
