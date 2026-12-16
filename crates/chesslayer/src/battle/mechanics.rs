//! v0.3 battle rules. Movement programs remain independently defined by each piece.
pub(crate) mod choices;
mod combat;
pub(in crate::battle) use choices::state::ChoicePrompt;
mod piece_rules;
mod relics;
use relics::RelicEvent;
mod shooting;
mod status_view;
mod statuses;
pub use status_view::{VisibleStatus, VisibleStatusId};
use super::*;
use crate::content::Relic;
use crate::Effect;
use serde::Serialize;
use std::collections::VecDeque;

#[derive(Clone, Debug, Serialize)]
pub struct EffectChoice {
    pub name: String,
    pub targets: Vec<PieceId>,
    pub can_finish: bool,
}
#[derive(Clone)]
pub(in crate::battle) enum ChoiceEffect {
    Status(StatusChange),
    Ability {
        actor: Piece,
        source: Piece,
        ability: &'static AbilityDefinition,
        source_layer: LayerId,
    },
    Formation,
    Relocate(PieceId),
    ReservePawn,
    Revenge(PieceId),
    LastDefense(PieceId),
    ExtraMove,
    ExtraMoveDestination(PieceId),
}
#[derive(Clone)]
struct PendingChoice {
    prompt: ChoicePrompt,
    view: EffectChoice,
    effect: ChoiceEffect,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum StatusChange {
    Set(StatusId, u8),
    Grant(StatusId, u8),
    Reduce(StatusId, u8),
    Clear(StatusId),
}

#[derive(Clone, Default, Debug, Hash, Serialize)]
pub struct PieceStatus {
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
#[derive(Clone)]
pub(super) struct Mechanics {
    pub statuses: HashMap<PieceId, PieceStatus>,
    pub(super) rng: Rng,
    relics: Vec<Relic>,
    pub(super) used: BTreeSet<AbilityUse>,
    pub(super) turn_used: BTreeSet<AbilityUse>,
    pub(super) reacting: BTreeSet<(PieceType, AbilityId)>,
    corpse_eaten: [u32; 2],
    pub(super) pending_draw: u32,
    pub(super) pending_mana: i32,
    pub(super) pending_ammo: i32,
    pub player_artillery: bool,
    pub(super) enemy_actions: u8,
    pending_enemy_blessing: bool,
    pending_enemy_guest_moves: u8,
    pub(super) enemy_bonus_moves: u8,
    pub(super) rounds: u32,
    pub(super) cell_effects: BTreeMap<usize, Vec<CellEffectInstance>>,
    pub(super) next_cell_effect_sequence: u64,
    bell_targets: [Option<PieceId>; 2],
    finished: bool,
    initial_allies: usize,
    last_stand: bool,
    pub(super) killed_this_turn: bool,
    endless: bool,
    pub(super) ammo: u32,
    choices: VecDeque<PendingChoice>,
    time_stop_choices: VecDeque<PendingChoice>,
    pub(super) search_shot_outcome: Option<bool>,
    search_boss_shots: Option<VecDeque<bool>>,
    search_boss_shot_chance: Option<u8>,
    search_random_index: Option<usize>,
    search_random_arity: Option<usize>,
    pub(super) temporary_pieces: HashSet<PieceId>,
    mobilization_left: u8,
    revenge_ready: bool,
    relief_ready: bool,
    human_wave_left: u8,
    wave_movers: HashSet<PieceId>,
    last_defense_ready: bool,
    pub(super) reckless: HashSet<PieceId>,
    aimed: HashMap<PieceId, u8>,
    propellant: HashMap<PieceId, u8>,
    fire_data_sharing: bool,
    shared_target: Option<PieceId>,
    entrenched_pending: HashSet<PieceId>,
    entrenched_ready: HashSet<PieceId>,
    pub(super) suppressed: HashSet<PieceId>,
    shot_counts: HashMap<PieceId, u32>,
    shot_hits_this_turn: u8,
    regular_losses: u8,
    pub(super) turn_moved: HashSet<PieceId>,
}
impl Mechanics {
    const BLESSING_MOVES: u8 = 3;

    fn pending_enemy_moves(&self) -> u8 {
        u8::from(self.pending_enemy_blessing) * Self::BLESSING_MOVES + self.pending_enemy_guest_moves
    }

    pub(super) fn start_enemy_move_budget(&mut self, take_reservation: bool) {
        self.enemy_bonus_moves = if take_reservation {
            let moves = self.pending_enemy_moves().min(u8::MAX - self.enemy_actions);
            self.pending_enemy_blessing = false;
            self.pending_enemy_guest_moves = 0;
            moves
        } else {
            0
        };
    }

