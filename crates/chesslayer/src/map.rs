//! One immutable, seeded Act graph. Run traversal is kept separately by Game.
use crate::content::dungeons::{self, DungeonDefinition};
use crate::content::{
    encounters::{self, EncounterDefinition, EncounterTier, StartRule},
    Relic, Rng,
};
use serde::{Deserialize, Serialize};

pub const MAP_ROWS: usize = 15;
pub const MAP_LANES: usize = 7;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Combat,
    Elite,
    Rest,
    Treasure,
    Boss,
    Event,
    Shop,
}
impl From<EncounterTier> for NodeKind {
    fn from(tier: EncounterTier) -> Self {
        match tier {
            EncounterTier::Normal => Self::Combat,
            EncounterTier::Elite => Self::Elite,
            EncounterTier::Boss => Self::Boss,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapNode {
    pub id: usize,
    pub row: usize,
    pub lane: usize,
    pub kind: NodeKind,
    pub encounter: Option<usize>,
    pub relic: Option<Relic>,
    pub next: Vec<usize>,
}
impl MapNode {
    pub fn name(&self) -> &'static str {
        self.name_with(self.encounter.and_then(|index| {
            dungeons::registry()
                .encounter_by_index(index)
                .or_else(|| encounters::simulator_definition(index))
        }))
    }
    pub(crate) fn name_with(&self, encounter: Option<&EncounterDefinition>) -> &'static str {
        match self.kind {
            NodeKind::Rest => "작은 쉼터",
            NodeKind::Treasure => "남겨진 보물",
            NodeKind::Event => "미지의 사건",
            NodeKind::Shop => "원정 상점",
            _ => encounter.map_or("등록되지 않은 전투 상대", |definition| definition.name),
        }
    }
    pub fn description(&self) -> String {
        self.description_with(self.encounter.and_then(|index| {
            dungeons::registry()
                .encounter_by_index(index)
                .or_else(|| encounters::simulator_definition(index))
        }))
    }
    pub(crate) fn description_with(&self, encounter: Option<&EncounterDefinition>) -> String {
        if let Some(definition) = encounter.filter(|definition| definition.has_start_rule(StartRule::AuthoredFormation)) {
            return definition.description.into();
        }
        match self.kind {
            NodeKind::Combat => {
                "적 로얄을 쓰러뜨리고 강화석과 영입 기회를 얻습니다.".into()
            }
            NodeKind::Elite => "승리하면 금화, 강화 재료와 영입 기회를 얻습니다.".into(),
            NodeKind::Rest => {
                "기물을 강화·부활시키거나 영입해 진형을 정비합니다."
                    .into()
            }
            NodeKind::Treasure => self.relic.map_or_else(
                || "보물방을 탐색합니다.".into(),
                |relic| format!("{}을 얻습니다. ", relic.name()),
            ),
            NodeKind::Boss => "격파하면 다음 층으로 이동하거나 원정을 완료합니다.".into(),
            NodeKind::Event => "뜻밖의 보상이나 위험이 기다립니다. 진입 후 사건과 선택지를 확인하세요.".into(),
            NodeKind::Shop => "금화로 기물과 소모품을 구입합니다.".into(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ActMap {
    pub nodes: Vec<MapNode>,
    pub rows: usize,
}
impl ActMap {
    pub fn generate(seed: u32) -> Self {
        Self::generate_for_dungeon(seed, 1, dungeons::opening())
    }

    pub fn generate_for_dungeon(
        seed: u32,
        stage_index: u32,
        dungeon: &DungeonDefinition,
    ) -> Self {
        // Map creation never consumes the combat RNG stream.
        let stage_salt = stage_index
            .saturating_sub(1)
            .wrapping_mul(0x9e37_79b9)
            ^ dungeon_hash(dungeon.id);
        let mut rng = Rng::new(seed ^ 0x41c7_9e35 ^ stage_salt);
        let mut elite_rng = Rng::new(seed ^ 0xe11e_0001 ^ stage_salt);
        let mut relic_rng = Rng::new(seed ^ 0x7e11_c001 ^ stage_salt);
        let mut boss_rng = Rng::new(seed ^ 0x3fac_2701 ^ stage_salt);

        let grid_rows = dungeon.map.grid_rows.max(2);
        let lanes = dungeon.map.lanes.clamp(1, MAP_LANES);
        let path_count = dungeon.map.path_count.max(1);
        let mut occupied = vec![vec![false; lanes]; grid_rows];
        let mut edges = vec![Vec::<(usize, usize)>::new(); grid_rows - 1];
        let first_start = rng.index(lanes);
        let second_start = if lanes > 1 {
            (first_start + 1 + rng.index(lanes - 1)) % lanes
        } else {
            first_start
        };
        for path in 0..path_count {
            let mut lane = match path {
                0 => first_start,
                1 => second_start,
                _ => rng.index(lanes),
            };
            occupied[0][lane] = true;
            for row in 0..grid_rows - 1 {
                let left = lane.saturating_sub(1);
                let right = (lane + 1).min(lanes - 1);
                let next_lane = left + rng.index(right - left + 1);
                if !edges[row].contains(&(lane, next_lane)) {
                    edges[row].push((lane, next_lane));
                }
                occupied[row + 1][next_lane] = true;
                lane = next_lane;
            }
        }

        let mut nodes = vec![];
        let mut ids = vec![vec![None; lanes]; grid_rows];
        let total_weight = dungeon.map.weights.total().max(1);
        let relic_pool = dungeon.map.relic_pool;
        let mut assigned_relics: Vec<Relic> = Vec::new();
        for row in 0..grid_rows {
            for lane in 0..lanes {
                if !occupied[row][lane] {
                    continue;
                }
                let kind = dungeon.map.fixed_kind_for_row(row).unwrap_or_else(|| {
                    dungeon
                        .map
                        .weights
                        .pick(rng.index(total_weight as usize) as u32)
                });
                let encounter = match kind {
                    NodeKind::Combat => Some(
                        dungeon.normal_encounters[rng.index(dungeon.normal_encounters.len())]
                            .index,
                    ),
                    NodeKind::Elite => Some(
                        dungeon.elite_encounters[elite_rng.index(dungeon.elite_encounters.len())]
                            .index,
                    ),
                    _ => None,
                };
                let relic = (!relic_pool.is_empty()
                    && matches!(kind, NodeKind::Elite | NodeKind::Treasure))
                .then(|| {
                    let remaining: Vec<Relic> = relic_pool
                        .iter()
                        .copied()
                        .filter(|relic| !assigned_relics.contains(relic))
                        .collect();
                    let choices = if remaining.is_empty() {
                        relic_pool
                    } else {
                        remaining.as_slice()
                    };
                    let chosen = choices[relic_rng.index(choices.len())];
                    assigned_relics.push(chosen);
                    chosen
                });
                let id = nodes.len();
                ids[row][lane] = Some(id);
                nodes.push(MapNode {
                    id,
                    row,
                    lane,
                    kind,
                    encounter,
                    relic,
                    next: vec![],
                });
            }
        }
        for (row, row_edges) in edges.into_iter().enumerate() {
            for (from_lane, to_lane) in row_edges {
                let from = ids[row][from_lane].unwrap();
                let to = ids[row + 1][to_lane].unwrap();
                nodes[from].next.push(to);
            }
        }
        let boss_id = nodes.len();
        for &lane_node in &ids[grid_rows - 1] {
            if let Some(id) = lane_node {
                nodes[id].next.push(boss_id);
            }
        }
        let boss = dungeon.boss_encounters[boss_rng.index(dungeon.boss_encounters.len())].index;
        nodes.push(MapNode {
            id: boss_id,
            row: grid_rows,
            lane: lanes / 2,
            kind: NodeKind::Boss,
            encounter: Some(boss),
            relic: None,
            next: vec![],
        });
        Self {
            nodes,
            rows: grid_rows + 1,
        }
    }
    pub fn starts(&self) -> Vec<usize> {
        self.nodes
            .iter()
            .filter(|n| n.row == 0)
            .map(|n| n.id)
            .collect()
    }
}

fn dungeon_hash(id: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in id.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

#[derive(Serialize)]
pub struct MapView {
    pub rows: usize,
    pub lanes: usize,
    pub current: Option<usize>,
    pub path: Vec<usize>,
    pub nodes: Vec<NodeView>,
}
#[derive(Serialize)]
pub struct NodeView {
    pub id: usize,
    pub row: usize,
    pub lane: usize,
    pub kind: NodeKind,
    pub name: &'static str,
    pub description: String,
    pub next: Vec<usize>,
    pub available: bool,
    pub visited: bool,
    pub current: bool,
    pub reward_revisit: bool,
    pub unclaimed_reward: bool,
    pub skipped: bool,
}

pub(crate) mod state;
