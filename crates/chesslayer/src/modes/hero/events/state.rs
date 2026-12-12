use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeroEventSave {
    pub revision: u32,
    pub service: HeroServiceSave,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum HeroServiceSave {
    Recruit {
        offers: Vec<PieceKey>,
        #[serde(deserialize_with = "crate::save::required")]
        recruited_id: Option<PieceId>,
    },
    Enhance {
        stones_gained: u32,
    },
    Revive {
        remaining: u32,
        cost: u32,
        revived: Vec<PieceId>,
    },
    Shop,
    Sacrifice {
        stones_per_piece: u32,
        sacrificed: Vec<EventPieceSave>,
        count: u32,
        stones_gained: u32,
    },
    Duel {
        participant: EventPieceSave,
        start_cell: Cell,
        enemy: EventPieceSave,
        #[serde(deserialize_with = "crate::save::required")]
        won: Option<bool>,
    },
    Minefield {
        target: EventPieceSave,
    },
}

use super::{HeroCategory, HeroEventKind, HeroEventView, HeroService, EVENTS};
use crate::game::{EventKind, EventPiece, EventStage, EventView};

impl HeroEventView {
    pub(crate) fn export_state(&self) -> HeroEventSave {
        use HeroService as Service;
        HeroEventSave {
            revision: self.revision,
            service: match &self.service {
                Service::Recruit {
                    offers,
                    recruited_id,
                    ..
                } => HeroServiceSave::Recruit {
                    offers: offers.iter().map(|offer| offer.key.into()).collect(),
                    recruited_id: *recruited_id,
                },
                Service::Enhance { stones_gained, .. } => HeroServiceSave::Enhance {
                    stones_gained: *stones_gained,
                },
                Service::Revive {
                    remaining,
                    cost,
                    revived,
                    ..
                } => HeroServiceSave::Revive {
                    remaining: *remaining,
                    cost: *cost,
                    revived: revived.clone(),
                },
                Service::Shop => HeroServiceSave::Shop,
                Service::Sacrifice {
                    stones_per_piece,
                    sacrificed,
                    count,
                    stones_gained,
                    ..
                } => HeroServiceSave::Sacrifice {
                    stones_per_piece: *stones_per_piece,
                    sacrificed: sacrificed.iter().map(EventPiece::export_state).collect(),
                    count: *count,
                    stones_gained: *stones_gained,
                },
                Service::Duel {
                    participant,
                    start_cell,
                    enemy,
                    won,
                } => HeroServiceSave::Duel {
                    participant: participant.export_state(),
                    start_cell: *start_cell as u8,
                    enemy: enemy.export_state(),
                    won: *won,
                },
                Service::Minefield { target } => HeroServiceSave::Minefield {
                    target: target.export_state(),
                },
            },
        }
    }

    pub(crate) fn restore_state(
        event: &mut EventView,
        state: HeroEventSave,
        ctx: &RestoreContext,
    ) -> Result<(), SaveError> {
        use HeroEventKind::*;
        let EventKind::Hero(kind) = event.kind else {
            return Err(ctx.invalid("hero body belongs to a different mode"));
        };
        let definition = EVENTS
            .iter()
            .find(|definition| definition.kind == kind)
            .ok_or_else(|| ctx.missing("hero.events", enum_key(kind)))?;
        let service = match (kind, state.service) {
            (
                HeroRescue,
                HeroServiceSave::Recruit {
                    offers,
                    recruited_id,
                },
            ) => HeroService::Recruit {
                offers: offers
                    .iter()
                    .enumerate()
                    .map(|(index, key)| {
                        Ok(ctx.field("service.offers").index(index).piece(key)?.into())
                    })
                    .collect::<Result<Vec<_>, SaveError>>()?,
                recruited_id,
                placements: vec![],
            },
            (HeroEnhancement | HeroBlacksmith, HeroServiceSave::Enhance { stones_gained }) => {
                HeroService::Enhance {
                    stones_gained,
                    targets: vec![],
                }
            }
            (
                HeroPrayer,
                HeroServiceSave::Revive {
                    remaining,
                    cost,
                    revived,
                },
            ) => {
                if remaining > 1 || revived.len() + remaining as usize != 1 {
                    return Err(ctx
                        .field("service.remaining")
                        .invalid("invalid prayer state"));
                }
                HeroService::Revive {
                    remaining,
                    cost,
                    revived,
                    targets: vec![],
                }
            }
            (HeroShop, HeroServiceSave::Shop) => HeroService::Shop,
            (
                HeroSacrifice,
                HeroServiceSave::Sacrifice {
                    stones_per_piece,
                    sacrificed,
                    count,
                    stones_gained,
                },
            ) => {
                if sacrificed.len() != count as usize {
                    return Err(ctx
                        .field("service.count")
                        .invalid("invalid sacrifice count"));
                }
                HeroService::Sacrifice {
                    stones_per_piece,
                    count,
                    stones_gained,
                    targets: vec![],
                    sacrificed: sacrificed
                        .into_iter()
                        .enumerate()
                        .map(|(index, piece)| {
                            EventPiece::restore_state(
                                piece,
                                &ctx.field("service.sacrificed").index(index),
                            )
                        })
                        .collect::<Result<_, _>>()?,
                }
            }
            (
                HeroAmbush,
                HeroServiceSave::Duel {
                    participant,
                    start_cell,
                    enemy,
                    won,
                },
            ) => {
                ctx.field("service.start_cell").position(start_cell, 64)?;
                HeroService::Duel {
                    participant: EventPiece::restore_state(
                        participant,
                        &ctx.field("service.participant"),
                    )?,
                    start_cell: usize::from(start_cell),
                    enemy: EventPiece::restore_state(enemy, &ctx.field("service.enemy"))?,
                    won,
                }
            }
            (HeroMinefield, HeroServiceSave::Minefield { target }) => HeroService::Minefield {
                target: EventPiece::restore_state(target, &ctx.field("service.target"))?,
            },
            _ => {
                return Err(ctx
                    .field("service")
                    .invalid("hero service disagrees with event kind"))
            }
        };
        event.title = definition.title.into();
        event.description = definition.description.into();
        event.grade = match definition.category {
            HeroCategory::Negative => "danger",
            _ => "common",
        };
        for choice in &mut event.choices {
            let valid = match event.stage {
                EventStage::Choosing => choice.id == "leave",
                EventStage::Resolved => choice.id == "continue",
                EventStage::Completed => false,
            };
            if !valid || choice.card.is_some() || choice.card_id.is_some() {
                return Err(ctx.field("choices").reference(&choice.id));
            }
            choice.label = "원정 경로로 돌아가기".into();
        }
        event.hero = Some(Self {
            category: definition.category,
            revision: state.revision,
            service,
        });
        Ok(())
    }
}
