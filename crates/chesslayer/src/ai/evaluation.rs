//! Material and positional utility, measured from the monster side.
use super::{
    analysis::{PositionAnalysis, SCALE},
    StandardTier,
};
use crate::{
    battle::{ENEMY, PLAYER},
    content::{
        pieces,
        relics::{enables, RunRule},
    },
    Battle, GameResult, PieceId, PieceType, PlayerId,
};

#[derive(Clone, Copy)]
struct Weights {
    player_loss: i32,
    enemy_power: i32,
    tactical: i32,
    access: i32,
    mobility: i32,
    space: i32,
    risk: i32,
}

impl Weights {
    const ATTRITION: Self = Self {
        player_loss: 120,
        enemy_power: 30,
        tactical: 25,
        access: 12,
        mobility: 8,
        space: 5,
        risk: 20,
    };
    const BOSS: Self = Self {
        player_loss: 85,
        enemy_power: 55,
        tactical: 25,
        access: 10,
        mobility: 10,
        space: 5,
        risk: 45,
    };

    const fn positive_total(self) -> i32 {
        self.player_loss + self.enemy_power + self.tactical + self.access + self.mobility + self.space
    }
}

/// Non-terminal evaluations stay bounded within `2 * SCALE`, clearly below this floor.
pub(super) const CERTAIN_WIN_FLOOR: i32 = 50_000;
/// Each step further from a certain terminal state decays toward zero by this penalty.
pub(super) const WIN_STEP_PENALTY: i32 = 20_000;
/// Terminal win/loss bonus, kept well below `ai::WIN`.
pub(super) const VICTORY_BONUS: i32 = 400_000;

// Keep non-terminal scores strictly separated from certain terminal scores and depth decay.
const _: () = {
    assert!(Weights::ATTRITION.positive_total() <= 200);
    assert!(Weights::BOSS.positive_total() <= 200);
    assert!(2 * SCALE < CERTAIN_WIN_FLOOR);
    assert!(WIN_STEP_PENALTY > Weights::ATTRITION.player_loss * SCALE / 100);
    assert!(VICTORY_BONUS < super::WIN);
    assert!(VICTORY_BONUS - 12 * WIN_STEP_PENALTY > CERTAIN_WIN_FLOOR);
};

const TEMPORARY_MATERIAL_WEIGHT: i32 = 25;

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub(super) struct ScoreBreakdown {
    pub(super) player_loss: i32,
    /// Player losses valued using the expedition roster and carry-health rules.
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
    tier: StandardTier,
    weights: Weights,
    root_player_combat_power: Option<i32>,
    player: PlayerPower,
    recovered_player: Option<i32>,
    material_scale: i32,
    carry_health: bool,
}

impl Evaluation {
    pub(super) fn new(root: &Battle, revive_after_player_win: bool, tier: StandardTier) -> Self {
        let carry_health = enables(root.sandbox_relics(), RunRule::CarryHealth);
        let player = player_power(root, carry_health, true);
        let (weights, root_player_combat_power, player_scale) = match tier {
            StandardTier::Normal | StandardTier::Elite => {
                (Weights::ATTRITION, None, player.undamaged)
            }
            StandardTier::Boss => (
                Weights::BOSS,
                Some(combat_power(root, PLAYER, tier)),
                undamaged_power(root, PLAYER, tier),
            ),
        };
        Self {
            tier,
            weights,
            root_player_combat_power,
            player,
            recovered_player: revive_after_player_win
                .then(|| player.persistent + revived_power(root)),
            material_scale: player_scale.max(undamaged_power(root, ENEMY, tier)).max(1),
            carry_health,
        }
    }

    pub(super) fn evaluate(self, battle: &Battle, position: PositionAnalysis) -> ScoreBreakdown {
        if let Some(terminal) = self.terminal(battle) {
            return terminal;
        }
        let (player_loss, persistent_player_loss) = self.active_losses(battle);
        let tactical = if self.uses_combat_material() {
            position.tactical.min(SCALE)
        } else {
            position.tactical
        };
        let risk_weight = if position.boss_exposed {
            if self.tier == StandardTier::Boss {
                if early_survival_bias(battle) {
                    self.weights.risk * 5 / 2
                } else {
                    self.weights.risk
                }
            } else {
                // Protect enemy royals in Normal/Elite even with lower base risk (20 -> 60).
                self.weights.risk * 3
            }
        } else {
            self.weights.risk
        };
        ScoreBreakdown {
            player_loss,
            persistent_player_loss,
            enemy_remaining_power: self.enemy_power(battle),
            tactical: weighted(tactical, self.weights.tactical),
            access: weighted(position.access, self.weights.access),
            mobility: weighted(position.mobility, self.weights.mobility),
            space: weighted(position.space, self.weights.space),
            risk: weighted(position.risk, risk_weight),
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
            victory_bonus: if winner == ENEMY {
                VICTORY_BONUS
            } else {
                -VICTORY_BONUS
            },
        })
    }

    pub(super) fn player_loss(self, battle: &Battle) -> i32 {
        match battle.result {
            GameResult::Ongoing => self.active_losses(battle).0,
            GameResult::Win { winner, .. } => self.terminal_loss(battle, winner).0,
        }
    }

    fn terminal_loss(self, battle: &Battle, winner: PlayerId) -> (i32, i32) {
        if winner == PLAYER {
            if let Some(reference) = self.recovered_player {
                let current = player_power(battle, self.carry_health, false).persistent;
                let loss = weighted(
                    self.normalize_material(reference - current - revived_power(battle)),
                    self.weights.player_loss,
                );
                return (loss, loss);
            }
        }
        self.losses(battle, false)
    }

    pub(super) fn enemy_power(self, battle: &Battle) -> i32 {
        weighted(
            self.normalize_material(combat_power(battle, ENEMY, self.tier)),
            self.weights.enemy_power,
        )
    }

    pub(super) fn uses_combat_material(self) -> bool {
        self.root_player_combat_power.is_some()
    }

    fn active_losses(self, battle: &Battle) -> (i32, i32) {
        let (attrition_loss, persistent_loss) = self.losses(battle, true);
        let loss = self.root_player_combat_power.map_or(attrition_loss, |reference| {
            weighted(
                self.normalize_material(reference - combat_power(battle, PLAYER, self.tier)),
                self.weights.player_loss,
            )
        });
        (loss, persistent_loss)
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
                self.weights.player_loss,
            ),
            weighted(self.normalize_material(durable), self.weights.player_loss),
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

