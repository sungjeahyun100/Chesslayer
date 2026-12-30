use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestSave {
    pub recruit_offers: Vec<PieceKey>,
    pub recruit_done: bool,
    pub recruit_skipped: bool,
    #[serde(deserialize_with = "crate::save::required")]
    pub recruited_kind: Option<PieceKey>,
    pub revive_done: bool,
    pub evolve_done: bool,
}

use super::RestVisitState;

impl RestVisitState {
    pub(crate) fn export_state(&self) -> RestSave {
        RestSave {
            recruit_offers: self.recruit_offers.iter().copied().map(piece_key).collect(),
            recruit_done: self.recruit_done,
            recruit_skipped: self.recruit_skipped,
            recruited_kind: self.recruited_kind.map(piece_key),
            revive_done: self.revive_done,
            evolve_done: self.evolve_done,
        }
    }

    pub(crate) fn restore_state(state: RestSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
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
            return Err(ctx.invalid("invalid rest recruitment"));
        }
        Ok(Self {
            recruit_offers,
            recruit_done: state.recruit_done,
            recruit_skipped: state.recruit_skipped,
            recruited_kind,
            revive_done: state.revive_done,
            evolve_done: state.evolve_done,
        })
    }
}
