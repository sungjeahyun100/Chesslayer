use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AvengerEventSave {
    #[serde(with = "crate::save::tagged::optional")]
    pub subtype: Option<HiddenSubtype>,
    #[serde(deserialize_with = "crate::save::required")]
    pub entry_draw: Option<EntryDrawSave>,
    #[serde(deserialize_with = "crate::save::required")]
    pub burn: Option<BurnSave>,
    #[serde(deserialize_with = "crate::save::required")]
    pub battle: Option<AmbushBattleSave>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum EntryDrawSave {
    Cards {
        candidates: Vec<CardKey>,
        selected: Vec<CardKey>,
    },
    HiddenSubtype {
        #[serde(with = "crate::save::tagged::list")]
        candidates: Vec<HiddenSubtype>,
        #[serde(with = "crate::save::tagged")]
        selected: HiddenSubtype,
    },
    CardBurn {
        candidates: Vec<CardSave>,
        #[serde(deserialize_with = "crate::save::required")]
        selected: Option<CardSave>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BurnSave {
    pub selected: Vec<CardSave>,
    pub remaining: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmbushBattleSave {
    pub encounter: EncounterKey,
    pub victory_gold: u32,
    #[serde(with = "crate::save::tagged")]
    pub card_min_rarity: Rarity,
    pub max_card_offers: u32,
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
    event_card_view, event_relic_view, Card, CardDefinition, EventBattleView, EventBurnProgress,
    EventChoiceView, EventEffect, EventEntryDraw, EventKind, EventOffer, EventOfferKind,
    EventPiece, EventPieceKind, EventResult, EventStage, EventUpgradeCandidate, EventView,
    PileCardView,
};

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

fn save_card(card: &PileCardView) -> CardSave {
    CardSave {
        id: card.id,
        kind: CardKey(enum_key(card.definition.kind)),
    }
}

fn restore_card(card: CardSave, ctx: &RestoreContext) -> Result<PileCardView, SaveError> {
    Ok(event_card_view(&Card::restore_state(card, ctx)?))
}

fn save_cards(cards: &[CardDefinition]) -> Vec<CardKey> {
    cards
        .iter()
        .map(|card| CardKey(enum_key(card.kind)))
        .collect()
}

fn restore_cards(
    cards: Vec<CardKey>,
    ctx: &RestoreContext,
) -> Result<Vec<CardDefinition>, SaveError> {
    restore_vec(cards, ctx, |key, ctx| Ok(ctx.card(&key)?.definition()))
}

fn restore_vec<T, U>(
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

impl EventEntryDraw {
    fn export_state(&self) -> EntryDrawSave {
        match self {
            Self::Cards {
                candidates,
                selected,
            } => EntryDrawSave::Cards {
                candidates: save_cards(candidates),
                selected: save_cards(selected),
            },
            Self::HiddenSubtype {
                candidates,
                selected,
            } => EntryDrawSave::HiddenSubtype {
                candidates: candidates.clone(),
                selected: *selected,
            },
            Self::CardBurn {
                candidates,
                selected,
            } => EntryDrawSave::CardBurn {
                candidates: candidates.iter().map(save_card).collect(),
                selected: selected.as_ref().map(save_card),
            },
        }
    }

    fn restore_state(state: EntryDrawSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
        Ok(match state {
            EntryDrawSave::Cards {
                candidates,
                selected,
            } => {
                if selected.iter().any(|card| !candidates.contains(card)) {
                    return Err(ctx
                        .field("selected")
                        .invalid("card was outside the draw candidates"));
                }
                Self::Cards {
                    candidates: restore_cards(candidates, &ctx.field("candidates"))?,
                    selected: restore_cards(selected, &ctx.field("selected"))?,
                }
            }
            EntryDrawSave::HiddenSubtype {
                candidates,
                selected,
            } => {
                if !candidates.contains(&selected) {
                    return Err(ctx
                        .field("selected")
                        .invalid("subtype was outside the draw candidates"));
                }
                Self::HiddenSubtype {
                    candidates,
                    selected,
                }
            }
            EntryDrawSave::CardBurn {
                candidates,
                selected,
            } => {
                if selected
                    .as_ref()
                    .is_some_and(|card| !candidates.contains(card))
                {
                    return Err(ctx
                        .field("selected")
                        .invalid("card was outside the burn candidates"));
                }
                Self::CardBurn {
                    candidates: restore_vec(candidates, &ctx.field("candidates"), restore_card)?,
                    selected: selected
                        .map(|card| restore_card(card, &ctx.field("selected")))
                        .transpose()?,
                }
            }
        })
    }
}

impl EventView {
    pub(in crate::game) fn export_avenger_state(&self) -> AvengerEventSave {
        AvengerEventSave {
            subtype: self.subtype,
            entry_draw: self.entry_draw.as_ref().map(EventEntryDraw::export_state),
            burn: self.burn.as_ref().map(|burn| BurnSave {
                selected: burn.selected.iter().map(save_card).collect(),
                remaining: burn.remaining as u32,
            }),
            battle: self.battle.as_ref().map(|battle| AmbushBattleSave {
                encounter: battle.id.into(),
                victory_gold: battle.victory_gold,
                card_min_rarity: battle.card_min_rarity,
                max_card_offers: battle.max_card_offers as u32,
            }),
        }
    }

    pub(in crate::game) fn restore_avenger_state(
        &mut self,
        state: AvengerEventSave,
        ctx: &RestoreContext,
    ) -> Result<(), SaveError> {
        use EventKind::*;
        self.subtype = state.subtype;
        if self.subtype.is_some() != (self.kind == Hidden)
            || state.burn.is_some() != (self.kind == DoubleBurn)
            || state.battle.is_some() != (self.kind == Ambush)
            || !match (self.kind, &state.entry_draw) {
                (LuckyDay, Some(EntryDrawSave::Cards { .. }))
                | (RandomBurn, Some(EntryDrawSave::CardBurn { .. })) => true,
                (Hidden, Some(EntryDrawSave::HiddenSubtype { selected, .. })) => {
                    self.subtype == Some(*selected)
                }
                (LuckyDay | RandomBurn | Hidden, _) => false,
                (_, None) => true,
                _ => false,
            }
        {
            return Err(ctx.invalid("event body disagrees with visit kind"));
        }
        self.entry_draw = state
            .entry_draw
            .map(|draw| EventEntryDraw::restore_state(draw, &ctx.field("entry_draw")))
            .transpose()?;
        self.burn = state
            .burn
            .map(|burn| {
                let ctx = ctx.field("burn");
                let mut seen = Set::new();
                if burn.selected.len() + burn.remaining as usize > 2 {
                    return Err(ctx
                        .field("remaining")
                        .invalid("invalid remaining burn count"));
                }
                for card in &burn.selected {
                    if !seen.insert(card.id) {
                        return Err(ctx.field("selected").duplicate(card.id));
                    }
                    if self.stage == EventStage::Choosing
                        && !self
                            .choices
                            .iter()
                            .any(|choice| choice.disabled && choice.card_id == Some(card.id))
                    {
                        return Err(ctx.field("selected").reference(card.id));
                    }
                }
                Ok(EventBurnProgress {
                    selected: restore_vec(burn.selected, &ctx.field("selected"), restore_card)?,
                    remaining: burn.remaining as usize,
                })
            })
            .transpose()?;
        self.battle = state
            .battle
            .map(|battle| {
                let mut view = EventBattleView::from(
                    ctx.field("battle.encounter").encounter(&battle.encounter)?,
                );
                view.victory_gold = battle.victory_gold;
                view.card_min_rarity = battle.card_min_rarity;
                view.max_card_offers = battle.max_card_offers as usize;
                Ok(view)
            })
            .transpose()?;
        let (title, description) = self.subtype.map_or_else(
            || self.kind.metadata(),
            |subtype| {
                let (title, description, _) = super::hidden_metadata(subtype);
                (title, description)
            },
        );
        self.title = title.into();
        self.description = if self.burn.as_ref().is_some_and(|burn| {
            !burn.selected.is_empty() && burn.selected.len() + burn.remaining == 2
        }) {
            "한 장을 선택했습니다. 소각할 다른 카드를 선택하세요.".into()
        } else {
            description.into()
        };
        self.grade = match self.kind {
            Ambush | UnluckyDay => "danger",
            LuckyDay | Hidden => "rare",
            _ => "common",
        };
        for (index, choice) in self.choices.iter_mut().enumerate() {
            choice.label = avenger_choice_label(self.kind, self.subtype, self.stage, choice)
                .ok_or_else(|| ctx.field("choices").index(index).reference(&choice.id))?;
        }
        Ok(())
    }
}

fn avenger_choice_label(
    kind: EventKind,
    subtype: Option<HiddenSubtype>,
    stage: EventStage,
    choice: &EventChoiceView,
) -> Option<String> {
    use EventKind::*;
    if stage == EventStage::Resolved
        && choice.id == "continue"
        && choice.card.is_none()
        && choice.card_id.is_none()
    {
        return Some(super::continue_choice().label);
    }
    if stage != EventStage::Choosing {
        return None;
    }
    let label = match (kind, choice.id.as_str()) {
        (LuckyDay, id) if id.parse::<usize>().is_ok() && choice.card_id.is_none() => {
            return Some(choice.card.as_ref()?.name.into())
        }
        (Disposal | DoubleBurn, id) if id.parse::<u32>().ok() == choice.card_id => {
            let name = choice.card.as_ref()?.name;
            return Some(if kind == Disposal {
                format!("{name} 소각")
            } else {
                format!("{name} #{} 선택", choice.card_id?)
            });
        }
        (Ambush, "fight") => "기습에 맞선다",
        (Ambush, "bypass") => "우회한다",
        (Roulette, "spin") => "룰렛을 돌린다",
        (UnluckyDay, "gold") => "현재 골드의 50%를 잃는다",
        (UnluckyDay, "threshold") => "무작위 아군 비로얄에 죽음의 문턱 (다음 전투 즉사)",
        (UnluckyDay, "penalty") => "다음 전투 초기 마나 −1, 첫 손패 −1",
        (Hidden, "accept") => super::hidden_metadata(subtype?).2,
        (Hidden, "leave") => "떠난다",
        (Supplies, "open") => "상자를 연다",
        (Restaurant, "eat") => "식사하기 · 무료",
        (Restaurant, "leave") => "떠나기",
        _ => return None,
    };
    (choice.card.is_none() && choice.card_id.is_none()).then(|| label.into())
}

impl EventResult {
    pub(in crate::game) fn export_state(&self) -> EventResultSave {
        EventResultSave {
            choice_id: self.choice_id.clone(),
            message: self.message.clone(),
            roulette: self.roulette,
            offers: self.offers.iter().map(EventOffer::export_state).collect(),
            effects: self.effects.iter().map(EventEffect::export_state).collect(),
        }
    }

    pub(in crate::game) fn restore_state(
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
