//! One immutable, seeded Act graph. Run traversal is kept separately by Game.
use crate::content::relics::EXPEDITION_RELICS;
use crate::content::{
    encounters::{self, EncounterDefinition, EncounterTier, StartRule},
    Relic, Rng,
};
use serde::{Deserialize, Serialize};

pub const EXPEDITION_FLOORS: u32 = 10;
pub(crate) const MID_BOSS_FLOOR: u32 = 5;
/// Route rows per floor, excluding the single boss above the grid.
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NodeWeights {
    combat: u32,
    event: u32,
    elite: u32,
    rest: u32,
    shop: u32,
}

impl NodeWeights {
    const STANDARD: Self = Self {
        combat: 45,
        event: 22,
        elite: 16,
        rest: 12,
        shop: 5,
    };

    const fn total(self) -> u32 {
        self.combat + self.event + self.elite + self.rest + self.shop
    }

    fn pick(self, roll: u32) -> NodeKind {
        let mut cursor = self.combat;
        if roll < cursor {
            return NodeKind::Combat;
        }
        cursor += self.event;
        if roll < cursor {
            return NodeKind::Event;
        }
        cursor += self.elite;
        if roll < cursor {
            return NodeKind::Elite;
        }
        cursor += self.rest;
        if roll < cursor {
            return NodeKind::Rest;
        }
        NodeKind::Shop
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
        self.name_with(self.encounter.and_then(encounters::simulator_definition), None)
    }
    pub(crate) fn name_with(&self, encounter: Option<&EncounterDefinition>, floor: Option<u32>) -> &'static str {
        match self.kind {
            NodeKind::Rest => "작은 쉼터",
            NodeKind::Treasure => "남겨진 보물",
            NodeKind::Event => "미지의 사건",
            NodeKind::Shop => "원정 상점",
            _ => encounter.map_or_else(
                || match self.kind {
                    NodeKind::Combat => "일반 전투",
                    NodeKind::Elite => "정예 전투",
                    NodeKind::Boss => match floor {
                        Some(MID_BOSS_FLOOR) => "중간 보스",
                        Some(EXPEDITION_FLOORS) => "최종 보스",
                        _ => "층 보스",
                    },
                    _ => unreachable!(),
                },
                |definition| definition.name,
            ),
        }
    }
    pub fn description(&self) -> String {
        self.description_with(self.encounter.and_then(encounters::simulator_definition), None)
    }
    pub(crate) fn description_with(&self, encounter: Option<&EncounterDefinition>, floor: Option<u32>) -> String {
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
            NodeKind::Boss => match floor {
                Some(EXPEDITION_FLOORS) => "보상을 받으면 원정을 완료합니다.".into(),
                Some(_) => "보상을 받으면 다음 층으로 이동합니다.".into(),
                None => "보스를 격파하고 보상을 받습니다.".into(),
            },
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
        Self::generate_for_floor(seed, 1)
    }

    pub fn generate_for_floor(seed: u32, floor: u32) -> Self {
        // Keep map rolls independent of the expedition's combat RNG.
        let seed = seed ^ floor.saturating_sub(1).wrapping_mul(0x9e37_79b9);
        let rows = MAP_ROWS;
        let lanes = MAP_LANES;
        let mut rng = Rng::new(seed ^ 0x41c7_9e35);
        let mut relic_rng = Rng::new(seed ^ 0x7e11_c001);
        let mut occupied = vec![vec![false; lanes]; rows];
        let mut edges = vec![Vec::<(usize, usize)>::new(); rows - 1];
        let first_start = rng.index(lanes);
        let second_start = (first_start + 1 + rng.index(lanes - 1)) % lanes;
        for path in 0..6 {
            let mut lane = match path {
                0 => first_start,
                1 => second_start,
                _ => rng.index(lanes),
            };
            occupied[0][lane] = true;
            for row in 0..rows - 1 {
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
        let mut ids = vec![vec![None; lanes]; rows];
        let weights = NodeWeights::STANDARD;
        let mut assigned_relics = Vec::new();
        for (row, occupied_lanes) in occupied.iter().enumerate() {
            for (lane, &occupied) in occupied_lanes.iter().enumerate() {
                if !occupied {
                    continue;
                }
                let kind = match row {
                    0 => NodeKind::Combat,
                    8 => NodeKind::Treasure,
                    _ if row == rows - 1 => NodeKind::Rest,
                    _ => weights.pick(rng.index(weights.total() as usize) as u32),
                };
                let relic = matches!(kind, NodeKind::Elite | NodeKind::Treasure).then(|| {
                    let remaining: Vec<_> = EXPEDITION_RELICS
                        .iter()
                        .copied()
                        .filter(|relic| !assigned_relics.contains(relic))
                        .collect();
                    let choices = if remaining.is_empty() {
                        EXPEDITION_RELICS
                    } else {
                        &remaining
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
                    encounter: None,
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
        for &id in ids[rows - 1].iter().flatten() {
            nodes[id].next.push(boss_id);
        }
        nodes.push(MapNode {
            id: boss_id,
            row: rows,
            lane: lanes / 2,
            kind: NodeKind::Boss,
            encounter: None,
            relic: None,
            next: vec![],
        });
        Self { nodes, rows: rows + 1 }
    }

    pub(crate) fn has_seeded_topology(&self, seed: u32, floor: u32) -> bool {
        let generated = Self::generate_for_floor(seed, floor);
        self.rows == generated.rows
            && self.nodes.len() == generated.nodes.len()
            && self.nodes.iter().zip(generated.nodes).all(|(saved, original)| {
                (saved.row, saved.lane, &saved.next) == (original.row, original.lane, &original.next)
                    && (saved.kind == NodeKind::Boss) == (original.kind == NodeKind::Boss)
            })
    }

    pub fn starts(&self) -> Vec<usize> {
        self.nodes
            .iter()
            .filter(|n| n.row == 0)
            .map(|n| n.id)
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BossPreviewView {
    pub kind: crate::PieceType,
    pub key: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
}

#[derive(Serialize)]
pub struct MapView {
    pub rows: usize,
    pub lanes: usize,
    pub current: Option<usize>,
    pub path: Vec<usize>,
    pub nodes: Vec<NodeView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boss_preview: Option<BossPreviewView>,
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
