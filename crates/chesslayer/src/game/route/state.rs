use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteSave {
    #[serde(with = "crate::save::tagged")]
    pub kind: ExpeditionKind,
    pub dungeons: Vec<DungeonKey>,
    pub cursor: u32,
}

use super::ExpeditionRoute;

impl ExpeditionRoute {
    pub(crate) fn export_state(&self) -> RouteSave {
        RouteSave {
            kind: self.kind,
            dungeons: self.dungeons.iter().cloned().map(DungeonKey).collect(),
            cursor: self.cursor as u32,
        }
    }

    pub(crate) fn restore_state(
        state: RouteSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        if state.dungeons.is_empty() {
            return Err(ctx
                .field("dungeons")
                .invalid("expedition route requires at least one dungeon"));
        }
        if state.kind == ExpeditionKind::Dungeon && state.dungeons.len() != 1 {
            return Err(ctx
                .field("dungeons")
                .invalid("single-dungeon expedition requires exactly one dungeon"));
        }
        let cursor = state.cursor as usize;
        if cursor >= state.dungeons.len() {
            return Err(ctx
                .field("cursor")
                .invalid("route cursor exceeds configured dungeons"));
        }
        let mut seen = Set::new();
        let mut dungeons = Vec::with_capacity(state.dungeons.len());
        for (index, key) in state.dungeons.iter().enumerate() {
            let entry_ctx = ctx.field("dungeons").index(index);
            let dungeon = entry_ctx.dungeon(key)?;
            if !seen.insert(dungeon.id) {
                return Err(entry_ctx.duplicate(dungeon.id));
            }
            dungeons.push(dungeon.id.to_string());
        }
        Ok(Self {
            kind: state.kind,
            dungeons,
            cursor,
        })
    }
}
