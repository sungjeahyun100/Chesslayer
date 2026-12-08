//! Expedition attrition and positional utility, measured from the monster side.
use super::{
    analysis::{PositionAnalysis, SCALE},
    WIN,
};
use crate::{
    battle::{ENEMY, PLAYER},
    content::{
        pieces,
        relics::{enables, RunRule},
    },
    Battle, BattleAction, GameResult, PieceType, PlayerId,
};

const PLAYER_LOSS_WEIGHT: i32 = 100;
const ENEMY_POWER_WEIGHT: i32 = 40;
const TACTICAL_WEIGHT: i32 = 30;
const ACCESS_WEIGHT: i32 = 15;
const MOBILITY_WEIGHT: i32 = 10;
const SPACE_WEIGHT: i32 = 5;
const RISK_WEIGHT: i32 = 30;
const TEMPORARY_MATERIAL_WEIGHT: i32 = 25;

/// Playable positions score at most twice SCALE. Even a win with the lowest
/// possible player loss stays above that range.
pub(super) const VICTORY_BONUS: i32 = 3 * SCALE + SCALE / 10;

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub(super) struct ScoreBreakdown {
    pub(super) player_loss: i32,
    /// The portion of player_loss that carries beyond the current battle.
    pub(super) persistent_player_loss: i32,
    pub(super) enemy_remaining_power: i32,
    pub(super) tactical: i32,
    pub(super) access: i32,
    pub(super) mobility: i32,
    pub(super) space: i32,
    pub(super) risk: i32,
    pub(super) victory_bonus: i32,
}

impl ScoreBreakdown {
    pub(super) fn total(self) -> i32 {
        self.player_loss
            + self.enemy_remaining_power
            + self.tactical
            + self.access
            + self.mobility
            + self.space
            - self.risk
            + self.victory_bonus
    }

    pub(super) fn for_turn(self, turn: PlayerId) -> i32 {
        let score = self.total();
        if turn == ENEMY {
            score
        } else {
            -score
        }
    }
}

#[derive(Clone, Copy, Default)]
struct PlayerPower {
    persistent: i32,
    temporary: i32,
    undamaged: i32,
}

#[derive(Clone, Copy)]
pub(super) struct Evaluation {
    player: PlayerPower,
    recovered_player: Option<i32>,
    material_scale: i32,
    carry_health: bool,
}

impl Evaluation {
    pub(super) fn new(root: &Battle, revive_after_player_win: bool) -> Self {
        let carry_health = enables(root.sandbox_relics(), RunRule::CarryHealth);
        let player = player_power(root, carry_health, true);
        let enemy_undamaged = root
            .board
            .cells()
            .iter()
            .flatten()
            .filter(|piece| piece.owner == ENEMY && piece.kind != pieces::CORPSE)
            .map(|piece| base_value(root, piece.kind))
            .sum();
        Self {
            player,
            recovered_player: revive_after_player_win
                .then(|| player.persistent + revived_power(root)),
            material_scale: player.undamaged.max(enemy_undamaged).max(1),
            carry_health,
        }
    }

    pub(super) fn evaluate(self, battle: &Battle, position: PositionAnalysis) -> ScoreBreakdown {
        if let Some(terminal) = self.terminal(battle) {
            return terminal;
        }
        let (player_loss, persistent_player_loss) = self.losses(battle, true);
        ScoreBreakdown {
            player_loss,
            persistent_player_loss,
            enemy_remaining_power: self.enemy_power(battle),
            tactical: weighted(position.tactical, TACTICAL_WEIGHT),
            access: weighted(position.access, ACCESS_WEIGHT),
            mobility: weighted(position.mobility, MOBILITY_WEIGHT),
            space: weighted(position.space, SPACE_WEIGHT),
            risk: weighted(position.risk, RISK_WEIGHT),
            victory_bonus: 0,
        }
    }

    pub(super) fn terminal(self, battle: &Battle) -> Option<ScoreBreakdown> {
        let GameResult::Win { winner, .. } = battle.result else {
            return None;
        };
        let (player_loss, persistent_player_loss) = self.terminal_loss(battle, winner);
        Some(ScoreBreakdown {
            player_loss,
            persistent_player_loss,
            enemy_remaining_power: 0,
            tactical: 0,
            access: 0,
            mobility: 0,
            space: 0,
            risk: 0,
            victory_bonus: i32::from(winner == ENEMY) * VICTORY_BONUS,
        })
    }

    pub(super) fn player_loss(self, battle: &Battle) -> i32 {
        match battle.result {
            GameResult::Ongoing => self.losses(battle, true).0,
            GameResult::Win { winner, .. } => self.terminal_loss(battle, winner).0,
        }
    }

