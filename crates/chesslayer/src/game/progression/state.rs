use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TraversalSave {
    #[serde(deserialize_with = "crate::save::required")]
    pub current_node: Option<NodeId>,
    pub path: Vec<NodeId>,
    pub completed: Vec<NodeId>,
    #[serde(deserialize_with = "crate::save::required")]
    pub last_cleared_node: Option<NodeId>,
    #[serde(deserialize_with = "crate::save::required")]
    pub last_counted_node: Option<NodeId>,
    #[serde(with = "crate::save::u64_string")]
    pub cleared_stages: u64,
    pub bosses_defeated: u32,
    pub prior_floor_elites: u32,
}

use super::{ActMap, Game};

impl Game {
    pub(in crate::game) fn export_traversal(&self) -> TraversalSave {
        TraversalSave {
            current_node: self.current_node.map(|id| id as u32),
            path: self.path.iter().map(|&id| id as u32).collect(),
            completed: self.completed.iter().map(|&id| id as u32).collect(),
            last_cleared_node: self.last_cleared_node.map(|id| id as u32),
            last_counted_node: self.last_counted_node.map(|id| id as u32),
            cleared_stages: self.cleared_stages,
            bosses_defeated: self.bosses_defeated,
            prior_floor_elites: self.prior_floor_elites,
        }
    }
}

impl TraversalSave {
    pub(in crate::game) fn validate(
        &self,
        map: &ActMap,
        allow_jump: bool,
        ctx: &RestoreContext,
    ) -> Result<(), SaveError> {
        for (field, ids) in [
            ("path", self.path.as_slice()),
            ("completed", self.completed.as_slice()),
        ] {
            let mut seen = Set::new();
            for (index, &id) in ids.iter().enumerate() {
                let ctx = ctx.field(field).index(index);
                if map.nodes.get(id as usize).is_none() {
                    return Err(ctx.reference(id));
                }
                if !seen.insert(id) {
                    return Err(ctx.duplicate(id));
                }
            }
        }
        for (field, id) in [
            ("current_node", self.current_node),
            ("last_cleared_node", self.last_cleared_node),
            ("last_counted_node", self.last_counted_node),
        ] {
            if let Some(id) = id.filter(|id| map.nodes.get(*id as usize).is_none()) {
                return Err(ctx.field(field).reference(id));
            }
        }
        if self.completed.iter().any(|id| !self.path.contains(id))
            || self
                .last_cleared_node
                .is_some_and(|id| !self.completed.contains(&id))
            || self
                .last_counted_node
                .is_some_and(|id| !self.path.contains(&id))
        {
            return Err(ctx.invalid("completed or counted node is outside the expedition path"));
        }
        if !allow_jump
            && self
                .path
                .first()
                .is_some_and(|&id| map.nodes[id as usize].row != 0)
        {
            return Err(ctx.field("path").invalid("path must start at row zero"));
        }
        for pair in self.path.windows(2) {
            if !map.nodes[pair[0] as usize]
                .next
                .contains(&(pair[1] as usize))
            {
                return Err(ctx.field("path").invalid("path follows a missing edge"));
            }
        }
        Ok(())
    }
}
