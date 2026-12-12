//! Chesslayer battle rules and persistent player piece state.
use crate::{
    apply_default_action, ActionError, Board, BoardError, DefaultAction, GameResult, Piece,
    PieceId, PieceType, PlayerId, Position, ResultReason,
};
use chessembly::{Error as DslError, Program};
use crate::modes::{avenger::DEFINITION as AVENGER, UpgradeTree};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
mod abilities;
use abilities::AbilityUse;
pub use abilities::{
    AbilityCondition, AbilityDefinition, AbilityEffect, AbilityId, AbilityLimit, AbilityTargeting,
    AbilityTrigger, AutomaticTargetOrder, BattleEvent,
};
mod active_abilities;
pub use active_abilities::{
    AbilityAction, AbilityCandidate, ActiveAbilityDefinition, ActiveAbilityId, BattleAction,
    CustomActiveAbility, CustomActiveAbilityId,
};
mod cell_effects;
mod capture;
mod combat_state;
mod effect_command;
pub(crate) use cell_effects::{
    CellEffectDefinition, CellEffectDuration, CellEffectStacking, CellEffectTrigger,
};
pub use cell_effects::{CellEffectId, CellEffectInstance, CellEffectSource};
pub use capture::{CaptureCause, CaptureCondition, CaptureContext, CaptureRecord};
pub(crate) use capture::CaptureOrigin;
pub use combat_state::{classification, CombatStats, PieceClass};
pub(crate) use effect_command::{EffectCommand, EffectOutcome};
mod effects;
mod fog;
mod layers;
mod mana;
mod mechanics;
mod movement;
mod presentation;
use presentation::{ActionImpact, MoveResolution};
pub use presentation::{
    ActionId, ActionResult, CombatEvent, CorpseChange, CorpseChangeKind, EffectHit, PieceRelocation,
    PieceRemoval, ShotgunHit, ShotgunRay, ShotgunResult,
};
pub(crate) mod shooting_profile;
mod specials;
pub use specials::BossState;
pub use crate::content::statuses::StatusId;
pub(crate) use mechanics::StatusChange;
pub use mechanics::{EffectChoice, PieceStatus, VisibleStatus, VisibleStatusId};
pub use shooting_profile::{BlastShape, ShotImpact, ShotObstacles, ShotPath, ShotProfile};
mod timed_effects;
pub use timed_effects::{battle_cell, battle_position, SubspaceView, TimeStopView, SUBSPACE_CELLS};
use timed_effects::TimedEffects;
pub const PLAYER: PlayerId = 0;
pub const ENEMY: PlayerId = 1;
// Keep the existing crate-root API through battle's re-exports.
pub use crate::content::pieces::{
    piece_name, AMAZON, BISHOP, BOUNCING_BISHOP, BOUNCING_PAWN, BOUNCING_QUEEN, BOUNCING_ROOK,
    KING, KNIGHT, PAWN, QUEEN, ROOK, TEMPEST_BISHOP, TEMPEST_KNIGHT, TEMPEST_PAWN, TEMPEST_QUEEN,
    TEMPEST_ROOK,
};
use crate::content::{
    cards::CardKind,
    pieces::{self, LayerId, LayerMovement, PieceCatalog, PieceDefinition},
    Rng, INITIATIVE_TURNS,
};

#[derive(Debug, Clone, Copy)]
pub struct BattleOptions {
    /// A single combatant on each side. Only their removal decides the battle.
    pub capture_duel: bool,
    pub enemy_racing_goal: Option<i32>,
    pub actions_per_turn: u8,
    pub self_defense: bool,
    pub initiative: bool,
    pub enemy_initiative: bool,
    pub arbiter: bool,
}
impl Default for BattleOptions {
    fn default() -> Self {
        Self {
            capture_duel: false,
            enemy_racing_goal: None,
            actions_per_turn: 1,
            self_defense: false,
            initiative: false,
            enemy_initiative: false,
            arbiter: false,
        }
    }
}

pub use mana::{class_mana_cost, ManaPolicy, ManaRecovery};

/// How players pay for movement and hand over the turn.
#[derive(Debug, Clone, Copy, Default)]
pub enum PlayerMovement {
    /// Movement spends the side's action budget, which ends the turn when exhausted.
    #[default]
    ActionBudget,
    /// Movement spends the actor's rights. The player may end the turn explicitly.
    MoveRights,
    /// Movement spends the shared mana pool. The player may end the turn explicitly.
    Mana(fn(&Battle, Piece) -> u32),
}

/// A mode selects a combat rule at setup. Encounter and relic options remain per battle.
#[derive(Debug, Clone, Copy, Default)]
pub struct BattleRules {
    pub player_movement: PlayerMovement,
    pub mana: Option<ManaPolicy>,
    /// Additional shared mana cost for an allied piece's active ability.
    pub ability_mana_cost: Option<fn(&Battle, Piece, ActiveAbilityId) -> u32>,
}

enum BattleSetup {
    Combat,
    Roster,
    Sandbox,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerPiece {
    pub id: PieceId,
    /// Permanent kind. Combat promotions exist only on the battle board.
    pub kind: PieceType,
    /// Permanent home, independent of the current kind, position or survival.
    pub origin: Position,
    pub position: Option<Position>,
    pub moved: bool,
    pub upgrades: Vec<String>,
    pub persistent: BTreeMap<String, i32>,
}
impl PlayerPiece {
    pub(crate) fn saved_status(&self, id: StatusId) -> Option<i32> {
        self.persistent
            .get(id.definition().carry.save_key()?)
            .copied()
    }

