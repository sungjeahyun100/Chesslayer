use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureSave {
    pub victim_id: PieceId,
    pub victim_kind: PieceKey,
    pub victim_layer: LayerId,
    pub victim_owner: PlayerId,
    #[serde(deserialize_with = "crate::save::required")]
    pub captor_id: Option<PieceId>,
    #[serde(deserialize_with = "crate::save::required")]
    pub captor_owner: Option<PlayerId>,
    #[serde(with = "crate::save::tagged")]
    pub cause: CaptureCause,
}

use super::CaptureRecord;

impl CaptureRecord {
    pub(in crate::battle) fn export_state(&self) -> CaptureSave {
        CaptureSave {
            victim_id: self.victim_id,
            victim_kind: piece_key(self.victim_kind),
            victim_layer: self.victim_layer,
            victim_owner: self.victim_owner,
            captor_id: self.captor_id,
            captor_owner: self.captor_owner,
            cause: self.cause,
        }
    }

    pub(in crate::battle) fn restore_state(
        state: CaptureSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let victim = ctx.field("victim_kind").definition(&state.victim_kind)?;
        if !victim.has_layer(state.victim_layer) {
            return Err(ctx.field("victim_layer").reference(state.victim_layer));
        }
        if state.victim_owner > crate::ENEMY + 1
            || state
                .captor_owner
                .is_some_and(|owner| owner > crate::ENEMY + 1)
        {
            return Err(ctx.invalid("invalid capture owner"));
        }
        Ok(Self {
            victim_id: state.victim_id,
            victim_kind: victim.kind,
            victim_layer: state.victim_layer,
            victim_owner: state.victim_owner,
            captor_id: state.captor_id,
            captor_owner: state.captor_owner,
            cause: state.cause,
        })
    }
}
