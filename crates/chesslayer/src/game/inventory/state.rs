use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventorySave {
    #[serde(with = "crate::save::map")]
    pub quantities: Map<ItemKey, u32>,
}

use super::Inventory;

impl Inventory {
    pub(in crate::game) fn export_state(&self) -> InventorySave {
        InventorySave {
            quantities: self
                .quantities
                .iter()
                .map(|(&key, &quantity)| (key.into(), quantity))
                .collect(),
        }
    }

    pub(in crate::game) fn restore_state(
        state: InventorySave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let quantities = state
            .quantities
            .into_iter()
            .map(|(key, quantity)| {
                let ctx = ctx.field("quantities").index(&key.0);
                let item = ctx.item(&key)?;
                if quantity == 0 {
                    return Err(ctx.invalid("inventory quantity must be positive"));
                }
                Ok((item.id, quantity))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { quantities })
    }
}