    fn terminal_loss(self, battle: &Battle, winner: PlayerId) -> (i32, i32) {
        if winner == PLAYER {
            if let Some(reference) = self.recovered_player {
                let current = player_power(battle, self.carry_health, false).persistent;
                let loss = weighted(
                    self.normalize_material(reference - current - revived_power(battle)),
                    PLAYER_LOSS_WEIGHT,
                );
                return (loss, loss);
            }
        }
        self.losses(battle, false)
    }

    pub(super) fn enemy_power(self, battle: &Battle) -> i32 {
        let power = battle
            .board
            .cells()
            .iter()
            .flatten()
            .filter(|piece| piece.owner == ENEMY && piece.kind != pieces::CORPSE)
            .map(|piece| {
                let value = base_value(battle, piece.kind);
                let stats = battle.stats(piece.id);
                let extra_health = if piece.kind == pieces::VAMPIRE {
                    let initial_health = battle
                        .piece_definition(piece.kind)
                        .and_then(|definition| definition.starting_stats)
                        .map_or(1, |(health, _)| health);
                    stats.health.saturating_sub(initial_health).clamp(0, 8) * value / 8
                } else {
                    0
                };
                value + extra_health - health_loss(value, stats.health, stats.max_health)
            })
            .sum();
        weighted(self.normalize_material(power), ENEMY_POWER_WEIGHT)
    }

    fn losses(self, battle: &Battle, active: bool) -> (i32, i32) {
        let current = player_power(battle, self.carry_health, active);
        let durable = self.player.persistent - current.persistent;
        let temporary = if active {
            self.player.temporary - current.temporary
        } else {
            0
        };
        (
            weighted(
                self.normalize_material(durable + temporary),
                PLAYER_LOSS_WEIGHT,
            ),
            weighted(self.normalize_material(durable), PLAYER_LOSS_WEIGHT),
        )
    }

    fn normalize_material(self, value: i32) -> i32 {
        let scaled = i64::from(value) * i64::from(SCALE) / i64::from(self.material_scale);
        scaled.clamp(i64::from(-SCALE), i64::from(SCALE)) as i32
    }
}

fn weighted(value: i32, weight: i32) -> i32 {
    value * weight / 100
}

fn revived_power(battle: &Battle) -> i32 {
    battle
        .player_pieces()
        .iter()
        .filter(|piece| piece.position.is_none())
        .map(|piece| base_value(battle, piece.kind))
        .sum()
}

fn player_power(battle: &Battle, carry_health: bool, active: bool) -> PlayerPower {
    let mut power = PlayerPower::default();
    let roster = battle.player_pieces();
    for piece in battle
        .board
        .cells()
        .iter()
        .flatten()
        .filter(|piece| piece.owner == PLAYER && piece.kind != pieces::CORPSE)
    {
        let owned = roster.iter().find(|owned| owned.id == piece.id);
        if owned.is_none() && !active {
            continue;
        }
        let durable_value = owned.map_or(0, |owned| base_value(battle, owned.kind));
        let live_value = base_value(battle, piece.kind);
        let temporary_value = weighted(live_value - durable_value, TEMPORARY_MATERIAL_WEIGHT);
        let stats = battle.stats(piece.id);
        let carried_damage = if carry_health && owned.is_some() {
            let (health, max_health) = stats.carried_health();
            health_loss(durable_value, health, max_health)
        } else {
            0
        };
        let undamaged = durable_value + temporary_value;
        power.persistent += durable_value - carried_damage;
        power.undamaged += undamaged;
        if active {
            let combat_damage = health_loss(undamaged, stats.health, stats.max_health);
            // HP that carries has already reduced expedition power.
            power.temporary += temporary_value - (combat_damage - carried_damage).max(0);
        }
    }
    power
}

pub(super) fn base_value(battle: &Battle, kind: PieceType) -> i32 {
    // Keep definition values and retain enough precision for individual HP points.
    battle
        .piece_definition(kind)
        .map_or(10, |definition| definition.value)
        * 10
}

pub(super) fn health_loss(value: i32, health: i32, max_health: i32) -> i32 {
    if health <= 0 {
        return value;
    }
    let missing = i64::from(max_health.saturating_sub(health).max(0));
    let ratio = 1_000 * missing / i64::from(max_health.max(1));
    // The marginal cost increases toward defeat. Actual removal accounts for
    // the full piece, after defeat reactions have settled on the board.
    let fraction = ratio * (200 + 450 * ratio / 1_000) / 1_000;
    (i64::from(value) * fraction / 1_000) as i32
}

