use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeStatesSave {
    pub reward: RewardSave,
    pub shop: ShopSave,
    // This key belongs to the existing GameSave format.
    #[serde(rename = "hero_rest")]
    pub rest: ModeRestSave,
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
    pub finish: DuelFinish,
}

use super::{EventDuel, EventState, NodeStates};
use crate::{
    game::{rewards::RewardState, shop::ShopState},
    modes::ModeDefinition,
    Battle,
};
use std::sync::Arc;

impl NodeStates {
    pub(in crate::game) fn export_state(&self, mode: &ModeDefinition) -> NodeStatesSave {
        NodeStatesSave {
            reward: self.reward.export_state(mode),
            shop: self.shop.export_state(),
            rest: mode.nodes.rest.export_rest_state(self.rest.as_deref()),
            event: self.event.export_state(mode),
            duel: self.duel.as_ref().map(|duel| {
                let rules = mode.event_duel_rules().expect("registered event duel");
                DuelSave {
                    expedition: Box::new(duel.expedition.export_state()),
                    round: duel.round,
                    ammo: duel.ammo,
                    finish: (rules.export)(duel.instance_id),
                }
            }),
        }
    }

    pub(in crate::game) fn restore_state(
        state: NodeStatesSave,
        debugger: bool,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let event = EventState::restore_state(state.event, debugger, &ctx.field("event"))?;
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
                let finish = ctx.field("duel.finish");
                let rules = ctx
                    .mode
                    .event_duel_rules()
                    .ok_or_else(|| finish.invalid("mode does not support event duels"))?;
                let instance_id = (rules.restore)(duel.finish, event.active.as_ref(), &finish)?;
                Ok(EventDuel {
                    expedition: Arc::new(expedition),
                    round: duel.round,
                    ammo: duel.ammo,
                    instance_id,
                })
            })
            .transpose()?;
        Ok(Self {
            reward: RewardState::restore_state(state.reward, debugger, &ctx.field("reward"))?,
            shop: ShopState::restore_state(state.shop, &ctx.field("shop"))?,
            rest: ctx
                .mode
                .nodes
                .rest
                .restore_rest_state(state.rest, &ctx.field("hero_rest"))?,
            event,
            duel,
        })
    }
}
