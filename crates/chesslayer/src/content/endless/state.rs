use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScalingSave {
    #[serde(with = "crate::save::u64_string")]
    pub stage: u64,
    pub extra_pieces: u32,
    pub health: i32,
    pub attack: i32,
    pub modifiers: Vec<ModifierKey>,
    #[serde(deserialize_with = "crate::save::required")]
    pub special: Option<SpecialKey>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "type")]
pub enum ModifierKey {
    IronFormation,
    EliteTroops,
    Reinforcements,
    BattleReady,
    RoyalGuard,
    ReinforcedArmor,
    Berserker,
    TacticalDoctrine,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "type")]
pub enum SpecialKey {
    ReinforcedBoss,
    ReinforcedElite,
    MixedArmy,
    DangerousFormation,
}

use super::{Modifier, Scaling};

macro_rules! modifier_keys {
    ($($name:ident),+ $(,)?) => {
        impl From<Modifier> for ModifierKey {
            fn from(value: Modifier) -> Self {
                match value { $(Modifier::$name => Self::$name),+ }
            }
        }
        impl From<ModifierKey> for Modifier {
            fn from(value: ModifierKey) -> Self {
                match value { $(ModifierKey::$name => Self::$name),+ }
            }
        }
    }
}
modifier_keys!(
    IronFormation,
    EliteTroops,
    Reinforcements,
    BattleReady,
    RoyalGuard,
    ReinforcedArmor,
    Berserker,
    TacticalDoctrine
);

impl SpecialKey {
    fn text(&self) -> &'static str {
        match self {
            Self::ReinforcedBoss => "강화 보스",
            Self::ReinforcedElite => "강화 엘리트",
            Self::MixedArmy => "복합 부대",
            Self::DangerousFormation => "위험 진형",
        }
    }
}

impl Scaling {
    pub(crate) fn export_state(&self) -> ScalingSave {
        ScalingSave {
            stage: self.stage,
            extra_pieces: self.extra_pieces as u32,
            health: self.health,
            attack: self.attack,
            modifiers: self.modifiers.iter().copied().map(Into::into).collect(),
            special: match self.special {
                "" => None,
                "강화 보스" => Some(SpecialKey::ReinforcedBoss),
                "강화 엘리트" => Some(SpecialKey::ReinforcedElite),
                "복합 부대" => Some(SpecialKey::MixedArmy),
                "위험 진형" => Some(SpecialKey::DangerousFormation),
                _ => unreachable!("registered endless special rule"),
            },
        }
    }

    pub(crate) fn restore_state(
        state: ScalingSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let modifiers: Vec<Modifier> = state.modifiers.into_iter().map(Into::into).collect();
        if modifiers
            .iter()
            .enumerate()
            .any(|(i, modifier)| modifiers[..i].contains(modifier))
            || state.stage == 0
            || state.extra_pieces > 32
            || state.health < 0
            || state.attack < 0
        {
            return Err(ctx.invalid("invalid endless encounter scaling"));
        }
        Ok(Self {
            stage: state.stage,
            extra_pieces: state.extra_pieces as usize,
            health: state.health,
            attack: state.attack,
            modifiers,
            special: state.special.as_ref().map_or("", SpecialKey::text),
        })
    }
}
