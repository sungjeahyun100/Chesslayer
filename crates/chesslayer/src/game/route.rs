//! Expedition route configuration separating dungeon lineup from active run traversal.
use crate::content::dungeons::DungeonRegistry;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExpeditionKind {
    Dungeon,
    Chronicle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExpeditionOutcome {
    Victory,
    Defeat,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpeditionRoute {
    pub kind: ExpeditionKind,
    pub dungeons: Vec<String>,
    pub cursor: usize,
}

impl ExpeditionRoute {
    pub fn dungeon(id: impl Into<String>) -> Self {
        Self {
            kind: ExpeditionKind::Dungeon,
            dungeons: vec![id.into()],
            cursor: 0,
        }
    }

    pub fn chronicle(dungeons: Vec<String>) -> Self {
        Self::chronicle_at(dungeons, 0)
    }

    pub fn chronicle_at(dungeons: Vec<String>, cursor: usize) -> Self {
        Self {
            kind: ExpeditionKind::Chronicle,
            dungeons,
            cursor,
        }
    }

    pub fn current_dungeon_id(&self) -> &str {
        &self.dungeons[self.cursor]
    }

    pub fn current_floor(&self) -> u32 {
        (self.cursor + 1) as u32
    }

    pub fn total_floors(&self) -> u32 {
        self.dungeons.len() as u32
    }

    pub fn has_next_dungeon(&self) -> bool {
        self.cursor + 1 < self.dungeons.len()
    }

    pub fn advance(&mut self) -> bool {
        if self.has_next_dungeon() {
            self.cursor += 1;
            true
        } else {
            false
        }
    }

    pub fn validate(&self, registry: &DungeonRegistry) -> Result<(), String> {
        if self.dungeons.is_empty() {
            return Err("원정에 방문할 던전이 하나 이상 필요합니다.".into());
        }
        if self.kind == ExpeditionKind::Dungeon && self.dungeons.len() != 1 {
            return Err("기본 던전 원정은 단일 던전으로만 구성할 수 있습니다.".into());
        }
        if self.cursor >= self.dungeons.len() {
            return Err("원정의 현재 던전 위치가 경로 범위를 벗어났습니다.".into());
        }
        let mut seen = HashSet::new();
        for id in &self.dungeons {
            if registry.get(id).is_none() {
                return Err(format!("등록되지 않은 던전입니다: {id}"));
            }
            if !seen.insert(id.as_str()) {
                return Err(format!("원정 경로에 중복된 던전이 있습니다: {id}"));
            }
        }
        Ok(())
    }
}

pub(crate) mod state;
