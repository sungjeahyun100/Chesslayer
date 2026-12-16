use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeStatesSave {
    pub reward: RewardSave,
    pub shop: ShopSave,
    #[serde(deserialize_with = "crate::save::required")]
    pub rest: Option<RestSave>,
    pub event: EventStateSave,
    #[serde(deserialize_with = "crate::save::required")]
    pub duel: Option<DuelSave>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DuelSave {
    pub expedition: Box<BattleSave>,
    pub round: u32,
    #[serde(deserialize_with = "crate::save::required")]
    pub ammo: Option<u32>,
    pub instance_id: u32,
}

use super::{event::ambush, rest::RestVisitState, EventDuel, EventState, NodeStates};
use crate::{
    game::{rewards::RewardState, shop::ShopState},
    Battle,
};
use std::sync::Arc;

impl NodeStates {
    pub(in crate::game) fn export_state(&self) -> NodeStatesSave {
        NodeStatesSave {
            reward: self.reward.export_state(),
            shop: self.shop.export_state(),
            rest: self.rest.as_ref().map(RestVisitState::export_state),
            event: self.event.export_state(),
            duel: self.duel.as_ref().map(|duel| DuelSave {
                expedition: Box::new(duel.expedition.export_state()),
                round: duel.round,
                ammo: duel.ammo,
                instance_id: duel.instance_id,
            }),
        }
    }

    pub(in crate::game) fn restore_state(
        state: NodeStatesSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let event = EventState::restore_state(state.event, &ctx.field("event"))?;
        let duel = state
            .duel
            .map(|duel| {
                if duel.round == 0 {
                    return Err(ctx.field("duel.round").invalid("invalid expedition round"));
                }
                let expedition =
                    Battle::restore_in_context(*duel.expedition, &ctx.field("duel.expedition"))?;
                if expedition.phase != Phase::Finished || expedition.is_capture_duel() {
                    return Err(ctx
                        .field("duel.expedition")
                        .invalid("invalid original expedition battle"));
                }
                let instance_id = ambush::restore(
                    duel.instance_id,
                    event.active.as_ref(),
                    &ctx.field("duel.instance_id"),
                )?;
                Ok(EventDuel {
                    expedition: Arc::new(expedition),
                    round: duel.round,
                    ammo: duel.ammo,
                    instance_id,
                })
            })
            .transpose()?;
        let rest = state
            .rest
            .map(|rest| RestVisitState::restore_state(rest, &ctx.field("rest")))
            .transpose()?;
        Ok(Self {
            reward: RewardState::restore_state(state.reward, &ctx.field("reward"))?,
            shop: ShopState::restore_state(state.shop, &ctx.field("shop"))?,
            rest,
            event,
            duel,
        })
    }
}