// Historical command replay and the Dictator keep their original policy.
pub(super) fn tactical_value(
    battle: &Battle,
    action: &BattleAction,
    include_friendly: bool,
    royal_value: impl Fn(crate::PieceId) -> i32,
) -> i32 {
    battle
        .action_target_chances(action)
        .into_iter()
        .filter_map(|(at, chance)| {
            let victim = battle.board.piece_at(at).ok().flatten()?;
            if !include_friendly && victim.owner == battle.turn {
                return None;
            }
            let mut value = if battle.is_royal_piece(victim.id) {
                royal_value(victim.id)
            } else {
                battle.piece_definition(victim.kind).map_or(10, |d| d.value) * 10
            };
            if battle.has_ward(victim.id) {
                value /= 4;
            }
            value = value * i32::from(chance.unwrap_or(100)) / 100;
            Some(if victim.owner == battle.turn {
                -value
            } else {
                value
            })
        })
        .sum()
}

pub(super) fn evaluate_classic(
    battle: &Battle,
    guarded: bool,
    enemy_bonus: impl FnOnce(&[usize]) -> i32,
) -> i32 {
    if let GameResult::Win { winner, .. } = battle.result {
        return if winner == battle.turn { WIN } else { -WIN };
    }
    let mut enemy = 0;
    let mut player = 0;
    let mut enemy_royals = 0;
    let mut enemy_royal_cells = Vec::new();
    let mut player_royal_cells = Vec::new();
    for (i, piece) in battle.board.cells().iter().enumerate() {
        if let Some(p) = piece {
            if battle.is_royal_piece(p.id) {
                if p.owner == ENEMY {
                    enemy_royal_cells.push(i);
                } else if p.owner == PLAYER && battle.enemy_racing_goal.is_none() {
                    player_royal_cells.push(i);
                }
            }
        }
    }
    for (i, piece) in battle.board.cells().iter().enumerate() {
        let Some(p) = piece else {
            continue;
        };
        let status = battle.status(p.id);
        let is_royal = battle.is_royal_piece(p.id);
        let base =
            battle.piece_definition(p.kind).map_or(10, |d| d.value) * if guarded { 12 } else { 9 };
        let activity = 7 - ((i % 8) as i32 - 3).abs() - ((i / 8) as i32 - 3).abs();
        let opposing_royals = if p.owner == ENEMY {
            &player_royal_cells
        } else {
            &enemy_royal_cells
        };
        let pressure = if is_royal {
            0
        } else {
            opposing_royals
                .iter()
                .map(|&target| {
                    ((i % 8) as i32 - (target % 8) as i32).abs()
                        + ((i / 8) as i32 - (target / 8) as i32).abs()
                })
                .min()
                .map_or(0, |distance| (10 - distance).max(0))
        };
        let support = if !is_royal {
            0
        } else {
            battle
                .board
                .cells()
                .iter()
                .enumerate()
                .filter(|(j, ally)| {
                    ally.is_some_and(|other| other.owner == p.owner && other.id != p.id)
                        && ((i % 8) as i32 - (j % 8) as i32).abs() <= 1
                        && ((i / 8) as i32 - (j / 8) as i32).abs() <= 1
                })
                .count() as i32
        };
        let stats = battle.stats(p.id);
        // A planted mark threatens the bearer even after it moves. Discount its
        // potential HP loss until the Queen actually spends a turn igniting it.
        let ignition_risk = if status.explosive {
            stats.health.clamp(0, pieces::killer_queen::IGNITION_DAMAGE) * 30
        } else {
            0
        };
        let value = base
            + (stats.health.clamp(1, 10_000) - 1) * 60
            + (stats.attack.clamp(1, 10_000) - 1) * 40
            + activity * if guarded { 2 } else { 5 }
            + pressure * if guarded { 1 } else { 4 }
            + support * if guarded { 16 } else { 6 }
            + i32::from(status.agility) * 25
            + i32::from(status.blessing) * 30
            - i32::from(status.incapacitated) * 60
            - i32::from(status.weakness) * 15
            + i32::from(battle.has_ward(p.id)) * 25
            - ignition_risk;
        if p.owner == ENEMY {
            enemy += value;
            if battle.is_enemy_royal(p.id) {
                enemy_royals += 1;
            }
        } else if p.owner == PLAYER {
            player += value;
        }
    }
    // Every remaining enemy royal is a separate victory objective.
    // Non-boss royals already decide the game on capture. A survival bonus here
    // made their guardians avoid useful trades; bosses retain that positional bias.
    let mut score = enemy - player + enemy_royals * if guarded { 300 } else { 0 };
    if let Some(goal) = battle.enemy_racing_goal {
        score += enemy_royal_cells
            .iter()
            .map(|&cell| (7 - (goal - (cell / 8) as i32).abs()) * 180)
            .max()
            .unwrap_or(0);
    }
    score += enemy_bonus(&player_royal_cells);
    if battle.turn == ENEMY {
        score
    } else {
        -score
    }
}
