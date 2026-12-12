use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActMapSave {
    pub rows: u32,
    pub nodes: Vec<MapNodeSave>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapNodeSave {
    pub id: NodeId,
    pub row: u32,
    pub lane: u32,
    #[serde(with = "crate::save::tagged")]
    pub kind: NodeKind,
    #[serde(deserialize_with = "crate::save::required")]
    pub encounter: Option<EncounterKey>,
    #[serde(deserialize_with = "crate::save::required")]
    pub relic: Option<RelicKey>,
    pub next: Vec<NodeId>,
}

use super::{ActMap, MapNode, MAP_LANES};
use crate::content::encounters::EncounterDefinition;

impl ActMap {
    pub(crate) fn export_state(
        &self,
        encounter: impl Fn(usize) -> Option<&'static EncounterDefinition>,
    ) -> ActMapSave {
        ActMapSave {
            rows: self.rows as u32,
            nodes: self
                .nodes
                .iter()
                .map(|node| MapNodeSave {
                    id: node.id as u32,
                    row: node.row as u32,
                    lane: node.lane as u32,
                    kind: node.kind,
                    encounter: node.encounter.map(|index| {
                        encounter(index)
                            .expect("registered map encounter")
                            .id
                            .into()
                    }),
                    relic: node.relic.map(|relic| RelicKey(enum_key(relic))),
                    next: node.next.iter().map(|&id| id as u32).collect(),
                })
                .collect(),
        }
    }

    pub(crate) fn restore_state(
        state: ActMapSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        validate_graph(
            state.rows,
            state
                .nodes
                .iter()
                .map(|node| (node.id, node.row, node.lane, node.next.as_slice())),
            ctx,
        )?;
        let nodes = state
            .nodes
            .into_iter()
            .enumerate()
            .map(|(index, node)| {
                let ctx = ctx.field("nodes").index(index);
                let encounter = node
                    .encounter
                    .as_ref()
                    .map(|key| {
                        ctx.field("encounter")
                            .encounter(key)
                            .map(|definition| definition.index)
                    })
                    .transpose()?;
                let relic = node
                    .relic
                    .as_ref()
                    .map(|key| ctx.field("relic").relic(key))
                    .transpose()?;
                if matches!(
                    node.kind,
                    NodeKind::Combat | NodeKind::Elite | NodeKind::Boss
                ) && encounter.is_none()
                {
                    return Err(ctx
                        .field("encounter")
                        .invalid("combat node requires an encounter"));
                }
                if encounter.is_some()
                    && !matches!(
                        node.kind,
                        NodeKind::Combat | NodeKind::Elite | NodeKind::Boss | NodeKind::Event
                    )
                    || relic.is_some() && !matches!(node.kind, NodeKind::Treasure | NodeKind::Elite)
                {
                    return Err(ctx.invalid("node contents do not match its kind"));
                }
                Ok(MapNode {
                    id: node.id as usize,
                    row: node.row as usize,
                    lane: node.lane as usize,
                    kind: node.kind,
                    encounter,
                    relic,
                    next: node.next.into_iter().map(|id| id as usize).collect(),
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            rows: state.rows as usize,
            nodes,
        })
    }
}

pub(crate) fn validate_graph<'a>(
    rows: u32,
    nodes: impl ExactSizeIterator<Item = (u32, u32, u32, &'a [u32])>,
    ctx: &RestoreContext,
) -> Result<(), SaveError> {
    let count = nodes.len();
    let mut incoming = vec![0; count];
    let mut by_id = Vec::with_capacity(count);
    let mut occupied = Set::new();
    let mut ids = Set::new();
    for (index, (id, row, lane, next)) in nodes.enumerate() {
        let node = ctx.field("nodes").index(index);
        if !ids.insert(id) {
            return Err(node.field("id").duplicate(id));
        }
        if id as usize != index || row >= rows || lane as usize >= MAP_LANES {
            return Err(node.invalid("invalid node ID, row or lane"));
        }
        if !occupied.insert((row, lane)) {
            return Err(node.duplicate(format!("{row},{lane}")));
        }
        let mut edges = Set::new();
        for &target in next {
            if !edges.insert(target) {
                return Err(node.field("next").duplicate(target));
            }
            *incoming
                .get_mut(target as usize)
                .ok_or_else(|| node.field("next").reference(target))? += 1;
        }
        by_id.push((row, next));
    }
    let mut roots: Vec<_> = (0..count).filter(|&id| incoming[id] == 0).collect();
    let mut visited = 0;
    while let Some(id) = roots.pop() {
        visited += 1;
        for &target in by_id[id].1 {
            incoming[target as usize] -= 1;
            if incoming[target as usize] == 0 {
                roots.push(target as usize);
            }
        }
    }
    if visited != count {
        return Err(ctx.field("nodes").invalid("map contains a cycle"));
    }
    let mut reachable = vec![false; count];
    let mut pending: Vec<_> = (0..count).filter(|&id| by_id[id].0 == 0).collect();
    while let Some(id) = pending.pop() {
        if !std::mem::replace(&mut reachable[id], true) {
            pending.extend(by_id[id].1.iter().map(|&id| id as usize));
        }
    }
    if count == 0 || reachable.contains(&false) {
        return Err(ctx
            .field("nodes")
            .invalid("map nodes must be reachable from row zero"));
    }
    Ok(())
}
