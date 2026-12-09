//! Piece status rules. Counts and freshness belong to each battle's PieceStatus.
use crate::battle::{Battle, Error};
use std::collections::BTreeMap;

pub(crate) const ARBITER_LABEL: &str = "아비터";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stacking {
    Unique,
    Add(u8),
    Refresh(u8),
}

impl Stacking {
    pub(crate) fn normalize(self, amount: u8) -> u8 {
        if amount == 0 { return 0; }
        match self {
            Self::Unique => 1,
            Self::Add(cap) | Self::Refresh(cap) => amount.min(cap),
        }
    }

    pub(crate) fn grant(self, current: u8, amount: u8) -> u8 {
        match self {
            Self::Unique => u8::from(current > 0 || amount > 0),
            Self::Add(cap) => current.saturating_add(amount).min(cap),
            Self::Refresh(value) => value,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Carry {
    BattleOnly,
    Floor(&'static str),
    Expedition(&'static str),
}

impl Carry {
    pub(crate) fn save_key(self) -> Option<&'static str> {
        match self {
            Self::BattleOnly => None,
            Self::Floor(key) | Self::Expedition(key) => Some(key),
        }
    }
}

/// Natural removal point in addition to explicit cleanse (except Ward).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Duration {
    UntilCleared,
    UntilConsumed,
    UntilTriggered,
    OwnerTurn,
    OwnerCombatStatsEnd,
    OwnerTurnsAfterGrant,
    TurnEndCountdown,
    NextAction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StatusPhase {
    BattleStart,
    TurnEnd,
    OwnerTurnStart,
    PlayerTurnStart,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Trigger {
    Phase(StatusPhase, fn(&mut Battle) -> Result<(), Error>),
    Defeat,
    CorpseMeal,
    HungerRestrictionAndMeal,
    Conscience(u8),
    ActionBudget,
    ActionRestriction,
    MoveRightsReset,
    AttackIncrease,
    AbilityCost,
    AbilityRestriction,
    IncomingHit,
    CaptureRestriction,
    Ignition,
    EndTurnAfterMove,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StatusDefinition {
    pub(crate) id: StatusId,
    pub(crate) stacking: Stacking,
    pub(crate) duration: Duration,
    pub(crate) trigger: Trigger,
    pub(crate) carry: Carry,
    pub(crate) cleansable: bool,
}

// Generate the ID and the exhaustive ordered registry from the same declarations.
macro_rules! statuses {
    ($($id:ident: $stack:expr, $duration:ident, $trigger:expr, $carry:expr, $cleanse:literal;)+) => {
        #[derive(Debug, Clone, Copy, Hash, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        #[repr(usize)]
        pub enum StatusId { $($id,)+ }
        pub(crate) const DEFINITIONS: &[StatusDefinition] = &[
            $(StatusDefinition {
                id: StatusId::$id, stacking: $stack, duration: Duration::$duration,
                trigger: $trigger, carry: $carry, cleansable: $cleanse,
            },)+
        ];
        impl StatusId {
            pub(crate) fn definition(self) -> &'static StatusDefinition {
                &DEFINITIONS[self as usize]
            }
        }
    };
}

use Carry::{BattleOnly, Expedition, Floor};
use Stacking::{Add, Refresh, Unique};
use Trigger::*;

statuses! {
    Ingredient: Unique, UntilCleared, Defeat, BattleOnly, true;
    Blessing: Unique, UntilCleared, CorpseMeal, Expedition("blessing"), true;
    Hunger: Add(3), UntilConsumed, HungerRestrictionAndMeal, Expedition("hunger"), true;
    Madness: Add(u8::MAX), UntilTriggered, Conscience(3), Expedition("madness"), true;
    Guilt: Add(u8::MAX), UntilTriggered, Conscience(2), Expedition("guilt"), true;
    Incapacitated: Add(u8::MAX), OwnerTurnsAfterGrant, ActionRestriction, Floor("incapacitated"), true;
    Pest: Refresh(3), TurnEndCountdown, Phase(StatusPhase::TurnEnd, Battle::advance_pest), BattleOnly, true;
    SpiritBomb: Unique, UntilCleared, MoveRightsReset, BattleOnly, true;
    Excited: Unique, UntilCleared, AttackIncrease, BattleOnly, true;
    CorpseBags: Add(u8::MAX), UntilConsumed, AbilityCost, BattleOnly, true;
    Agility: Add(u8::MAX), OwnerTurn, ActionBudget, BattleOnly, true;
    Weakness: Add(u8::MAX), UntilTriggered, Phase(StatusPhase::OwnerTurnStart, Battle::resolve_weakness), BattleOnly, true;
    Dining: Unique, NextAction, AbilityRestriction, BattleOnly, true;
    DeathThreshold: Unique, UntilTriggered, Phase(StatusPhase::BattleStart, Battle::trigger_death_thresholds), Expedition("death_threshold"), true;
    Ward: Unique, UntilConsumed, IncomingHit, BattleOnly, false;
    Disarmed: Unique, OwnerCombatStatsEnd, CaptureRestriction, BattleOnly, true;
    DiesNextTurn: Unique, UntilTriggered, Phase(StatusPhase::PlayerTurnStart, Battle::resolve_next_turn_deaths), BattleOnly, true;
    Explosive: Unique, UntilConsumed, Ignition, BattleOnly, true;
    Arbiter: Unique, UntilCleared, EndTurnAfterMove, BattleOnly, false;
}

pub(crate) fn resolve_phase(battle: &mut Battle, phase: StatusPhase) -> Result<(), Error> {
    for definition in DEFINITIONS {
        if let Phase(at, effect) = definition.trigger {
            if phase == at {
                let origin = crate::battle::CaptureOrigin::unattributed(crate::CaptureCause::Status);
                battle.with_capture_origin(origin, effect)?;
            }
        }
    }
    Ok(())
}

pub(crate) fn expire_floor_statuses(persistent: &mut BTreeMap<String, i32>) {
    for definition in DEFINITIONS {
        if let Floor(key) = definition.carry {
            persistent.remove(key);
        }
    }
}
