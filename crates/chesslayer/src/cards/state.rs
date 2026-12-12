use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardSave {
    pub id: CardId,
    pub kind: CardKey,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardCombatSave {
    pub draw: Vec<CardSave>,
    pub hand: Vec<CardSave>,
    pub discard: Vec<CardSave>,
    pub exhausted: Vec<CardSave>,
    #[serde(with = "crate::save::map")]
    pub cost_overrides: Map<CardId, u32>,
    pub draw_locked: bool,
    pub turn_rule: CardTurnRule,
}

use super::{Card, CardCombat};

impl Card {
    pub(crate) fn export_state(&self) -> CardSave {
        CardSave {
            id: self.id,
            kind: CardKey(enum_key(self.kind)),
        }
    }

    pub(crate) fn restore_state(state: CardSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
        if state.id == 0 {
            return Err(ctx.field("id").invalid("card ID zero is reserved"));
        }
        Ok(Self {
            id: state.id,
            kind: ctx.field("kind").card(&state.kind)?,
        })
    }
}

impl CardCombat {
    pub(crate) fn export_state(&self) -> CardCombatSave {
        let save = |cards: &[Card]| cards.iter().map(Card::export_state).collect();
        CardCombatSave {
            draw: save(&self.draw),
            hand: save(&self.hand),
            discard: save(&self.discard),
            exhausted: save(&self.exhausted),
            cost_overrides: self.cost_overrides.clone(),
            draw_locked: self.draw_locked,
            turn_rule: self.turn_rule,
        }
    }

    pub(crate) fn restore_state(
        state: CardCombatSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let mut seen = Set::new();
        let mut pile = |name, cards: Vec<CardSave>| {
            cards
                .into_iter()
                .enumerate()
                .map(|(index, card)| {
                    let ctx = ctx.field(name).index(index);
                    if !seen.insert(card.id) {
                        return Err(ctx.field("id").duplicate(card.id));
                    }
                    Card::restore_state(card, &ctx)
                })
                .collect::<Result<Vec<_>, _>>()
        };
        let draw = pile("draw", state.draw)?;
        let hand = pile("hand", state.hand)?;
        let discard = pile("discard", state.discard)?;
        let exhausted = pile("exhausted", state.exhausted)?;
        Ok(Self {
            draw,
            hand,
            discard,
            exhausted,
            cost_overrides: state.cost_overrides,
            draw_locked: state.draw_locked,
            turn_rule: state.turn_rule,
        })
    }
}