    pub(crate) fn set_saved_status(&mut self, id: StatusId, value: Option<i32>) {
        if let Some(key) = id.definition().carry.save_key() {
            if let Some(value) = value {
                self.persistent.insert(key.into(), value);
            } else {
                self.persistent.remove(key);
            }
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnemyPiece {
    pub id: PieceId,
    pub kind: PieceType,
    pub position: Position,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encounter {
    pub enemies: Vec<EnemyPiece>,
    pub royal_id: PieceId,
    /// Additional enemies that must also be captured to win.
    pub additional_royal_ids: Vec<PieceId>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleStart {
    pub players: Vec<PlayerPiece>,
    pub encounter: Encounter,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Active,
    Finished,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionSource {
    PieceMove,
    ResolvedCardEffect,
}
/// Read-only, board-relative action details for the inspection UI.
pub struct ActionPreview {
    pub destination: Position,
    pub captures: Vec<Position>,
    pub route: Option<Vec<Position>>,
}
/// Can only be obtained from this battle while it is immutably borrowed.
#[derive(Clone)]
pub(crate) struct GeneratedBattleAction<'a> {
    battle: &'a Battle,
    action: BattleAction,
}
impl GeneratedBattleAction<'_> {
    pub(crate) fn battle(&self) -> &Battle {
        self.battle
    }
    pub(crate) fn into_action(self) -> BattleAction {
        self.action
    }
    /// Branch only the chance draws. This candidate is bound to the exact state it was generated from.
    pub(crate) fn project(
        &self,
        shot: Option<bool>,
        shotgun: Option<Vec<bool>>,
        random_index: usize,
    ) -> Result<Battle, Error> {
        let mut next = self.battle.clone();
        next.record_action_events = false;
        next.capture_records.clear();
        if let Some(hits) = shotgun {
            next.force_search_boss_shots(hits);
        } else if let Some(hit) = shot {
            next.force_search_shot(hit);
        }
        next.force_search_random(random_index);
        next.apply_battle_action_unchecked(&self.action)?;
        Ok(next)
    }
    pub(crate) fn action(&self) -> &BattleAction {
        &self.action
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Board(BoardError),
    Dsl(DslError),
    Effect(ActionError),
    InvalidSetup,
    WrongTurn,
    Finished,
    IllegalAction,
    ProtectedRoyal,
}
impl From<BoardError> for Error {
    fn from(e: BoardError) -> Self {
        Self::Board(e)
    }
}
impl From<DslError> for Error {
    fn from(e: DslError) -> Self {
        Self::Dsl(e)
    }
}
impl From<ActionError> for Error {
    fn from(e: ActionError) -> Self {
        Self::Effect(e)
    }
}
#[derive(Clone)]
pub struct Battle {
    pub board: Board,
    piece_catalog: &'static PieceCatalog,
    upgrade_tree: UpgradeTree,
    rules: BattleRules,
    mana: u32,
    combat_stats: BTreeMap<PieceId, CombatStats>,
    /// Only stores forms that differ from the active kind's initial layer.
    active_layers: BTreeMap<PieceId, (PieceType, LayerId)>,
    timed_effects: TimedEffects,
    pub(crate) legacy_subspace: bool,
    movement_god_this_turn: bool,
    limited_cards_played_this_turn: BTreeSet<CardKind>,
    /// Enabled only while replaying card plays recorded before save version 26.
    pub legacy_card_balance: bool,
    /// Enabled only while replaying actions recorded before save version 28.
    pub legacy_cell_effects: bool,
    /// Enabled only while replaying card plays recorded before save version 29.
    pub legacy_gun_barrage: bool,
    ppongtta_piece: Option<PieceId>,
    en_passant: Option<(PieceId, Position)>,
    pub enemy_racing_goal: Option<i32>,
    pub turn: PlayerId,
    pub result: GameResult,
    pub phase: Phase,
    pub royal_id: PieceId,
    additional_royal_ids: Vec<PieceId>,
    pub king_id: PieceId,
    capture_duel: bool,
    pub actions_left: u8,
    normal_actions_used: u8,
    limiter_turn: bool,
    forced_turn_end: bool,
    arbiter: bool,
    pub(crate) legacy_enemy_only_arbiter: bool,
    pub events: Vec<String>,
    pub combat_events: Vec<CombatEvent>,
    capture_records: Vec<CaptureRecord>,
    capture_origin: Option<CaptureOrigin>,
    copied_piece_kind: Option<(PieceId, PieceType)>,
    record_action_events: bool,
    actions_per_turn: u8,
    wards: HashSet<PieceId>,
    kind_passives: HashMap<PieceId, KindPassive>,
    gambler_dice: HashMap<PieceId, u8>,
    /// First board kind before a battle-only upgrade, including for allies without a roster slot.
    temporary_upgrades: BTreeMap<PieceId, PieceType>,
    /// Undo only Divinity's roster writes after replaying pre-v27 commands.
    pub(crate) legacy_divinity: Option<BTreeMap<PieceId, LegacyDivinityUpgrade>>,
    /// Historical card summons keyed by ID, with `true` for the current battle.
    pub(crate) legacy_summons: Option<BTreeMap<PieceId, bool>>,
    limiter: HashMap<PieceId, LimiterState>,
    self_defense_target: Option<PieceId>,
    initiative_turns_left: u8,
    enemy_initiative_turns_left: u8,
    absorbed: HashMap<PieceId, HashSet<PieceType>>,
    boss: Option<BossState>,
    pub(crate) boss_id: PieceId,
    players: Vec<PlayerPiece>,
    programs: Arc<BTreeMap<(PieceType, Option<LayerId>), Program>>,
    initial_double_step: Arc<Program>,
    moved_ids: HashSet<PieceId>,
    mechanics: mechanics::Mechanics,
    sandbox: bool,
}
#[derive(Clone, Copy)]
pub(crate) struct LegacyDivinityUpgrade {
    kind: PieceType,
    path_len: usize,
    in_current_battle: bool,
}
#[derive(Clone, Copy)]
struct LimiterState {
    owner: PlayerId,
    moves_left: u8,
}
#[derive(Clone, Copy, Default)]
pub(crate) struct KindPassive {
    pub(crate) agility: u8,
    pub(crate) ward: bool,
}
impl KindPassive {
    pub(crate) const NONE: Self = Self {
        agility: 0,
        ward: false,
    };
}
impl Battle {
    /// Read-only engine internals for the separate expedition debugger.
    pub fn debug_state(&self) -> serde_json::Value {
        let sorted = |values: &HashSet<PieceId>| {
            let mut values: Vec<_> = values.iter().copied().collect();
            values.sort_unstable();
            values
        };
        let absorbed: BTreeMap<_, _> = self
            .absorbed
            .iter()
            .map(|(id, kinds)| {
                let mut kinds: Vec<_> = kinds.iter().copied().collect();
                kinds.sort_unstable();
                (*id, kinds)
            })
            .collect();
        serde_json::json!({
            "turn": self.turn, "phase": format!("{:?}", self.phase),
            "result": format!("{:?}", self.result), "actions_left": self.actions_left,
            "normal_actions_used": self.normal_actions_used,
            "actions_per_turn": self.actions_per_turn, "limiter_turn": self.limiter_turn,
            "forced_turn_end": self.forced_turn_end,
            "initiative_turns_left": self.initiative_turns_left,
            "enemy_initiative_turns_left": self.enemy_initiative_turns_left,
            "self_defense_target": self.self_defense_target,
            "temporary_upgrades": self.temporary_upgrades.keys().collect::<Vec<_>>(),
            "wards": sorted(&self.wards), "gambler_dice": self.gambler_dice,
            "limiter": self.limiter.iter().map(|(id, state)| (*id,
                serde_json::json!({"owner": state.owner, "moves_left": state.moves_left})))
                .collect::<std::collections::BTreeMap<_, _>>(),
            "kind_passives": self.kind_passives.iter().map(|(id, passive)| (*id,
                serde_json::json!({"agility": passive.agility, "ward": passive.ward})))
                .collect::<std::collections::BTreeMap<_, _>>(),
            "absorbed": absorbed, "moved_ids": sorted(&self.moved_ids),
            "combat_stats": self.combat_stats,
            "active_layers": self.active_layers,
            "movement_god_this_turn": self.movement_god_this_turn,
            "limited_cards_played_this_turn": self.limited_cards_played_this_turn,
            "ppongtta_piece": self.ppongtta_piece,
            "battle_events": self.events,
            "mechanics": self.mechanics.debug_state(),
        })
    }
    pub(crate) fn force_search_shot(&mut self, hit: bool) {
        self.mechanics.force_search_shot(hit);
    }
    pub(crate) fn force_search_boss_shots(&mut self, hits: Vec<bool>) {
        self.mechanics.force_search_boss_shots(hits);
    }
    pub(crate) fn take_search_boss_shot_chance(&mut self) -> Option<u8> {
        self.mechanics.take_search_boss_shot_chance()
    }
    pub(crate) fn force_search_random(&mut self, index: usize) {
        self.mechanics.force_search_random(index);
    }
    pub(crate) fn take_search_random_arity(&mut self) -> Option<usize> {
        self.mechanics.take_search_random_arity()
    }
    pub(crate) fn search_hash(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.board.cells().hash(&mut h);
        if !self.active_layers.is_empty() {
            for &piece in self.board.cells().iter().flatten() {
                let layer = self.active_layer(piece);
                if self.active_layers.get(&piece.id) == Some(&(piece.kind, layer)) {
                    (piece.id, layer).hash(&mut h);
                }
            }
        }
        self.timed_effects.hash(&mut h);
        self.legacy_subspace.hash(&mut h);
        self.combat_stats.hash(&mut h);
        self.uses_move_rights().hash(&mut h);
        if self.uses_mana_movement()
            || self.rules.ability_mana_cost.is_some()
            || self.piece_catalog.has_ability_mana_cost()
        {
            self.rules.mana.hash(&mut h);
            self.mana.hash(&mut h);
        }
        self.legacy_cell_effects.hash(&mut h);
        self.movement_god_this_turn.hash(&mut h);
        self.ppongtta_piece.hash(&mut h);
        self.en_passant.hash(&mut h);
        self.king_id.hash(&mut h);
        if self.capture_duel {
            self.capture_duel.hash(&mut h);
        }
        self.royal_id.hash(&mut h);
        self.boss_id.hash(&mut h);
        self.additional_royal_ids.hash(&mut h);
        self.enemy_racing_goal.hash(&mut h);
        self.turn.hash(&mut h);
        self.actions_left.hash(&mut h);
        self.normal_actions_used.hash(&mut h);
        self.limiter_turn.hash(&mut h);
        self.forced_turn_end.hash(&mut h);
        self.arbiter.hash(&mut h);
        self.legacy_enemy_only_arbiter.hash(&mut h);
        self.initiative_turns_left.hash(&mut h);
        self.enemy_initiative_turns_left.hash(&mut h);
        self.self_defense_target.hash(&mut h);
        if let Some(boss) = &self.boss {
            boss.hp.hash(&mut h);
            boss.max_health.hash(&mut h);
            boss.ammo.hash(&mut h);
            boss.hook.hash(&mut h);
            boss.movement_used.hash(&mut h);
            boss.special_used.hash(&mut h);
        }
        self.temporary_upgrades.hash(&mut h);
        for set in [&self.wards, &self.moved_ids] {
            let mut ids: Vec<_> = set.iter().collect();
            ids.sort();
            ids.hash(&mut h);
        }
        let mut dice: Vec<_> = self.gambler_dice.iter().collect();
        dice.sort_by_key(|(id, _)| **id);
        dice.hash(&mut h);
        let mut limiter: Vec<_> = self.limiter.iter().collect();
        limiter.sort_by_key(|(id, _)| **id);
        for (id, state) in limiter {
            id.hash(&mut h);
            state.owner.hash(&mut h);
            state.moves_left.hash(&mut h);
        }
        let mut absorbed: Vec<_> = self.absorbed.iter().collect();
        absorbed.sort_by_key(|(id, _)| **id);
        for (id, kinds) in absorbed {
            id.hash(&mut h);
            let mut kinds: Vec<_> = kinds.iter().collect();
            kinds.sort();
            kinds.hash(&mut h);
        }
        self.mechanics.search_hash(&mut h);
        h.finish()
    }
    pub fn standard_roster() -> Vec<PlayerPiece> {
        let back = [ROOK, KNIGHT, BISHOP, QUEEN, KING, BISHOP, KNIGHT, ROOK];
        (0..16)
            .map(|i| PlayerPiece {
                id: i + 1,
                kind: if i < 8 { back[i as usize] } else { PAWN },
                origin: Position::new((i % 8) as i32, if i < 8 { 7 } else { 6 }),
                position: Some(Position::new((i % 8) as i32, if i < 8 { 7 } else { 6 })),
                moved: false,
                upgrades: vec![],
                persistent: BTreeMap::new(),
            })
            .collect()
    }
    pub fn new(start: BattleStart) -> Result<Self, Error> {
        Self::with_options(start, BattleOptions::default(), &mut Rng::new(0))
    }
    pub fn with_options(
        start: BattleStart,
        options: BattleOptions,
        rng: &mut Rng,
    ) -> Result<Self, Error> {
        Self::with_mode(
            start,
            options,
            rng,
            pieces::registry(),
            AVENGER.upgrades(),
            BattleRules::default(),
        )
    }
    pub fn with_mode(
        start: BattleStart,
        options: BattleOptions,
        rng: &mut Rng,
        piece_catalog: &'static PieceCatalog,
        upgrade_tree: UpgradeTree,
        rules: BattleRules,
    ) -> Result<Self, Error> {
        Self::build(start, options, rng, piece_catalog, upgrade_tree, rules, BattleSetup::Combat)
    }

    pub(crate) fn for_roster(
        players: Vec<PlayerPiece>,
        piece_catalog: &'static PieceCatalog,
        upgrade_tree: UpgradeTree,
        rules: BattleRules,
    ) -> Result<Self, Error> {
        Self::build(
            BattleStart {
                players,
                encounter: Encounter { enemies: vec![], royal_id: 0, additional_royal_ids: vec![] },
            },
            BattleOptions::default(),
            &mut Rng::new(0),
            piece_catalog,
            upgrade_tree,
            rules,
            BattleSetup::Roster,
        )
    }
    pub fn piece_catalog(&self) -> &'static PieceCatalog {
        self.piece_catalog
    }
    pub(crate) fn upgrade_tree(&self) -> UpgradeTree {
        self.upgrade_tree
    }
    pub fn piece_definition(&self, kind: PieceType) -> Option<&'static PieceDefinition> {
        self.piece_catalog.definition(kind)
    }
    pub fn piece_name(&self, kind: PieceType) -> &'static str {
        self.piece_catalog.piece_name(kind)
    }
    fn build(
        start: BattleStart,
        options: BattleOptions,
        rng: &mut Rng,
        piece_catalog: &'static PieceCatalog,
        upgrade_tree: UpgradeTree,
        rules: BattleRules,
        setup: BattleSetup,
    ) -> Result<Self, Error> {
        let sandbox = matches!(setup, BattleSetup::Sandbox);
        let requires_mana = matches!(rules.player_movement, PlayerMovement::Mana(_))
            || rules.ability_mana_cost.is_some();
        if options.actions_per_turn == 0 || (requires_mana && rules.mana.is_none()) {
            return Err(Error::InvalidSetup);
        }
        let mut events = vec![];
        let mut board = Board::new(8, 8)?;
        board.set_catalog(
            piece_catalog.catalog(),
            vec!["player".into(), "enemy".into(), "corpse".into()],
            vec![1, -1, 1],
        )?;
        let mut ids = HashSet::new();
        let mut origins = HashSet::new();
        if options.capture_duel && (start.players.len() != 1 || start.encounter.enemies.len() != 1
            || start.players[0].position.is_none() || options.enemy_racing_goal.is_some()) {
            return Err(Error::InvalidSetup);
        }
        let mut king_id = None;
        for p in &start.players {
            if !ids.insert(p.id)
                || piece_catalog.definition(p.kind).is_none()
                || board.index(p.origin).is_none()
                || !origins.insert(p.origin)
            {
                return Err(Error::InvalidSetup);
            }
            if (p
                .persistent
                .get("royal")
                .map(|&v| v != 0)
                .unwrap_or_else(|| piece_catalog.is_royal(p.kind)))
                && king_id.replace(p.id).is_some()
            {
                return Err(Error::InvalidSetup);
            }
            if let Some(pos) = p.position {
                if board.piece_at(pos)?.is_some() {
                    return Err(Error::InvalidSetup);
                }
                board.set_piece(
                    pos,
                    Some(Piece {
                        kind: p.kind,
                        owner: PLAYER,
                        id: p.id,
                    }),
                )?
            }
        }
        // Keep the ordinary objective ID for AI and capture processing without granting royal traits.
        let king_id = king_id
            .or_else(|| options.capture_duel.then(|| start.players[0].id))
            .or_else(|| {
                start
                    .players
                    .iter()
                    .find(|p| p.kind == pieces::WAREHOUSE)
                    .map(|p| p.id)
            })
            .or(if sandbox { Some(0) } else { None })
            .ok_or(Error::InvalidSetup)?;
        let mut players = start.players;
        for p in &mut players {
            p.persistent.remove("hunger_worsened");
        }
        let mut required_royals = start.encounter.additional_royal_ids.clone();
        required_royals.push(start.encounter.royal_id);
        if required_royals
            .iter()
            .copied()
            .collect::<HashSet<_>>()
            .len()
            != required_royals.len()
        {
            return Err(Error::InvalidSetup);
        }
        let mut found_royals = HashSet::new();
        let mut enemy_positions = HashSet::new();
        for e in &start.encounter.enemies {
            if !ids.insert(e.id)
                || piece_catalog.definition(e.kind).is_none()
                || !enemy_positions.insert(e.position)
            {
                return Err(Error::InvalidSetup);
            }
            if required_royals.contains(&e.id) {
                found_royals.insert(e.id);
            }
            if let Some(old) = board.piece_at(e.position)? {
                if old.owner == ENEMY {
                    return Err(Error::InvalidSetup);
                }
                if let Some(p) = players.iter_mut().find(|p| p.id == old.id) {
                    p.position = None;
                    events.push(format!(
                        "역습: {}의 아군 {}이 제거되었습니다.",
                        square(e.position),
                        piece_catalog.piece_name(p.kind)
                    ));
                }
            }
            board.set_piece(
                e.position,
                Some(Piece {
                    kind: e.kind,
                    owner: ENEMY,
                    id: e.id,
                }),
            )?
        }
        if matches!(setup, BattleSetup::Combat) && found_royals.len() != required_royals.len() {
            return Err(Error::InvalidSetup);
        }
        let mut programs = BTreeMap::new();
        for definition in piece_catalog.battle_definitions() {
            programs.insert(
                (definition.kind, None),
                Program::parse(&(definition.movement)())?,
            );
            for layer in definition.layers {
                if let Some(LayerMovement::Program(source)) = layer.movement {
                    programs.insert(
                        (definition.kind, Some(layer.id)),
                        Program::parse(&source())?,
                    );
                }
            }
        }
        let initial_double_step = Program::parse(pieces::movement::INITIAL_DOUBLE_STEP)?;
        let moved_ids = players.iter().filter(|p| p.moved).map(|p| p.id).collect();
        let mut battle = Self {
            piece_catalog,
            upgrade_tree,
            rules,
            mana: if matches!(setup, BattleSetup::Roster) {
                0
            } else {
                rules.mana.map_or(0, |policy| policy.initial)
            },
            timed_effects: TimedEffects::default(),
            legacy_subspace: false,
            combat_stats: board
                .cells()
                .iter()
                .flatten()
                .filter_map(|p| {
                    let (health, attack) = piece_catalog.definition(p.kind)?.initial_stats()?;
                    Some((
                        p.id,
                        CombatStats {
                            health,
                            max_health: health,
                            attack,
                            ..CombatStats::default()
                        },
                    ))
                })
                .collect(),
            active_layers: BTreeMap::new(),
            movement_god_this_turn: false,
            limited_cards_played_this_turn: BTreeSet::new(),
            legacy_card_balance: false,
            legacy_cell_effects: false,
            legacy_gun_barrage: false,
            ppongtta_piece: None,
            en_passant: None,
            enemy_racing_goal: options.enemy_racing_goal,
            events,
            combat_events: vec![],
            record_action_events: true,
            capture_records: Vec::new(),
            capture_origin: None,
            copied_piece_kind: None,
            wards: HashSet::new(),
            kind_passives: HashMap::new(),
            gambler_dice: HashMap::new(),
            temporary_upgrades: BTreeMap::new(),
            legacy_divinity: None,
            legacy_summons: None,
            limiter: HashMap::new(),
            self_defense_target: None,
            initiative_turns_left: if options.initiative && !options.enemy_initiative {
                INITIATIVE_TURNS
            } else {
                0
            },
            enemy_initiative_turns_left: if options.enemy_initiative && !options.initiative {
                INITIATIVE_TURNS
            } else {
                0
            },
            absorbed: HashMap::new(),
            boss_id: start.encounter.royal_id,
            boss: start
                .encounter
                .enemies
                .iter()
                .find(|p| p.id == start.encounter.royal_id)
                .and_then(|p| piece_catalog.definition(p.kind)?.boss)
                .map(|initialize| initialize()),
            actions_left: options.actions_per_turn,
            normal_actions_used: 0,
            limiter_turn: false,
            forced_turn_end: false,
            arbiter: options.arbiter,
            legacy_enemy_only_arbiter: false,
            actions_per_turn: options.actions_per_turn,
            board,
            turn: PLAYER,
            result: GameResult::Ongoing,
            phase: Phase::Active,
            royal_id: start.encounter.royal_id,
            additional_royal_ids: start.encounter.additional_royal_ids,
            king_id,
            capture_duel: options.capture_duel,
            players,
            programs: Arc::new(programs),
            initial_double_step: Arc::new(initial_double_step),
            moved_ids,
            mechanics: mechanics::Mechanics::new(rng.clone()),
            sandbox,
        };
        if let Some(boss) = &battle.boss {
            battle.combat_stats.insert(
                battle.boss_id,
                CombatStats {
                    health: boss.hp,
                    max_health: boss.hp,
                    ..CombatStats::default()
                },
            );
        }
        battle.initialize_statuses();
        if matches!(setup, BattleSetup::Roster) {
            battle.phase = Phase::Finished;
            return Ok(battle);
        }
        if options.arbiter {
            for (_, piece) in battle.living(PLAYER).into_iter().chain(battle.living(ENEMY)) {
                battle.sync_arbiter_status(piece.id, piece.owner)?;
            }
        }
        battle.roll_gambler_dice(None);
        crate::content::statuses::resolve_phase(
            &mut battle,
            crate::content::statuses::StatusPhase::BattleStart,
        )?;
        battle.mechanics.enemy_actions = options.actions_per_turn;
        battle.update_result(ResultReason::Counterattack);
        if options.self_defense && battle.phase == Phase::Active {
            let living: Vec<_> = battle
                .board
                .cells()
                .iter()
                .flatten()
                .filter(|p| p.owner == PLAYER)
                .collect();
            let target = living[rng.index(living.len())];
            battle.self_defense_target = Some(target.id);
            battle.events.push(format!(
                "호신용품: 아군 {}이 보호 대상으로 선택되었습니다. 적에게 포획되면 포획자도 사망합니다.",
                battle.piece_name(target.kind)
            ));
        }
        if battle.phase == Phase::Active {
            battle.resolve_turn_abilities(true)?;
        }
        Ok(battle)
    }
    /// Isolated board using the normal movement and mechanics pipeline.
    pub fn sandbox() -> Result<Self, Error> {
        Self::sandbox_with_catalog(pieces::registry(), AVENGER.upgrades(), BattleRules::default())
    }

    pub(crate) fn sandbox_with_catalog(
        catalog: &'static PieceCatalog,
        upgrade_tree: UpgradeTree,
        rules: BattleRules,
    ) -> Result<Self, Error> {
        Self::build(
            BattleStart {
                players: vec![],
                encounter: Encounter {
                    enemies: vec![],
                    royal_id: 0,
                    additional_royal_ids: vec![],
                },
            },
            BattleOptions::default(),
            &mut Rng::new(0),
            catalog,
            upgrade_tree,
            rules,
            BattleSetup::Sandbox,
        )
    }
    pub fn sandbox_place(
        &mut self,
        id: PieceId,
        kind: PieceType,
        owner: PlayerId,
        at: Position,
    ) -> Result<(), Error> {
        if !self.sandbox
            || owner > ENEMY
            || self.piece_definition(kind).is_none()
            || self.piece_catalog.is_monopiece(kind)
            || self.board.piece_at(at)?.is_some()
            || self.board.cells().iter().flatten().any(|p| p.id == id)
        {
            return Err(Error::InvalidSetup);
        }
        let piece = Piece { id, kind, owner };
        self.board.set_piece(at, Some(piece))?;
        self.initialize_layered_piece(piece);
        if owner == PLAYER {
            self.players.push(PlayerPiece {
                id,
                kind,
                origin: at,
                position: Some(at),
                moved: false,
                upgrades: vec![],
                persistent: BTreeMap::new(),
            });
            self.sandbox_ally_added();
        }
        self.mechanics.statuses.insert(id, PieceStatus::default());
        self.sync_arbiter_status(id, owner)?;
        self.roll_gambler_die(piece);
        Ok(())
    }
    fn place_new_piece(&mut self, at: Position, piece: Piece) -> Result<(), Error> {
        if self.piece_definition(piece.kind).is_none() {
            return Err(Error::InvalidSetup);
        }
        self.board.set_piece(at, Some(piece))?;
        self.initialize_layered_piece(piece);
        self.sync_arbiter_status(piece.id, piece.owner)
    }

    pub fn sandbox_remove(&mut self, at: Position) -> Result<(), Error> {
        if !self.sandbox {
            return Err(Error::IllegalAction);
        }
        let piece = self.board.piece_at(at)?.ok_or(Error::IllegalAction)?;
        self.board.set_piece(at, None)?;
        self.active_layers.remove(&piece.id);
        self.players.retain(|p| p.id != piece.id);
        self.mechanics.statuses.remove(&piece.id);
        self.mechanics.pending_agility.remove(&piece.id);
        self.kind_passives.remove(&piece.id);
        self.moved_ids.remove(&piece.id);
        self.wards.remove(&piece.id);
        self.limiter.remove(&piece.id);
        self.gambler_dice.remove(&piece.id);
        self.mechanics
            .used
            .retain(|usage| !usage.belongs_to(piece.id));
        self.mechanics
            .turn_used
            .retain(|usage| !usage.belongs_to(piece.id));
        Ok(())
    }
    pub fn sandbox_change_kind(&mut self, at: Position, kind: PieceType) -> Result<(), Error> {
        if !self.sandbox
            || self.piece_definition(kind).is_none()
            || self.piece_catalog.is_monopiece(kind)
        {
            return Err(Error::IllegalAction);
        }
        let mut piece = self.board.piece_at(at)?.ok_or(Error::IllegalAction)?;
        piece.kind = kind;
        self.board.set_piece(at, Some(piece))?;
        self.initialize_layered_piece(piece);
        if let Some(p) = self.players.iter_mut().find(|p| p.id == piece.id) {
            p.kind = kind;
        }
        self.mechanics
            .statuses
            .insert(piece.id, PieceStatus::default());
        self.mechanics.pending_agility.remove(&piece.id);
        self.kind_passives.remove(&piece.id);
        self.roll_gambler_die(piece);
        Ok(())
    }
    pub fn sandbox_actions(&self, from: Position) -> Result<Vec<DefaultAction>, Error> {
        Ok(self
            .sandbox_battle_actions(from)?
            .into_iter()
            .filter_map(|action| action.legacy_action())
            .collect())
    }
    pub fn sandbox_battle_actions(&self, from: Position) -> Result<Vec<BattleAction>, Error> {
        let (actions, groups) = self.sandbox_candidates(from)?;
        Ok(Self::actions_for_search(actions, groups))
    }
    pub fn sandbox_ability_candidates(
        &self,
        from: Position,
    ) -> Result<Vec<AbilityCandidate>, Error> {
        let (actions, groups) = self.sandbox_candidates(from)?;
        self.ability_candidates_from(from, actions, groups)
    }
    fn sandbox_candidates(
        &self,
        from: Position,
    ) -> Result<(Vec<BattleAction>, Vec<AbilityCandidate>), Error> {
        if !self.sandbox {
            return Err(Error::IllegalAction);
        }
        let actor = self.board.piece_at(from)?.ok_or(Error::IllegalAction)?;
        if self.time_stop().is_some() && actor.owner == PLAYER {
            return Ok((vec![], vec![]));
        }
        if self.sandbox_uses_move_right(actor) {
            let mut next = self.clone();
            next.enable_card_movement();
            return next.battle_candidates(from, true);
        }
        self.battle_candidates(from, false)
    }
    fn sandbox_uses_move_right(&self, piece: Piece) -> bool {
        self.turn == PLAYER && self.stats(piece.id).move_rights > 0
    }
    pub fn sandbox_apply_action(&mut self, action: &DefaultAction) -> Result<(), Error> {
        let action = self
            .sandbox_battle_actions(action.first.from)?
            .into_iter()
            .find(|candidate| candidate.legacy_action().as_ref() == Some(action))
            .ok_or(Error::IllegalAction)?;
        self.sandbox_apply_battle_action(&action)
    }
    pub fn sandbox_apply_battle_action(&mut self, action: &BattleAction) -> Result<(), Error> {
        if !self.sandbox || self.pending_choice().is_some() {
            return Err(Error::IllegalAction);
        }
        let piece = self
            .board
            .piece_at(action.from())?
            .ok_or(Error::IllegalAction)?;
        let action = match action {
            BattleAction::Ability(action) => self
                .sandbox_ability_candidates(action.from)?
                .into_iter()
                .any(|candidate| candidate.accepts(action))
                .then(|| BattleAction::Ability(action.clone()))
                .ok_or(Error::IllegalAction)?,
            _ => self
                .sandbox_battle_actions(action.from())?
                .into_iter()
                .find(|candidate| candidate == action)
                .ok_or(Error::IllegalAction)?,
        };
        let mut next = self.clone();
        next.combat_events.clear();
        if self.sandbox_uses_move_right(piece) {
            next.enable_card_movement();
        } else {
            next.turn = piece.owner;
        }
        next.normal_actions_used = 0;
        next.actions_left = u8::MAX;
        next.apply_battle_action_unchecked(&action)?;
        next.rules = self.rules;
        next.turn = PLAYER;
        next.reset_turn_budget();
        *self = next;
        Ok(())
    }
    pub fn sandbox_progress_effects(&mut self) -> Result<(), Error> {
        if !self.sandbox || self.pending_choice().is_some() {
            return Err(Error::IllegalAction);
        }
        self.transact(|battle| {
            battle.combat_events.clear();
            battle.turn = PLAYER;
            battle.advance_turn()?;
            battle.advance_turn()
        })
    }
    pub fn sandbox_drone_ability(&mut self, from: Position) -> Result<(), Error> {
        self.sandbox_apply_battle_action(&BattleAction::Ability(AbilityAction {
            from,
            id: ActiveAbilityId::SelfDestruct,
            targets: vec![from],
            copied_kind: None,
        }))
    }
    fn reset_turn_budget(&mut self) {
        self.normal_actions_used = 0;
        if let Some(boss) = self.boss.as_mut() {
            boss.movement_used = false;
            boss.special_used = false;
        }
        for piece in self
            .board
            .cells()
            .iter()
            .flatten()
            .copied()
            .filter(|piece| piece.owner == self.turn)
        {
            if let Some(bonus) = self.mechanics.pending_agility.remove(&piece.id) {
                let status = self.mechanics.statuses.entry(piece.id).or_default();
                // Match grant_agility's stacking; the budget is summed once below.
                status.agility = status.agility.saturating_add(bonus);
            }
        }
        self.refresh_remaining_turn_budget();
    }
    /// Recount currently spendable actions without starting a turn or paying pending bonuses.
    fn refresh_remaining_turn_budget(&mut self) {
        if self.turn == PLAYER && self.time_stop().is_some() {
            self.actions_left = 0;
            self.limiter_turn = false;
            return;
        }
        let used = if self.uses_move_rights() && self.turn == PLAYER {
            // With movement rights this counter limits stationary actions only.
            0
        } else {
            self.normal_actions_used
        };
        self.actions_left = self.side_actions(self.turn).saturating_sub(used);
        if let Some(boss) = self.boss.as_ref().filter(|_| self.turn == ENEMY) {
            // The dictator has exactly one movement and one stationary ability;
            // agility and limiter budgets cannot grant a third boss action.
            let slots = u8::from(!boss.movement_used) + u8::from(!boss.special_used);
            self.actions_left = self.actions_left.min(slots);
            self.limiter_turn = false;
            return;
        }
        let bonus = self
            .board
            .cells()
            .iter()
            .flatten()
            .filter(|p| p.owner == self.turn)
            .fold(0u8, |n, p| n.saturating_add(self.agility(p.id)));
        self.actions_left = self.actions_left.saturating_add(bonus);
        let remaining_moves = self
            .limiter
            .values()
            .filter(|s| s.owner == self.turn)
            .fold(0u8, |total, s| total.saturating_add(s.moves_left));
        self.limiter_turn = remaining_moves > 0;
        self.actions_left = self.actions_left.saturating_add(remaining_moves);
    }
    /// Run boundary: keep identities, deaths and permanent growth; discard combat state.
    pub(crate) fn reset_after_battle(&mut self) -> Result<(), Error> {
        let mut roster = self.outcome();
        for p in &mut roster {
            p.position = p.position.map(|_| p.origin);
            p.moved = false;
        }
        self.replace_roster_at_rest(roster)?;
        self.mana = 0;
        if let Some(upgrades) = &mut self.legacy_divinity {
            for upgrade in upgrades.values_mut() {
                upgrade.in_current_battle = false;
            }
        }
        if let Some(summons) = &mut self.legacy_summons {
            for in_current_battle in summons.values_mut() {
                *in_current_battle = false;
            }
        }
        Ok(())
    }
    pub(crate) fn replace_roster_at_rest(&mut self, roster: Vec<PlayerPiece>) -> Result<(), Error> {
        if self.phase != Phase::Finished {
            return Err(Error::IllegalAction);
        }
        let mut next = self.board.without_extra_cells();
        for rank in 0..8 {
            for file in 0..8 {
                next.set_piece(Position::new(file, rank), None)?;
            }
        }
        for p in &roster {
            if self.piece_definition(p.kind).is_none() {
                return Err(Error::InvalidSetup);
            }
            if let Some(pos) = p.position {
                if next.piece_at(pos)?.is_some() {
                    return Err(Error::InvalidSetup);
                }
                next.set_piece(
                    pos,
                    Some(Piece {
                        id: p.id,
                        kind: p.kind,
                        owner: PLAYER,
                    }),
                )?;
            }
        }
        self.combat_stats.clear();
        self.active_layers.clear();
        self.timed_effects = TimedEffects::default();
        self.clear_time_stop_choices();
        self.movement_god_this_turn = false;
        self.ppongtta_piece = None;
        self.wards.clear();
        self.kind_passives.clear();
        self.gambler_dice.clear();
        self.temporary_upgrades.clear();
        self.mechanics.used.clear();
        self.mechanics.turn_used.clear();
        self.mechanics.temporary_pieces.clear();
        self.limiter.clear();
        self.forced_turn_end = false;
        self.self_defense_target = None;
        self.initiative_turns_left = 0;
        self.enemy_initiative_turns_left = 0;
        self.absorbed.clear();
        self.moved_ids = roster.iter().filter(|p| p.moved).map(|p| p.id).collect();
        self.board = next;
        self.players = roster;
        self.clear_cell_effects();
        self.initialize_statuses();
        Ok(())
    }
    /// Change a permanent kind without moving the piece or resetting combat state.
    pub(crate) fn set_permanent_upgrade(
        &mut self,
        id: PieceId,
        kind: PieceType,
        upgrades: Vec<String>,
        in_combat: bool,
    ) -> Result<(), Error> {
        if self.piece_definition(kind).is_none() {
            return Err(Error::InvalidSetup);
        }
        let player = self
            .players
            .iter()
            .find(|p| p.id == id)
            .ok_or(Error::IllegalAction)?;
        let board_piece = if let Some(at) = player.position {
            let piece = self.board.piece_at(at)?.ok_or(Error::IllegalAction)?;
            if piece.owner != PLAYER || piece.id != id {
                return Err(Error::IllegalAction);
            }
            let upgraded = Piece { kind, ..piece };
            self.board.set_piece(at, Some(upgraded))?;
            Some(upgraded)
        } else {
            None
        };
        let player = self.players.iter_mut().find(|p| p.id == id).unwrap();
        player.kind = kind;
        player.upgrades = upgrades;
        self.temporary_upgrades.remove(&id);
        if let Some(originals) = &mut self.legacy_divinity {
            originals.remove(&id);
        }
        self.refresh_upgrade_effects(id, board_piece, in_combat);
        Ok(())
    }
    fn refresh_upgrade_effects(
        &mut self,
        id: PieceId,
        board_piece: Option<Piece>,
        in_combat: bool,
    ) {
        let combat_piece = board_piece.filter(|_| in_combat);
        if let Some(piece) = combat_piece {
            self.roll_gambler_die(piece);
        } else {
            self.gambler_dice.remove(&id);
        }
        if let Some(passive) = self.kind_passives.remove(&id) {
            if passive.ward {
                self.wards.remove(&id);
            }
            if let Some(status) = self.mechanics.statuses.get_mut(&id) {
                let removed = status.agility.min(passive.agility);
                status.agility -= removed;
                if board_piece.is_some() && self.phase == Phase::Active && self.turn == PLAYER {
                    self.actions_left = self.actions_left.saturating_sub(removed);
                }
            }
        }
        if let Some(piece) = combat_piece.filter(|_| self.phase == Phase::Active) {
            self.apply_kind_passive(piece);
        }
    }
    pub fn player_pieces(&self) -> &[PlayerPiece] {
        &self.players
    }
    pub fn has_temporary_upgrade(&self, id: PieceId) -> bool {
        self.temporary_upgrades.contains_key(&id)
    }
    pub fn absorbed_kinds(&self, id: PieceId) -> Vec<PieceType> {
        let mut kinds: Vec<_> = self
            .absorbed
            .get(&id)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        kinds.sort_unstable();
        kinds
    }
    /// Compatibility projection for callers using the original movement protocol.
    pub fn legal_actions(&self, from: Position) -> Result<Vec<DefaultAction>, Error> {
        self.actions_from(from, true)
    }

    pub fn battle_actions(&self, from: Position) -> Result<Vec<BattleAction>, Error> {
        let (actions, groups) = self.battle_candidates(from, true)?;
        Ok(Self::actions_for_search(actions, groups))
    }

    /// Shared candidate generation for executable actions and interactive target selection.
    fn battle_candidates(
        &self,
        from: Position,
        enforce_turn: bool,
    ) -> Result<(Vec<BattleAction>, Vec<AbilityCandidate>), Error> {
        let actions = self.battle_actions_from(from, enforce_turn)?;
        let actor = self.board.piece_at(from)?.ok_or(Error::IllegalAction)?;
        Ok((
            actions,
            self.group_ability_candidates(actor, from, enforce_turn),
        ))
    }

    // Search uses one deterministic selection per group; interactive callers
    // can choose any legal selection from the same target pool.
    fn actions_for_search(
        mut actions: Vec<BattleAction>,
        groups: Vec<AbilityCandidate>,
    ) -> Vec<BattleAction> {
        for candidate in groups {
            let targets = candidate
                .targets
                .iter()
                .copied()
                .take(candidate.min_targets)
                .collect();
            actions.push(BattleAction::Ability(candidate.action(targets)));
        }
        actions
    }

    pub fn gambler_die(&self, id: PieceId) -> Option<u8> {
        self.piece_position(id)
            .filter(|(_, piece)| {
                self.piece_definition(piece.kind)
                    .is_some_and(|d| d.rolled_movement.is_some())
            })
            .and_then(|_| self.gambler_dice.get(&id).copied())
    }
    fn roll_gambler_die(&mut self, piece: Piece) {
        let Some(movement) = self
            .piece_definition(piece.kind)
            .and_then(|d| d.rolled_movement)
        else {
            self.gambler_dice.remove(&piece.id);
            return;
        };
        let face = self.mechanics.rng.index(movement.faces.len());
        let die = (face + 1) as u8;
        self.gambler_dice.insert(piece.id, die);
        let kind = movement.faces[face];
        self.events.push(format!(
            "{}: 주사위 {} · {} 행마",
            self.piece_name(piece.kind),
            die,
            self.piece_name(kind)
        ));
    }
    fn roll_gambler_dice(&mut self, owner: Option<PlayerId>) {
        let pieces: Vec<_> = self
            .board
            .cells()
            .iter()
            .flatten()
            .copied()
            .filter(|p| {
                owner.is_none_or(|side| p.owner == side)
                    && self
                        .piece_definition(p.kind)
                        .is_some_and(|d| d.rolled_movement.is_some())
            })
            .collect();
        for piece in pieces {
            self.roll_gambler_die(piece);
        }
    }
    pub fn apply_piece_action(&mut self, action: &DefaultAction) -> Result<(), Error> {
        let action = self
            .battle_actions_from(action.first.from, true)?
            .into_iter()
            .find(|candidate| candidate.legacy_action().as_ref() == Some(action))
            .ok_or(Error::IllegalAction)?;
        self.transact(|battle| battle.apply_battle_action_unchecked(&action))
    }

    pub fn apply_battle_action(&mut self, action: &BattleAction) -> Result<(), Error> {
        match action {
            BattleAction::Ability(ability) => {
                self.validate_ability_action(ability)?;
                self.transact(|battle| battle.apply_battle_action_unchecked(action))
            }
            BattleAction::Move(action) => {
                let legal = self.battle_actions_from(action.first.from, true)?.into_iter()
                    .find(|candidate| matches!(candidate, BattleAction::Move(known) if known == action))
                    .ok_or(Error::IllegalAction)?;
                self.transact(|battle| battle.apply_battle_action_unchecked(&legal))
            }
        }
    }

    #[cfg(test)]
    fn apply_piece_action_unchecked(&mut self, action: &DefaultAction) -> Result<(), Error> {
        let action = self
            .battle_actions_from(action.first.from, false)?
            .into_iter()
            .find(|candidate| candidate.legacy_action().as_ref() == Some(action))
            .unwrap_or_else(|| BattleAction::Move(action.clone()));
        self.transact(|battle| battle.apply_battle_action_unchecked(&action))
    }

    fn transact<T, E>(&mut self, apply: impl FnOnce(&mut Self) -> Result<T, E>) -> Result<T, E> {
        let mut next = self.clone();
        let result = apply(&mut next)?;
        *self = next;
        Ok(result)
    }

    fn apply_battle_action_unchecked(
        &mut self,
        action: &BattleAction,
    ) -> Result<(), Error> {
        if self.phase != Phase::Active {
            return Err(Error::Finished);
        }
        if self.turn == PLAYER && self.time_stop().is_some() {
            return Err(Error::IllegalAction);
        }
        let piece = self
            .board
            .piece_at(action.from())?
            .ok_or(Error::IllegalAction)?;
        if piece.owner != self.turn
            && !(self.uses_move_rights() && self.turn == PLAYER && self.player_controls(piece))
        {
            return Err(Error::WrongTurn);
        }
        if !self.can_act(piece) {
            return Err(Error::IllegalAction);
        }
        let boss_actor = self.is_boss_actor(piece);
        let boss_movement = Self::boss_battle_action_is_movement(action);
        if boss_actor && !self.boss_slot_available(boss_movement) {
            return Err(Error::IllegalAction);
        }
        if let BattleAction::Ability(ability) = action {
            self.apply_active_ability(piece, ability)?;
            if self.uses_mana_movement() {
                self.settle_mana();
            }
            return Ok(());
        }
        let BattleAction::Move(action) = action else {
            unreachable!()
        };
        let mana_cost = self.move_mana_cost(piece);
        if mana_cost.is_some_and(|cost| !self.can_afford_mana(cost)) {
            return Err(Error::IllegalAction);
        }
        let arbiter_move = piece.owner == self.turn && self.status(piece.id).arbiter;
        let victim = self.warded_victim(action, piece.owner)?;
        let swapped_piece = if action.first.effect == crate::Effect::Shift {
            self.board.piece_at(action.first.take)?
        } else {
            None
        };
        let movement = if let Some((at, victim)) = victim {
            self.consume_capture_ward(at, Some(victim))?;
            let mut movement = MoveResolution::new(self.record_action_events);
            movement.contact(at, victim, ActionResult::Ward);
            movement
        } else {
            let movement = self.apply_movement_with_cell_effects(action)?;
            self.resolve_piece_action(
                piece,
                action.first.from,
                swapped_piece.map(|swapped| (swapped, action.first.take)),
            )?;
            movement
        };
        let move_succeeded = victim.is_none()
            && (movement.last_landing.is_some() || self.legacy_enemy_only_arbiter);
        movement.record(self, action, piece);
        if piece.owner == ENEMY {
            self.en_passant = if action.first.effect != crate::Effect::Shift
                && self.matches_kind(piece, PAWN)
                && (action.first.from.rank - action.first.move_to.rank).abs() == 2
            {
                Some((
                    piece.id,
                    Position::new(
                        action.first.from.file,
                        (action.first.from.rank + action.first.move_to.rank) / 2,
                    ),
                ))
            } else {
                None
            };
        }
        if boss_actor {
            self.spend_boss_slot(boss_movement);
        }
        let end_turn_after_move = arbiter_move
            && move_succeeded
            && self.turn == piece.owner
            && self.phase == Phase::Active;
        self.complete_action(
            piece,
            true,
            !action.free_move,
            mana_cost.is_some(),
            end_turn_after_move,
        )?;
        // A resolved capture attempt can damage or consume a ward without landing.
        if let Some(cost) = mana_cost {
            self.spend_mana(cost)?;
        }
        if self.uses_mana_movement() {
            self.settle_mana();
        }
        Ok(())
    }

    fn apply_movement_with_cell_effects(&mut self, action: &DefaultAction) -> Result<MoveResolution, Error> {
        self.resolve_action_cell_effects(|battle| {
            let from = action.first.from;
            let leaves_corpse = battle
                .board
                .piece_at(from)?
                .and_then(|piece| battle.piece_definition(piece.kind))
                .is_some_and(|definition| definition.leaves_corpse_on_move);
            let mut movement = battle.apply_effect(action, ActionSource::PieceMove)?;
            if leaves_corpse && movement.last_landing.is_some_and(|landing| landing != from) {
                if let Some(change) = battle.leave_movement_corpse(from)? {
                    movement.corpse_changes.push(change);
                }
            }
            Ok(movement)
        })
    }

    fn resolve_action_cell_effects<T>(
        &mut self,
        apply: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let probes = self.cell_transition_probes()?;
        let outcome = apply(self)?;
        self.resolve_cell_transitions(probes)?;
        Ok(outcome)
    }

    fn resolve_piece_action(
        &mut self,
        actor: Piece,
        from: Position,
        swapped: Option<(Piece, Position)>,
    ) -> Result<(), Error> {
        self.check_king_goal(actor, from);
        if let Some((swapped, before)) = swapped {
            self.moved_ids.insert(swapped.id);
            self.mechanics.turn_moved.insert(swapped.id);
            self.check_king_goal(swapped, before);
        }
        if let Some((at, _)) = self.piece_position(actor.id) {
            self.resolve_battle_event(BattleEvent::PieceActionResolved { actor, from, at })?;
        }
        Ok(())
    }

    fn consume_capture_ward(&mut self, at: Position, victim: Option<Piece>) -> Result<bool, Error> {
        let Some(victim) = victim else {
            return Ok(false);
        };
        if !self.consume_hit_ward(victim.id)? {
            return Ok(false);
        }
        self.combat_events.push(CombatEvent::StatusTriggered {
            piece_id: victim.id,
            at,
            status: StatusId::Ward,
        });
        self.events.push(format!(
            "가호: {}의 포획을 한 번 막았습니다.",
            self.piece_name(victim.kind)
        ));
        Ok(true)
    }
    fn complete_action(
        &mut self,
        piece: Piece,
        moved: bool,
        spend_move_right: bool,
        uses_mana_budget: bool,
        end_turn_after_move: bool,
    ) -> Result<(), Error> {
        self.expire_piece_statuses(piece.id, crate::content::statuses::Duration::NextAction)?;
        if moved {
            self.moved_ids.insert(piece.id);
        }
        if self.uses_move_rights() && self.turn == PLAYER {
            if moved {
                if spend_move_right {
                    let stats = self.stats_mut(piece.id);
                    stats.move_rights = stats.move_rights.saturating_sub(1);
                }
            } else {
                self.normal_actions_used = self.normal_actions_used.saturating_add(1);
            }
            self.forced_turn_end = end_turn_after_move;
            return self.finish_forced_turn();
        }
        self.forced_turn_end |= end_turn_after_move;
        let limiter_expired = if let Some(state) = self.limiter.get_mut(&piece.id) {
            state.moves_left = state.moves_left.saturating_sub(1);
            state.moves_left == 0
        } else if !uses_mana_budget {
            if self.normal_actions_used >= self.side_actions(piece.owner)
                && self.agility(piece.id) > 0
            {
                self.mechanics.statuses.entry(piece.id).or_default().agility -= 1;
            } else {
                self.normal_actions_used = self.normal_actions_used.saturating_add(1);
            }
            false
        } else {
            false
        };
        if moved {
            if let Some(p) = self.players.iter_mut().find(|p| p.id == piece.id) {
                p.moved = true;
            }
        }
        if !uses_mana_budget {
            self.actions_left = self.actions_left.saturating_sub(1);
        }
        if self.is_boss_actor(piece) && self.boss_actions_spent() {
            self.forced_turn_end = true;
        }
        if limiter_expired && self.phase == Phase::Active {
            self.remove_for_limiter(&[piece.id])?;
            self.events
                .push("리미터 해제: 이동 횟수를 모두 사용해 기물이 사망했습니다.".into());
            if self.phase == Phase::Active {
                self.forced_turn_end = true;
                self.finish_forced_turn()?;
            }
        } else {
            let side = self.turn;
            self.finish_forced_turn()?;
            if self.turn == side
                && self.phase == Phase::Active
                && !self.player_uses_mana_movement()
                && self.actions_left == 0
                && self.pending_choice().is_none()
            {
                self.advance_turn()?;
            }
        }
        Ok(())
    }
    /// Spend one announced slot without triggering any actor's action effects.
    pub(crate) fn forfeit_enemy_action(&mut self, boss_movement: Option<bool>) -> Result<(), Error> {
        if self.turn != ENEMY || self.phase != Phase::Active || self.pending_choice().is_some() {
            return Err(Error::IllegalAction);
        }
        if let Some(movement) = boss_movement {
            if !self.boss_slot_available(movement) {
                return Err(Error::IllegalAction);
            }
            self.spend_boss_slot(movement);
        }
        self.normal_actions_used = self.normal_actions_used.saturating_add(1);
        self.actions_left = self.actions_left.saturating_sub(1);
        if self.actions_left == 0 || self.boss_actions_spent() {
            self.advance_turn()?;
        }
        Ok(())
    }

    pub fn end_turn(&mut self) -> Result<(), Error> {
        self.transact(Self::advance_turn)
    }

    fn advance_turn(&mut self) -> Result<(), Error> {
        if self.pending_choice().is_some() {
            return Err(Error::IllegalAction);
        }
        if self.phase != Phase::Active {
            return Err(Error::Finished);
        }
        self.forced_turn_end = false;
        if self.turn == PLAYER {
            self.en_passant = None;
        }
        if self.turn == ENEMY && self.initiative_turns_left > 0 {
            self.initiative_turns_left -= 1;
            if self.initiative_turns_left == 0 {
                self.events
                    .push("선공권: 적 턴 10회가 지나 보호가 끝났습니다.".into());
            }
        }
        if self.turn == PLAYER && self.enemy_initiative_turns_left > 0 {
            self.enemy_initiative_turns_left -= 1;
            if self.enemy_initiative_turns_left == 0 {
                self.events
                    .push("선공권: 아군 턴 10회가 지나 적의 보호가 끝났습니다.".into());
            }
        }
        self.finish_stats_turn()?;
        self.finish_mechanics_turn()?;
        if self.phase != Phase::Active {
            return Ok(());
        }
        self.finish_timed_turn()?;
        if self.phase != Phase::Active {
            return Ok(());
        }
        self.turn = if self.turn == PLAYER { ENEMY } else { PLAYER };
        self.start_stats_turn()?;
        self.start_mechanics_turn()?;
        self.restore_choices_after_time_stop();
        if self.phase != Phase::Active {
            return Ok(());
        }
        self.roll_gambler_dice(Some(self.turn));
        self.forced_turn_end = false;
        self.reset_turn_budget();
        // The board editor advances both sides as one step and refreshes its own turn.
        if let Some(policy) = self.mana_policy().filter(|_| self.turn == PLAYER && !self.sandbox) {
            self.settle_mana();
            self.recover_mana(policy.turn_start);
        }
        self.resolve_turn_abilities(true)
    }
    pub(crate) fn finish_forced_turn(&mut self) -> Result<(), Error> {
        if self.forced_turn_end && self.phase == Phase::Active && self.pending_choice().is_none() {
            self.advance_turn()?;
        }
        Ok(())
    }
    pub fn limiter_status(&self, id: PieceId) -> Option<(bool, u8)> {
        self.limiter.get(&id).map(|s| (true, s.moves_left))
    }
}
fn push_unique_action(
    result: &mut Vec<DefaultAction>,
    seen: &mut Option<HashMap<u64, Vec<usize>>>,
    action: DefaultAction,
) {
    // Small move lists are cheaper to scan. Build the index only for crowded positions.
    if result.len() < 16 {
        if let Some(existing) = result.iter_mut().find(|existing| **existing == action) {
            if action.free_move && !existing.free_move {
                *existing = action;
            }
        } else {
            result.push(action);
        }
        return;
    }
    let seen = seen.get_or_insert_with(|| {
        let mut index: HashMap<u64, Vec<usize>> = HashMap::new();
        for (i, existing) in result.iter().enumerate() {
            index.entry(action_hash(existing)).or_default().push(i);
        }
        index
    });
    let hash = action_hash(&action);
    let indices = seen.entry(hash).or_default();
    if let Some(&i) = indices.iter().find(|&&i| result[i] == action) {
        if action.free_move && !result[i].free_move {
            result[i] = action;
        }
        return;
    }
    indices.push(result.len());
    result.push(action);
}
fn action_hash(action: &DefaultAction) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for step in action.steps() {
        step.from.hash(&mut hasher);
        step.take.hash(&mut hasher);
        step.move_to.hash(&mut hasher);
        std::mem::discriminant(&step.effect).hash(&mut hasher);
        step.transition.hash(&mut hasher);
    }
    hasher.finish()
}
pub fn square(p: Position) -> String {
    if (0..8).contains(&p.file) && (0..8).contains(&p.rank) {
        format!("{}{}", (b'a' + p.file as u8) as char, 8 - p.rank)
    } else {
        format!("({}, {})", p.file, p.rank)
    }
}

#[cfg(test)]
mod mode_tests {
    use super::*;
    use crate::modes::UpgradeEdge;
    use std::sync::LazyLock;

