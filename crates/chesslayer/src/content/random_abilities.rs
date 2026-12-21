//! Per-instance random abilities decoupled from piece kind definitions.
use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum RandomAbilityId {
    // Existing GameSave IDs omit the underscore before the number.
    #[serde(alias = "max_mana_plus_1")]
MaxManaPlus1,
    #[serde(alias = "move_mana_minus_1")]
    MoveManaMinus1,
    #[serde(rename = "move_mana_plus_3")]
    MoveManaPlus3,
    #[serde(rename = "move_mana_plus_2")]
    MoveManaPlus2,
    #[serde(rename = "move_mana_plus_1")]
    MoveManaPlus1,
    #[serde(rename = "move_mana_minus_2")]
    MoveManaMinus2,
    #[serde(rename = "move_mana_minus_3")]
    MoveManaMinus3,
    #[serde(rename = "attack_plus_1")]
    AttackPlus1,
    #[serde(rename = "attack_plus_2")]
    AttackPlus2,
    #[serde(rename = "health_plus_1")]
    HealthPlus1,
    #[serde(rename = "health_plus_2")]
    HealthPlus2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RandomAbilityCategory {
    MaxMana,
    MoveManaCost,
    Attack,
    Health,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RandomAbilityEffect {
    /// Adjusts the owner's maximum/turn-start mana while this piece lives on the board.
    MaxManaBonus(i32),
    /// Adjusts this specific piece's movement mana cost (clamped at 0).
    MoveManaCostDelta(i32),
    AttackBonus(i32),
    HealthBonus(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RandomAbilityDefinition {
    pub id: RandomAbilityId,
    pub category: RandomAbilityCategory,
    pub key: &'static str,
    pub icon: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub effect: RandomAbilityEffect,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RandomAbilityView {
    pub id: RandomAbilityId,
    pub category: RandomAbilityCategory,
    pub key: &'static str,
    pub icon: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

pub const ALL: &[RandomAbilityDefinition] = &[
    RandomAbilityDefinition {
        id: RandomAbilityId::MaxManaPlus1,
        category: RandomAbilityCategory::MaxMana,
        key: "max_mana_plus_1",
        icon: "◈",
        name: "마나 증폭 (+1)",
        description: "이 기물이 전장에 살아 있는 동안 최대 마나량이 1 증가합니다.",
        effect: RandomAbilityEffect::MaxManaBonus(1),
    },
    RandomAbilityDefinition {
        id: RandomAbilityId::MoveManaMinus1,
        category: RandomAbilityCategory::MoveManaCost,
        key: "move_mana_minus_1",
        icon: "⚡",
        name: "신속한 행마 (-1)",
        description: "이 기물의 행마 시 마나 소비량이 1 감소합니다.",
        effect: RandomAbilityEffect::MoveManaCostDelta(-1),
    },
    RandomAbilityDefinition {
        id: RandomAbilityId::MoveManaPlus3,
        category: RandomAbilityCategory::MoveManaCost,
        key: "move_mana_plus_3",
        icon: "▼",
        name: "무거운 행마 (+3)",
        description: "이 기물의 행마 시 마나 소비량이 3 증가합니다 (페널티).",
        effect: RandomAbilityEffect::MoveManaCostDelta(3),
    },
    RandomAbilityDefinition {
        id: RandomAbilityId::MoveManaPlus2,
        category: RandomAbilityCategory::MoveManaCost,
        key: "move_mana_plus_2",
        icon: "▼",
        name: "무거운 행마 (+2)",
        description: "이 기물의 행마 시 마나 소비량이 2 증가합니다 (페널티).",
        effect: RandomAbilityEffect::MoveManaCostDelta(2),
    },
    RandomAbilityDefinition {
        id: RandomAbilityId::MoveManaPlus1,
        category: RandomAbilityCategory::MoveManaCost,
        key: "move_mana_plus_1",
        icon: "▼",
        name: "무거운 행마 (+1)",
        description: "이 기물의 행마 시 마나 소비량이 1 증가합니다 (페널티).",
        effect: RandomAbilityEffect::MoveManaCostDelta(1),
    },
    RandomAbilityDefinition {
        id: RandomAbilityId::MoveManaMinus2,
        category: RandomAbilityCategory::MoveManaCost,
        key: "move_mana_minus_2",
        icon: "⚡",
        name: "신속한 행마 (-2)",
        description: "이 기물의 행마 시 마나 소비량이 2 감소합니다.",
        effect: RandomAbilityEffect::MoveManaCostDelta(-2),
    },
    RandomAbilityDefinition {
        id: RandomAbilityId::MoveManaMinus3,
        category: RandomAbilityCategory::MoveManaCost,
        key: "move_mana_minus_3",
        icon: "⚡",
        name: "신속한 행마 (-3)",
        description: "이 기물의 행마 시 마나 소비량이 3 감소합니다.",
        effect: RandomAbilityEffect::MoveManaCostDelta(-3),
    },
    RandomAbilityDefinition {
        id: RandomAbilityId::AttackPlus1,
        category: RandomAbilityCategory::Attack,
        key: "attack_plus_1",
        icon: "⚔",
        name: "공격력 증가 (+1)",
        description: "이 기물의 공격력이 1 증가합니다.",
        effect: RandomAbilityEffect::AttackBonus(1),
    },
    RandomAbilityDefinition {
        id: RandomAbilityId::AttackPlus2,
        category: RandomAbilityCategory::Attack,
        key: "attack_plus_2",
        icon: "⚔",
        name: "공격력 증가 (+2)",
        description: "이 기물의 공격력이 2 증가합니다.",
        effect: RandomAbilityEffect::AttackBonus(2),
    },
    RandomAbilityDefinition {
        id: RandomAbilityId::HealthPlus1,
        category: RandomAbilityCategory::Health,
        key: "health_plus_1",
        icon: "♥",
        name: "체력 증가 (+1)",
        description: "이 기물의 최대 체력과 시작 체력이 1 증가합니다.",
        effect: RandomAbilityEffect::HealthBonus(1),
    },
    RandomAbilityDefinition {
        id: RandomAbilityId::HealthPlus2,
        category: RandomAbilityCategory::Health,
        key: "health_plus_2",
        icon: "♥",
        name: "체력 증가 (+2)",
        description: "이 기물의 최대 체력과 시작 체력이 2 증가합니다.",
        effect: RandomAbilityEffect::HealthBonus(2),
    },
];

pub(crate) fn move_mana_delta(abilities: &[RandomAbilityId]) -> i32 {
    abilities
        .iter()
        .map(|ability| match ability.definition().effect {
            RandomAbilityEffect::MoveManaCostDelta(delta) => delta,
            RandomAbilityEffect::MaxManaBonus(_)
            | RandomAbilityEffect::AttackBonus(_)
            | RandomAbilityEffect::HealthBonus(_) => 0,
        })
        .sum()
}

pub(crate) fn attack_bonus(abilities: &[RandomAbilityId]) -> i32 {
    abilities
        .iter()
        .filter_map(|ability| match ability.definition().effect {
            RandomAbilityEffect::AttackBonus(bonus) => Some(bonus),
            _ => None,
        })
        .sum()
}

pub(crate) fn health_bonus(abilities: &[RandomAbilityId]) -> i32 {
    abilities
        .iter()
        .filter_map(|ability| match ability.definition().effect {
            RandomAbilityEffect::HealthBonus(bonus) => Some(bonus),
            _ => None,
        })
        .sum()
}

pub(crate) fn reroll(
    previous: &[RandomAbilityId],
    rng: &mut super::Rng,
) -> Option<Vec<RandomAbilityId>> {
    if ALL.is_empty() {
        return None;
    }
    let count = previous.len().max(1).min(ALL.len());
    let avoid_previous = count == 1 && ALL.len() > 1;
    let mut candidates: Vec<_> = ALL
        .iter()
        .map(|definition| definition.id)
        .filter(|id| !avoid_previous || !previous.contains(id))
        .collect();
    rng.shuffle(&mut candidates);
    candidates.truncate(count);
    Some(candidates)
}

impl RandomAbilityId {
    pub fn definition(self) -> &'static RandomAbilityDefinition {
        ALL.iter()
            .find(|def| def.id == self)
            .expect("all RandomAbilityId variants are registered in ALL")
    }

    pub fn key(self) -> &'static str {
        self.definition().key
    }

    pub fn from_key(key: &str) -> Option<Self> {
        ALL.iter().find(|def| def.key == key).map(|def| def.id)
    }

    pub fn view(self) -> RandomAbilityView {
        self.definition().into()
    }
}

impl From<&RandomAbilityDefinition> for RandomAbilityView {
    fn from(def: &RandomAbilityDefinition) -> Self {
        Self {
            id: def.id,
            category: def.category,
            key: def.key,
            icon: def.icon,
            name: def.name,
            description: def.description,
        }
    }
}

impl From<RandomAbilityId> for RandomAbilityView {
    fn from(id: RandomAbilityId) -> Self {
        id.view()
    }
}

/// Policy hook isolating undecided random ability generation rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RandomAbilityPolicy {
    pub enabled: bool,
    pub max_per_piece: usize,
}
