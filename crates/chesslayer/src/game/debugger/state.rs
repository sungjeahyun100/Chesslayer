use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugSave {
    #[serde(deserialize_with = "crate::save::required")]
    pub map: Option<CustomMapSave>,
    #[serde(deserialize_with = "crate::save::required")]
    pub node_override: Option<(NodeId, Option<NodeSpecSave>)>,
    pub custom_roster: bool,
    pub opening_statuses: Vec<DebugStatusSave>,
    pub debug_log: Vec<String>,
    pub debug_events: Vec<DebugEventSave>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugStatusSave {
    pub id: PieceId,
    pub status: StatusKey,
    pub stacks: u8,
    pub ignore_cap: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugEventSave {
    #[serde(with = "crate::save::u64_string")]
    pub order: u64,
    pub kind: String,
    #[serde(deserialize_with = "crate::save::required")]
    pub actor: Option<String>,
    #[serde(deserialize_with = "crate::save::required")]
    pub target: Option<String>,
    pub result: String,
    pub state: Value,
}

use super::{ActMap, Arc, CustomActMap, DebugState, DebugStatus, Game, NodeSpec};

impl DebugState {
    pub(in crate::game) fn checkpoint(&self) -> Option<&Game> {
        self.checkpoint.as_deref()
    }

    pub(in crate::game) fn set_checkpoint(&mut self, checkpoint: Option<Game>) {
        self.checkpoint = checkpoint.map(Arc::new);
    }

    pub(in crate::game) fn export_state(&self, game: &Game) -> DebugSave {
        DebugSave {
            map: self.map.as_ref().map(|map| map.export_state(game)),
            node_override: self.node_override.as_ref().map(|(id, spec)| {
                (
                    *id as u32,
                    spec.as_ref().map(|spec| spec.export_state(game)),
                )
            }),
            custom_roster: self.custom_roster,
            opening_statuses: self
                .opening_statuses
                .iter()
                .map(|status| DebugStatusSave {
                    id: status.id,
                    status: StatusKey(enum_key(status.status)),
                    stacks: status.stacks,
                    ignore_cap: status.ignore_cap,
                })
                .collect(),
            debug_log: game.debug_log.clone(),
            debug_events: game
                .debug_events
                .iter()
                .map(|entry| {
                    serde_json::from_value::<DebugEventRecord>(entry.clone())
                        .expect("debug event record")
                        .into()
                })
                .collect(),
        }
    }

    pub(in crate::game) fn restore_state(
        state: DebugSave,
        map: &ActMap,
        ctx: &RestoreContext,
    ) -> Result<(Self, Vec<String>, Vec<Value>), SaveError> {
        let custom_map = state
            .map
            .map(|map| CustomActMap::restore_state(map, &ctx.field("map")))
            .transpose()?;
        let node_override = state
            .node_override
            .map(|(id, spec)| {
                let ctx = ctx.field("node_override");
                let node = map
                    .nodes
                    .get(id as usize)
                    .ok_or_else(|| ctx.reference(id))?;
                let spec = spec
                    .map(|spec| NodeSpec::restore_state(spec, node.kind, &ctx))
                    .transpose()?;
                Ok((id as usize, spec))
            })
            .transpose()?;
        if let Some(custom) = &custom_map {
            if custom.nodes.len() != map.nodes.len()
                || custom.nodes.iter().zip(&map.nodes).any(|(layout, node)| {
                    node.row != layout.row || node.lane != layout.lane || node.next != layout.next
                })
            {
                return Err(ctx
                    .field("map")
                    .invalid("authored map disagrees with current graph"));
            }
        }
        let opening_statuses = state
            .opening_statuses
            .into_iter()
            .enumerate()
            .map(|(index, status)| {
                let ctx = ctx.field("opening_statuses").index(index);
                Ok(DebugStatus {
                    id: status.id,
                    status: ctx.field("status").status(&status.status)?,
                    stacks: status.stacks,
                    ignore_cap: status.ignore_cap,
                })
            })
            .collect::<Result<_, SaveError>>()?;
        let debug_events = state
            .debug_events
            .into_iter()
            .enumerate()
            .map(|(index, event)| {
                if event.order != index as u64 + 1 {
                    return Err(ctx
                        .field("debug_events")
                        .index(index)
                        .field("order")
                        .invalid("diagnostic order is not contiguous"));
                }
                Ok(serde_json::to_value(DebugEventRecord::from(event))
                    .expect("diagnostic data serializes"))
            })
            .collect::<Result<_, _>>()?;
        Ok((
            Self {
                map: custom_map.map(Arc::new),
                node_override,
                checkpoint: None,
                custom_roster: state.custom_roster,
                opening_statuses,
            },
            state.debug_log,
            debug_events,
        ))
    }
}

// Existing diagnostics expose the order as a number. Save files use a decimal string.
#[derive(Serialize, Deserialize)]
struct DebugEventRecord {
    order: u64,
    kind: String,
    actor: Option<String>,
    target: Option<String>,
    result: String,
    state: Value,
}

impl From<DebugEventRecord> for DebugEventSave {
    fn from(event: DebugEventRecord) -> Self {
        Self {
            order: event.order,
            kind: event.kind,
            actor: event.actor,
            target: event.target,
            result: event.result,
            state: event.state,
        }
    }
}

impl From<DebugEventSave> for DebugEventRecord {
    fn from(event: DebugEventSave) -> Self {
        Self {
            order: event.order,
            kind: event.kind,
            actor: event.actor,
            target: event.target,
            result: event.result,
            state: event.state,
        }
    }
}
