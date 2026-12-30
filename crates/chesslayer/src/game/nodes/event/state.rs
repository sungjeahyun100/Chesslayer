use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventStateSave {
    #[serde(deserialize_with = "crate::save::required")]
    pub active: Option<VisitSave>,
    #[serde(deserialize_with = "crate::save::required")]
    pub last: Option<EventKey>,
    pub instance_id: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisitSave {
    pub instance_id: u32,
    pub kind: EventKey,
    pub revision: u32,
    pub stage: VisitStage,
    pub choices: Vec<EventChoiceSave>,
    pub service: EventServiceSave,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum VisitStage {
    Choosing,
    Resolved(EventResultSave),
    Completed(Option<EventResultSave>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventChoiceSave {
    pub id: String,
    pub disabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum EventServiceSave {
    Recruit {
        offers: Vec<PieceKey>,
        #[serde(deserialize_with = "crate::save::required")]
        recruited_id: Option<PieceId>,
    },
    Enhance {
        remaining: u32,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventPieceSave {
    pub id: PieceId,
    pub kind: PieceKey,
    #[serde(deserialize_with = "crate::save::required")]
    pub cell: Option<Cell>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventResultSave {
    #[serde(deserialize_with = "crate::save::required")]
    pub choice_id: Option<String>,
    pub message: String,
    pub effects: Vec<EventEffectSave>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum EventEffectSave {
    PieceLoss {
        before: EventPieceSave,
        after: EventPieceSave,
    },
}

use super::{
    event_definition, EventCategory, EventChoiceView, EventEffect, EventKind, EventPiece,
    EventResult, EventService, EventStage, EventState, EventView,
};

impl EventState {
    pub(in crate::game) fn export_state(&self) -> EventStateSave {
        EventStateSave {
            active: self.active.as_ref().map(EventView::export_state),
            last: self.last.map(|kind| EventKey(enum_key(kind))),
            instance_id: self.instance_id,
        }
    }

    pub(in crate::game) fn restore_state(
        state: EventStateSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let last = state
            .last
            .as_ref()
            .map(|key| ctx.field("last").event(key))
            .transpose()?;
        let active = state
            .active
            .map(|visit| {
                let ctx = ctx.field("active");
                if visit.instance_id == 0 || visit.instance_id != state.instance_id {
                    return Err(ctx.field("instance_id").reference(visit.instance_id));
                }
                let visit = EventView::restore_state(visit, &ctx)?;
                if Some(visit.kind) != last {
                    return Err(ctx
                        .field("kind")
                        .invalid("active visit differs from latest visit"));
                }
                Ok(visit)
            })
            .transpose()?;
        Ok(Self {
            active,
            last,
            instance_id: state.instance_id,
        })
    }
}

impl EventPiece {
    pub(crate) fn export_state(&self) -> EventPieceSave {
        EventPieceSave {
            id: self.id,
            kind: self.definition.key.into(),
            cell: self.cell.map(|cell| cell as u8),
        }
    }

    pub(crate) fn restore_state(
        state: EventPieceSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        if let Some(cell) = state.cell {
            ctx.field("cell").position(cell, 100)?;
        }
        Ok(Self {
            id: state.id,
            definition: ctx.field("kind").piece(&state.kind)?.into(),
            cell: state.cell.map(usize::from),
        })
    }
}

impl EventResult {
    pub(crate) fn export_state(&self) -> EventResultSave {
        EventResultSave {
            choice_id: self.choice_id.clone(),
            message: self.message.clone(),
            effects: self
                .effects
                .iter()
                .map(|effect| match effect {
                    EventEffect::PieceLoss { before, after } => EventEffectSave::PieceLoss {
                        before: before.export_state(),
                        after: after.export_state(),
                    },
                })
                .collect(),
        }
    }

    pub(crate) fn restore_state(
        state: EventResultSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let effects = state
            .effects
            .into_iter()
            .enumerate()
            .map(|(index, effect)| {
                let ctx = ctx.field("effects").index(index);
                Ok(match effect {
                    EventEffectSave::PieceLoss { before, after } => EventEffect::PieceLoss {
                        before: EventPiece::restore_state(before, &ctx.field("before"))?,
                        after: EventPiece::restore_state(after, &ctx.field("after"))?,
                    },
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            choice_id: state.choice_id,
            message: state.message,
            effects,
        })
    }
}

impl EventView {
    fn export_state(&self) -> VisitSave {
        let stage = match self.stage {
            EventStage::Choosing => VisitStage::Choosing,
            EventStage::Resolved => {
                VisitStage::Resolved(self.result.as_ref().expect("resolved visit").export_state())
            }
            EventStage::Completed => {
                VisitStage::Completed(self.result.as_ref().map(EventResult::export_state))
            }
        };
        let service = match &self.service {
            EventService::Recruit {
                offers,
                recruited_id,
                ..
            } => EventServiceSave::Recruit {
                offers: offers.iter().map(|offer| offer.key.into()).collect(),
                recruited_id: *recruited_id,
            },
            EventService::Enhance {
                remaining,
                stones_gained,
                ..
            } => EventServiceSave::Enhance {
                remaining: *remaining,
                stones_gained: *stones_gained,
            },
            EventService::Revive {
                remaining,
                cost,
                revived,
                ..
            } => EventServiceSave::Revive {
                remaining: *remaining,
                cost: *cost,
                revived: revived.clone(),
            },
            EventService::Shop => EventServiceSave::Shop,
            EventService::Sacrifice {
                stones_per_piece,
                sacrificed,
                count,
                stones_gained,
                ..
            } => EventServiceSave::Sacrifice {
                stones_per_piece: *stones_per_piece,
                sacrificed: sacrificed.iter().map(EventPiece::export_state).collect(),
                count: *count,
                stones_gained: *stones_gained,
            },
            EventService::Duel {
                participant,
                start_cell,
                enemy,
                won,
            } => EventServiceSave::Duel {
                participant: participant.export_state(),
                start_cell: *start_cell as u8,
                enemy: enemy.export_state(),
                won: *won,
            },
            EventService::Minefield { target } => EventServiceSave::Minefield {
                target: target.export_state(),
            },
        };
        VisitSave {
            instance_id: self.instance_id,
            kind: EventKey(enum_key(self.kind)),
            revision: self.revision,
            stage,
            choices: self
                .choices
                .iter()
                .map(|choice| EventChoiceSave {
                    id: choice.id.clone(),
                    disabled: choice.disabled,
                })
                .collect(),
            service,
        }
    }

    fn restore_state(state: VisitSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
        let kind = ctx.field("kind").event(&state.kind)?;
        let definition = event_definition(kind);
        let (stage, result) = match state.stage {
            VisitStage::Choosing => (EventStage::Choosing, None),
            VisitStage::Resolved(result) => (EventStage::Resolved, Some(result)),
            VisitStage::Completed(result) => (EventStage::Completed, result),
        };
        let result = result
            .map(|result| EventResult::restore_state(result, &ctx.field("stage")))
            .transpose()?;
        if stage == EventStage::Completed && !state.choices.is_empty() {
            return Err(ctx
                .field("choices")
                .invalid("completed visit must have no choices"));
        }
        let mut seen = Set::new();
        let choices = state
            .choices
            .into_iter()
            .enumerate()
            .map(|(index, choice)| {
                let ctx = ctx.field("choices").index(index);
                if !seen.insert(choice.id.clone()) {
                    return Err(ctx.field("id").duplicate(choice.id));
                }
                let valid = match stage {
                    EventStage::Choosing => choice.id == "leave",
                    EventStage::Resolved => choice.id == "continue",
                    EventStage::Completed => false,
                };
                if !valid {
                    return Err(ctx.reference(&choice.id));
                }
                Ok(EventChoiceView {
                    id: choice.id,
                    label: "원정 경로로 돌아가기".into(),
                    disabled: choice.disabled,
                })
            })
            .collect::<Result<_, SaveError>>()?;
        let service_ctx = ctx.field("service");
        let service = match (kind, state.service) {
            (
                EventKind::Rescue,
                EventServiceSave::Recruit {
                    offers,
                    recruited_id,
                },
            ) => EventService::Recruit {
                offers: offers
                    .iter()
                    .enumerate()
                    .map(|(index, key)| {
                        Ok(service_ctx
                            .field("offers")
                            .index(index)
                            .piece(key)?
                            .into())
                    })
                    .collect::<Result<Vec<_>, SaveError>>()?,
                recruited_id,
                placements: vec![],
            },
            (
                EventKind::Enhancement | EventKind::Blacksmith,
                EventServiceSave::Enhance {
                    remaining,
                    stones_gained,
                },
            ) => {
                if remaining > 1 {
                    return Err(service_ctx
                        .field("remaining")
                        .invalid("invalid enhance remaining count"));
                }
                EventService::Enhance {
                    remaining,
                    stones_gained,
                    targets: vec![],
                }
            }
            (
                EventKind::Prayer,
                EventServiceSave::Revive {
                    remaining,
                    cost,
                    revived,
                },
            ) => {
                if remaining > 1 || revived.len() + remaining as usize != 1 {
                    return Err(service_ctx
                        .field("remaining")
                        .invalid("invalid prayer state"));
                }
                EventService::Revive {
                    remaining,
                    cost,
                    revived,
                    targets: vec![],
                }
            }
            (EventKind::Shop, EventServiceSave::Shop) => EventService::Shop,
            (
                EventKind::Sacrifice,
                EventServiceSave::Sacrifice {
                    stones_per_piece,
                    sacrificed,
                    count,
                    stones_gained,
                },
            ) => {
                if sacrificed.len() != count as usize {
                    return Err(service_ctx
                        .field("count")
                        .invalid("invalid sacrifice count"));
                }
                EventService::Sacrifice {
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
                                &service_ctx.field("sacrificed").index(index),
                            )
                        })
                        .collect::<Result<_, _>>()?,
                }
            }
            (
                EventKind::Ambush,
                EventServiceSave::Duel {
                    participant,
                    start_cell,
                    enemy,
                    won,
                },
            ) => {
                service_ctx.field("start_cell").position(start_cell, 64)?;
                EventService::Duel {
                    participant: EventPiece::restore_state(
                        participant,
                        &service_ctx.field("participant"),
                    )?,
                    start_cell: usize::from(start_cell),
                    enemy: EventPiece::restore_state(enemy, &service_ctx.field("enemy"))?,
                    won,
                }
            }
            (EventKind::Minefield, EventServiceSave::Minefield { target }) => {
                EventService::Minefield {
                    target: EventPiece::restore_state(target, &service_ctx.field("target"))?,
                }
            }
            _ => {
                return Err(service_ctx.invalid("event service disagrees with event kind"));
            }
        };
        Ok(Self {
            instance_id: state.instance_id,
            kind,
            category: definition.category,
            stage,
            title: definition.title.into(),
            description: definition.description.into(),
            grade: match definition.category {
                EventCategory::Negative => "danger",
                _ => "common",
            },
            revision: state.revision,
            choices,
            service,
            result,
        })
    }
}
