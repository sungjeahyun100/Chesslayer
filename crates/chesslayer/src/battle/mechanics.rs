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
#[cfg(test)]
use crate::ActionStep;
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
#[cfg(test)]
#[test]
fn pistol_and_rifle_accuracy_keep_existing_ranges() {
    let from = Position::new(4, 0);
    let mut battle = Battle::sandbox().unwrap();
    battle
        .sandbox_place(1, pieces::PISTOL_INFANTRY, ENEMY, from)
        .unwrap();
    let scenarios = [
        (
            pieces::PISTOL_INFANTRY,
            [(1, Some(100)), (2, Some(95)), (7, Some(70))],
        ),
        (
            pieces::MACHINE_GUN_DRONE,
            [(1, Some(90)), (4, Some(75)), (5, None)],
        ),
        (
            pieces::GRENADE_LAUNCHER_DRONE,
            [(1, Some(90)), (4, Some(75)), (5, None)],
        ),
        (pieces::RIFLEMAN, [(1, Some(95)), (6, Some(70)), (7, None)]),
    ];
    for (kind, shots) in scenarios {
        battle.sandbox_change_kind(from, kind).unwrap();
        for (rank, chance) in shots {
            assert_eq!(battle.hit_chance(from, Position::new(4, rank)), chance);
        }
    }
}
impl Battle {
    pub(super) fn sandbox_ally_added(&mut self) {
        self.mechanics.initial_allies = self.mechanics.initial_allies.saturating_add(1);
    }
    pub fn set_ammunition(&mut self, amount: u32) {
        self.mechanics.ammo = amount;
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
        if self.boss.is_some() {
            0
        } else if self.turn == ENEMY {
            self.mechanics.enemy_bonus_moves.min(self.actions_left)
        } else {
            self.mechanics.pending_enemy_moves().min(u8::MAX - self.mechanics.enemy_actions)
        }
    }

