//! One immutable, seeded Act graph. Run traversal is kept separately by Game.
use crate::content::{
    encounters::{self, EncounterDefinition, EncounterTier, StartRule},
    Relic, Rng,
};
use crate::content::encounters::FloorPool;
use serde::{Deserialize, Serialize};

pub const MAP_ROWS: usize = 15;
pub const MAP_LANES: usize = 7;
const PATH_COUNT: usize = 6;
// The boss is a separate node after the 7x15 grid.
const BOSS_ROW: usize = MAP_ROWS;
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
        self.name_with(self.encounter.and_then(encounters::simulator_definition))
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
        self.description_with(self.encounter.and_then(encounters::simulator_definition))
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
        Self::generate_for_floor(seed, 1)
    }
    pub fn generate_for_floor(seed: u32, floor: u8) -> Self {
        FloorPool::campaign_for_floor(floor)
            .generate(seed, floor, &[])
            .expect("campaign floors have complete encounter pools")
    }

    pub(crate) fn generate_floor(
        seed: u32,
        floor: u8,
        encounter_for: impl Fn(NodeKind, usize, &mut Rng, &mut Rng) -> Option<usize>,
        boss: usize,
        relic_pool: &[Relic],
    ) -> Self {
        // Map creation never consumes the combat RNG stream.
        let mut rng = Rng::new(seed ^ 0x41c7_9e35 ^ (u32::from(floor - 1) << 24));
        let mut elite_rng = Rng::new(seed ^ 0xe11e_0001 ^ (u32::from(floor - 1) << 24));
        let mut occupied = [[false; MAP_LANES]; MAP_ROWS];
        let mut edges = vec![Vec::<(usize, usize)>::new(); MAP_ROWS - 1];
        let first_start = rng.index(MAP_LANES);
        let second_start = (first_start + 1 + rng.index(MAP_LANES - 1)) % MAP_LANES;
        for path in 0..PATH_COUNT {
            let mut lane = match path {
                0 => first_start,
                1 => second_start,
                _ => rng.index(MAP_LANES),
            };
            occupied[0][lane] = true;
            for row in 0..MAP_ROWS - 1 {
                let left = lane.saturating_sub(1);
                let right = (lane + 1).min(MAP_LANES - 1);
                let next_lane = left + rng.index(right - left + 1);
                if !edges[row].contains(&(lane, next_lane)) {
                    edges[row].push((lane, next_lane));
                }
                occupied[row + 1][next_lane] = true;
                lane = next_lane;
            }
        }

        let mut nodes = vec![];
        let mut ids = [[None; MAP_LANES]; MAP_ROWS];
        for row in 0..MAP_ROWS {
            for lane in 0..MAP_LANES {
                if !occupied[row][lane] {
                    continue;
                }
                let kind = match row {
                    0 => NodeKind::Combat,
                    8 => NodeKind::Treasure,
                    14 => NodeKind::Rest,
                    _ => match rng.index(100) {
                        0..=44 => NodeKind::Combat,
                        45..=66 => NodeKind::Event,
                        67..=82 => NodeKind::Elite,
                        83..=94 => NodeKind::Rest,
                        _ => NodeKind::Shop,
                    },
                };
                let encounter = encounter_for(kind, row, &mut rng, &mut elite_rng);
                let relic = (!relic_pool.is_empty() && matches!(kind, NodeKind::Elite | NodeKind::Treasure))
                    .then(|| relic_pool[rng.index(relic_pool.len())]);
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
        for &lane_node in &ids[MAP_ROWS - 1] {
            if let Some(id) = lane_node {
                nodes[id].next.push(boss_id);
            }
        }
        nodes.push(MapNode {
            id: boss_id,
            row: BOSS_ROW,
            lane: MAP_LANES / 2,
            kind: NodeKind::Boss,
            encounter: Some(boss),
            relic: None,
            next: vec![],
        });
        Self {
            nodes,
            rows: MAP_ROWS + 1,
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
