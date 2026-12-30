use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardSave {
    #[serde(deserialize_with = "crate::save::required")]
    pub node: Option<NodeId>,
    pub offers: Vec<RewardOfferSave>,
    #[serde(with = "crate::save::u64_string")]
    pub next_id: u64,
    pub recruit_claimed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardOfferSave {
    #[serde(with = "crate::save::u64_string")]
    pub id: u64,
    pub reward: RewardValue,
    pub claimed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemStack {
    pub id: ItemKey,
    pub quantity: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum RewardValue {
    Item(ItemStack),
    Recruit(PieceKey),
    Relic(RelicKey),
}

use super::{Reward, RewardOffer, RewardState};

impl Reward {
    pub(in crate::game) fn export_state(&self) -> RewardValue {
        match self {
            Self::Item { id, quantity, .. } => RewardValue::Item(ItemStack {
                id: (*id).into(),
                quantity: *quantity,
            }),
            Self::Recruit { kind } => RewardValue::Recruit(piece_key(*kind)),
            Self::Relic(relic) => RewardValue::Relic(RelicKey(enum_key(relic))),
        }
    }

    fn restore_state(state: RewardValue, ctx: &RestoreContext) -> Result<Self, SaveError> {
        Ok(match state {
            RewardValue::Item(item) => {
                let definition = item.definition(ctx)?;
                Self::Item {
                    id: definition.id,
                    name: definition.name,
                    description: definition.description,
                    image: definition.image,
                    quantity: item.quantity,
                }
            }
            RewardValue::Recruit(key) => Self::Recruit {
                kind: ctx.piece(&key)?,
            },
            RewardValue::Relic(key) => Self::Relic(ctx.relic(&key)?),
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
            next_id: self.next_id,
            recruit_claimed: self.recruit_claimed,
        }
    }

    pub(in crate::game) fn restore_state(
        state: RewardSave,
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
                    reward: Reward::restore_state(offer.reward, &ctx.field("reward"))?,
                    claimed: offer.claimed,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if state.node.is_none() && !offers.is_empty() {
            return Err(ctx.field("node").invalid("rewards require an owning node"));
        }
        let claimed_recruits = offers
            .iter()
            .filter(|offer| offer.claimed && matches!(offer.reward, Reward::Recruit { .. }))
            .count();
        if claimed_recruits > 1 {
            return Err(ctx
                .field("offers")
                .invalid("at most one recruit offer may be claimed"));
        }
        if claimed_recruits == 1 && !state.recruit_claimed {
            return Err(ctx
                .field("recruit_claimed")
                .invalid("claimed recruit offer requires recruit_claimed"));
        }
        Ok(Self {
            node: state.node.map(|node| node as usize),
            offers,
            next_id: state.next_id,
            recruit_claimed: state.recruit_claimed,
        })
    }
}