    pub(super) fn side_actions(&self, owner: PlayerId) -> u8 {
        if owner == ENEMY {
            if self.boss.is_some() {
                2
            } else {
                self.mechanics.enemy_actions.saturating_add(self.mechanics.enemy_bonus_moves)
            }
        } else {
            self.actions_per_turn
        }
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

#[cfg(test)]
mod smoke {
    use super::*;
    fn fixture(kind: PieceType) -> Battle {
        let mut roster = Battle::standard_roster();
        roster.retain(|p| p.id == 1 || p.id == 5);
        roster[0].kind = kind;
        roster[0].position = Some(Position::new(3, 4));
        Battle::new(BattleStart {
            players: roster,
            encounter: Encounter {
                enemies: vec![
                    EnemyPiece {
                        id: 101,
                        kind: PAWN,
                        position: Position::new(3, 3),
                    },
                    EnemyPiece {
                        id: 100,
                        kind: KING,
                        position: Position::new(7, 0),
                    },
                ],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        })
        .unwrap()
    }
    #[test]
    fn meal_relics_keep_independent_turn_and_battle_limits() {
        let mut battle = fixture(ROOK);
        let relics = [
            Relic::SmilingMask,
            Relic::GoldenTray,
            Relic::EmptyGoblet,
            Relic::CarnivalFlare,
            Relic::TornMenu,
        ];
        battle.configure_relics(&relics);
        battle.configure_relics(&relics);
        assert_eq!(battle.status(101).hunger, 1);

        battle.eat_corpse(1).unwrap();
        assert_eq!(battle.pending_choice().unwrap().targets, [101]);
        battle.resolve_choice(101).unwrap();
        battle.eat_corpse(1).unwrap();
        assert!(battle.pending_choice().is_none());
        assert_eq!(battle.take_resource_effects(), (0, 4, 0));
        assert_eq!(battle.status(101).hunger, 2);

        battle.end_turn().unwrap();
        battle.end_turn().unwrap();
        battle.eat_corpse(1).unwrap();
        assert!(battle.pending_choice().is_none());
        assert_eq!(battle.take_resource_effects(), (0, 3, 0));
        assert_eq!(battle.status(101).hunger, 2);
    }

    #[test]
    fn hungry_follower_and_upgrades_do_not_jump_over_named_families() {
        let from = Position::new(3, 4);
        let beyond = Position::new(3, 2);
        for kind in [
            pieces::HUNGRY_FOLLOWER,
            pieces::GLUTTON_FOLLOWER,
            pieces::INVITING_FOLLOWER,
        ] {
            let mut b = fixture(kind);
            b.board
                .set_piece(
                    Position::new(3, 3),
                    Some(Piece {
                        id: 101,
                        kind: pieces::TOAST_LORD,
                        owner: ENEMY,
                    }),
                )
                .unwrap();
            assert!(
                !b.legal_actions(from)
                    .unwrap()
                    .iter()
                    .any(|a| a.first.move_to == beyond),
                "kind {kind} must not leap"
            );
        }
    }
    #[test]
    fn named_families_jump_over_hungry_follower_and_upgrades() {
        let from = Position::new(3, 4);
        for kind in [
            pieces::INTOXICATED_PRIEST,
            pieces::FEAST_PRIEST,
            pieces::LOCUST_HIGH_PRIEST,
            pieces::HUNGER_PRIEST,
            pieces::BUTCHER_CART,
            pieces::FUNERAL_CART,
            pieces::SLAUGHTER_CART,
            pieces::FEAST_CART,
            pieces::MASKED_LADY,
            pieces::RED_LADY,
            pieces::BANQUET_LADY,
            pieces::INVITING_LADY,
            pieces::TOAST_LORD,
            pieces::ECSTATIC_LORD,
            pieces::ETERNAL_GUEST,
        ] {
            let diagonal = matches!(
                kind,
                pieces::INTOXICATED_PRIEST
                    | pieces::FEAST_PRIEST
                    | pieces::LOCUST_HIGH_PRIEST
                    | pieces::HUNGER_PRIEST
            );
            let blocker = if diagonal {
                Position::new(4, 3)
            } else {
                Position::new(3, 3)
            };
            let beyond = if diagonal {
                Position::new(5, 2)
            } else {
                Position::new(3, 2)
            };
            for follower in [
                pieces::HUNGRY_FOLLOWER,
                pieces::GLUTTON_FOLLOWER,
                pieces::INVITING_FOLLOWER,
            ] {
                let mut b = Battle::sandbox().unwrap();
                b.sandbox_place(1, kind, PLAYER, from).unwrap();
                b.sandbox_place(2, follower, PLAYER, blocker).unwrap();
                let action = b
                    .sandbox_actions(from)
                    .unwrap()
                    .into_iter()
                    .find(|a| a.first.move_to == beyond)
                    .unwrap_or_else(|| panic!("kind {kind} must jump over follower {follower}"));
                b.sandbox_apply_action(&action).unwrap();
                assert_eq!(b.board.piece_at(blocker).unwrap().unwrap().kind, follower);

                let mut enemy = Battle::sandbox().unwrap();
                enemy.sandbox_place(1, kind, PLAYER, from).unwrap();
                enemy.sandbox_place(2, follower, ENEMY, blocker).unwrap();
                assert!(
                    !enemy
                        .sandbox_actions(from)
                        .unwrap()
                        .iter()
                        .any(|a| a.first.move_to == beyond),
                    "kind {kind} must not jump over enemy follower {follower}"
                );
            }
        }
        for kind in [
            pieces::FRENZIED_DANCER,
            pieces::MASKED_DANCER,
            pieces::ECSTATIC_DANCER,
            pieces::TEMPTING_DANCER,
        ] {
            let mut b = Battle::sandbox().unwrap();
            b.sandbox_place(1, kind, PLAYER, from).unwrap();
            b.sandbox_place(2, pieces::HUNGRY_FOLLOWER, PLAYER, Position::new(3, 3))
                .unwrap();
            assert!(b
                .sandbox_actions(from)
                .unwrap()
                .iter()
                .any(|a| a.first.move_to == Position::new(4, 2)));
        }
    }
    #[test]
    fn follower_jump_still_respects_other_blockers_and_can_capture_after_landing() {
        let from = Position::new(3, 4);
        let mut b = Battle::sandbox().unwrap();
        b.sandbox_place(1, pieces::BUTCHER_CART, PLAYER, from)
            .unwrap();
        b.sandbox_place(2, pieces::HUNGRY_FOLLOWER, PLAYER, Position::new(3, 3))
            .unwrap();
        b.sandbox_place(3, pieces::PAWN, ENEMY, Position::new(3, 2))
            .unwrap();
        let capture = b
            .sandbox_actions(from)
            .unwrap()
            .into_iter()
            .find(|a| a.first.move_to == Position::new(3, 2))
            .unwrap();
        b.sandbox_apply_action(&capture).unwrap();
        assert_eq!(
            b.board.piece_at(Position::new(3, 3)).unwrap().unwrap().kind,
            pieces::HUNGRY_FOLLOWER
        );
        assert_eq!(
            b.board.piece_at(Position::new(3, 2)).unwrap().unwrap().kind,
            pieces::BUTCHER_CART
        );

        let mut blocked = fixture(pieces::BUTCHER_CART);
        assert!(!blocked
            .legal_actions(from)
            .unwrap()
            .iter()
            .any(|a| a.first.move_to == Position::new(3, 2)));
        blocked.board.set_piece(Position::new(3, 3), None).unwrap();
        blocked
            .board
            .set_piece(
                Position::new(3, 2),
                Some(Piece {
                    id: 102,
                    kind: pieces::HUNGRY_FOLLOWER,
                    owner: ENEMY,
                }),
            )
            .unwrap();
        blocked
            .board
            .set_piece(
                Position::new(3, 3),
                Some(Piece {
                    id: 101,
                    kind: pieces::PAWN,
                    owner: PLAYER,
                }),
            )
            .unwrap();
        assert!(!blocked
            .legal_actions(from)
            .unwrap()
            .iter()
            .any(|a| a.first.move_to == Position::new(3, 1)));
    }
    #[test]
    fn funeral_cart_keeps_its_corpse_passage_when_jumping_a_follower() {
        let from = Position::new(3, 4);
        let mut b = Battle::sandbox().unwrap();
        b.sandbox_place(1, pieces::FUNERAL_CART, PLAYER, from)
            .unwrap();
        b.board
            .set_piece(
                Position::new(3, 3),
                Some(Piece {
                    id: 3,
                    kind: pieces::CORPSE,
                    owner: 2,
                }),
            )
            .unwrap();
        b.sandbox_place(2, pieces::HUNGRY_FOLLOWER, PLAYER, Position::new(3, 2))
            .unwrap();
        assert!(b
            .sandbox_actions(from)
            .unwrap()
            .iter()
            .any(|a| a.first.move_to == Position::new(3, 1)));
    }
    #[test]
    fn lord_jump_ends_on_the_square_after_the_follower() {
        let from = Position::new(3, 4);
        let mut b = Battle::sandbox().unwrap();
        b.sandbox_place(1, pieces::TOAST_LORD, PLAYER, from)
            .unwrap();
        b.sandbox_place(2, pieces::HUNGRY_FOLLOWER, PLAYER, Position::new(3, 3))
            .unwrap();
        let actions = b.sandbox_actions(from).unwrap();
        assert!(actions
            .iter()
            .any(|a| a.first.move_to == Position::new(3, 2)));
        assert!(!actions
            .iter()
            .any(|a| a.first.move_to == Position::new(3, 1)));
    }
    #[test]
    fn glutton_receives_one_move_right_per_corpse_without_negative_effects() {
        let mut b = fixture(pieces::GLUTTON_FOLLOWER);
        b.eat_corpse(1).unwrap();
        b.eat_corpse(1).unwrap();
        assert_eq!(b.stats(1).move_rights, 2);
        let mut dancer = fixture(pieces::ECSTATIC_DANCER);
        dancer.eat_corpse(1).unwrap();
        assert_eq!(dancer.stats(1).move_rights, 2);
        assert_eq!(dancer.status(1).madness + dancer.status(1).guilt, 0);
    }
    #[test]
    fn lady_can_make_enemy_pawn_a_corpse() {
        let mut b = fixture(pieces::MASKED_LADY);
        let from = Position::new(3, 4);
        let to = Position::new(3, 3);
        let action = b
            .legal_actions(from)
            .unwrap()
            .into_iter()
            .find(|a| a.first.effect == Effect::Catch && a.first.take == to)
            .unwrap();
        b.apply_piece_action(&action).unwrap();
        assert_eq!(b.board.piece_at(to).unwrap().unwrap().kind, pieces::CORPSE);
    }
    #[test]
    fn once_per_turn_ability_is_spent_only_by_the_actor_that_resolved_it() {
        let mut battle = Battle::sandbox().unwrap();
        let first = Position::new(3, 4);
        let second = Position::new(5, 4);
        let warded = Position::new(3, 3);
        let shared = Position::new(4, 3);
        battle
            .sandbox_place(1, pieces::MASKED_LADY, PLAYER, first)
            .unwrap();
        battle
            .sandbox_place(2, pieces::RED_LADY, PLAYER, second)
            .unwrap();
        battle.sandbox_place(3, PAWN, ENEMY, warded).unwrap();
        battle.sandbox_place(4, PAWN, ENEMY, shared).unwrap();
        battle.grant_ward(3).unwrap();

        let sacrifice = |from, target| {
            BattleAction::Ability(AbilityAction {
                from,
                id: ActiveAbilityId::Sacrifice,
                targets: vec![target],
                copied_kind: None,
            })
        };
        let first_use = sacrifice(first, warded);
        let repeated_use = sacrifice(first, shared);
        let other_actor = sacrifice(second, shared);
        battle.sandbox_apply_battle_action(&first_use).unwrap();
        assert!(battle
            .sandbox_battle_actions(first)
            .unwrap()
            .contains(&first_use));
        battle.sandbox_apply_battle_action(&first_use).unwrap();

        assert!(!battle
            .sandbox_battle_actions(first)
            .unwrap()
            .contains(&repeated_use));
        assert_eq!(
            battle.sandbox_apply_battle_action(&repeated_use),
            Err(Error::IllegalAction)
        );
        assert!(battle
            .sandbox_battle_actions(second)
            .unwrap()
            .contains(&other_actor));

        battle.sandbox_progress_effects().unwrap();
        battle.sandbox_apply_battle_action(&repeated_use).unwrap();
    }
    #[test]
    fn spirit_bomb_carries_move_rights_across_turns() {
        use crate::{
            cards::{resolve_selection, Card, CardCombat, CardResources},
            content::cards::CardSelection,
        };

        let mut b = fixture(pieces::ROOK);
        b.enable_card_movement();
        b.configure_mana(ManaPolicy {
            initial: CardKind::SpiritBomb.definition().cost,
            turn_start: ManaRecovery::Reset(crate::content::BASE_MANA),
        });
        b.grant_move_rights(1, 2).unwrap();
        let mut cards = CardCombat {
            hand: vec![Card {
                id: 1,
                kind: CardKind::SpiritBomb,
            }],
            ..CardCombat::default()
        };
        let mut resources = CardResources {
            rng: &mut Rng::new(0),
            gold: None,
            ammo: None,
        };
        resolve_selection(
            &mut b,
            &mut cards,
            &mut resources,
            1,
            &CardSelection::default(),
        )
        .unwrap()
        .finish_turn(&mut b, &mut cards)
        .unwrap();
        b.end_turn().unwrap();
        b.end_turn().unwrap();
        assert_eq!(b.stats(1).move_rights, 2);
    }
    #[test]
    fn removals_preserve_the_current_action_budget_and_their_limiter_rules() {
        let mut battle = fixture(ROOK);
        battle.grant_limiter(1).unwrap();
        battle.grant_ward(1).unwrap();
        battle.set_health(1, 5, 5);
        let actions_left = battle.actions_left;

        let mut area = battle.clone();
        assert_eq!(area.remove_nonroyals(&[1]), Ok(1));
        assert!(!area.limiter.contains_key(&1));
        assert_eq!(area.actions_left, actions_left);

        assert_eq!(
            battle.execute_effect(EffectCommand::ForceRemove { targets: &[1] }),
            Ok(EffectOutcome::Removed(1))
        );
        assert!(battle.piece_position(1).is_none());
        assert!(!battle.has_ward(1));
        assert_eq!(battle.limiter.get(&1).unwrap().moves_left, 3);
        assert_eq!(battle.actions_left, actions_left);
    }
    #[test]
    fn cleansing_recounts_only_remaining_actions_of_the_active_side() {
        let mut b = fixture(ROOK);
        b.grant_limiter(1).unwrap();
        b.grant_limiter(101).unwrap();
        let king_at = b.piece_position(5).unwrap().0;
        let step = b
            .legal_actions(king_at)
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        b.apply_piece_action(&step).unwrap();
        b.mechanics.pending_enemy_blessing = true;
        assert_eq!(b.actions_left, 3);

        for (target, remaining, has_limiter) in [(101, 3, true), (1, 0, false), (5, 0, false)] {
            b.execute_effect(EffectCommand::ClearStatuses { target })
                .unwrap();
            assert_eq!(b.actions_left, remaining);
            assert_eq!(b.limiter_turn, has_limiter);
            assert_eq!(b.normal_actions_used, 1);
            assert_eq!(b.turn, PLAYER);
            assert!(b.mechanics.pending_enemy_blessing);
        }
    }
    #[test]
    fn follower_last_rank_chooses_a_nonroyal_enemy_to_remove() {
        let mut b = fixture(pieces::PROCESSION_FOLLOWER);
        let from = Position::new(3, 1);
        let actor = b.board.piece_at(Position::new(3, 4)).unwrap().unwrap();
        b.board.set_piece(Position::new(3, 4), None).unwrap();
        b.board.set_piece(from, Some(actor)).unwrap();
        let action = b
            .legal_actions(from)
            .unwrap()
            .into_iter()
            .find(|a| a.first.move_to == Position::new(3, 0))
            .unwrap();
        b.apply_piece_action(&action).unwrap();
        let choice = b.pending_choice().unwrap();
        assert_eq!(choice.targets, vec![101]);
        b.resolve_choice(101).unwrap();
        assert!(b.piece_position(101).is_none());
        assert_eq!(
            b.piece_position(1).unwrap().1.kind,
            pieces::PROCESSION_FOLLOWER
        );
    }
    #[test]
    fn corpse_throw_creates_plague_and_entry_applies_both_statuses() {
        let mut b = fixture(pieces::SLAUGHTER_CART);
        b.mechanics.statuses.entry(1).or_default().corpse_bags = 1;
        b.mechanics.enemy_actions = 2;
        let from = Position::new(3, 4);
        let to = Position::new(4, 4);
        let enemy_from = Position::new(4, 3);
        let enemy = b.board.piece_at(Position::new(3, 3)).unwrap().unwrap();
        b.board.set_piece(Position::new(3, 3), None).unwrap();
        b.board.set_piece(enemy_from, Some(enemy)).unwrap();
        let action = b
            .legal_actions(from)
            .unwrap()
            .into_iter()
            .find(|a| a.first.effect == Effect::Catch && a.first.take == to)
            .unwrap();
        b.apply_piece_action(&action).unwrap();
        assert_eq!(b.status(1).corpse_bags, 0);
        assert_eq!(
            b.plague_cells()
                .iter()
                .find(|(at, _)| *at == to)
                .map(|(_, n)| *n),
            Some(2)
        );
        let entry = b
            .legal_actions(enemy_from)
            .unwrap()
            .into_iter()
            .find(|a| a.first.move_to == to)
            .unwrap();
        b.apply_piece_action(&entry).unwrap();
        assert!(b.status(enemy.id).ingredient);
        assert_eq!(b.status(enemy.id).pest, 3);
    }
    #[test]
    fn pest_expiry_on_enemy_royal_finishes_battle_immediately() {
        let mut b = fixture(pieces::ROOK);
        b.mechanics.statuses.entry(100).or_default().pest = 1;
        b.end_turn().unwrap();
        assert!(b.piece_position(100).is_none());
        assert_eq!(b.phase, Phase::Finished);
        assert!(matches!(b.result, GameResult::Win { winner: PLAYER, .. }));
    }
    #[test]
    fn repeated_piece_setup_preserves_consumed_starting_bonuses() {
        let mut battle = fixture(pieces::SHADOW_COMMANDER);
        battle.configure_relics(&[]);
        let actions = battle.actions_left;
        assert!(battle.wards.remove(&1));
        battle.configure_relics(&[]);
        assert_eq!(battle.actions_left, actions);
        assert!(!battle.wards.contains(&1));
    }

    #[test]
    fn hunger_priest_queues_move_rights_before_the_selected_enemy_status() {
        let mut battle = fixture(pieces::HUNGER_PRIEST);
        battle.mechanics.statuses.entry(101).or_default().hunger = 2;
        battle.eat_corpse(1).unwrap();
        assert!(battle.pending_choice().unwrap().targets.contains(&5));
        battle.resolve_choice(5).unwrap();
        assert_eq!(battle.stats(5).move_rights, 1);
        assert_eq!(battle.pending_choice().unwrap().targets, vec![101]);

        // A previously queued priest choice follows the recorded ID after removal.
        battle.force_remove(&[101]).unwrap();
        battle.resolve_choice(101).unwrap();
        assert_eq!(battle.status(101).hunger, 1);
        assert!(battle.pending_choice().is_none());
    }

    #[test]
    fn ordinary_lord_marks_both_sides_as_ingredients_without_blessing() {
        let mut b = fixture(pieces::ROOK);
        b.board
            .set_piece(
                Position::new(3, 3),
                Some(Piece {
                    id: 101,
                    kind: pieces::TOAST_LORD,
                    owner: ENEMY,
                }),
            )
            .unwrap();
        b.configure_relics(&[]);
        assert!(b.status(1).ingredient);
        assert!(b.status(101).ingredient);
        assert!(!b.status(1).blessing);
        assert!(!b.status(101).blessing);
    }
    #[test]
    fn incapacitation_keeps_its_full_stack_on_the_application_turn() {
        let mut b = fixture(pieces::ROOK);
        b.execute_effect(EffectCommand::ChangeStatus {
            target: 1,
            change: StatusChange::Grant(StatusId::Incapacitated, 3),
        })
        .unwrap();
        b.end_turn().unwrap();
        assert_eq!(b.status(1).incapacitated, 3);
        b.end_turn().unwrap();
        b.end_turn().unwrap();
        assert_eq!(b.status(1).incapacitated, 2);
    }
    #[test]
    fn ingredient_capture_stays_then_corpse_capture_ends_turn_after_effects() {
        let mut b = fixture(ROOK);
        b.mechanics.statuses.entry(101).or_default().ingredient = true;
        b.mechanics.statuses.entry(1).or_default().blessing = true;
        let from = Position::new(3, 4);
        let to = Position::new(3, 3);
        let a = b
            .legal_actions(from)
            .unwrap()
            .into_iter()
            .find(|a| a.first.move_to == to)
            .unwrap();
        b.apply_piece_action(&a).unwrap();
        assert_eq!(b.board.piece_at(from).unwrap().unwrap().id, 1);
        assert_eq!(b.board.piece_at(to).unwrap().unwrap().kind, pieces::CORPSE);
        assert_eq!(b.board.piece_at(to).unwrap().unwrap().owner, 2);
        assert_eq!(b.capture_records().len(), 1);
        assert_eq!(b.capture_records()[0].victim_id, 101);
        b.end_turn().unwrap();
        b.mechanics.statuses.entry(1).or_default().hunger = 3;
        let actions = b.legal_actions(from).unwrap();
        assert!(actions.iter().all(|a| a.first.take == to));
        b.apply_piece_action(&actions[0]).unwrap();
        assert_eq!(b.board.piece_at(to).unwrap().unwrap().id, 1);
        assert_eq!(b.status(1).hunger, 0);
        assert_eq!(b.mechanics.corpse_eaten[0], 1);
        assert_eq!(b.capture_records().len(), 1);
        assert_eq!(b.turn, ENEMY);
    }
    #[test]
    fn blessing_yields_mana_or_one_reservation_per_enemy_turn() {
        let mut b = fixture(ROOK);
        for id in [1, 101] {
            let status = b.mechanics.statuses.entry(id).or_default();
            status.blessing = true;
            status.hunger = 2;
        }
        b.eat_corpse(1).unwrap();
        b.eat_corpse(1).unwrap();
        assert_eq!(b.take_resource_effects(), (0, 2, 0));
        assert_eq!(b.actions_left, 1);
        b.end_turn().unwrap();
        b.eat_corpse(101).unwrap();
        b.eat_corpse(101).unwrap();
        assert_eq!(b.actions_left, 1);
        for id in [1, 101] {
            let status = b.status(id);
            assert_eq!((status.hunger, status.madness, status.guilt), (0, 0, 0));
        }

        let mut without_reward = b.clone();
        without_reward.mechanics.pending_enemy_blessing = false;
        assert_ne!(b.search_hash(), without_reward.search_hash());
        b.end_turn().unwrap();
        assert_eq!(b.enemy_bonus_moves(), 3);
        b.end_turn().unwrap();
        assert_eq!(b.enemy_bonus_moves(), 3);
        assert_eq!(b.actions_left, 4);
        assert!(!b.mechanics.pending_enemy_blessing);

        b.end_turn().unwrap();
        b.end_turn().unwrap();
        assert_eq!(b.enemy_bonus_moves(), 0);
        assert_eq!(b.actions_left, 1);
    }
    #[test]
    fn conscience_and_hunger_persist_once() {
        let mut b = fixture(ROOK);
        b.execute_effect(EffectCommand::ChangeStatus {
            target: 1,
            change: StatusChange::Grant(StatusId::Guilt, 2),
        })
        .unwrap();
        assert!(b.status(1).incapacitated > 0);
        assert!(b.legal_actions(Position::new(3, 4)).unwrap().is_empty());
        b.mechanics.statuses.entry(1).or_default().hunger = 1;
        b.finish_persistent_statuses();
        b.finish_persistent_statuses();
        let out = b.outcome();
        let p = out.iter().find(|p| p.id == 1).unwrap();
        assert_eq!(p.persistent.get("hunger"), Some(&2));
        assert_eq!(p.persistent.get("incapacitated"), Some(&1));
        let mut b = fixture(ROOK);
        b.execute_effect(EffectCommand::ChangeStatus {
            target: 1,
            change: StatusChange::Grant(StatusId::Madness, 3),
        })
        .unwrap();
        assert_eq!(b.piece_position(1).unwrap().1.owner, ENEMY);
        assert!(b.status(1).blessing);
        assert_eq!(b.status(1).madness, 0);
    }
    #[test]
    fn status_grants_refresh_cap_and_cleanse_without_spending_a_ward() {
        let mut b = fixture(ROOK);
        for (id, amount) in [
            (StatusId::Ward, 1),
            (StatusId::Pest, 3),
            (StatusId::Hunger, 2),
        ] {
            for _ in 0..2 {
                b.execute_effect(EffectCommand::ChangeStatus {
                    target: 1,
                    change: StatusChange::Grant(id, amount),
                })
                .unwrap();
            }
        }
        assert_eq!(b.status(1).pest, 3);
        assert_eq!(b.status(1).hunger, 3);
        assert_eq!(
            b.outcome()
                .iter()
                .find(|p| p.id == 1)
                .unwrap()
                .persistent
                .get("hunger"),
            Some(&3)
        );
        b.execute_effect(EffectCommand::ClearStatuses { target: 1 })
            .unwrap();
        assert!(b.has_ward(1));
        assert_eq!(b.status(1).pest, 0);
        assert!(!b
            .outcome()
            .iter()
            .find(|p| p.id == 1)
            .unwrap()
            .persistent
            .contains_key("hunger"));
    }

    #[test]
    fn shooting_requires_and_spends_ammunition_without_moving() {
        let mut b = fixture(pieces::RIFLEMAN);
        b.force_search_shot(true);
        b.grant_ward(101).unwrap();
        let from = Position::new(3, 4);
        b.set_ammunition(0);
        assert!(b.special_actions(from).is_empty());
        b.set_ammunition(1);
        let shot = b
            .special_actions(from)
            .into_iter()
            .find(|a| a.first.effect == Effect::Catch && a.first.take == Position::new(3, 3))
            .unwrap();
        b.set_ammunition(0);
        assert_eq!(b.apply_piece_action(&shot), Err(Error::IllegalAction));
        assert_eq!(b.turn, PLAYER);
        b.set_ammunition(1);
        b.apply_piece_action(&shot).unwrap();
        assert_eq!(b.board.piece_at(from).unwrap().unwrap().id, 1);
        assert_eq!(b.take_resource_effects().2, -1);
        assert!(matches!(
            b.combat_events.last(),
            Some(CombatEvent::ActionResolved {
                action_id: ActionId::Ability(ActiveAbilityId::Shoot),
                result: ActionResult::Ward,
                targets,
                ..
            }) if targets == &[(Position::new(3, 3), Some(101))]
        ));
        assert!(!b.has_ward(101));
        assert_eq!(
            b.board.piece_at(Position::new(3, 3)).unwrap().unwrap().kind,
            PAWN
        );
    }
    #[test]
    fn weakness_follows_the_recorded_cross_squad_upgrade_path() {
        let mut battle = fixture(pieces::SNIPER);
        battle
            .players
            .iter_mut()
            .find(|p| p.id == 1)
            .unwrap()
            .upgrades = vec!["rifleman".into(), "sniper".into()];
        battle.mechanics.statuses.entry(1).or_default().weakness = 2;
        battle.start_mechanics_turn().unwrap();
        assert_eq!(battle.piece_position(1).unwrap().1.kind, BISHOP);
        let owned = battle.players.iter().find(|p| p.id == 1).unwrap();
        assert!(owned.upgrades.is_empty());
        assert!(battle.piece_catalog().is_infantry(pieces::SNIPER));
        assert!(!battle.piece_catalog().is_infantry(BISHOP));
    }
    #[test]
    fn eternal_guest_grants_the_first_three_corpse_bonuses_on_either_side() {
        for owner in [PLAYER, ENEMY] {
            let mut players = Battle::standard_roster();
            for p in &mut players {
                if p.id != 5 {
                    p.position = None;
                }
            }
            if owner == PLAYER {
                players[4].kind = pieces::ETERNAL_GUEST;
            }
            let mut battle = Battle::new(BattleStart {
                players,
                encounter: Encounter {
                    enemies: vec![EnemyPiece {
                        id: 100,
                        kind: if owner == ENEMY {
                            pieces::ETERNAL_GUEST
                        } else {
                            KING
                        },
                        position: Position::new(4, 0),
                    }],
                    royal_id: 100,
                    additional_royal_ids: vec![],
                },
            })
            .unwrap();
            let guest = if owner == PLAYER { 5 } else { 100 };
            battle.configure_relics(&[]);
            battle.turn = owner;
            for n in 1..=4 {
                battle.eat_corpse(guest).unwrap();
                if owner == PLAYER {
                    assert_eq!(battle.take_resource_effects(), (0, if n <= 3 { 2 } else { 1 }, 0));
                } else {
                    assert!(battle.mechanics.pending_enemy_blessing);
                    assert_eq!(battle.mechanics.pending_enemy_guest_moves, n.min(3));
                }
            }
        }
    }
    #[test]
    fn arbiter_ends_only_successful_moves_after_follow_up_choices_in_live_play_and_search() {
        let from = Position::new(0, 4);
        let target = Position::new(0, 6);
        let royal = Position::new(4, 0);
        let mut battle = Battle::with_options(
            BattleStart {
                players: Battle::standard_roster(),
                encounter: Encounter {
                    enemies: vec![
                        EnemyPiece {
                            id: 100,
                            kind: pieces::TYPHOON_KING,
                            position: royal,
                        },
                        EnemyPiece {
                            id: 101,
                            kind: ROOK,
                            position: from,
                        },
                    ],
                    royal_id: 100,
                    additional_royal_ids: vec![],
                },
            },
            BattleOptions {
                actions_per_turn: 3,
                arbiter: true,
                ..BattleOptions::default()
            },
            &mut Rng::new(19),
        )
        .unwrap();
        assert!(battle.status(100).arbiter && battle.status(101).arbiter);
        assert!(battle.status(5).arbiter);

        let mut ally = battle.clone();
        ally.enable_card_movement();
        let ally_at = Position::new(1, 5);
        let ally_id = ally.spawn_pawn(ally_at).unwrap();
        assert!(ally.status(ally_id).arbiter);
        ally.grant_move_rights(ally_id, 2).unwrap();
        let quiet = ally
            .generated_battle_actions(ally_at)
            .unwrap()
            .into_iter()
            .find(|candidate| candidate.action().destination() == Position::new(1, 4))
            .unwrap();
        let projected = quiet.project(None, None, 0).unwrap();
        let mut live = ally.clone();
        live.apply_battle_action(&quiet.into_action()).unwrap();
        assert_eq!(live.turn, ENEMY);
        assert_eq!(live.search_hash(), projected.search_hash());

        let mut winning = ally.clone();
        let royal_target = Position::new(2, 4);
        winning
            .relocate_pieces_with_cell_effects(&[(royal, royal_target)])
            .unwrap();
        let win = winning
            .generated_battle_actions(ally_at)
            .unwrap()
            .into_iter()
            .find(|candidate| candidate.action().destination() == royal_target)
            .unwrap()
            .into_action();
        winning.apply_battle_action(&win).unwrap();
        assert_eq!((winning.phase, winning.turn), (Phase::Finished, PLAYER));

        ally.mechanics.human_wave_left = 1;
        let capture = ally
            .generated_battle_actions(ally_at)
            .unwrap()
            .into_iter()
            .find(|candidate| candidate.action().destination() == from)
            .unwrap();
        let mut projected = capture.project(None, None, 0).unwrap();
        ally.apply_battle_action(&capture.into_action()).unwrap();
        assert!(ally.piece_position(101).is_none());
        assert_eq!((ally.turn, ally.stats(ally_id).move_rights), (PLAYER, 1));
        for after_choice in [PLAYER, ENEMY] {
            let choice = ally.pending_choice().unwrap();
            assert!(!choice.can_finish);
            ally.resolve_choice(choice.targets[0]).unwrap();
            projected.resolve_choice(choice.targets[0]).unwrap();
            assert_eq!(ally.turn, after_choice);
            assert_eq!(ally.search_hash(), projected.search_hash());
        }
        assert!(ally.pending_choice().is_none());

        let summon_at = Position::new(7, 3);
        let summoned = Piece {
            id: 102,
            kind: PAWN,
            owner: ENEMY,
        };
        battle.place_new_piece(summon_at, summoned).unwrap();
        battle
            .execute_effect(EffectCommand::ClearStatuses {
                target: summoned.id,
            })
            .unwrap();
        let statuses = battle.visible_statuses(summoned.id);
        assert_eq!(statuses.len(), 1);
        assert_eq!(statuses[0].id, VisibleStatusId::Status(StatusId::Arbiter));
        assert_eq!(statuses[0].stacks, 1);

        battle.end_turn().unwrap();
        let budget = battle.actions_left;
        assert!(budget > 1);
        assert_eq!(
            battle.apply_piece_action(&DefaultAction::one(ActionStep::new(
                from,
                Position::new(1, 5),
                Position::new(1, 5),
                Effect::Move,
            ))),
            Err(Error::IllegalAction)
        );
        assert_eq!((battle.turn, battle.actions_left), (ENEMY, budget));
        assert!(battle
            .select_and_apply_battle_action(|_| Ok(None))
            .unwrap()
            .is_none());
        assert_eq!((battle.turn, battle.actions_left), (ENEMY, budget));

        let quiet = battle
            .generated_battle_actions(summon_at)
            .unwrap()
            .into_iter()
            .find(|candidate| matches!(candidate.action(), BattleAction::Move(_)))
            .unwrap();
        let projected = quiet.project(None, None, 0).unwrap();
        let move_action = quiet.into_action();
        let mut live = battle.clone();
        live.apply_battle_action(&move_action).unwrap();
        assert_eq!(live.turn, PLAYER);
        assert!(live.status(summoned.id).arbiter);
        assert_eq!(live.search_hash(), projected.search_hash());

        let mut relocated = battle.clone();
        let forced_destination = Position::new(7, 4);
        relocated
            .relocate_pieces_with_cell_effects(&[(summon_at, forced_destination)])
            .unwrap();
        assert_eq!(
            relocated.piece_position(summoned.id).unwrap().0,
            forced_destination
        );
        assert_eq!((relocated.turn, relocated.actions_left), (ENEMY, budget));

        let mut special = battle.clone();
        let ability = special
            .generated_battle_actions(royal)
            .unwrap()
            .into_iter()
            .find(|candidate| {
                matches!(candidate.action(), BattleAction::Ability(a)
                if a.id == ActiveAbilityId::KingReposition)
            })
            .unwrap()
            .into_action();
        special.apply_battle_action(&ability).unwrap();
        assert_eq!((special.turn, special.actions_left), (ENEMY, budget - 1));

        let victim = battle.board.piece_at(target).unwrap().unwrap();
        let mut warded = battle.clone();
        warded.grant_ward(victim.id).unwrap();
        let capture = battle
            .generated_battle_actions(from)
            .unwrap()
            .into_iter()
            .find(|candidate| candidate.action().destination() == target)
            .unwrap()
            .into_action();
        warded.apply_battle_action(&capture).unwrap();
        assert_eq!((warded.turn, warded.actions_left), (ENEMY, budget - 1));
        assert!(warded.piece_position(victim.id).is_some());

        let mut survived = battle.clone();
        survived.stats_mut(victim.id).health = 3;
        survived.apply_battle_action(&capture).unwrap();
        assert_eq!((survived.turn, survived.actions_left), (ENEMY, budget - 1));
        assert!(survived.piece_position(victim.id).is_some());

        battle.mechanics.relief_ready = true;
        let candidate = battle
            .generated_battle_actions(from)
            .unwrap()
            .into_iter()
            .find(|candidate| candidate.action() == &capture)
            .unwrap();
        let mut projected = candidate.project(None, None, 0).unwrap();
        battle.apply_battle_action(&capture).unwrap();
        assert_eq!(battle.search_hash(), projected.search_hash());
        assert!(battle.piece_position(victim.id).is_none());
        assert_eq!((battle.turn, battle.actions_left), (ENEMY, budget - 1));

        let choice = battle.pending_choice().unwrap();
        assert!(!choice.can_finish);
        assert!(battle.resolve_choice(0).is_err());
        assert_eq!(battle.turn, ENEMY);
        battle.resolve_choice(choice.targets[0]).unwrap();
        projected.resolve_choice(choice.targets[0]).unwrap();
        assert_eq!(battle.turn, PLAYER);
        assert!(battle.pending_choice().is_none());
        let reserve_cell = (choice.targets[0] - 10000) as usize;
        let reserve_at = battle.board.position(reserve_cell).unwrap();
        let reserve = battle.board.piece_at(reserve_at).unwrap().unwrap();
        assert_eq!(reserve.owner, PLAYER);
        assert!(battle.status(reserve.id).arbiter);
        assert_eq!(battle.search_hash(), projected.search_hash());
    }

    #[test]
    fn missed_shot_ends_turn_despite_remaining_actions() {
        let mut b = fixture(pieces::RIFLEMAN);
        b.set_ammunition(1);
        b.actions_left = 3;
        b.force_search_shot(false);
        let from = Position::new(3, 4);
        let shot = b
            .special_actions(from)
            .into_iter()
            .find(|a| a.first.take == Position::new(3, 3))
            .unwrap();
        b.apply_piece_action(&shot).unwrap();
        assert_eq!(b.turn, ENEMY);
        assert_eq!(
            b.board.piece_at(Position::new(3, 3)).unwrap().unwrap().id,
            101
        );
    }
    #[test]
    fn card_shot_and_card_corpse_capture_end_turn() {
        let mut shot = fixture(pieces::RIFLEMAN);
        shot.set_ammunition(1);
        shot.actions_left = 3;
        shot.force_search_shot(false);
        shot.free_counterattack(1, 101, true).unwrap();
        shot.finish_forced_turn().unwrap();
        assert_eq!(shot.turn, ENEMY);

        let mut corpse = fixture(ROOK);
        let from = Position::new(3, 4);
        let to = Position::new(3, 3);
        corpse
            .board
            .set_piece(
                to,
                Some(Piece {
                    id: 101,
                    kind: pieces::CORPSE,
                    owner: 2,
                }),
            )
            .unwrap();
        corpse.actions_left = 3;
        let action = DefaultAction::one(ActionStep::new(from, to, to, Effect::Take));
        corpse.apply_resolved_card_effect(&action).unwrap();
        corpse.finish_forced_turn().unwrap();
        assert_eq!(corpse.turn, ENEMY);
    }
    #[test]
    fn death_threshold_persists_then_triggers_once_before_next_action() {
        let mut first = fixture(ROOK);
        first.grant_limiter(1).unwrap();
        first.grant_death_threshold(1).unwrap();
        assert!(first.piece_position(1).is_some());
        assert!(first.status(1).death_threshold);
        let players = first.outcome();
        assert_eq!(
            players
                .iter()
                .find(|p| p.id == 1)
                .unwrap()
                .persistent
                .get("death_threshold"),
            Some(&1)
        );
        let second = Battle::new(BattleStart {
            players,
            encounter: Encounter {
                enemies: vec![EnemyPiece {
                    id: 100,
                    kind: KING,
                    position: Position::new(7, 0),
                }],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        })
        .unwrap();
        assert!(second.piece_position(1).is_none());
        assert!(!second.status(1).death_threshold);
        assert!(!second
            .outcome()
            .iter()
            .find(|p| p.id == 1)
            .unwrap()
            .persistent
            .contains_key("death_threshold"));
        assert_eq!(
            second
                .events
                .iter()
                .filter(|event| event.contains("죽음의 문턱"))
                .count(),
            1
        );
    }
}

#[cfg(test)]
mod ordnance_tests {
    use super::*;
    fn p(file: i32, rank: i32) -> Position {
        Position::new(file, rank)
    }

    #[test]
    fn drone_tree_keeps_movement_and_nuclear_blast_has_seventeen_cells() {
        for kind in [
            pieces::C4_DRONE,
            pieces::MACHINE_GUN_DRONE,
            pieces::TACTICAL_NUKE_DRONE,
            pieces::GRENADE_LAUNCHER_DRONE,
        ] {
            assert_eq!(
                (pieces::definition(kind).unwrap().movement)(),
                (pieces::definition(pieces::DRONE).unwrap().movement)()
            );
        }
        let battle = Battle::sandbox().unwrap();
        assert_eq!(battle.blast_preview(pieces::DRONE, p(3, 3)).len(), 5);
        assert_eq!(battle.blast_preview(pieces::C4_DRONE, p(3, 3)).len(), 9);
        assert_eq!(
            battle
                .blast_preview(pieces::TACTICAL_NUKE_DRONE, p(3, 3))
                .len(),
            17
        );
        assert_eq!(
            battle
                .blast_preview(pieces::TACTICAL_NUKE_DRONE, p(0, 0))
                .len(),
            6
        );
    }

    #[test]
    fn self_destruct_removes_both_sides_and_simultaneous_royals_favor_enemy() {
        let mut players = Battle::standard_roster();
        players.retain(|piece| piece.id == 1 || piece.id == 5);
        players[0].kind = pieces::TACTICAL_NUKE_DRONE;
        players[0].position = Some(p(3, 4));
        players[1].position = Some(p(4, 4));
        let mut battle = Battle::new(BattleStart {
            players,
            encounter: Encounter {
                enemies: vec![EnemyPiece {
                    id: 100,
                    kind: KING,
                    position: p(3, 3),
                }],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        })
        .unwrap();
        battle.use_drone_ability(p(3, 4)).unwrap();
        assert!(battle.board.piece_at(p(3, 4)).unwrap().is_none());
        assert!(battle.board.piece_at(p(4, 4)).unwrap().is_none());
        assert!(battle.board.piece_at(p(3, 3)).unwrap().is_none());
        assert!(matches!(
            battle.result,
            GameResult::Win { winner: ENEMY, .. }
        ));
        let fallout = battle.fallout_cells();
        assert_eq!(fallout.len(), 17);
        assert!(matches!(
            battle.combat_events.last(),
            Some(CombatEvent::ActionResolved {
                action_id: ActionId::Ability(ActiveAbilityId::SelfDestruct),
                effect_id: "nuclear_explosion",
                actor_id: 1,
                destination: None,
                area,
                ..
            }) if area.len() == fallout.len() && area.iter().all(|at| battle.fallout_remaining(*at) > 0)
        ));
        battle.reset_after_battle().unwrap();
        assert!(battle.fallout_cells().is_empty());
    }

    #[test]
    fn fallout_damages_on_own_turn_end_and_expires_after_two_rounds() {
        let mut battle = Battle::sandbox().unwrap();
        battle
            .sandbox_place(1, pieces::TACTICAL_NUKE_DRONE, PLAYER, p(3, 3))
            .unwrap();
        battle.sandbox_drone_ability(p(3, 3)).unwrap();
        assert_eq!(battle.fallout_remaining(p(3, 3)), 2);
        battle
            .sandbox_place(2, pieces::PAWN, PLAYER, p(3, 3))
            .unwrap();
        battle.sandbox_progress_effects().unwrap();
        assert!(battle.board.piece_at(p(3, 3)).unwrap().is_none());
        assert_eq!(battle.fallout_remaining(p(3, 3)), 1);
        battle.sandbox_progress_effects().unwrap();
        assert_eq!(battle.fallout_remaining(p(3, 3)), 0);
        battle
            .sandbox_place(3, pieces::PAWN, PLAYER, p(3, 3))
            .unwrap();
        battle.sandbox_progress_effects().unwrap();
        assert!(battle.board.piece_at(p(3, 3)).unwrap().is_some());
    }

    #[test]
    fn high_explosive_shot_hits_allies_and_enemies_without_extra_rolls() {
        let mut battle = Battle::sandbox().unwrap();
        battle
            .sandbox_place(1, pieces::HE_TANK, PLAYER, p(3, 4))
            .unwrap();
        battle
            .sandbox_place(2, pieces::PAWN, ENEMY, p(3, 2))
            .unwrap();
        battle
            .sandbox_place(3, pieces::PAWN, PLAYER, p(4, 2))
            .unwrap();
        battle
            .sandbox_place(4, pieces::PAWN, ENEMY, p(2, 2))
            .unwrap();
        battle.force_search_shot(true);
        let action = battle
            .sandbox_actions(p(3, 4))
            .unwrap()
            .into_iter()
            .find(|a| a.first.effect == Effect::Catch && a.first.take == p(3, 2))
            .unwrap();
        battle.sandbox_apply_action(&action).unwrap();
        for pos in [p(3, 2), p(4, 2), p(2, 2)] {
            assert!(battle.board.piece_at(pos).unwrap().is_none());
        }
        assert!(battle.board.piece_at(p(3, 4)).unwrap().is_some());
    }

    #[test]
    fn missed_high_explosive_shot_does_not_explode() {
        let mut battle = Battle::sandbox().unwrap();
        battle
            .sandbox_place(1, pieces::HE_TANK, PLAYER, p(3, 4))
            .unwrap();
        battle
            .sandbox_place(2, pieces::PAWN, ENEMY, p(3, 2))
            .unwrap();
        battle
            .sandbox_place(3, pieces::PAWN, PLAYER, p(4, 2))
            .unwrap();
        battle.force_search_shot(false);
        let action = battle
            .sandbox_actions(p(3, 4))
            .unwrap()
            .into_iter()
            .find(|a| a.first.effect == Effect::Catch && a.first.take == p(3, 2))
            .unwrap();
        battle.sandbox_apply_action(&action).unwrap();
        assert!(battle.board.piece_at(p(3, 2)).unwrap().is_some());
        assert!(battle.board.piece_at(p(4, 2)).unwrap().is_some());
    }

    #[test]
    fn grenade_launcher_and_double_barrel_share_the_hit_blast() {
        for (kind, target, neighbor) in [
            (pieces::GRENADE_LAUNCHER_DRONE, p(3, 2), p(4, 2)),
            (pieces::DOUBLE_BARREL, p(4, 2), p(5, 2)),
        ] {
            let mut battle = Battle::sandbox().unwrap();
            battle.sandbox_place(1, kind, PLAYER, p(3, 4)).unwrap();
            battle
                .sandbox_place(2, pieces::PAWN, ENEMY, target)
                .unwrap();
            battle
                .sandbox_place(3, pieces::PAWN, PLAYER, neighbor)
                .unwrap();
            battle.force_search_shot(true);
            let action = battle
                .sandbox_actions(p(3, 4))
                .unwrap()
                .into_iter()
                .find(|a| a.first.effect == Effect::Catch && a.first.take == target)
                .unwrap();
            battle.sandbox_apply_action(&action).unwrap();
            assert!(
                battle.board.piece_at(target).unwrap().is_none(),
                "kind {kind}"
            );
            assert!(
                battle.board.piece_at(neighbor).unwrap().is_none(),
                "kind {kind}"
            );
        }
    }

    #[test]
    fn double_barrel_shoots_a_tempest_rook_destination() {
        let mut battle = Battle::sandbox().unwrap();
        battle
            .sandbox_place(1, pieces::DOUBLE_BARREL, PLAYER, p(3, 4))
            .unwrap();
        battle
            .sandbox_place(2, pieces::PAWN, ENEMY, p(4, 2))
            .unwrap();
        assert_eq!(battle.hit_chance(p(3, 4), p(4, 2)), Some(90));
        battle.sandbox_change_kind(p(3, 4), pieces::TANK).unwrap();
        assert_eq!(battle.hit_chance(p(3, 4), p(4, 2)), None);

        let mut edge_battle = Battle::sandbox().unwrap();
        edge_battle
            .sandbox_place(1, pieces::DOUBLE_BARREL, PLAYER, p(3, 4))
            .unwrap();
        edge_battle
            .sandbox_place(2, pieces::PAWN, ENEMY, p(4, 0))
            .unwrap();
        assert_eq!(edge_battle.hit_chance(p(3, 4), p(4, 0)), Some(90));
    }

    #[test]
    fn tanks_can_shoot_pieces_on_the_far_board_edge() {
        for kind in [
            pieces::TANK,
            pieces::HE_TANK,
            pieces::AP_TANK,
            pieces::FRAGMENT_TANK,
        ] {
            for (from, to) in [(p(3, 7), p(3, 0)), (p(0, 4), p(7, 4)), (p(3, 4), p(3, 0))] {
                let mut battle = Battle::sandbox().unwrap();
                battle.sandbox_place(1, kind, PLAYER, from).unwrap();
                battle.sandbox_place(2, pieces::PAWN, ENEMY, to).unwrap();
                assert_eq!(battle.hit_chance(from, to), Some(90), "kind {kind}");
                assert!(
                    battle.sandbox_actions(from).unwrap().iter().any(|action| {
                        action.first.effect == Effect::Catch && action.first.take == to
                    }),
                    "kind {kind}"
                );
            }
        }
    }

    #[test]
    fn tank_shot_to_board_edge_still_stops_at_an_intervening_piece() {
        let mut battle = Battle::sandbox().unwrap();
        battle
            .sandbox_place(1, pieces::TANK, PLAYER, p(3, 7))
            .unwrap();
        battle
            .sandbox_place(2, pieces::PAWN, PLAYER, p(3, 4))
            .unwrap();
        battle
            .sandbox_place(3, pieces::PAWN, ENEMY, p(3, 0))
            .unwrap();
        assert_eq!(battle.hit_chance(p(3, 7), p(3, 0)), None);
    }

    #[test]
    fn penetration_counts_hits_not_empty_cells_and_fragments_rotate_relative_to_shot() {
        assert_eq!(
            (0..5)
                .map(|n| penetration_chance(80, 20, n))
                .collect::<Vec<_>>(),
            [80, 60, 40, 20, 0]
        );
        assert_eq!(
            (0..4)
                .map(|n| penetration_chance(75, 25, n))
                .collect::<Vec<_>>(),
            [75, 50, 25, 0]
        );
        let mut battle = Battle::sandbox().unwrap();
        battle
            .sandbox_place(1, pieces::AP_TANK, PLAYER, p(3, 6))
            .unwrap();
        battle
            .sandbox_place(2, pieces::PAWN, ENEMY, p(3, 1))
            .unwrap();
        let shooter = battle.board.piece_at(p(3, 6)).unwrap().unwrap();
        battle.force_search_shot(true);
        battle
            .penetrate(p(3, 4), (0, -1), 80, 20, None, shooter)
            .unwrap();
        assert!(battle.board.piece_at(p(3, 1)).unwrap().is_none());
        let (_, paths) = battle.shot_effect_preview(pieces::FRAGMENT_TANK, p(3, 6), p(3, 4));
        assert_eq!(
            paths.iter().map(|path| path[0]).collect::<Vec<_>>(),
            [p(3, 3), p(2, 3), p(4, 3)]
        );
    }

    #[test]
    fn artillery_boss_enemy_drone_can_choose_self_destruct() {
        let index = crate::content::encounters::ENCOUNTERS
            .iter()
            .position(|entry| entry.id == "3F-B01")
            .unwrap();
        let mut battle = Battle::new(BattleStart {
            players: Battle::standard_roster(),
            encounter: crate::content::encounters::encounter(index),
        })
        .unwrap();
        battle.turn = ENEMY;
        let (from, _) = battle
            .living(ENEMY)
            .into_iter()
            .find(|(_, piece)| piece.kind == pieces::DRONE)
            .unwrap();
        assert!(battle.legal_actions(from).unwrap().iter().any(|action| {
            action.first.effect == Effect::Catch
                && action.first.take == from
                && action.first.move_to == from
        }));
    }
}

pub(crate) mod state;
