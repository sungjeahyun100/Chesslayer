use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MechanicsSave {
    #[serde(with = "crate::save::map")]
    pub statuses: Map<PieceId, PieceStatusSave>,
    pub rng: RngSave,
    pub relics: Vec<RelicKey>,
    #[serde(with = "crate::save::set")]
    pub used: Set<AbilityUseSave>,
    #[serde(with = "crate::save::set")]
    pub turn_used: Set<AbilityUseSave>,
    pub corpse_eaten: [u32; 2],
    pub bell_targets: [Option<PieceId>; 2],
    pub pending_draw: u32,
    pub pending_mana: i32,
    pub pending_ammo: i32,
    pub ammo: u32,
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
    pub initial_allies: u32,
    pub last_stand: bool,
    pub killed_this_turn: bool,
    pub endless: bool,
    pub choices: Vec<PendingChoiceSave>,
    pub time_stop_choices: Vec<PendingChoiceSave>,
    #[serde(with = "crate::save::set")]
    pub temporary_pieces: Set<PieceId>,
    #[serde(with = "crate::save::set")]
    pub turn_moved: Set<PieceId>,
    pub mobilization_left: u8,
    pub revenge_ready: bool,
    pub relief_ready: bool,
    pub human_wave_left: u8,
    #[serde(with = "crate::save::set")]
    pub wave_movers: Set<PieceId>,
    pub last_defense_ready: bool,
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
    pub spirit_bomb: bool,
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
    #[serde(with = "crate::save::set")]
    pub reckless: Set<PieceId>,
    #[serde(with = "crate::save::map")]
    pub aimed: Map<PieceId, u8>,
    #[serde(with = "crate::save::map")]
    pub propellant: Map<PieceId, u8>,
    pub fire_data_sharing: bool,
    #[serde(deserialize_with = "crate::save::required")]
    pub shared_target: Option<PieceId>,
    #[serde(with = "crate::save::set")]
    pub entrenched_pending: Set<PieceId>,
    #[serde(with = "crate::save::set")]
    pub entrenched_ready: Set<PieceId>,
    #[serde(with = "crate::save::set")]
    pub suppressed: Set<PieceId>,
    #[serde(with = "crate::save::map")]
    pub shot_counts: Map<PieceId, u32>,
    pub shot_hits_this_turn: u8,
    pub regular_losses: u8,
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
            spirit_bomb: self.spirit_bomb,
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
            spirit_bomb: state.spirit_bomb,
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
                let ability = ctx
                    .mode
                    .piece_catalog()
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
    pub(in crate::battle) fn export_state(&self) -> MechanicsSave {
        MechanicsSave {
            statuses: self
                .statuses
                .iter()
                .map(|(&id, status)| (id, status.export_state()))
                .collect(),
            rng: self.rng.export_state(),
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
            corpse_eaten: self.corpse_eaten,
            bell_targets: self.bell_targets,
            pending_draw: self.pending_draw,
            pending_mana: self.pending_mana,
            pending_ammo: self.pending_ammo,
            ammo: self.ammo,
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
            initial_allies: self.initial_allies as u32,
            last_stand: self.last_stand,
            killed_this_turn: self.killed_this_turn,
            endless: self.endless,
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
            mobilization_left: self.mobilization_left,
            revenge_ready: self.revenge_ready,
            relief_ready: self.relief_ready,
            human_wave_left: self.human_wave_left,
            wave_movers: self.wave_movers.iter().copied().collect(),
            last_defense_ready: self.last_defense_ready,
            shooting: ShootingSave {
                reckless: self.reckless.iter().copied().collect(),
                aimed: self.aimed.iter().map(|(&id, &value)| (id, value)).collect(),
                propellant: self
                    .propellant
                    .iter()
                    .map(|(&id, &value)| (id, value))
                    .collect(),
                fire_data_sharing: self.fire_data_sharing,
                shared_target: self.shared_target,
                entrenched_pending: self.entrenched_pending.iter().copied().collect(),
                entrenched_ready: self.entrenched_ready.iter().copied().collect(),
                suppressed: self.suppressed.iter().copied().collect(),
                shot_counts: self
                    .shot_counts
                    .iter()
                    .map(|(&id, &value)| (id, value))
                    .collect(),
                shot_hits_this_turn: self.shot_hits_this_turn,
                regular_losses: self.regular_losses,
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
        Ok(Self {
            statuses: state
                .statuses
                .into_iter()
                .map(|(id, status)| (id, PieceStatus::restore_state(status)))
                .collect(),
            rng: Rng::restore_state(state.rng),
            relics: state
                .relics
                .iter()
                .enumerate()
                .map(|(index, key)| ctx.field("relics").index(index).relic(key))
                .collect::<Result<_, _>>()?,
            used: restore_uses(state.used, &ctx.field("used"))?,
            turn_used: restore_uses(state.turn_used, &ctx.field("turn_used"))?,
            corpse_eaten: state.corpse_eaten,
            bell_targets: state.bell_targets,
            pending_draw: state.pending_draw,
            pending_mana: state.pending_mana,
            pending_ammo: state.pending_ammo,
            ammo: state.ammo,
            player_artillery: state.player_artillery,
            enemy_actions: state.enemy_actions,
            pending_enemy_blessing: state.pending_enemy_blessing,
            pending_enemy_guest_moves: state.pending_enemy_guest_moves,
            enemy_bonus_moves: state.enemy_bonus_moves,
            rounds: state.rounds,
            cell_effects,
            next_cell_effect_sequence: state.next_cell_effect_sequence,
            finished: state.finished,
            initial_allies: state.initial_allies as usize,
            last_stand: state.last_stand,
            killed_this_turn: state.killed_this_turn,
            endless: state.endless,
            choices: restore_choices(state.choices, &ctx.field("choices"))?,
            time_stop_choices: restore_choices(
                state.time_stop_choices,
                &ctx.field("time_stop_choices"),
            )?,
            temporary_pieces: state.temporary_pieces.into_iter().collect(),
            turn_moved: state.turn_moved.into_iter().collect(),
            mobilization_left: state.mobilization_left,
            revenge_ready: state.revenge_ready,
            relief_ready: state.relief_ready,
            human_wave_left: state.human_wave_left,
            wave_movers: state.wave_movers.into_iter().collect(),
            last_defense_ready: state.last_defense_ready,
            reckless: state.shooting.reckless.into_iter().collect(),
            aimed: state.shooting.aimed.into_iter().collect(),
            propellant: state.shooting.propellant.into_iter().collect(),
            fire_data_sharing: state.shooting.fire_data_sharing,
            shared_target: state.shooting.shared_target,
            entrenched_pending: state.shooting.entrenched_pending.into_iter().collect(),
            entrenched_ready: state.shooting.entrenched_ready.into_iter().collect(),
            suppressed: state.shooting.suppressed.into_iter().collect(),
            shot_counts: state.shooting.shot_counts.into_iter().collect(),
            shot_hits_this_turn: state.shooting.shot_hits_this_turn,
            regular_losses: state.shooting.regular_losses,
            reacting: Set::new(),
            search_shot_outcome: None,
            search_boss_shots: None,
            search_boss_shot_chance: None,
            search_random_index: None,
            search_random_arity: None,
        })
    }
}
