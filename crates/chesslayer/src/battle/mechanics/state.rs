use crate::save::*;
use serde::{Deserialize, Serialize};

/// Battle-owned counters and piece identities, separate from the run's relic inventory.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelicState {
    pub battery_used: bool,
    pub leaps_used: u8,
    #[serde(with = "crate::save::set")]
    pub leap_discount: Set<PieceId>,
    #[serde(with = "crate::save::map")]
    pub ambush_paths: Map<PieceId, Vec<Cell>>,
    #[serde(with = "crate::save::set")]
    pub banner_pawns: Set<PieceId>,
    pub banner_mana: u32,
    #[serde(with = "crate::save::set")]
    pub split_pawns: Set<PieceId>,
    #[serde(with = "crate::save::map")]
    pub frenzy: Map<PieceId, u8>,
    #[serde(with = "crate::save::set")]
    pub frenzy_awarded: Set<PieceId>,
    #[serde(with = "crate::save::set")]
    pub phantom_rooks: Set<PieceId>,
    #[serde(deserialize_with = "crate::save::required")]
    pub free_rook: Option<PieceId>,
    pub reinforcement_turns: u8,
    pub early_reinforcement: bool,
    pub exiled: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MechanicsSave {
    #[serde(with = "crate::save::map")]
    pub statuses: Map<PieceId, PieceStatusSave>,
    pub rng: RngSave,
    pub relics: Vec<RelicKey>,
    pub relic_state: RelicState,
    #[serde(with = "crate::save::set")]
    pub used: Set<AbilityUseSave>,
    #[serde(with = "crate::save::set")]
    pub turn_used: Set<AbilityUseSave>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ability_cooldowns: Vec<AbilityCooldownSave>,
    pub corpse_eaten: [u32; 2],
    pub bell_targets: [Option<PieceId>; 2],
    pub pending_mana: i32,
    pub player_artillery: bool,
    pub enemy_actions: u8,
    pub pending_enemy_blessing: bool,
    pub pending_enemy_guest_moves: u8,
    pub enemy_bonus_moves: u8,
    pub rounds: u32,
    #[serde(with = "crate::save::map")]
    pub cell_effects: Map<Cell, Vec<CellEffectSave>>,
    #[serde(with = "crate::save::u64_string")]
    pub next_cell_effect_sequence: u64,
    pub finished: bool,
    pub choices: Vec<PendingChoiceSave>,
    pub time_stop_choices: Vec<PendingChoiceSave>,
    #[serde(with = "crate::save::set")]
    pub temporary_pieces: Set<PieceId>,
    #[serde(with = "crate::save::set")]
    pub turn_moved: Set<PieceId>,
    pub shooting: ShootingSave,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PieceStatusSave {
    pub hatch_turns_remaining: u8,
    pub ingredient: bool,
    pub blessing: bool,
    pub hunger: u8,
    pub madness: u8,
    pub guilt: u8,
    pub incapacitated: u8,
    pub incapacitated_fresh: bool,
    pub pest: u8,
    pub excited: bool,
    pub corpse_bags: u8,
    pub weakness: u8,
    pub dining: bool,
    pub death_threshold: bool,
    pub explosive: bool,
    pub arbiter: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShootingSave {
    #[serde(with = "crate::save::map")]
    pub shot_counts: Map<PieceId, u32>,
    pub shot_hits_this_turn: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbilityCooldownSave {
    pub piece_id: PieceId,
    pub ability: ActiveKey,
    pub remaining: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum AbilityUseSave {
    Piece(PieceId, AbilityKey),
    Active(PieceId, ActiveKey),
    Relic(RelicKey, AbilityKey),
}

use super::PieceStatus;

impl PieceStatus {
    pub(super) fn export_state(&self) -> PieceStatusSave {
        PieceStatusSave {
            hatch_turns_remaining: self.hatch_turns_remaining,
            ingredient: self.ingredient,
            blessing: self.blessing,
            hunger: self.hunger,
            madness: self.madness,
            guilt: self.guilt,
            incapacitated: self.incapacitated,
            incapacitated_fresh: self.incapacitated_fresh,
            pest: self.pest,
            excited: self.excited,
            corpse_bags: self.corpse_bags,
            weakness: self.weakness,
            dining: self.dining,
            death_threshold: self.death_threshold,
            explosive: self.explosive,
            arbiter: self.arbiter,
        }
    }

    pub(super) fn restore_state(state: PieceStatusSave) -> Self {
        Self {
            hatch_turns_remaining: state.hatch_turns_remaining,
            ingredient: state.ingredient,
            blessing: state.blessing,
            hunger: state.hunger,
            madness: state.madness,
            guilt: state.guilt,
            incapacitated: state.incapacitated,
            incapacitated_fresh: state.incapacitated_fresh,
            pest: state.pest,
            excited: state.excited,
            corpse_bags: state.corpse_bags,
            weakness: state.weakness,
            dining: state.dining,
            death_threshold: state.death_threshold,
            explosive: state.explosive,
            arbiter: state.arbiter,
        }
    }
}

use super::{AbilityUse, CellEffectInstance, Mechanics, PendingChoice, Rng};
use crate::content::relics::RelicEffect;

impl AbilityUse {
    fn export_state(self) -> AbilityUseSave {
        match self {
            Self::Piece(id, ability) => AbilityUseSave::Piece(id, ability.0.into()),
            Self::Active(id, ability) => AbilityUseSave::Active(id, ActiveKey(enum_key(ability))),
            Self::Relic(relic, ability) => {
                AbilityUseSave::Relic(RelicKey(enum_key(relic)), ability.0.into())
            }
        }
    }

    fn restore_state(state: AbilityUseSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
        Ok(match state {
            AbilityUseSave::Piece(id, key) => {
                let ability = crate::content::pieces::registry()
                    .battle_definitions()
                    .find_map(|piece| {
                        piece
                            .abilities
                            .iter()
                            .chain(
                                piece
                                    .layers
                                    .iter()
                                    .flat_map(|layer| layer.abilities.unwrap_or_default()),
                            )
                            .find(|ability| ability.id.0 == key.0)
                            .map(|ability| ability.id)
                    })
                    .ok_or_else(|| ctx.missing("piece_abilities", key.0))?;
                Self::Piece(id, ability)
            }
            AbilityUseSave::Active(id, key) => Self::Active(id, ctx.active(&key)?),
            AbilityUseSave::Relic(key, ability) => {
                let relic = ctx.relic(&key)?;
                let id = relic
                    .effects()
                    .iter()
                    .find_map(|effect| match effect {
                        RelicEffect::Reaction(reaction) if reaction.id.0 == ability.0 => {
                            Some(reaction.id)
                        }
                        _ => None,
                    })
                    .ok_or_else(|| ctx.missing("relic_abilities", ability.0))?;
                Self::Relic(relic, id)
            }
        })
    }
}

impl Mechanics {
    pub(in crate::battle) fn validate_relic_state(
        &self,
        board: &crate::Board,
        roster: &Set<PieceId>,
        ctx: &RestoreContext,
    ) -> Result<(), SaveError> {
        use crate::content::Relic::*;
        let s = &self.relic_state;
        if s.leaps_used > 2 || s.leap_discount.len() > usize::from(s.leaps_used)
            || s.split_pawns.len() > 4 || s.exiled > 2
            || s.reinforcement_turns >= if s.early_reinforcement { 3 } else { 5 }
            || s.early_reinforcement && !s.phantom_rooks.is_empty()
            || s.banner_mana > 64
            || s.frenzy.values().any(|&moves| moves > 2)
            || s.frenzy.keys().chain(&s.frenzy_awarded).collect::<Set<_>>().len() > 3
        {
            return Err(ctx.invalid("invalid relic counter"));
        }
        for (relic, active) in [
            (AlekhineBattery, s.battery_used),
            (FrontlineLeap, s.leaps_used != 0),
            (IrregularAmbush, !s.ambush_paths.is_empty()),
            (DesperationBanner, !s.banner_pawns.is_empty() || s.banner_mana != 0),
            (CellDivision, !s.split_pawns.is_empty()),
            (VanguardFrenzy, !s.frenzy.is_empty() || !s.frenzy_awarded.is_empty()),
            (PhantomReinforcements, s.early_reinforcement || s.reinforcement_turns != 0 || !s.phantom_rooks.is_empty()),
            (DressCode, s.exiled != 0),
        ] {
            if active && !self.relics.contains(&relic) {
                return Err(ctx.invalid("state requires an equipped relic"));
            }
        }
        if !s.split_pawns.is_disjoint(&s.phantom_rooks)
            || s.split_pawns.iter().chain(&s.phantom_rooks)
                .any(|id| !self.temporary_pieces.contains(id) || roster.contains(id))
            || s.free_rook.is_some_and(|id| !s.phantom_rooks.contains(&id))
        {
            return Err(ctx.invalid("invalid temporary relic piece"));
        }
        for (&id, path) in &s.ambush_paths {
            let ctx = ctx.field("ambush_paths").index(id);
            let mut previous = board.cells().iter().position(|cell| {
                cell.is_some_and(|p| p.id == id && p.owner == crate::ENEMY)
            }).and_then(crate::battle_position).ok_or_else(|| ctx.reference(id))?;
            let mut direction = None;
            for &cell in path.iter().rev() {
                let at = ctx.position(cell, board.cells().len())?;
                let step = (at.file - previous.file, at.rank - previous.rank);
                if step.0.abs() + step.1.abs() != 1 || direction.is_some_and(|d| d != step) {
                    return Err(ctx.invalid("invalid ambush path"));
                }
                direction = Some(step);
                previous = at;
            }
            if direction.is_none() {
                return Err(ctx.invalid("empty ambush path"));
            }
        }
        Ok(())
    }

    pub(in crate::battle) fn export_state(&self) -> MechanicsSave {
        MechanicsSave {
            statuses: self
                .statuses
                .iter()
                .map(|(&id, status)| (id, status.export_state()))
                .collect(),
            rng: self.rng.export_state(),
            relic_state: self.relic_state.clone(),
            relics: self
                .relics
                .iter()
                .map(|relic| RelicKey(enum_key(relic)))
                .collect(),
            used: self
                .used
                .iter()
                .map(|use_key| use_key.export_state())
                .collect(),
            turn_used: self
                .turn_used
                .iter()
                .map(|use_key| use_key.export_state())
                .collect(),
            ability_cooldowns: self
                .ability_cooldowns
                .iter()
                .map(|(&(piece_id, ability), &remaining)| AbilityCooldownSave {
                    piece_id,
                    ability: ActiveKey(enum_key(ability)),
                    remaining,
                })
                .collect(),
            corpse_eaten: self.corpse_eaten,
            bell_targets: self.bell_targets,
            pending_mana: self.pending_mana,
            player_artillery: self.player_artillery,
            enemy_actions: self.enemy_actions,
            pending_enemy_blessing: self.pending_enemy_blessing,
            pending_enemy_guest_moves: self.pending_enemy_guest_moves,
            enemy_bonus_moves: self.enemy_bonus_moves,
            rounds: self.rounds,
            cell_effects: self
                .cell_effects
                .iter()
                .map(|(&cell, effects)| {
                    (
                        cell as u8,
                        effects
                            .iter()
                            .map(CellEffectInstance::export_state)
                            .collect(),
                    )
                })
                .collect(),
            next_cell_effect_sequence: self.next_cell_effect_sequence,
            finished: self.finished,
            choices: self
                .choices
                .iter()
                .map(PendingChoice::export_state)
                .collect(),
            time_stop_choices: self
                .time_stop_choices
                .iter()
                .map(PendingChoice::export_state)
                .collect(),
            temporary_pieces: self.temporary_pieces.iter().copied().collect(),
            turn_moved: self.turn_moved.iter().copied().collect(),
            shooting: ShootingSave {
                shot_counts: self
                    .shot_counts
                    .iter()
                    .map(|(&id, &value)| (id, value))
                    .collect(),
                shot_hits_this_turn: self.shot_hits_this_turn,
            },
        }
    }

    pub(in crate::battle) fn restore_state(
        state: MechanicsSave,
        cells: usize,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let max_guest_moves = crate::content::pieces::eternal_guest::REWARDED_MEALS;
        if state.pending_enemy_guest_moves > max_guest_moves
            || u32::from(state.pending_enemy_guest_moves)
                > state.corpse_eaten[usize::from(crate::ENEMY)]
        {
            return Err(ctx
                .field("pending_enemy_guest_moves")
                .invalid("invalid number of reserved guest moves"));
        }
        let max_bonus = (max_guest_moves + Self::BLESSING_MOVES).min(u8::MAX - state.enemy_actions);
        if state.enemy_bonus_moves > max_bonus {
            return Err(ctx
                .field("enemy_bonus_moves")
                .invalid("invalid enemy move allocation"));
        }
        let restore_choices = |choices: Vec<PendingChoiceSave>, ctx: &RestoreContext| {
            choices
                .into_iter()
                .enumerate()
                .map(|(index, choice)| PendingChoice::restore_state(choice, &ctx.index(index)))
                .collect::<Result<_, _>>()
        };
        let restore_uses = |uses: Set<AbilityUseSave>, ctx: &RestoreContext| {
            uses.into_iter()
                .enumerate()
                .map(|(index, used)| AbilityUse::restore_state(used, &ctx.index(index)))
                .collect::<Result<_, _>>()
        };
        let mut sequences = Set::new();
        let mut cell_effects = Map::new();
        for (cell, effects) in state.cell_effects {
            let ctx = ctx.field("cell_effects").index(cell);
            ctx.position(cell, cells)?;
            let effects = effects
                .into_iter()
                .enumerate()
                .map(|(index, effect)| {
                    let ctx = ctx.index(index);
                    if effect.sequence >= state.next_cell_effect_sequence {
                        return Err(ctx
                            .field("sequence")
                            .invalid("sequence has not been issued"));
                    }
                    if !sequences.insert(effect.sequence) {
                        return Err(ctx.field("sequence").duplicate(effect.sequence));
                    }
                    CellEffectInstance::restore_state(effect, &ctx)
                })
                .collect::<Result<_, _>>()?;
            cell_effects.insert(usize::from(cell), effects);
        }
        let mut ability_cooldowns = Map::new();
        for (index, entry) in state.ability_cooldowns.into_iter().enumerate() {
            let entry_ctx = ctx.field("ability_cooldowns").index(index);
            if entry.remaining == 0 {
                return Err(entry_ctx
                    .field("remaining")
                    .invalid("cooldown remaining must be greater than zero"));
            }
            let ability = entry_ctx.field("ability").active(&entry.ability)?;
            if ability_cooldowns
                .insert((entry.piece_id, ability), entry.remaining)
                .is_some()
            {
                return Err(entry_ctx.duplicate(format!("{}:{:?}", entry.piece_id, ability)));
            }
        }
        Ok(Self {
            statuses: state
                .statuses
                .into_iter()
                .map(|(id, status)| (id, PieceStatus::restore_state(status)))
                .collect(),
            rng: Rng::restore_state(state.rng),
            relic_state: state.relic_state,
            relics: state
                .relics
                .iter()
                .enumerate()
                .map(|(index, key)| ctx.field("relics").index(index).relic(key))
                .collect::<Result<_, _>>()?,
            used: restore_uses(state.used, &ctx.field("used"))?,
            turn_used: restore_uses(state.turn_used, &ctx.field("turn_used"))?,
            ability_cooldowns,
            corpse_eaten: state.corpse_eaten,
            bell_targets: state.bell_targets,
            pending_mana: state.pending_mana,
            player_artillery: state.player_artillery,
            enemy_actions: state.enemy_actions,
            pending_enemy_blessing: state.pending_enemy_blessing,
            pending_enemy_guest_moves: state.pending_enemy_guest_moves,
            enemy_bonus_moves: state.enemy_bonus_moves,
            rounds: state.rounds,
            cell_effects,
            next_cell_effect_sequence: state.next_cell_effect_sequence,
            finished: state.finished,
            choices: restore_choices(state.choices, &ctx.field("choices"))?,
            time_stop_choices: restore_choices(
                state.time_stop_choices,
                &ctx.field("time_stop_choices"),
            )?,
            temporary_pieces: state.temporary_pieces.into_iter().collect(),
            turn_moved: state.turn_moved.into_iter().collect(),
            shot_counts: state.shooting.shot_counts.into_iter().collect(),
            shot_hits_this_turn: state.shooting.shot_hits_this_turn,
            reacting: Set::new(),
            search_shot_outcome: None,
            search_boss_shots: None,
            search_boss_shot_chance: None,
            search_random_index: None,
            search_random_arity: None,
        })
    }
}
