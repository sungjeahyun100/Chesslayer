use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimedEffectsSave {
    #[serde(deserialize_with = "crate::save::required")]
    pub subspace: Option<SubspaceSave>,
    #[serde(deserialize_with = "crate::save::required")]
    pub time_stop: Option<TimeStopSave>,
    pub world_requires_normal_turn: [bool; 2],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubspaceSave {
    pub actor_id: PieceId,
    pub remaining: u8,
    pub owner: PlayerId,
    pub casting_turn: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeStopSave {
    pub actor_id: PieceId,
    pub frozen_owner: PlayerId,
    pub remaining: u8,
}

use super::{
    Subspace, SubspaceView, TimeStopView, TimedEffects, SUBSPACE_DURATION, TIME_STOP_DURATION,
};

impl TimedEffects {
    pub(in crate::battle) fn has_subspace(&self) -> bool {
        self.subspace.is_some()
    }

    pub(in crate::battle) fn export_state(&self) -> TimedEffectsSave {
        TimedEffectsSave {
            subspace: self.subspace.map(|space| SubspaceSave {
                actor_id: space.view.actor_id,
                remaining: space.view.remaining,
                owner: space.owner,
                casting_turn: space.casting_turn,
            }),
            time_stop: self.time_stop.map(|stop| TimeStopSave {
                actor_id: stop.actor_id,
                frozen_owner: stop.frozen_owner,
                remaining: stop.remaining,
            }),
            world_requires_normal_turn: self.world_requires_normal_turn,
        }
    }

    pub(in crate::battle) fn restore_state(
        state: TimedEffectsSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let subspace = state
            .subspace
            .map(|space| {
                let ctx = ctx.field("subspace");
                ctx.field("owner").check_side(space.owner)?;
                if space.remaining > SUBSPACE_DURATION
                    || (space.casting_turn && space.remaining != SUBSPACE_DURATION)
                {
                    return Err(ctx
                        .field("remaining")
                        .invalid("invalid space expansion duration"));
                }
                Ok(Subspace {
                    view: SubspaceView {
                        actor_id: space.actor_id,
                        remaining: space.remaining,
                    },
                    owner: space.owner,
                    casting_turn: space.casting_turn,
                })
            })
            .transpose()?;
        let time_stop = state
            .time_stop
            .map(|stop| {
                ctx.field("time_stop.frozen_owner").check_side(stop.frozen_owner)?;
                if !(1..=TIME_STOP_DURATION).contains(&stop.remaining) {
                    return Err(ctx
                        .field("time_stop.remaining")
                        .invalid("invalid time stop duration"));
                }
                Ok(TimeStopView {
                    actor_id: stop.actor_id,
                    frozen_owner: stop.frozen_owner,
                    remaining: stop.remaining,
                })
            })
            .transpose()?;
        Ok(Self {
            subspace,
            time_stop,
            world_requires_normal_turn: state.world_requires_normal_turn,
        })
    }
}
