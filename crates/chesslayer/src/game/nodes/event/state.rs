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
    pub ambushed: bool,
    pub ambush_combat: bool,
    pub next_battle_penalty: bool,
    #[serde(deserialize_with = "crate::save::required")]
    pub ambush_rng_after_draw: Option<RngSave>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisitSave {
    pub instance_id: u32,
    pub kind: EventKey,
    pub stage: VisitStage,
    pub choices: Vec<EventChoiceSave>,
    pub body: VisitBody,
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
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum VisitBody {
    Avenger(AvengerEventSave),
    Hero(HeroEventSave),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventChoiceSave {
    pub id: String,
    pub disabled: bool,
    #[serde(deserialize_with = "crate::save::required")]
    pub card: Option<CardKey>,
    #[serde(deserialize_with = "crate::save::required")]
    pub card_id: Option<CardId>,
}

use super::{
    EventChoiceView, EventKind, EventResult, EventStage, EventState, EventView, HeroEventView, Rng,
};

impl EventState {
    pub(in crate::game) fn export_state(&self) -> EventStateSave {
        EventStateSave {
            active: self.active.as_ref().map(EventView::export_state),
            last: self.last.map(|kind| EventKey(enum_key(kind))),
            instance_id: self.instance_id,
            ambushed: self.ambushed,
            ambush_combat: self.ambush_combat,
            next_battle_penalty: self.next_battle_penalty,
            ambush_rng_after_draw: self.ambush_rng_after_draw.as_ref().map(Rng::export_state),
        }
    }

    pub(in crate::game) fn restore_state(
        state: EventStateSave,
        debugger: bool,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let last = state
            .last
            .as_ref()
            .map(|key| {
                let ctx = ctx.field("last");
                if debugger {
                    ctx.enum_definition(&key.0, "events")
                } else {
                    ctx.event(key)
                }
            })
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
        let awaits_ambush = active.as_ref().is_some_and(|visit| {
            visit.kind == EventKind::Ambush && visit.stage == EventStage::Choosing
        });
        if awaits_ambush != state.ambush_rng_after_draw.is_some()
            || awaits_ambush && !state.ambushed
        {
            return Err(ctx
                .field("ambush_rng_after_draw")
                .invalid("pending ambush and reserved RNG must coexist"));
        }
        Ok(Self {
            active,
            last,
            instance_id: state.instance_id,
            ambushed: state.ambushed,
            ambush_combat: state.ambush_combat,
            next_battle_penalty: state.next_battle_penalty,
            ambush_rng_after_draw: state.ambush_rng_after_draw.map(Rng::restore_state),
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
        VisitSave {
            instance_id: self.instance_id,
            kind: EventKey(enum_key(self.kind)),
            stage,
            choices: self
                .choices
                .iter()
                .map(|choice| EventChoiceSave {
                    id: choice.id.clone(),
                    disabled: choice.disabled,
                    card: choice
                        .card
                        .as_ref()
                        .map(|card| CardKey(enum_key(card.kind))),
                    card_id: choice.card_id,
                })
                .collect(),
            body: self.hero.as_ref().map_or_else(
                || VisitBody::Avenger(self.export_avenger_state()),
                |hero| VisitBody::Hero(hero.export_state()),
            ),
        }
    }

    fn restore_state(state: VisitSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
        let kind = ctx.field("kind").event(&state.kind)?;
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
                Ok(EventChoiceView {
                    id: choice.id,
                    label: String::new(),
                    disabled: choice.disabled,
                    card: choice
                        .card
                        .as_ref()
                        .map(|key| ctx.field("card").card(key).map(|kind| kind.definition()))
                        .transpose()?,
                    card_id: choice.card_id,
                    offers: vec![],
                })
            })
            .collect::<Result<_, SaveError>>()?;
        let mut event = Self {
            instance_id: state.instance_id,
            kind,
            stage,
            result,
            choices,
            subtype: None,
            entry_draw: None,
            burn: None,
            battle: None,
            hero: None,
            title: String::new(),
            description: String::new(),
            grade: "common",
        };
        match state.body {
            VisitBody::Avenger(avenger) if !matches!(kind, EventKind::Hero(_)) => {
                event.restore_avenger_state(avenger, &ctx.field("body"))?
            }
            VisitBody::Hero(hero) => {
                HeroEventView::restore_state(&mut event, hero, &ctx.field("body"))?
            }
            _ => {
                return Err(ctx
                    .field("body")
                    .invalid("event body belongs to a different mode"))
            }
        }
        Ok(event)
    }
}
