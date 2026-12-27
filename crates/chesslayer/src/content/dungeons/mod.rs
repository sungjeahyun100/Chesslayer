//! Independent dungeon definitions, registry, and catalog views.
use crate::content::encounters::{EncounterDefinition, EncounterTier};
use crate::content::Relic;
use crate::game::economy::{
    get_battle_gold, EXTRACTION, IMPERFECT_EVOLUTION, IMPERFECT_EXTRACTION, PERFECT_EVOLUTION,
    PHILOSOPHERS,
};
use crate::game::growth::ITEMS;
use crate::game::EventKind;
use crate::map::{NodeKind, MAP_LANES, MAP_ROWS};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

mod mono;
mod opening;
mod poly;

pub const OPENING_ID: &str = opening::ID;
pub const POLY_ID: &str = poly::ID;
pub const MONO_ID: &str = mono::ID;
pub const CHRONICLE_ID: &str = "chronicle";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedRowRule {
    pub row: usize,
    pub kind: NodeKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeWeights {
    pub combat: u32,
    pub event: u32,
    pub elite: u32,
    pub rest: u32,
    pub shop: u32,
}

impl NodeWeights {
    pub const STANDARD: Self = Self {
        combat: 45,
        event: 22,
        elite: 16,
        rest: 12,
        shop: 5,
    };

    pub const fn total(self) -> u32 {
        self.combat + self.event + self.elite + self.rest + self.shop
    }

    pub fn pick(self, roll: u32) -> NodeKind {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapGenerationRules {
    pub grid_rows: usize,
    pub lanes: usize,
    pub path_count: usize,
    pub fixed_rows: &'static [FixedRowRule],
    pub weights: NodeWeights,
    pub relic_pool: &'static [Relic],
}

impl MapGenerationRules {
    pub const STANDARD: Self = Self {
        grid_rows: MAP_ROWS,
        lanes: MAP_LANES,
        path_count: 6,
        fixed_rows: &[
            FixedRowRule {
                row: 0,
                kind: NodeKind::Combat,
            },
            FixedRowRule {
                row: 8,
                kind: NodeKind::Treasure,
            },
            FixedRowRule {
                row: 14,
                kind: NodeKind::Rest,
            },
        ],
        weights: NodeWeights::STANDARD,
        relic_pool: crate::content::relics::DUNGEON_RELICS,
    };

    pub fn fixed_kind_for_row(&self, row: usize) -> Option<NodeKind> {
        self.fixed_rows
            .iter()
            .find(|rule| rule.row == row)
            .map(|rule| rule.kind)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BattleDropRule {
    pub guaranteed_item: &'static str,
    pub bonus_item: &'static str,
    pub bonus_chance_percent: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DungeonRewardRules {
    pub combat_gold: u32,
    pub elite_gold: u32,
    pub boss_gold: u32,
    pub combat_drop: BattleDropRule,
    pub elite_drop: BattleDropRule,
    pub boss_drop: BattleDropRule,
}

impl DungeonRewardRules {
    pub const fn for_tier(tier: u32) -> Self {
        Self {
            combat_gold: get_battle_gold(NodeKind::Combat, tier),
            elite_gold: get_battle_gold(NodeKind::Elite, tier),
            boss_gold: get_battle_gold(NodeKind::Boss, tier),
            combat_drop: BattleDropRule {
                guaranteed_item: IMPERFECT_EVOLUTION,
                bonus_item: IMPERFECT_EXTRACTION,
                bonus_chance_percent: 30,
            },
            elite_drop: BattleDropRule {
                guaranteed_item: PHILOSOPHERS,
                bonus_item: IMPERFECT_EXTRACTION,
                bonus_chance_percent: 50,
            },
            boss_drop: BattleDropRule {
                guaranteed_item: PERFECT_EVOLUTION,
                bonus_item: EXTRACTION,
                bonus_chance_percent: 30,
            },
        }
    }

    pub const fn battle_gold(self, kind: NodeKind) -> u32 {
        match kind {
            NodeKind::Combat => self.combat_gold,
            NodeKind::Elite => self.elite_gold,
            NodeKind::Boss => self.boss_gold,
            _ => 0,
        }
    }

    pub const fn battle_drop(self, kind: NodeKind) -> Option<BattleDropRule> {
        match kind {
            NodeKind::Combat => Some(self.combat_drop),
            NodeKind::Elite => Some(self.elite_drop),
            NodeKind::Boss => Some(self.boss_drop),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DungeonSettings {
    pub arbiter: bool,
    pub economy_tier: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct DungeonDefinition {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub map: MapGenerationRules,
    pub normal_encounters: &'static [EncounterDefinition],
    pub elite_encounters: &'static [EncounterDefinition],
    pub boss_encounters: &'static [EncounterDefinition],
    pub events: &'static [EventKind],
    pub rewards: DungeonRewardRules,
    pub settings: DungeonSettings,
}

impl DungeonDefinition {
    pub fn encounters(&self) -> impl Iterator<Item = &'static EncounterDefinition> {
        self.normal_encounters
            .iter()
            .chain(self.elite_encounters)
            .chain(self.boss_encounters)
    }

    pub fn encounters_for_kind(&self, kind: NodeKind) -> &'static [EncounterDefinition] {
        match kind {
            NodeKind::Combat => self.normal_encounters,
            NodeKind::Elite => self.elite_encounters,
            NodeKind::Boss => self.boss_encounters,
            _ => &[],
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.id.is_empty() || self.id == CHRONICLE_ID {
            return Err(format!("유효하지 않은 던전 ID입니다: '{}'", self.id));
        }
        if self.name.is_empty() {
            return Err(format!("{}: 던전 이름이 비어 있습니다.", self.id));
        }
        if self.map.grid_rows < 2 {
            return Err(format!("{}: 지도는 최소 2행 이상이어야 합니다.", self.id));
        }
        if !(1..=MAP_LANES).contains(&self.map.lanes) {
            return Err(format!(
                "{}: 지도 레인은 1~{MAP_LANES} 범위여야 합니다.",
                self.id
            ));
        }
        if self.map.path_count == 0 {
            return Err(format!("{}: 지도 경로 수는 1 이상이어야 합니다.", self.id));
        }
        let mut fixed_rows = BTreeSet::new();
        let mut can_spawn_event = false;
        for rule in self.map.fixed_rows {
            if rule.row >= self.map.grid_rows {
                return Err(format!(
                    "{}: 고정 행 {}이 지도 범위를 벗어났습니다.",
                    self.id, rule.row
                ));
            }
            if !fixed_rows.insert(rule.row) {
                return Err(format!(
                    "{}: 고정 행 {}이 중복되었습니다.",
                    self.id, rule.row
                ));
            }
            if rule.kind == NodeKind::Boss {
                return Err(format!(
                    "{}: 일반 격자 행에 보스 노드를 둘 수 없습니다.",
                    self.id
                ));
            }
            if rule.kind == NodeKind::Event {
                can_spawn_event = true;
            }
        }
        let has_weighted_rows = fixed_rows.len() < self.map.grid_rows;
        if has_weighted_rows && self.map.weights.total() == 0 {
            return Err(format!("{}: 노드 가중치 합계가 0입니다.", self.id));
        }
        if has_weighted_rows && self.map.weights.event > 0 {
            can_spawn_event = true;
        }
        if can_spawn_event && self.events.is_empty() {
            return Err(format!("{}: 이벤트 풀이 비어 있습니다.", self.id));
        }
        for (label, pool, expected_tier) in [
            ("일반", self.normal_encounters, EncounterTier::Normal),
            ("엘리트", self.elite_encounters, EncounterTier::Elite),
            ("보스", self.boss_encounters, EncounterTier::Boss),
        ] {
            if pool.is_empty() {
                return Err(format!("{}: {label} 조우 풀이 비어 있습니다.", self.id));
            }
            for encounter in pool {
                if encounter.id.is_empty() {
                    return Err(format!("{}: 조우 ID가 비어 있습니다.", self.id));
                }
                if encounter.tier != expected_tier {
                    return Err(format!(
                        "{}: 조우 {}의 등급이 {label} 풀과 일치하지 않습니다.",
                        self.id, encounter.id
                    ));
                }
            }
        }
        if self.settings.economy_tier == 0 {
            return Err(format!("{}: 경제 티어는 1 이상이어야 합니다.", self.id));
        }
        for drop in [
            self.rewards.combat_drop,
            self.rewards.elite_drop,
            self.rewards.boss_drop,
        ] {
            for item_id in [drop.guaranteed_item, drop.bonus_item] {
                if !ITEMS.iter().any(|item| item.id == item_id) {
                    return Err(format!(
                        "{}: 등록되지 않은 보상 아이템 '{item_id}'입니다.",
                        self.id
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DungeonCatalogEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub rows: usize,
    pub normal_count: usize,
    pub elite_count: usize,
    pub boss_count: usize,
    pub boss_names: Vec<&'static str>,
    pub arbiter: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ChronicleCatalogEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub dungeon_ids: Vec<&'static str>,
    pub dungeon_names: Vec<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DungeonCatalog {
    pub dungeons: Vec<DungeonCatalogEntry>,
    pub chronicle: ChronicleCatalogEntry,
}

pub struct DungeonRegistry {
    dungeons: &'static [DungeonDefinition],
}

impl DungeonRegistry {
    pub fn try_new(dungeons: &'static [DungeonDefinition]) -> Result<Self, String> {
        if dungeons.is_empty() {
            return Err("던전 등록부가 비어 있습니다.".into());
        }
        let mut ids = BTreeSet::new();
        let mut encounter_indices: BTreeMap<usize, &'static str> = BTreeMap::new();
        let mut encounter_ids: BTreeMap<&'static str, usize> = BTreeMap::new();
        for dungeon in dungeons {
            dungeon.validate()?;
            if !ids.insert(dungeon.id) {
                return Err(format!("중복된 던전 ID입니다: {}", dungeon.id));
            }
            for encounter in dungeon.encounters() {
                if let Some(&existing_id) = encounter_indices.get(&encounter.index) {
                    if existing_id != encounter.id {
                        return Err(format!(
                            "조우 인덱스 {}에 서로 다른 ID({}, {})가 등록되었습니다.",
                            encounter.index, existing_id, encounter.id
                        ));
                    }
                } else {
                    encounter_indices.insert(encounter.index, encounter.id);
                }
                if let Some(&existing_index) = encounter_ids.get(encounter.id) {
                    if existing_index != encounter.index {
                        return Err(format!(
                            "조우 ID {}에 서로 다른 인덱스({}, {})가 등록되었습니다.",
                            encounter.id, existing_index, encounter.index
                        ));
                    }
                } else {
                    encounter_ids.insert(encounter.id, encounter.index);
                }
            }
        }
        Ok(Self { dungeons })
    }

    pub fn new(dungeons: &'static [DungeonDefinition]) -> Self {
        Self::try_new(dungeons).expect("valid dungeon registry")
    }

    pub fn all(&self) -> &'static [DungeonDefinition] {
        self.dungeons
    }

    pub fn get(&self, id: &str) -> Option<&'static DungeonDefinition> {
        self.dungeons.iter().find(|dungeon| dungeon.id == id)
    }

    pub fn by_position(&self, position: usize) -> Option<&'static DungeonDefinition> {
        self.dungeons.get(position)
    }

    pub fn chronicle_ids(&self) -> Vec<String> {
        self.dungeons
            .iter()
            .map(|dungeon| dungeon.id.to_string())
            .collect()
    }

    pub fn encounter_by_index(&self, index: usize) -> Option<&'static EncounterDefinition> {
        self.dungeons
            .iter()
            .flat_map(DungeonDefinition::encounters)
            .find(|encounter| encounter.index == index)
    }

    pub fn encounter_by_id(&self, id: &str) -> Option<&'static EncounterDefinition> {
        self.dungeons
            .iter()
            .flat_map(DungeonDefinition::encounters)
            .find(|encounter| encounter.id == id)
    }

    pub fn dungeon_for_encounter_id(&self, id: &str) -> Option<&'static DungeonDefinition> {
        self.dungeons
            .iter()
            .find(|dungeon| dungeon.encounters().any(|encounter| encounter.id == id))
    }

    pub fn all_encounters(&self) -> impl Iterator<Item = &'static EncounterDefinition> {
        self.dungeons.iter().flat_map(DungeonDefinition::encounters)
    }

    pub fn catalog(&self) -> DungeonCatalog {
        let dungeons: Vec<_> = self
            .dungeons
            .iter()
            .map(|dungeon| DungeonCatalogEntry {
                id: dungeon.id,
                name: dungeon.name,
                description: dungeon.description,
                rows: dungeon.map.grid_rows + 1,
                normal_count: dungeon.normal_encounters.len(),
                elite_count: dungeon.elite_encounters.len(),
                boss_count: dungeon.boss_encounters.len(),
                boss_names: dungeon
                    .boss_encounters
                    .iter()
                    .map(|encounter| encounter.name)
                    .collect(),
                arbiter: dungeon.settings.arbiter,
            })
            .collect();
        let chronicle = ChronicleCatalogEntry {
            id: CHRONICLE_ID,
            name: "크로니클",
            description: "출시된 모든 기본 던전을 순서대로 돌파하는 연속 원정입니다.",
            dungeon_ids: self.dungeons.iter().map(|d| d.id).collect(),
            dungeon_names: self.dungeons.iter().map(|d| d.name).collect(),
        };
        DungeonCatalog {
            dungeons,
            chronicle,
        }
    }
}

pub const BASIC_DUNGEONS: &[DungeonDefinition] =
    &[opening::DEFINITION, poly::DEFINITION, mono::DEFINITION];

pub fn registry() -> &'static DungeonRegistry {
    static REGISTRY: OnceLock<DungeonRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| DungeonRegistry::new(BASIC_DUNGEONS))
}

pub fn catalog() -> DungeonCatalog {
    registry().catalog()
}

pub fn opening() -> &'static DungeonDefinition {
    &opening::DEFINITION
}

pub fn poly() -> &'static DungeonDefinition {
    &poly::DEFINITION
}

pub fn mono() -> &'static DungeonDefinition {
    &mono::DEFINITION
}
