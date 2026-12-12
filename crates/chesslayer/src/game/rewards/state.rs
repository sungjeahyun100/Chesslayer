use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardSave {
    #[serde(deserialize_with = "crate::save::required")]
    pub node: Option<NodeId>,
    pub offers: Vec<RewardOfferSave>,
    pub upgrades_claimed: u32,
    #[serde(with = "crate::save::u64_string")]
    pub next_id: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardOfferSave {
    #[serde(with = "crate::save::u64_string")]
    pub id: u64,
    pub reward: RewardValue,
    pub claimed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum RewardValue {
    Card(CardKey),
    Relic(RelicKey),
    Hero(HeroRewardSave),
    DebugItem(ItemStack),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum HeroRewardSave {
    GrowthItem(ItemStack),
    Recruit(PieceKey),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemStack {
    pub id: ItemKey,
    pub quantity: u32,
}

use super::{CustomReward, Reward, RewardOffer, RewardState};

impl Reward {
    pub(in crate::game) fn export_state(&self) -> RewardValue {
        match self {
            Self::Card(kind) => RewardValue::Card(CardKey(enum_key(kind))),
            Self::Relic(relic) => RewardValue::Relic(RelicKey(enum_key(relic))),
            Self::Custom(reward) if reward.kind == "item" => RewardValue::DebugItem(ItemStack {
                id: ItemKey(reward.data["item"].as_str().expect("debug item ID").into()),
                quantity: serde_json::from_value(reward.data["quantity"].clone())
                    .expect("debug item quantity"),
            }),
            Self::Custom(reward) => RewardValue::Hero(
                crate::modes::hero::rewards::export_reward(reward)
                    .expect("registered custom reward"),
            ),
        }
    }

    fn restore_state(
        state: RewardValue,
        debugger: bool,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        Ok(match state {
            RewardValue::Card(key) => Self::Card(ctx.card(&key)?),
            RewardValue::Relic(key) => Self::Relic(ctx.relic(&key)?),
            RewardValue::Hero(reward) => {
                Self::Custom(crate::modes::hero::rewards::restore_reward(reward, ctx)?)
            }
            RewardValue::DebugItem(item) if debugger => {
                let definition = item.definition(ctx)?;
                Self::Custom(CustomReward {
                    kind: "item",
                    name: definition.name,
                    description: definition.description,
                    image: Some(definition.image),
                    data: serde_json::json!({ "item": definition.id, "quantity": item.quantity }),
                })
            }
            RewardValue::DebugItem(_) => {
                return Err(ctx.invalid("debug rewards require a debugger session"))
            }
        })
    }
}

impl ItemStack {
    pub(in crate::game) fn definition(
        &self,
        ctx: &RestoreContext,
    ) -> Result<&'static crate::game::ItemDefinition, SaveError> {
        if self.quantity == 0 {
            return Err(ctx.field("quantity").invalid("item stack must be positive"));
        }
        ctx.field("id").item(&self.id)
    }
}

impl RewardState {
    pub(in crate::game) fn export_state(&self) -> RewardSave {
        RewardSave {
            node: self.node.map(|id| id as u32),
            offers: self
                .offers
                .iter()
                .map(|offer| RewardOfferSave {
                    id: offer.id,
                    reward: offer.reward.export_state(),
                    claimed: offer.claimed,
                })
                .collect(),
            upgrades_claimed: self.upgrades_claimed as u32,
            next_id: self.next_id,
        }
    }

    pub(in crate::game) fn restore_state(
        state: RewardSave,
        debugger: bool,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let mut seen = Set::new();
        let offers = state
            .offers
            .into_iter()
            .enumerate()
            .map(|(index, offer)| {
                let ctx = ctx.field("offers").index(index);
                if offer.id == 0 || offer.id > state.next_id {
                    return Err(ctx.field("id").invalid("reward ID has not been issued"));
                }
                if !seen.insert(offer.id) {
                    return Err(ctx.field("id").duplicate(offer.id));
                }
                Ok(RewardOffer {
                    id: offer.id,
                    reward: Reward::restore_state(offer.reward, debugger, &ctx.field("reward"))?,
                    claimed: offer.claimed,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if state.node.is_none() && (!offers.is_empty() || state.upgrades_claimed != 0) {
            return Err(ctx.field("node").invalid("rewards require an owning node"));
        }
        Ok(Self {
            node: state.node.map(|node| node as usize),
            offers,
            upgrades_claimed: state.upgrades_claimed as usize,
            next_id: state.next_id,
        })
    }
}
