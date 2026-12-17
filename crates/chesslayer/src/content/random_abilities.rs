//! Per-instance random abilities decoupled from piece kind definitions.
use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum RandomAbilityId {
    MaxManaPlus1,
    MoveManaMinus1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RandomAbilityEffect {
    /// Adjusts the owner's maximum/turn-start mana while this piece lives on the board.
    MaxManaBonus(i32),
    /// Adjusts this specific piece's movement mana cost (clamped at 0).
    MoveManaCostDelta(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RandomAbilityDefinition {
    pub id: RandomAbilityId,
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
    pub key: &'static str,
    pub icon: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

/// Minimal example abilities provided for system verification.
/// Full catalog, rarity, drop rates, and generation timing remain undecided.
pub const ALL: &[RandomAbilityDefinition] = &[
    RandomAbilityDefinition {
        id: RandomAbilityId::MaxManaPlus1,
        key: "max_mana_plus_1",
        icon: "◈",
        name: "마나 증폭",
        description: "이 기물이 전장에 살아 있는 동안 최대 마나량이 1 증가합니다.",
        effect: RandomAbilityEffect::MaxManaBonus(1),
    },
    RandomAbilityDefinition {
        id: RandomAbilityId::MoveManaMinus1,
        key: "move_mana_minus_1",
        icon: "⚡",
        name: "신속한 행마",
        description: "이 기물의 행마 시 마나 소비량이 1 감소합니다.",
        effect: RandomAbilityEffect::MoveManaCostDelta(-1),
    },
];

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
