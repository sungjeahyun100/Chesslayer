use super::{IntentSlot, StandardTier};
use crate::{
    game::{enemy_turn::enemy_selection_command, Command},
    save::*,
    Battle, ENEMY,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchTicket {
    #[serde(with = "crate::save::u64_string")]
    pub session_id: u64,
    #[serde(with = "crate::save::u64_string")]
    pub revision: u64,
    #[serde(with = "crate::save::u64_string")]
    pub request_id: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattleSearchRequest {
    pub ticket: SearchTicket,
    pub battle: BattleSave,
    pub tier: Tier,
    /// None selects free search. A present list is a monopiece plan.
    #[serde(deserialize_with = "crate::save::required")]
    pub remaining_intents: Option<Vec<IntentSlotSave>>,
    pub victory_revives_roster: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattleSearchResponse {
    pub ticket: SearchTicket,
    #[serde(deserialize_with = "crate::save::required")]
    pub recommendation: Option<Command>,
}

impl BattleSearchRequest {
    pub fn from_json(json: &str) -> Result<Self, SaveError> {
        let request: Self = serde_json::from_str(json).map_err(|error| SaveError::Decode {
            path: "search".into(),
            reason: error.to_string(),
        })?;
        request.battle.header.validate()?;
        Ok(request)
    }

    /// Search an independent battle and return a command for live validation.
    pub fn recommend(self) -> Result<BattleSearchResponse, SaveError> {
        let ctx = self.battle.header.context("search.battle", false)?;
        let battle = Battle::restore_in_context(self.battle, &ctx)?;
        if battle.phase != Phase::Active
            || battle.turn != ENEMY
            || battle.pending_choice().is_some()
        {
            return Err(ctx.invalid("search requires an active enemy turn without a pending choice"));
        }
        let intents = self
            .remaining_intents
            .map(|slots| {
                slots
                    .into_iter()
                    .enumerate()
                    .map(|(index, intent)| {
                        IntentSlot::restore_state(
                            intent,
                            &ctx.field("remaining_intents").index(index),
                        )
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?;
        let recommendation = StandardTier::from(self.tier)
            .choose_for_turn(&battle, self.victory_revives_roster, intents.as_deref())
            .map_err(|err| ctx.invalid(format!("enemy recommendation: {err:?}")))?
            .map(|action| enemy_selection_command(&battle, action))
            .transpose()
            .map_err(|err| ctx.invalid(err))?;
        Ok(BattleSearchResponse {
            ticket: self.ticket,
            recommendation,
        })
    }
}

impl From<StandardTier> for Tier {
    fn from(tier: StandardTier) -> Self {
        match tier {
            StandardTier::Normal => Self::Normal,
            StandardTier::Elite => Self::Elite,
            StandardTier::Boss => Self::Boss,
        }
    }
}

impl From<Tier> for StandardTier {
    fn from(tier: Tier) -> Self {
        match tier {
            Tier::Normal => Self::Normal,
            Tier::Elite => Self::Elite,
            Tier::Boss => Self::Boss,
        }
    }
}