    pub(super) fn debug_state(&self) -> serde_json::Value {
        let ids = |set: &HashSet<PieceId>| {
            let mut result: Vec<_> = set.iter().copied().collect();
            result.sort_unstable();
            result
        };
        let statuses: BTreeMap<_, _> = self
            .statuses
            .iter()
            .map(|(id, status)| (*id, status))
            .collect();
        let enemy_move_budget = serde_json::json!({
            "pending_blessing": self.pending_enemy_blessing,
            "pending_guest_moves": self.pending_enemy_guest_moves,
            "bonus_moves": self.enemy_bonus_moves,
        });
        serde_json::json!({
            "statuses": statuses, "used": self.used, "turn_used": self.turn_used,
            "corpse_eaten": self.corpse_eaten,
            "pending_draw": self.pending_draw, "pending_mana": self.pending_mana,
            "pending_ammo": self.pending_ammo,
            "player_artillery": self.player_artillery, "enemy_actions": self.enemy_actions,
            "enemy_move_budget": enemy_move_budget,
            "rounds": self.rounds, "cell_effects": self.cell_effects,
            "bell_targets": self.bell_targets, "finished": self.finished,
            "initial_allies": self.initial_allies, "last_stand": self.last_stand,
            "killed_this_turn": self.killed_this_turn, "endless": self.endless,
            "ammo": self.ammo, "pending_choices": self.choices.iter().map(|choice| &choice.view).collect::<Vec<_>>(),
            "temporary_pieces": ids(&self.temporary_pieces),
            "mobilization_left": self.mobilization_left, "revenge_ready": self.revenge_ready,
            "relief_ready": self.relief_ready, "human_wave_left": self.human_wave_left,
            "wave_movers": ids(&self.wave_movers), "last_defense_ready": self.last_defense_ready,
            "reckless": ids(&self.reckless), "aimed": self.aimed,
            "propellant": self.propellant, "fire_data_sharing": self.fire_data_sharing,
            "shared_target": self.shared_target, "entrenched_pending": ids(&self.entrenched_pending),
            "entrenched_ready": ids(&self.entrenched_ready), "suppressed": ids(&self.suppressed),
            "shot_counts": self.shot_counts, "shot_hits_this_turn": self.shot_hits_this_turn,
            "regular_losses": self.regular_losses, "revived_once": false,
            "turn_moved": ids(&self.turn_moved),
        })
    }
    pub(super) fn search_hash(&self, h: &mut impl Hasher) {
        self.rng.hash(h);
        self.ammo.hash(h);
        self.enemy_actions.hash(h);
        self.pending_enemy_blessing.hash(h);
        self.pending_enemy_guest_moves.hash(h);
        self.enemy_bonus_moves.hash(h);
        self.rounds.hash(h);
        self.cell_effects.hash(h);
        self.bell_targets.hash(h);
        self.player_artillery.hash(h);
        self.corpse_eaten.hash(h);
        self.pending_draw.hash(h);
        self.pending_mana.hash(h);
        self.pending_ammo.hash(h);
        self.killed_this_turn.hash(h);
        self.endless.hash(h);
        self.last_stand.hash(h);
        self.relics.hash(h);
        self.mobilization_left.hash(h);
        self.revenge_ready.hash(h);
        self.relief_ready.hash(h);
        self.human_wave_left.hash(h);
        self.last_defense_ready.hash(h);
        self.fire_data_sharing.hash(h);
        self.shared_target.hash(h);
        self.shot_hits_this_turn.hash(h);
        self.regular_losses.hash(h);
        for choice in &self.time_stop_choices {
            choice.view.name.hash(h);
            choice.view.targets.hash(h);
        }
        let mut moved: Vec<_> = self.turn_moved.iter().collect();
        moved.sort();
        moved.hash(h);
        for set in [
            &self.temporary_pieces,
            &self.reckless,
            &self.entrenched_pending,
            &self.entrenched_ready,
            &self.suppressed,
            &self.wave_movers,
        ] {
            let mut ids: Vec<_> = set.iter().collect();
            ids.sort();
            ids.hash(h);
        }
        for map in [&self.aimed, &self.propellant] {
            let mut values: Vec<_> = map.iter().collect();
            values.sort_by_key(|(id, _)| **id);
            values.hash(h);
        }
        let mut counts: Vec<_> = self.shot_counts.iter().collect();
        counts.sort_by_key(|(id, _)| **id);
        counts.hash(h);
        let mut statuses: Vec<_> = self.statuses.iter().collect();
        statuses.sort_by_key(|(id, _)| **id);
        for (id, status) in statuses {
            id.hash(h);
            status.hash(h);
        }
        self.used.hash(h);
        self.turn_used.hash(h);
    }
    pub(super) fn force_search_shot(&mut self, hit: bool) {
        self.search_shot_outcome = Some(hit);
    }
    pub(super) fn force_search_boss_shots(&mut self, hits: Vec<bool>) {
        self.search_boss_shots = Some(hits.into());
        self.search_boss_shot_chance = None;
    }
    pub(super) fn take_search_boss_shot_chance(&mut self) -> Option<u8> {
        self.search_boss_shots = None;
        self.search_boss_shot_chance.take()
    }
    pub(super) fn boss_shot_hit(&mut self, chance: u8) -> bool {
        if let Some(hits) = &mut self.search_boss_shots {
            // Keep later engine randomness aligned with the live transition.
            // The search branches only replace this roll's hit/miss result.
            self.rng.index(100);
            return hits.pop_front().unwrap_or_else(|| {
                self.search_boss_shot_chance.get_or_insert(chance);
                false
            });
        }
        self.search_shot_outcome
            .take()
            .unwrap_or_else(|| self.rng.index(100) < chance as usize)
    }
    pub(super) fn force_search_random(&mut self, index: usize) {
        self.search_random_index = Some(index);
        self.search_random_arity = None;
    }
    pub(super) fn take_search_random_arity(&mut self) -> Option<usize> {
        self.search_random_index = None;
        self.search_random_arity.take()
    }
    pub(super) fn floor_one_sample(&mut self, arity: usize) -> Option<usize> {
        let index = self.search_random_index.take()?;
        self.search_random_arity = Some(arity);
        Some(index % arity)
    }
    pub(super) fn new(rng: Rng) -> Self {
        Self {
            statuses: HashMap::new(),
            rng,
            relics: vec![],
            used: BTreeSet::new(),
            turn_used: BTreeSet::new(),
            reacting: BTreeSet::new(),
            corpse_eaten: [0, 0],
            pending_draw: 0,
            pending_mana: 0,
            pending_ammo: 0,
            player_artillery: false,
            enemy_actions: 1,
            pending_enemy_blessing: false,
            pending_enemy_guest_moves: 0,
            enemy_bonus_moves: 0,
            rounds: 0,
            cell_effects: BTreeMap::new(),
            next_cell_effect_sequence: 0,
            bell_targets: [None; 2],
            finished: false,
            initial_allies: 0,
            last_stand: false,
            killed_this_turn: false,
            endless: false,
            ammo: 400,
            choices: VecDeque::new(),
            time_stop_choices: VecDeque::new(),
            search_shot_outcome: None,
            search_boss_shots: None,
            search_boss_shot_chance: None,
            search_random_index: None,
            search_random_arity: None,
            temporary_pieces: HashSet::new(),
            mobilization_left: 0,
            revenge_ready: false,
            relief_ready: false,
            human_wave_left: 0,
            wave_movers: HashSet::new(),
            last_defense_ready: false,
            reckless: HashSet::new(),
            aimed: HashMap::new(),
            propellant: HashMap::new(),
            fire_data_sharing: false,
            shared_target: None,
            entrenched_pending: HashSet::new(),
            entrenched_ready: HashSet::new(),
            suppressed: HashSet::new(),
            shot_counts: HashMap::new(),
            shot_hits_this_turn: 0,
            regular_losses: 0,
            turn_moved: HashSet::new(),
        }
    }
}
pub(super) fn distance(a: Position, b: Position) -> i32 {
    (a.file - b.file).abs().max((a.rank - b.rank).abs())
}
fn rotate45(direction: (i32, i32), steps: i32) -> (i32, i32) {
    const DIRECTIONS: [(i32, i32); 8] = [
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
    ];
    let index = DIRECTIONS
        .iter()
        .position(|&d| d == direction)
        .expect("shot direction");
    DIRECTIONS[(index as i32 + steps).rem_euclid(8) as usize]
}
fn penetration_chance(initial: u8, decay: u8, successful_hits: u8) -> u8 {
    initial.saturating_sub(decay.saturating_mul(successful_hits))
}
impl Battle {
    pub(super) fn sandbox_ally_added(&mut self) {
        self.mechanics.initial_allies = self.mechanics.initial_allies.saturating_add(1);
    }
    pub fn set_ammunition(&mut self, amount: u32) {
        self.mechanics.ammo = amount;
    }
    pub(crate) fn adjust_ammunition_stock(&mut self, owner: PlayerId, ammo: i32) -> Result<bool, Error> {
        // Only the expedition squad has a shared stock. Boss magazines are per piece.
        if owner != PLAYER {
            return Ok(false);
        }
        self.execute_effect_follow_up(EffectCommand::GrantResources { draw: 0, mana: 0, ammo })?;
        Ok(true)
    }

