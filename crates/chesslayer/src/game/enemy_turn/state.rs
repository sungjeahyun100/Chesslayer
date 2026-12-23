use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyTurnSave {
    pub round: u32,
    pub enemy_policy: EnemyPolicySave,
    #[serde(deserialize_with = "crate::save::required")]
    pub enemy_intent_policy: Option<IntentPolicyRef>,
    pub base_intents: Vec<IntentSlotSave>,
    pub enemy_intent_step: u32,
    #[serde(with = "crate::save::map")]
    pub enemy_ability_rounds: Map<ActiveKey, u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum EnemyPolicySave {
    Standard(Tier),
    TribalDictator,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "type")]
pub enum Tier {
    Normal,
    Elite,
    Boss,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntentPolicyRef {
    pub opening_royal_kind: PieceKey,
}

use super::{EnemyPolicy, Game, IntentPolicy, IntentSlot};

impl Game {
    pub(in crate::game) fn export_enemy_turn(&self) -> EnemyTurnSave {
        EnemyTurnSave {
            round: self.round,
            enemy_policy: match self.enemy_policy {
                EnemyPolicy::Standard(tier) => EnemyPolicySave::Standard(tier.into()),
                EnemyPolicy::TribalDictator => EnemyPolicySave::TribalDictator,
            },
            enemy_intent_policy: self.enemy_intent_source.map(|kind| IntentPolicyRef {
                opening_royal_kind: piece_key(kind),
            }),
            base_intents: self
                .enemy_intents
                .iter()
                .map(IntentSlot::export_state)
                .collect(),
            enemy_intent_step: self.enemy_intent_step as u32,
            enemy_ability_rounds: self
                .enemy_ability_rounds
                .iter()
                .map(|(ability, &round)| (ActiveKey(enum_key(ability)), round))
                .collect(),
        }
    }

    pub(in crate::game) fn restore_enemy_turn(
        &mut self,
        state: EnemyTurnSave,
        ctx: &RestoreContext,
    ) -> Result<(), SaveError> {
        self.round = state.round;
        self.enemy_policy = match state.enemy_policy {
            EnemyPolicySave::Standard(tier) => EnemyPolicy::Standard(tier.into()),
            EnemyPolicySave::TribalDictator => EnemyPolicy::TribalDictator,
        };
        let (source, policy) = state
            .enemy_intent_policy
            .map(|source| {
                let ctx = ctx.field("enemy_intent_policy.opening_royal_kind");
                let piece = ctx.definition(&source.opening_royal_kind)?;
                if self.phase == RunPhase::Combat && !self.uses_monopiece_intents(piece.kind) {
                    return Err(ctx.invalid("intent policies require a monopiece encounter or royal"));
                }
                let policy = piece.enemy_intents.unwrap_or(IntentPolicy::Uniform);
                Ok((piece.kind, policy))
            })
            .transpose()?
            .unzip();
        self.enemy_intent_policy = policy;
        self.enemy_intent_source = source;
        self.enemy_intents = state
            .base_intents
            .into_iter()
            .enumerate()
            .map(|(index, slot)| {
                IntentSlot::restore_state(slot, &ctx.field("base_intents").index(index))
            })
            .collect::<Result<_, _>>()?;
        self.enemy_intent_step = state.enemy_intent_step as usize;
        if self.enemy_intent_step > self.enemy_intents.len() || self.round == 0 {
            return Err(ctx.invalid("invalid enemy turn round or intent cursor"));
        }
        self.enemy_ability_rounds = state
            .enemy_ability_rounds
            .into_iter()
            .map(|(key, round)| {
                let ctx = ctx.field("enemy_ability_rounds").index(&key.0);
                if round == 0 || self.phase == RunPhase::Combat && round > self.round {
                    return Err(ctx.invalid("ability round is out of range"));
                }
                Ok((ctx.active(&key)?, round))
            })
            .collect::<Result<_, SaveError>>()?;
        if policy.is_none()
            && (!self.enemy_intents.is_empty() || !self.enemy_ability_rounds.is_empty())
        {
            return Err(ctx.invalid("enemy intent slots and history require a monopiece policy"));
        }
        Ok(())
    }
}

impl Game {
    /// Capture the board and evaluation context for one enemy recommendation.
    pub fn battle_search_request(
        &self,
        ticket: SearchTicket,
    ) -> Result<BattleSearchRequest, SaveError> {
        let ctx = SaveHeader::new().context("search", self.simulator || self.expedition_debugger)?;
        if self.phase != RunPhase::Combat
            || self.battle.phase != Phase::Active
            || self.battle.turn != crate::ENEMY
            || self.battle.pending_choice().is_some()
        {
            return Err(
                ctx.invalid("search requires an active enemy turn without a pending choice")
            );
        }
        let remaining_intents = self
            .remaining_enemy_intents()
            .map(|slots| slots.iter().map(IntentSlot::export_state).collect());
        Ok(BattleSearchRequest {
            ticket,
            battle: self.battle.export_state_with_events(Vec::new()),
            tier: self.enemy_policy.tier().into(),
            remaining_intents,
            victory_revives_roster: self.victory_revives_roster(),
        })
    }
}
