use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeroRestSave {
    pub recruit_offers: Vec<PieceKey>,
    pub recruit_done: bool,
    pub recruit_skipped: bool,
    #[serde(deserialize_with = "crate::save::required")]
    pub recruited_kind: Option<PieceKey>,
}

use super::HeroRestState;

impl HeroRestState {
    pub(crate) fn export_state(&self) -> HeroRestSave {
        HeroRestSave {
            recruit_offers: self.recruit_offers.iter().copied().map(piece_key).collect(),
            recruit_done: self.recruit_done,
            recruit_skipped: self.recruit_skipped,
            recruited_kind: self.recruited_kind.map(piece_key),
        }
    }

    pub(crate) fn restore_state(
        state: HeroRestSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let recruit_offers = state
            .recruit_offers
            .iter()
            .enumerate()
            .map(|(index, key)| ctx.field("recruit_offers").index(index).piece(key))
            .collect::<Result<Vec<_>, _>>()?;
        let recruited_kind = state
            .recruited_kind
            .as_ref()
            .map(|key| ctx.field("recruited_kind").piece(key))
            .transpose()?;
        if state.recruit_done != (state.recruit_skipped || recruited_kind.is_some())
            || state.recruit_skipped && recruited_kind.is_some()
            || recruited_kind.is_some_and(|kind| !recruit_offers.contains(&kind))
        {
            return Err(ctx.invalid("invalid hero rest recruitment"));
        }
        Ok(Self {
            recruit_offers,
            recruit_done: state.recruit_done,
            recruit_skipped: state.recruit_skipped,
            recruited_kind,
        })
    }
}

impl ModeRestSave {
    pub(crate) fn empty() -> Self {
        Self(HeroRestSave::default())
    }

    pub(crate) fn validate_unused(self, ctx: &RestoreContext) -> Result<(), SaveError> {
        let state = HeroRestState::restore_state(self.0, ctx)?;
        if state.recruit_done || !state.recruit_offers.is_empty() {
            return Err(ctx.invalid("invalid hero rest recruitment"));
        }
        Ok(())
    }
}