    pub fn take_resource_effects(&mut self) -> (u32, i32, i32) {
        (
            std::mem::take(&mut self.mechanics.pending_draw),
            std::mem::take(&mut self.mechanics.pending_mana),
            std::mem::take(&mut self.mechanics.pending_ammo),
        )
    }
    pub fn is_royal_piece(&self, id: PieceId) -> bool {
        if self.sandbox {
            return self.piece_position(id).is_some_and(|(_, piece)| {
                self.piece_catalog.is_royal(piece.kind) || piece.kind == pieces::WAREHOUSE
            });
        }
        (id == self.king_id && !self.capture_duel)
            || self.is_enemy_royal(id)
            || self.piece_position(id).is_some_and(|(_, p)| {
                if p.owner == PLAYER {
                    (p.kind == pieces::WAREHOUSE || self.piece_catalog.is_royal(p.kind))
                        && self.players.iter().all(|roster_piece| {
                            roster_piece.id != id || roster_piece.persistent.get("royal") != Some(&0)
                        })
                } else {
                    p.kind == pieces::WAREHOUSE
                }
            })
    }
    pub fn piece_position(&self, id: PieceId) -> Option<(Position, Piece)> {
        self.board.cells().iter().enumerate().find_map(|(i, p)| {
            p.filter(|p| p.id == id)
                .and_then(|p| self.board.position(i).map(|at| (at, p)))
        })
    }
    pub(super) fn living(&self, owner: PlayerId) -> Vec<(Position, Piece)> {
        self.board
            .cells()
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                p.filter(|p| p.owner == owner && p.kind != pieces::CORPSE)
                    .and_then(|p| self.board.position(i).map(|at| (at, p)))
            })
            .collect()
    }
    fn friendly_empty_cells(&self, rear_only: bool) -> Vec<PieceId> {
        self.board
            .base_cells()
            .iter()
            .enumerate()
            .filter(|(i, p)| p.is_none() && *i / 8 >= if rear_only { 6 } else { 4 })
            .map(|(i, _)| 10000 + i as PieceId)
            .collect()
    }
    pub(in crate::battle) fn spawn_reserve_pawn(&mut self, at: Position) -> Result<PieceId, Error> {
        if at.rank < 4 || !self.board.contains_base(at) || self.board.piece_at(at)?.is_some() {
            return Err(Error::IllegalAction);
        }
        let id = self
            .players
            .iter()
            .map(|p| p.id)
            .chain(self.board.cells().iter().flatten().map(|p| p.id))
            .max()
            .unwrap_or(100)
            .max(100)
            .checked_add(1)
            .ok_or(Error::InvalidSetup)?;
        self.place_summoned_pawn(id, at)?;
        self.mechanics.temporary_pieces.insert(id);
        self.emit_cell_entry(id)?;
        self.events.push(format!("예비 폰 배치: {}.", square(at)));
        Ok(id)
    }