    fn knight_movement() -> String {
        pieces::movement::steps(pieces::movement::KNIGHT)
    }

    static TEST_PIECES: &[PieceDefinition] = &[
        pieces::king::DEFINITION,
        pieces::knight::DEFINITION,
        PieceDefinition {
            active_abilities: &[ActiveAbilityDefinition::shot(ShotProfile::new(
                100,
                0,
                3,
                ShotPath::Orthogonal,
            ))],
            ..PieceDefinition::new(ROOK, "rook", "룩", knight_movement)
        },
    ];
    static TEST_CATALOG: LazyLock<PieceCatalog> =
        LazyLock::new(|| PieceCatalog::new(TEST_PIECES, &[]));

    const TEST_TREE: &[UpgradeEdge] = &[UpgradeEdge {
        from: ROOK,
        to: KNIGHT,
        key: "test_upgrade",
        effect: "",
        requirement: "",
        required_owned: &[],
    }];

    #[test]
    fn isolated_battle_fixture_uses_its_configured_actions_and_growth() {
        let from = Position::new(3, 4);
        let jump = Position::new(5, 5);
        let slide = Position::new(3, 5);
        let shot_target = Position::new(3, 2);
        let mut players = Battle::standard_roster();
        players.retain(|p| p.id == 1 || p.id == 5);
        players[0].position = Some(from);
        let start = BattleStart {
            players,
            encounter: Encounter {
                enemies: vec![
                    EnemyPiece {
                        id: 100,
                        kind: KING,
                        position: Position::new(7, 0),
                    },
                    EnemyPiece {
                        id: 101,
                        kind: KNIGHT,
                        position: shot_target,
                    },
                ],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        };
        let mut default = Battle::new(start.clone()).unwrap();
        let mut custom = Battle::with_mode(
            start,
            BattleOptions::default(),
            &mut Rng::new(0),
            &TEST_CATALOG,
            UpgradeTree::new(TEST_TREE, &[]),
            BattleRules {
                player_movement: PlayerMovement::MoveRights,
                ..BattleRules::default()
            },
        )
        .unwrap();

        assert_eq!(default.piece_name(ROOK), custom.piece_name(ROOK));
        let available = custom.battle_actions(from).unwrap();
        assert!(!available
            .iter()
            .any(|action| matches!(action, BattleAction::Move(_))));
        assert!(custom.temporary_upgrade_options(1).contains(&KNIGHT));
        assert!(!default.temporary_upgrade_options(1).contains(&KNIGHT));

        let shot = available
            .into_iter()
            .find(|action| {
                if let BattleAction::Ability(ability) = action {
                    ability.id == ActiveAbilityId::Shoot && ability.targets == [shot_target]
                } else {
                    false
                }
            })
            .unwrap();
        assert!(matches!(
            default.apply_battle_action(&shot),
            Err(Error::IllegalAction)
        ));
        custom.apply_battle_action(&shot).unwrap();
        assert!(custom.board.piece_at(shot_target).unwrap().is_none());
        assert_eq!(custom.turn, PLAYER);

        custom.grant_move_rights(1, 1).unwrap();
        let custom_moves = custom.legal_actions(from).unwrap();
        assert!(!custom_moves
            .iter()
            .any(|action| action.first.move_to == slide));
        let custom_move = custom_moves
            .iter()
            .find(|action| action.first.move_to == jump)
            .unwrap();
        custom.apply_piece_action(custom_move).unwrap();
        assert_eq!(custom.stats(1).move_rights, 0);
        assert_eq!(custom.turn, PLAYER);

        let default_moves = default.legal_actions(from).unwrap();
        assert!(!default_moves
            .iter()
            .any(|action| action.first.move_to == jump));
        let default_move = default_moves
            .iter()
            .find(|action| action.first.move_to == slide)
            .unwrap();
        default.apply_piece_action(default_move).unwrap();
        assert_eq!(default.turn, ENEMY);
    }
}

#[cfg(test)]
mod dedupe_tests {
    use super::*;

    #[test]
    fn keeps_first_route_and_distinct_transition_after_indexing() {
        let mut result = Vec::new();
        let mut seen = None;
        for file in 0..16 {
            let mut action = DefaultAction::one(crate::ActionStep::new(
                Position::new(file, 0),
                Position::new(file, 1),
                Position::new(file, 1),
                crate::Effect::Move,
            ));
            action.route = Some(vec![Position::new(file, 1)]);
            push_unique_action(&mut result, &mut seen, action);
        }
        let mut duplicate = result[0].clone();
        duplicate.route = Some(vec![Position::new(7, 7)]);
        push_unique_action(&mut result, &mut seen, duplicate.clone());
        assert_eq!(result.len(), 16);
        assert_eq!(result[0].route, Some(vec![Position::new(0, 1)]));
        duplicate.first.transition = Some("queen".into());
        push_unique_action(&mut result, &mut seen, duplicate);
        assert_eq!(result.len(), 17);
    }
}
