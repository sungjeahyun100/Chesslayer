use crate::save::*;
use crate::game::nodes::event::state::{restore_card, restore_cards, restore_vec, save_card, save_cards};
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

use super::{EventBattleView, EventBurnProgress, EventChoiceView, EventEntryDraw, EventKind,
    EventStage, EventView};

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
    pub(super) fn export_avenger_state(&self) -> AvengerEventSave {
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

    pub(super) fn restore_avenger_state(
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
