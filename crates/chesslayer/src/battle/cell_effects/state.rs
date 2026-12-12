use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellEffectSave {
    pub id: CellEffectKey,
    pub source: CellSourceSave,
    pub expires_at_round: u32,
    #[serde(with = "crate::save::u64_string")]
    pub sequence: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellSourceSave {
    pub owner: PlayerId,
    #[serde(deserialize_with = "crate::save::required")]
    pub piece_id: Option<PieceId>,
}

use super::{catalog, CellEffectInstance, CellEffectSource};

impl CellEffectInstance {
    pub(in crate::battle) fn export_state(&self) -> CellEffectSave {
        CellEffectSave {
            id: self.id.0.into(),
            source: CellSourceSave {
                owner: self.source.owner,
                piece_id: self.source.piece_id,
            },
            expires_at_round: self.expires_at_round,
            sequence: self.sequence,
        }
    }

    pub(in crate::battle) fn restore_state(
        state: CellEffectSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        ctx.field("source.owner").check_side(state.source.owner)?;
        let id = catalog::definition_for_key(&state.id.0)
            .ok_or_else(|| ctx.field("id").missing("cell_effects", state.id.0))?
            .id;
        Ok(Self {
            id,
            source: CellEffectSource {
                owner: state.source.owner,
                piece_id: state.source.piece_id,
            },
            expires_at_round: state.expires_at_round,
            sequence: state.sequence,
        })
    }
}