    pub(in crate::battle) fn place_summoned_pawn(
        &mut self,
        id: PieceId,
        at: Position,
    ) -> Result<(), Error> {
        self.place_new_piece(
            at,
            Piece {
                id,
                kind: PAWN,
                owner: PLAYER,
            },
        )
    }
    /// Extra moves remaining in the current enemy turn, or reserved for the next one.
    pub(crate) fn enemy_bonus_moves(&self) -> u8 {
        if self.boss().is_some() {
            0
        } else if self.turn == ENEMY {
            self.mechanics.enemy_bonus_moves.min(self.actions_left)
        } else {
            self.mechanics.pending_enemy_moves().min(u8::MAX - self.mechanics.enemy_actions)
        }
    }

    pub(super) fn side_actions(&self, owner: PlayerId) -> u8 {
        if owner == ENEMY && self.boss().is_some() {
            return 2;
        }
        let (base, bonus) = if owner == ENEMY {
            (self.mechanics.enemy_actions, self.mechanics.enemy_bonus_moves)
        } else {
            (self.actions_per_turn, 0)
        };
        let two_actions = self.side_has_passive(owner, pieces::PassiveAbility::SecondSideAction)
            || self.bosses.keys().any(|&id| self.piece_position(id).is_some_and(|(_, piece)| piece.owner == owner));
        base.max(if two_actions { 2 } else { 1 }).saturating_add(bonus)
    }
    pub fn can_act(&self, p: Piece) -> bool {
        self.piece_definition(p.kind)
            .is_some_and(|piece| piece.can_act_on_layer(self.active_layer(p)))
            && self.status(p.id).incapacitated == 0
    }
    /// Compatibility projection for callers using the original movement protocol.
    pub fn special_actions(&self, from: Position) -> Vec<DefaultAction> {
        self.board
            .piece_at(from)
            .ok()
            .flatten()
            .map_or_else(Vec::new, |piece| {
                self.raw_special_actions(piece, from)
                    .into_iter()
                    .filter_map(|action| action.indexed_action())
                    .collect()
            })
    }
}

pub(crate) mod state;

#[cfg(test)]
mod tests;
