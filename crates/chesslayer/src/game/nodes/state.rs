use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeStatesSave {
    pub reward: RewardSave,
    pub shop: ShopSave,
    pub hero_rest: HeroRestSave,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum DuelFinish {
    HeroAmbush { instance_id: u32 },
}

use super::{EventDuel, EventState, NodeStates};
use crate::{
    game::{rewards::RewardState, shop::ShopState},
    modes::hero::HeroRestState,
    Battle,
};
use std::sync::Arc;

impl NodeStates {
    pub(in crate::game) fn export_state(&self) -> NodeStatesSave {
        NodeStatesSave {
            reward: self.reward.export_state(),
            shop: self.shop.export_state(),
            hero_rest: self.hero_rest.export_state(),
            event: self.event.export_state(),
            duel: self.duel.as_ref().map(|duel| DuelSave {
                expedition: Box::new(duel.expedition.export_state()),
                round: duel.round,
                ammo: duel.ammo,
                finish: duel.finish.clone(),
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
                let DuelFinish::HeroAmbush { instance_id } = duel.finish;
                if !event.active.as_ref().is_some_and(|visit| {
                    visit.instance_id == instance_id
                        && visit.stage == crate::game::EventStage::Choosing
                        && matches!(
                            visit.hero.as_ref().map(|hero| &hero.service),
                            Some(crate::game::HeroService::Duel { won: None, .. })
                        )
                }) {
                    return Err(ctx.field("duel.finish").reference(instance_id));
                }
                Ok(EventDuel {
                    expedition: Arc::new(expedition),
                    round: duel.round,
                    ammo: duel.ammo,
                    finish: duel.finish,
                })
            })
            .transpose()?;
        Ok(Self {
            reward: RewardState::restore_state(state.reward, debugger, &ctx.field("reward"))?,
            shop: ShopState::restore_state(state.shop, &ctx.field("shop"))?,
            hero_rest: HeroRestState::restore_state(state.hero_rest, &ctx.field("hero_rest"))?,
            event,
            duel,
        })
    }
}

impl DuelFinish {
    pub(in crate::game) fn apply(
        self,
        game: &mut crate::game::Game,
        victory: bool,
    ) -> Result<(), String> {
        match self {
            Self::HeroAmbush { instance_id } => {
                if game
                    .event_state()
                    .active
                    .as_ref()
                    .map(|event| event.instance_id)
                    != Some(instance_id)
                {
                    return Err("앰부쉬 전투 정보가 없습니다.".into());
                }
                crate::modes::hero::events::finish_ambush(game, victory)
            }
        }
    }
}
