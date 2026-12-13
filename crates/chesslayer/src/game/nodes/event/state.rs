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
#[serde(deny_unknown_fields)]
pub struct EventChoiceSave {
    pub id: String,
    pub disabled: bool,
    #[serde(deserialize_with = "crate::save::required")]
    pub card: Option<CardKey>,
    #[serde(deserialize_with = "crate::save::required")]
    pub card_id: Option<CardId>,
}

use super::{EventChoiceView, EventResult, EventStage, EventState, EventView, Rng};
use crate::modes::ModeDefinition;

impl EventState {
    pub(in crate::game) fn export_state(&self, mode: &ModeDefinition) -> EventStateSave {
        EventStateSave {
            active: self.active.as_ref().map(|visit| visit.export_state(mode)),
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
        let awaits_ambush = active
            .as_ref()
            .is_some_and(|visit| visit.battle.is_some() && visit.stage == EventStage::Choosing);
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
    fn export_state(&self, mode: &ModeDefinition) -> VisitSave {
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
            body: (mode
                .route
                .event
                .as_ref()
                .expect("registered event")
                .save
                .export)(self),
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
            stage,
            result,
            choices,
            ..Self::new(state.instance_id, kind)
        };
        let body = ctx.field("body");
        let rules = ctx
            .mode
            .route
            .event
            .as_ref()
            .ok_or_else(|| body.invalid("mode does not support events"))?;
        (rules.save.restore)(&mut event, state.body, &body)?;
        Ok(event)
    }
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
    #[serde(with = "crate::save::tagged::optional")]
    pub roulette: Option<RouletteOutcome>,
    pub offers: Vec<EventOfferSave>,
    pub effects: Vec<EventEffectSave>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventOfferSave {
    pub conditional: bool,
    pub effect: OfferKindSave,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum OfferKindSave {
    Battle,
    Gold(#[serde(with = "crate::save::i64_string")] i64),
    CardGain(Vec<CardKey>),
    CardBurn(Vec<CardSave>),
    RelicGain(Vec<RelicKey>),
    PieceLoss(Vec<EventPieceSave>),
    PieceUpgrade(Vec<UpgradeCandidateSave>),
    PieceStatus {
        status: StatusKey,
        pieces: Vec<EventPieceSave>,
        stacks: i32,
    },
    NextBattlePenalty {
        mana_delta: i32,
        hand_delta: i32,
    },
    HungerClear(Vec<EventPieceSave>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpgradeCandidateSave {
    pub piece: EventPieceSave,
    pub upgrades: Vec<PieceKey>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum EventEffectSave {
    BattleStarted(EncounterKey),
    Gold {
        before: u32,
        after: u32,
        #[serde(with = "crate::save::i64_string")]
        requested_delta: i64,
    },
    CardGain(CardSave),
    CardBurn(CardSave),
    RelicGain(RelicKey),
    PieceLoss {
        before: EventPieceSave,
        after: EventPieceSave,
    },
    PieceUpgrade {
        before: EventPieceSave,
        after: EventPieceSave,
    },
    PieceStatus {
        status: StatusKey,
        piece: EventPieceSave,
        before: i32,
        after: i32,
    },
    NextBattlePenalty {
        before: bool,
        after: bool,
        mana_delta: i32,
        hand_delta: i32,
    },
}

use super::{
    event_card_view, event_relic_view, EventEffect, EventOffer, EventOfferKind, EventPiece,
    EventPieceKind, EventUpgradeCandidate,
};
use crate::cards::{Card, CardDefinition};
use crate::game::PileCardView;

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

pub(crate) fn save_card(card: &PileCardView) -> CardSave {
    CardSave {
        id: card.id,
        kind: CardKey(enum_key(card.definition.kind)),
    }
}

pub(crate) fn restore_card(
    card: CardSave,
    ctx: &RestoreContext,
) -> Result<PileCardView, SaveError> {
    Ok(event_card_view(&Card::restore_state(card, ctx)?))
}

pub(crate) fn save_cards(cards: &[CardDefinition]) -> Vec<CardKey> {
    cards
        .iter()
        .map(|card| CardKey(enum_key(card.kind)))
        .collect()
}

pub(crate) fn restore_cards(
    cards: Vec<CardKey>,
    ctx: &RestoreContext,
) -> Result<Vec<CardDefinition>, SaveError> {
    restore_vec(cards, ctx, |key, ctx| Ok(ctx.card(&key)?.definition()))
}

pub(crate) fn restore_vec<T, U>(
    values: Vec<T>,
    ctx: &RestoreContext,
    restore: impl Fn(T, &RestoreContext) -> Result<U, SaveError>,
) -> Result<Vec<U>, SaveError> {
    values
        .into_iter()
        .enumerate()
        .map(|(index, value)| restore(value, &ctx.index(index)))
        .collect()
}

impl EventResult {
    pub(crate) fn export_state(&self) -> EventResultSave {
        EventResultSave {
            choice_id: self.choice_id.clone(),
            message: self.message.clone(),
            roulette: self.roulette,
            offers: self.offers.iter().map(EventOffer::export_state).collect(),
            effects: self.effects.iter().map(EventEffect::export_state).collect(),
        }
    }

    pub(crate) fn restore_state(
        state: EventResultSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        Ok(Self {
            choice_id: state.choice_id,
            message: state.message,
            roulette: state.roulette,
            offers: restore_vec(
                state.offers,
                &ctx.field("offers"),
                EventOffer::restore_state,
            )?,
            effects: restore_vec(
                state.effects,
                &ctx.field("effects"),
                EventEffect::restore_state,
            )?,
        })
    }
}

impl EventOffer {
    fn export_state(&self) -> EventOfferSave {
        use EventOfferKind as Kind;
        let effect = match &self.effect {
            Kind::Battle => OfferKindSave::Battle,
            Kind::Gold { delta } => OfferKindSave::Gold(*delta),
            Kind::CardGain { cards } => OfferKindSave::CardGain(save_cards(cards)),
            Kind::CardBurn { cards } => {
                OfferKindSave::CardBurn(cards.iter().map(save_card).collect())
            }
            Kind::RelicGain { relics } => OfferKindSave::RelicGain(
                relics
                    .iter()
                    .map(|relic| RelicKey(enum_key(relic.id)))
                    .collect(),
            ),
            Kind::PieceLoss { pieces } => {
                OfferKindSave::PieceLoss(pieces.iter().map(EventPiece::export_state).collect())
            }
            Kind::PieceUpgrade { pieces } => OfferKindSave::PieceUpgrade(
                pieces
                    .iter()
                    .map(|candidate| UpgradeCandidateSave {
                        piece: candidate.piece.export_state(),
                        upgrades: candidate
                            .upgrades
                            .iter()
                            .map(|piece| piece.key.into())
                            .collect(),
                    })
                    .collect(),
            ),
            Kind::PieceStatus {
                status,
                pieces,
                stacks,
            } => OfferKindSave::PieceStatus {
                status: StatusKey(enum_key(status)),
                pieces: pieces.iter().map(EventPiece::export_state).collect(),
                stacks: *stacks,
            },
            Kind::NextBattlePenalty {
                mana_delta,
                hand_delta,
            } => OfferKindSave::NextBattlePenalty {
                mana_delta: *mana_delta,
                hand_delta: *hand_delta,
            },
            Kind::HungerClear { pieces } => {
                OfferKindSave::HungerClear(pieces.iter().map(EventPiece::export_state).collect())
            }
        };
        EventOfferSave {
            conditional: self.conditional,
            effect,
        }
    }

    fn restore_state(state: EventOfferSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
        use EventOfferKind as Kind;
        let ctx = &ctx.field("effect");
        let effect = match state.effect {
            OfferKindSave::Battle => Kind::Battle,
            OfferKindSave::Gold(delta) => Kind::Gold { delta },
            OfferKindSave::CardGain(cards) => Kind::CardGain {
                cards: restore_cards(cards, ctx)?,
            },
            OfferKindSave::CardBurn(cards) => Kind::CardBurn {
                cards: restore_vec(cards, ctx, restore_card)?,
            },
            OfferKindSave::RelicGain(relics) => Kind::RelicGain {
                relics: restore_vec(relics, ctx, |key, ctx| {
                    Ok(event_relic_view(ctx.relic(&key)?))
                })?,
            },
            OfferKindSave::PieceLoss(pieces) => Kind::PieceLoss {
                pieces: restore_vec(pieces, ctx, EventPiece::restore_state)?,
            },
            OfferKindSave::PieceUpgrade(pieces) => Kind::PieceUpgrade {
                pieces: restore_vec(pieces, ctx, |candidate, ctx| {
                    Ok(EventUpgradeCandidate {
                        piece: EventPiece::restore_state(candidate.piece, &ctx.field("piece"))?,
                        upgrades: restore_vec(
                            candidate.upgrades,
                            &ctx.field("upgrades"),
                            |key, ctx| Ok(EventPieceKind::from(ctx.piece(&key)?)),
                        )?,
                    })
                })?,
            },
            OfferKindSave::PieceStatus {
                status,
                pieces,
                stacks,
            } => Kind::PieceStatus {
                status: ctx.field("status").status(&status)?,
                pieces: restore_vec(pieces, &ctx.field("pieces"), EventPiece::restore_state)?,
                stacks,
            },
            OfferKindSave::NextBattlePenalty {
                mana_delta,
                hand_delta,
            } => Kind::NextBattlePenalty {
                mana_delta,
                hand_delta,
            },
            OfferKindSave::HungerClear(pieces) => Kind::HungerClear {
                pieces: restore_vec(pieces, ctx, EventPiece::restore_state)?,
            },
        };
        Ok(Self {
            conditional: state.conditional,
            effect,
        })
    }
}

impl EventEffect {
    fn export_state(&self) -> EventEffectSave {
        match self {
            Self::BattleStarted { encounter_id } => {
                EventEffectSave::BattleStarted((*encounter_id).into())
            }
            Self::Gold {
                before,
                after,
                requested_delta,
            } => EventEffectSave::Gold {
                before: *before,
                after: *after,
                requested_delta: *requested_delta,
            },
            Self::CardGain { card } => EventEffectSave::CardGain(save_card(card)),
            Self::CardBurn { card } => EventEffectSave::CardBurn(save_card(card)),
            Self::RelicGain { relic } => EventEffectSave::RelicGain(RelicKey(enum_key(relic.id))),
            Self::PieceLoss { before, after } => EventEffectSave::PieceLoss {
                before: before.export_state(),
                after: after.export_state(),
            },
            Self::PieceUpgrade { before, after } => EventEffectSave::PieceUpgrade {
                before: before.export_state(),
                after: after.export_state(),
            },
            Self::PieceStatus {
                status,
                piece,
                before,
                after,
            } => EventEffectSave::PieceStatus {
                status: StatusKey(enum_key(status)),
                piece: piece.export_state(),
                before: *before,
                after: *after,
            },
            Self::NextBattlePenalty {
                before,
                after,
                mana_delta,
                hand_delta,
            } => EventEffectSave::NextBattlePenalty {
                before: *before,
                after: *after,
                mana_delta: *mana_delta,
                hand_delta: *hand_delta,
            },
        }
    }

    fn restore_state(state: EventEffectSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
        Ok(match state {
            EventEffectSave::BattleStarted(key) => Self::BattleStarted {
                encounter_id: ctx.encounter(&key)?.id,
            },
            EventEffectSave::Gold {
                before,
                after,
                requested_delta,
            } => Self::Gold {
                before,
                after,
                requested_delta,
            },
            EventEffectSave::CardGain(card) => Self::CardGain {
                card: restore_card(card, ctx)?,
            },
            EventEffectSave::CardBurn(card) => Self::CardBurn {
                card: restore_card(card, ctx)?,
            },
            EventEffectSave::RelicGain(relic) => Self::RelicGain {
                relic: event_relic_view(ctx.relic(&relic)?),
            },
            EventEffectSave::PieceLoss { before, after } => Self::PieceLoss {
                before: EventPiece::restore_state(before, &ctx.field("before"))?,
                after: EventPiece::restore_state(after, &ctx.field("after"))?,
            },
            EventEffectSave::PieceUpgrade { before, after } => Self::PieceUpgrade {
                before: EventPiece::restore_state(before, &ctx.field("before"))?,
                after: EventPiece::restore_state(after, &ctx.field("after"))?,
            },
            EventEffectSave::PieceStatus {
                status,
                piece,
                before,
                after,
            } => Self::PieceStatus {
                status: ctx.field("status").status(&status)?,
                piece: EventPiece::restore_state(piece, &ctx.field("piece"))?,
                before,
                after,
            },
            EventEffectSave::NextBattlePenalty {
                before,
                after,
                mana_delta,
                hand_delta,
            } => Self::NextBattlePenalty {
                before,
                after,
                mana_delta,
                hand_delta,
            },
        })
    }
}