pub(super) fn early_survival_bias(battle: &Battle) -> bool {
    let surviving_escorts = battle
        .board
        .cells()
        .iter()
        .flatten()
        .filter(|piece| {
            piece.owner == ENEMY
                && piece.kind != pieces::CORPSE
                && !battle.is_enemy_royal(piece.id)
        })
        .count();
    battle.current_round() <= 3 || surviving_escorts >= 2
}

fn is_player_royal_target(battle: &Battle, id: PieceId) -> bool {
    battle.enemy_racing_goal.is_none() && battle.is_royal_piece(id)
}

fn player_piece_value(battle: &Battle, id: PieceId, kind: PieceType) -> i32 {
    let value = base_value(battle, kind);
    if is_player_royal_target(battle, id) {
        value * 3 / 2
    } else {
        value
    }
}

fn enemy_piece_value(battle: &Battle, id: PieceId, kind: PieceType, tier: StandardTier) -> i32 {
    let value = base_value(battle, kind);
    if battle.is_enemy_royal(id) {
        value
    } else {
        let scale = match tier {
            StandardTier::Normal | StandardTier::Elite => 45,
            StandardTier::Boss => 55,
        };
        value * scale / 100
    }
}

fn ward_value(battle: &Battle, id: PieceId, value: i32) -> i32 {
    if !battle.has_ward(id) {
        return 0;
    }
    if is_player_royal_target(battle, id) {
        (value / 2).max(base_value(battle, pieces::ROOK) / 2)
    } else {
        value / 4
    }
}

fn undamaged_power(battle: &Battle, side: PlayerId, tier: StandardTier) -> i32 {
    battle
        .board
        .cells()
        .iter()
        .flatten()
        .filter(|piece| piece.owner == side && piece.kind != pieces::CORPSE)
        .map(|piece| {
            if side == ENEMY {
                enemy_piece_value(battle, piece.id, piece.kind, tier)
            } else {
                let value = player_piece_value(battle, piece.id, piece.kind);
                value + ward_value(battle, piece.id, value)
            }
        })
        .sum()
}

fn combat_power(battle: &Battle, side: PlayerId, tier: StandardTier) -> i32 {
    battle
        .board
        .cells()
        .iter()
        .flatten()
        .filter(|piece| piece.owner == side && piece.kind != pieces::CORPSE)
        .map(|piece| {
            let value = if side == ENEMY {
                enemy_piece_value(battle, piece.id, piece.kind, tier)
            } else {
                player_piece_value(battle, piece.id, piece.kind)
            };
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
            let ward = if side == PLAYER {
                ward_value(battle, piece.id, value)
            } else {
                0
            };
            value + extra_health + ward - health_loss(value, stats.health, stats.max_health)
        })
        .sum()
}

fn revived_power(battle: &Battle) -> i32 {
    battle
        .player_pieces()
        .iter()
        .filter(|piece| piece.position.is_none())
        .map(|piece| player_piece_value(battle, piece.id, piece.kind))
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
        let durable_value = owned.map_or(0, |owned| player_piece_value(battle, piece.id, owned.kind));
        let live_value = player_piece_value(battle, piece.id, piece.kind);
        let temporary_value = weighted(live_value - durable_value, TEMPORARY_MATERIAL_WEIGHT);
        let ward = if active {
            ward_value(battle, piece.id, live_value)
        } else {
            0
        };
        let stats = battle.stats(piece.id);
        let carried_damage = if carry_health && owned.is_some() {
            let (health, max_health) = stats.carried_health();
            health_loss(durable_value, health, max_health)
        } else {
            0
        };
        let undamaged = durable_value + temporary_value;
        power.persistent += durable_value - carried_damage;
        power.undamaged += undamaged + ward;
        if active {
            let combat_damage = health_loss(undamaged, stats.health, stats.max_health);
            // HP that carries has already reduced expedition power.
            power.temporary += temporary_value + ward - (combat_damage - carried_damage).max(0);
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
