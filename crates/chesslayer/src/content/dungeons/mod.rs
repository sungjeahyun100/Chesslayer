//! Authored encounter groups retained for battle tools.
use crate::content::encounters::{EncounterDefinition, EncounterTier};
use crate::map::NodeKind;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

mod mono;
mod opening;
mod poly;

pub const OPENING_ID: &str = opening::ID;
pub const POLY_ID: &str = poly::ID;
pub const MONO_ID: &str = mono::ID;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DungeonSettings {
    pub arbiter: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct DungeonDefinition {
    pub id: &'static str,
    pub normal_encounters: &'static [EncounterDefinition],
    pub elite_encounters: &'static [EncounterDefinition],
    pub boss_encounters: &'static [EncounterDefinition],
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
        if self.id.is_empty() {
            return Err("조우 그룹 ID가 비어 있습니다.".into());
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
        Ok(())
    }
}

pub struct DungeonRegistry {
    dungeons: &'static [DungeonDefinition],
}

impl DungeonRegistry {
    pub fn try_new(dungeons: &'static [DungeonDefinition]) -> Result<Self, String> {
        if dungeons.is_empty() {
            return Err("조우 그룹 등록부가 비어 있습니다.".into());
        }
        let mut ids = BTreeSet::new();
        let mut encounter_indices: BTreeMap<usize, &'static str> = BTreeMap::new();
        let mut encounter_ids: BTreeMap<&'static str, usize> = BTreeMap::new();
        for dungeon in dungeons {
            dungeon.validate()?;
            if !ids.insert(dungeon.id) {
                return Err(format!("중복된 조우 그룹 ID입니다: {}", dungeon.id));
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
        Self::try_new(dungeons).expect("valid authored encounter registry")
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


}

pub const BASIC_DUNGEONS: &[DungeonDefinition] =
    &[opening::DEFINITION, poly::DEFINITION, mono::DEFINITION];

pub fn registry() -> &'static DungeonRegistry {
    static REGISTRY: OnceLock<DungeonRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| DungeonRegistry::new(BASIC_DUNGEONS))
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
