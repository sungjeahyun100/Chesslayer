use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomMapSave {
    pub nodes: Vec<CustomNodeSave>,
    #[serde(with = "crate::save::tagged")]
    pub boss_policy: CustomBossPolicy,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomNodeSave {
    pub id: NodeId,
    pub row: u32,
    pub lane: u32,
    #[serde(with = "crate::save::tagged")]
    pub kind: NodeKind,
    pub next: Vec<NodeId>,
    #[serde(deserialize_with = "crate::save::required")]
    pub spec: Option<NodeSpecSave>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum NodeSpecSave {
    Battle(BattleSpecSave),
    Rest,
    Shop(Vec<ShopOfferSave>),
    Event(EventKey),
    Treasure(RelicKey),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattleSpecSave {
    #[serde(deserialize_with = "crate::save::required")]
    pub encounter: Option<EncounterKey>,
    #[serde(deserialize_with = "crate::save::required")]
    pub rewards: Option<Vec<RewardValue>>,
    #[serde(deserialize_with = "crate::save::required")]
    pub rules_floor: Option<u8>,
    #[serde(deserialize_with = "crate::save::required")]
    pub arbiter: Option<bool>,
}

use super::{
    BattleSpec, CustomActMap, CustomMapNode, DebugReward, DebugShopOffer, DebugShopProduct, Game,
    NodeSpec, ShopProduct,
};
use crate::map::state::validate_graph;

impl CustomActMap {
    pub(in crate::game) fn export_state(&self, game: &Game) -> CustomMapSave {
        CustomMapSave {
            boss_policy: self.boss_policy,
            nodes: self
                .nodes
                .iter()
                .map(|node| CustomNodeSave {
                    id: node.id as u32,
                    row: node.row as u32,
                    lane: node.lane as u32,
                    kind: node.kind,
                    next: node.next.iter().map(|&id| id as u32).collect(),
                    spec: node.spec.as_ref().map(|spec| spec.export_state(game)),
                })
                .collect(),
        }
    }

    pub(in crate::game) fn restore_state(
        state: CustomMapSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let rows = state
            .nodes
            .iter()
            .map(|node| node.row)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(|| ctx.field("nodes").invalid("row exceeds map bounds"))?;
        validate_graph(
            rows,
            state
                .nodes
                .iter()
                .map(|node| (node.id, node.row, node.lane, node.next.as_slice())),
            ctx,
        )?;
        let nodes = state
            .nodes
            .into_iter()
            .enumerate()
            .map(|(index, node)| {
                let ctx = ctx.field("nodes").index(index);
                let spec = node
                    .spec
                    .map(|spec| NodeSpec::restore_state(spec, node.kind, &ctx.field("spec")))
                    .transpose()?;
                Ok(CustomMapNode {
                    id: node.id as usize,
                    row: node.row as usize,
                    lane: node.lane as usize,
                    kind: node.kind,
                    next: node.next.into_iter().map(|id| id as usize).collect(),
                    spec,
                })
            })
            .collect::<Result<_, SaveError>>()?;
        Ok(Self {
            nodes,
            boss_policy: state.boss_policy,
        })
    }
}

impl NodeSpec {
    pub(in crate::game) fn export_state(&self, game: &Game) -> NodeSpecSave {
        match self {
            Self::Battle(spec) => NodeSpecSave::Battle(BattleSpecSave {
                encounter: spec.encounter.map(|index| {
                    game.encounter_definition(index)
                        .expect("registered fixed encounter")
                        .id
                        .into()
                }),
                rewards: spec.rewards.as_ref().map(|rewards| {
                    rewards
                        .iter()
                        .map(|reward| match reward {
                            DebugReward::Card { kind } => {
                                RewardValue::Card(CardKey(enum_key(kind)))
                            }
                            DebugReward::Relic { relic } => {
                                RewardValue::Relic(RelicKey(enum_key(relic)))
                            }
                            DebugReward::Item { id, quantity } => {
                                RewardValue::DebugItem(ItemStack {
                                    id: ItemKey(id.clone()),
                                    quantity: *quantity,
                                })
                            }
                        })
                        .collect()
                }),
                rules_floor: spec.rules_floor,
                arbiter: spec.arbiter,
            }),
            Self::Rest => NodeSpecSave::Rest,
            Self::Shop { offers } => NodeSpecSave::Shop(
                offers
                    .iter()
                    .map(|offer| ShopOfferSave {
                        product: match &offer.product {
                            DebugShopProduct::Card { kind } => {
                                ProductSave::Card(CardKey(enum_key(kind)))
                            }
                            DebugShopProduct::Item { id, quantity } => {
                                ProductSave::Item(ItemStack {
                                    id: ItemKey(id.clone()),
                                    quantity: *quantity,
                                })
                            }
                            DebugShopProduct::Relic { relic } => {
                                ProductSave::Relic(RelicKey(enum_key(relic)))
                            }
                            DebugShopProduct::Upgrade { id, target } => ProductSave::Upgrade {
                                id: *id,
                                target: piece_key(*target),
                            },
                        },
                        price: offer.price,
                    })
                    .collect(),
            ),
            Self::Event { kind } => NodeSpecSave::Event(EventKey(enum_key(kind))),
            Self::Treasure { relic } => NodeSpecSave::Treasure(RelicKey(enum_key(relic))),
        }
    }

    pub(in crate::game) fn restore_state(
        state: NodeSpecSave,
        kind: NodeKind,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        Ok(match (state, kind) {
            (NodeSpecSave::Battle(spec), NodeKind::Combat | NodeKind::Elite | NodeKind::Boss) => {
                let encounter = spec
                    .encounter
                    .as_ref()
                    .map(|key| {
                        let ctx = ctx.field("encounter");
                        let definition = ctx.encounter(key)?;
                        if NodeKind::from(definition.tier) != kind {
                            return Err(
                                ctx.invalid("fixed encounter tier disagrees with node kind")
                            );
                        }
                        Ok(definition.index)
                    })
                    .transpose()?;
                if spec
                    .rules_floor
                    .is_some_and(|floor| !(1..=ctx.mode.campaign_floors()).contains(&floor))
                {
                    return Err(ctx
                        .field("rules_floor")
                        .invalid("combat rules floor is out of range"));
                }
                let rewards = spec
                    .rewards
                    .map(|rewards| {
                        rewards
                            .into_iter()
                            .enumerate()
                            .map(|(index, reward)| {
                                let ctx = ctx.field("rewards").index(index);
                                Ok(match reward {
                                    RewardValue::Card(key) => DebugReward::Card {
                                        kind: ctx.card(&key)?,
                                    },
                                    RewardValue::Relic(key) => DebugReward::Relic {
                                        relic: ctx.relic(&key)?,
                                    },
                                    RewardValue::DebugItem(stack) => {
                                        let item = stack.definition(&ctx)?;
                                        DebugReward::Item {
                                            id: item.id.into(),
                                            quantity: stack.quantity,
                                        }
                                    }
                                    RewardValue::Hero(_) => {
                                        return Err(
                                            ctx.invalid("hero reward is not a fixed debug reward")
                                        )
                                    }
                                })
                            })
                            .collect::<Result<_, _>>()
                    })
                    .transpose()?;
                Self::Battle(BattleSpec {
                    encounter,
                    rewards,
                    rules_floor: spec.rules_floor,
                    arbiter: spec.arbiter,
                })
            }
            (NodeSpecSave::Rest, NodeKind::Rest) => Self::Rest,
            (NodeSpecSave::Shop(offers), NodeKind::Shop) => Self::Shop {
                offers: offers
                    .into_iter()
                    .enumerate()
                    .map(|(index, offer)| {
                        let ctx = ctx.field("offers").index(index);
                        let offer = crate::game::ShopOffer::restore_state(offer, &ctx)?;
                        let product = match offer.product {
                            ShopProduct::Card { kind } => DebugShopProduct::Card { kind },
                            ShopProduct::Item { id, quantity } => DebugShopProduct::Item {
                                id: id.into(),
                                quantity,
                            },
                            ShopProduct::Relic { relic } => DebugShopProduct::Relic { relic },
                            ShopProduct::Upgrade { id, target } => {
                                DebugShopProduct::Upgrade { id, target }
                            }
                            ShopProduct::Piece { .. } => {
                                return Err(
                                    ctx.invalid("recruits are not a fixed debug shop product")
                                )
                            }
                        };
                        Ok(DebugShopOffer {
                            product,
                            price: offer.price,
                        })
                    })
                    .collect::<Result<_, _>>()?,
            },
            (NodeSpecSave::Event(key), NodeKind::Event) => Self::Event {
                kind: ctx.event(&key)?,
            },
            (NodeSpecSave::Treasure(key), NodeKind::Treasure) => Self::Treasure {
                relic: ctx.relic(&key)?,
            },
            _ => return Err(ctx.invalid("fixed specification disagrees with node kind")),
        })
    }
}
