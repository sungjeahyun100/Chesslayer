//! Action tables are read once per round; concrete actions are chosen on the live enemy turn.

use super::legal;
use crate::{
    battle::{ENEMY, PLAYER},
    content::Rng,
    ActiveAbilityId, Battle, BattleAction, Error, Phase,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EnemyIntent {
    Move,
    Ability { ability: ActiveAbilityId },
    Wait,
}

impl EnemyIntent {
    pub fn matches(self, action: &BattleAction) -> bool {
        match (self, action) {
            (Self::Move, BattleAction::Move(_)) => true,
            (Self::Ability { ability }, BattleAction::Ability(action)) => ability == action.id,
            _ => false,
        }
    }
}

/// The boss tracks movement and stationary slots independently of the public intent type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct IntentSlot {
    pub(crate) intent: EnemyIntent,
    pub(crate) boss_movement: Option<bool>,
}

impl From<EnemyIntent> for IntentSlot {
    fn from(intent: EnemyIntent) -> Self {
        Self {
            intent,
            boss_movement: None,
        }
    }
}

impl IntentSlot {
    pub(crate) fn from_action(action: &BattleAction, boss: bool) -> Self {
        let intent = match action {
            BattleAction::Move(_) => EnemyIntent::Move,
            BattleAction::Ability(action) => EnemyIntent::Ability { ability: action.id },
        };
        Self {
            intent,
            boss_movement: boss.then(|| Battle::boss_battle_action_is_movement(action)),
        }
    }

    pub(crate) fn matches(self, action: &BattleAction) -> bool {
        self.intent.matches(action)
            && self
                .boss_movement
                .is_none_or(|movement| movement == Battle::boss_battle_action_is_movement(action))
    }

    pub(crate) fn accepts(&self, battle: &Battle, action: &BattleAction) -> bool {
        self.matches(action)
            && (self.boss_movement.is_none()
                || battle
                    .board
                    .piece_at(action.from())
                    .ok()
                    .flatten()
                    .is_some_and(|piece| piece.id == battle.boss_id))
    }
}

#[derive(Clone, Copy)]
pub(crate) enum IntentPolicy {
    // Encounter-specific tables are available for content authors.
    #[allow(dead_code)]
    Fixed(&'static [&'static [IntentSlot]]),
    #[allow(dead_code)]
    Random(&'static [WeightedIntent]),
    Uniform,
}

type IntentCondition = fn(&Battle, u32, &BTreeMap<ActiveAbilityId, u32>) -> bool;

pub(crate) struct WeightedIntent {
    pub(crate) intent: EnemyIntent,
    pub(crate) weight: u16,
    /// Extra eligibility on top of the battle's legal-action checks.
    pub(crate) condition: Option<IntentCondition>,
}

pub(crate) struct IntentSeed {
    pub(crate) run_seed: u32,
    pub(crate) battle_id: [u64; 4],
    pub(crate) round: u32,
}

impl IntentSeed {
    fn rng_for_slot(&self, slot: u8) -> Rng {
        // FNV-1a over fixed-width inputs keeps native and WASM draws identical.
        let mut seed: u64 = 0xcbf2_9ce4_8422_2325;
        for value in [u64::from(self.run_seed)]
            .into_iter()
            .chain(self.battle_id)
            .chain([u64::from(self.round), u64::from(slot)])
        {
            for byte in value.to_le_bytes() {
                seed = (seed ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        Rng::new((seed ^ (seed >> 32)) as u32)
    }
}

pub(crate) fn announce(
    battle: &Battle,
    policy: Option<IntentPolicy>,
    seed: IntentSeed,
    last_used: &BTreeMap<ActiveAbilityId, u32>,
) -> Result<Vec<IntentSlot>, Error> {
    if battle.is_time_stopped(ENEMY) {
        return Ok(vec![EnemyIntent::Wait.into()]);
    }
    if let Some(IntentPolicy::Fixed(rounds)) = policy {
        let index = seed.round.saturating_sub(1) as usize % rounds.len().max(1);
        return Ok(rounds
            .get(index)
            .map_or_else(Vec::new, |slots| slots.to_vec()));
    }
    let Some(projected) = enemy_opening(battle)? else {
        return Ok(vec![EnemyIntent::Wait.into()]);
    };
    // Reserved moves follow the base plan. The game derives them from the battle's
    // allocation so a reservation can also be reflected after the plan is drawn.
    let base_slots = projected.actions_left.saturating_sub(projected.enemy_bonus_moves());
    if policy.is_none()
        && !projected.board.cells().iter().flatten().any(|piece| {
            piece.owner == ENEMY && !projected.piece_active_abilities(*piece).is_empty()
        })
    {
        return Ok(vec![
            EnemyIntent::Move.into();
            usize::from(base_slots)
        ]);
    }

    let boss = projected.boss();
    let mut actions = legal(&projected)?;
    if boss.is_some() {
        let from = projected.piece_position(projected.boss_id).map(|(at, _)| at);
        actions.retain(|candidate| Some(candidate.action().from()) == from);
    }
    let legal_slots: BTreeSet<_> = actions
        .iter()
        .map(|action| IntentSlot::from_action(action.action(), boss.is_some()))
        .collect();
    let mut weights = Vec::new();
    if let Some(IntentPolicy::Random(table)) = policy {
        for entry in table.iter().filter(|entry| {
            entry.weight > 0
                && entry
                    .condition
                    .is_none_or(|condition| condition(&projected, seed.round, last_used))
        }) {
            if entry.intent == EnemyIntent::Wait {
                weights.push((EnemyIntent::Wait.into(), entry.weight));
            } else {
                weights.extend(
                    legal_slots
                        .iter()
                        .filter(|slot| slot.intent == entry.intent)
                        .map(|&slot| (slot, entry.weight)),
                );
            }
        }
    } else {
        weights.extend(legal_slots.into_iter().map(|slot| (slot, 1)));
    }

    let mut special_available = boss.is_some_and(|boss| !boss.special_used);
    let mut plan = Vec::with_capacity(usize::from(base_slots));
    for slot_index in 0..base_slots {
        let mut slot = draw(&weights, &mut seed.rng_for_slot(slot_index));
        if boss.is_some() {
            // Waiting also consumes a slot. Reserve the stationary slot first if no action was drawn.
            let movement = slot.boss_movement.unwrap_or(!special_available);
            special_available &= movement;
            slot.boss_movement = Some(movement);
            weights.retain(|(slot, _)| slot.boss_movement != Some(movement));
        }
        plan.push(slot);
    }
    Ok(plan)
}

fn draw(weights: &[(IntentSlot, u16)], rng: &mut Rng) -> IntentSlot {
    let mut roll = rng.index(weights.iter().map(|(_, weight)| usize::from(*weight)).sum());
    for &(slot, weight) in weights {
        let weight = usize::from(weight);
        if roll < weight {
            return slot;
        }
        roll -= weight;
    }
    EnemyIntent::Wait.into()
}

fn enemy_opening(battle: &Battle) -> Result<Option<Battle>, Error> {
    if battle.phase != Phase::Active {
        return Ok(None);
    }
    let mut projected = battle.clone();
    // Time Stop can restore dismissible player choices at the turn boundary.
    while let Some(choice) = projected.pending_choice() {
        if projected.turn != PLAYER || !choice.can_finish || projected.resolve_choice(0).is_err() {
            return Ok(None);
        }
    }
    if projected.turn == PLAYER && projected.phase == Phase::Active {
        projected.end_turn()?;
    }
    Ok((projected.phase == Phase::Active && projected.turn == ENEMY).then_some(projected))
}

pub(crate) mod state;
