use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattleSave {
    pub header: SaveHeader,
    pub state: BattleStateSave,
    pub events: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattleStateSave {
    pub rules: BattleRulesSave,
    pub board: BoardSave,
    pub players: Vec<PlayerPieceSave>,
    #[serde(with = "crate::save::set")]
    pub moved_ids: Set<PieceId>,
    pub pieces: PieceCombatSave,
    pub turn: TurnSave,
    pub objectives: ObjectivesSave,
    pub boss_id: PieceId,
    #[serde(with = "crate::save::map")]
    pub bosses: Map<PieceId, BossSave>,
    pub capture_records: Vec<CaptureSave>,
    pub timed_effects: TimedEffectsSave,
    pub mechanics: MechanicsSave,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattleRulesSave {
    pub profile: RulesProfile,
    pub mana: ManaProfile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "type")]
pub enum RulesProfile {
    Mode,
    Setup,
    Standalone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "type")]
pub enum ManaProfile {
    None,
    Mode,
    CarryMana,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoardSave {
    pub cells: Vec<Option<PieceSave>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PieceSave {
    pub id: PieceId,
    pub kind: PieceKey,
    pub owner: PlayerId,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerPieceSave {
    pub id: PieceId,
    pub kind: PieceKey,
    pub origin: Cell,
    #[serde(deserialize_with = "crate::save::required")]
    pub position: Option<Cell>,
    pub moved: bool,
    pub upgrades: Vec<UpgradeKey>,
    #[serde(with = "crate::save::map")]
    pub persistent: Map<String, i32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PieceCombatSave {
    #[serde(with = "crate::save::map")]
    pub combat_stats: Map<PieceId, StatsSave>,
    #[serde(with = "crate::save::map")]
    pub active_layers: Map<PieceId, (PieceKey, LayerId)>,
    #[serde(with = "crate::save::map")]
    pub temporary_upgrades: Map<PieceId, PieceKey>,
    #[serde(with = "crate::save::set")]
    pub wards: Set<PieceId>,
    #[serde(with = "crate::save::map")]
    pub kind_passives: Map<PieceId, PassiveSave>,
    #[serde(with = "crate::save::map")]
    pub gambler_dice: Map<PieceId, u8>,
    #[serde(with = "crate::save::map_of_sets")]
    pub absorbed: Map<PieceId, Set<PieceKey>>,
    #[serde(with = "crate::save::map")]
    pub limiter: Map<PieceId, LimiterSave>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassiveSave {
    pub ward: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimiterSave {
    pub owner: PlayerId,
    pub moves_left: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnSave {
    pub turn: PlayerId,
    pub phase: Phase,
    pub result: BattleResult,
    pub actions_left: u8,
    pub actions_per_turn: u8,
    pub normal_actions_used: u8,
    pub limiter_turn: bool,
    pub forced_turn_end: bool,
    pub initiative_turns_left: u8,
    pub enemy_initiative_turns_left: u8,
    pub mana: u32,
    pub movement_god_this_turn: bool,
    #[serde(with = "crate::save::set")]
    pub limited_cards_played_this_turn: Set<CardKey>,
    #[serde(deserialize_with = "crate::save::required")]
    pub ppongtta_piece: Option<PieceId>,
    #[serde(deserialize_with = "crate::save::required")]
    pub en_passant: Option<(PieceId, Cell)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectivesSave {
    #[serde(deserialize_with = "crate::save::required")]
    pub enemy_racing_goal: Option<i32>,
    pub royal_id: PieceId,
    pub additional_royal_ids: Vec<PieceId>,
    pub king_id: PieceId,
    pub capture_duel: bool,
    pub arbiter: bool,
    #[serde(deserialize_with = "crate::save::required")]
    pub self_defense_target: Option<PieceId>,
}

use super::{
    battle_cell, battle_position, mechanics::Mechanics, pieces, Battle, BattleOptions, BattleRules,
    BattleSetup, BattleStart, Board, BossState, CaptureRecord, CombatStats, Error, KindPassive,
    LimiterState, Piece, PlayerPiece, TimedEffects, ENEMY, PLAYER,
};
use crate::{
    content::{statuses, Rng, BASE_MANA},
    modes::ModeDefinition,
};
use std::sync::Arc;

impl BattleRulesSave {
    pub(crate) fn for_mode(mode: &ModeDefinition, profile: RulesProfile, carry_mana: bool) -> Self {
        Self {
            profile,
            mana: if mode.battle_rules.mana.is_none() {
                ManaProfile::None
            } else if carry_mana {
                ManaProfile::CarryMana
            } else {
                ManaProfile::Mode
            },
        }
    }

    pub(crate) fn rules(&self, mode: &ModeDefinition) -> BattleRules {
        let mut rules = match self.profile {
            RulesProfile::Mode => mode.battle_rules,
            RulesProfile::Setup | RulesProfile::Standalone => BattleRules::default(),
        };
        rules.mana = match self.mana {
            ManaProfile::None => None,
            ManaProfile::Mode => mode.battle_rules.mana,
            ManaProfile::CarryMana => mode.battle_rules.mana.map(|mut policy| {
                policy.turn_start = super::ManaRecovery::Add(BASE_MANA);
                policy
            }),
        };
        rules
    }
}

impl BattleSave {
    pub fn from_json(json: &str) -> Result<Self, SaveError> {
        decode_json(json)
    }
}

impl Battle {
    pub(crate) fn with_registered_rules(
        start: BattleStart,
        options: BattleOptions,
        rng: &mut Rng,
        mode: &'static ModeDefinition,
        profile: BattleRulesSave,
        setup: BattleSetup,
    ) -> Result<Self, Error> {
        let mut battle = Self::build(
            start,
            options,
            rng,
            mode.piece_catalog(),
            mode.upgrades(),
            profile.rules(mode),
            setup,
        )?;
        battle.save_rules = Some((mode.character.id, profile));
        Ok(battle)
    }

    /// Export a registered product battle at a command boundary.
    ///
    /// # Panics
    ///
    /// A sandbox or a battle with unregistered rules has no saved policy key.
    pub fn export_state(&self) -> BattleSave {
        self.export_state_with_events(self.events.clone())
    }

    pub(crate) fn export_state_with_events(&self, events: Vec<String>) -> BattleSave {
        let (mode, rules) = self
            .save_rules
            .as_ref()
            .expect("battle has registered save rules");
        BattleSave {
            header: SaveHeader::new(mode),
            state: BattleStateSave {
                rules: rules.clone(),
                board: BoardSave {
                    cells: self
                        .board
                        .cells()
                        .iter()
                        .map(|piece| piece.map(PieceSave::from))
                        .collect(),
                },
                players: self.players.iter().map(PlayerPiece::export_state).collect(),
                moved_ids: self.moved_ids.iter().copied().collect(),
                pieces: self.export_combat_state(),
                turn: TurnSave {
                    turn: self.turn,
                    phase: self.phase,
                    result: self.result,
                    actions_left: self.actions_left,
                    actions_per_turn: self.actions_per_turn,
                    normal_actions_used: self.normal_actions_used,
                    limiter_turn: self.limiter_turn,
                    forced_turn_end: self.forced_turn_end,
                    initiative_turns_left: self.initiative_turns_left,
                    enemy_initiative_turns_left: self.enemy_initiative_turns_left,
                    mana: self.mana,
                    movement_god_this_turn: self.movement_god_this_turn,
                    limited_cards_played_this_turn: self
                        .limited_cards_played_this_turn
                        .iter()
                        .map(|card| CardKey(enum_key(card)))
                        .collect(),
                    ppongtta_piece: self.ppongtta_piece,
                    en_passant: self.en_passant.map(|(id, at)| (id, battle_cell(at) as u8)),
                },
                objectives: ObjectivesSave {
                    enemy_racing_goal: self.enemy_racing_goal,
                    royal_id: self.royal_id,
                    additional_royal_ids: self.additional_royal_ids.clone(),
                    king_id: self.king_id,
                    capture_duel: self.capture_duel,
                    arbiter: self.arbiter,
                    self_defense_target: self.self_defense_target,
                },
                boss_id: self.boss_id,
                bosses: self.bosses.iter().map(|(&id, state)| (id, state.export_state())).collect(),
                capture_records: self
                    .capture_records
                    .iter()
                    .map(CaptureRecord::export_state)
                    .collect(),
                timed_effects: self.timed_effects.export_state(),
                mechanics: self.mechanics.export_state(),
            },
            events,
        }
    }

    pub fn restore_state(save: BattleSave) -> Result<Self, SaveError> {
        let ctx = save.header.context("battle", false)?;
        Self::restore_in_context(save, &ctx)
    }

    pub(crate) fn restore_in_context(
        save: BattleSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let header = save.header.context(&ctx.path, ctx.simulator)?;
        if header.mode.character.id != ctx.mode.character.id {
            return Err(ctx
                .field("header.game_mode")
                .invalid("battle mode differs from expedition mode"));
        }
        let ctx = &ctx.field("state");
        let BattleStateSave {
            rules: profile,
            board,
            players,
            moved_ids,
            pieces,
            turn,
            objectives,
            boss_id,
            bosses,
            capture_records,
            timed_effects,
            mechanics,
        } = save.state;
        if (profile.profile == RulesProfile::Setup && ctx.mode.setup_encounter.is_none())
            || (profile.profile == RulesProfile::Standalone && ctx.mode.character.id != "avenger")
            || (profile.profile == RulesProfile::Standalone && profile.mana != ManaProfile::None)
            || (profile.profile != RulesProfile::Standalone
                && (profile.mana == ManaProfile::None) != ctx.mode.battle_rules.mana.is_none())
            || (profile.profile == RulesProfile::Setup && profile.mana == ManaProfile::CarryMana)
        {
            return Err(ctx
                .field("rules")
                .invalid("incompatible registered battle policy"));
        }
        let rules = profile.rules(ctx.mode);
        let catalog = ctx.mode.piece_catalog();
        let tree = ctx.mode.upgrades();
        let timed_effects =
            TimedEffects::restore_state(timed_effects, &ctx.field("timed_effects"))?;
        let board =
            board.restore_state(catalog, timed_effects.has_subspace(), &ctx.field("board"))?;
        let len = board.cells().len();
        let mut roster_ids = Set::new();
        let mut origins = Set::new();
        let players = players
            .into_iter()
            .enumerate()
            .map(|(index, player)| {
                let ctx = ctx.field("players").index(index);
                if !roster_ids.insert(player.id) {
                    return Err(ctx.field("id").duplicate(player.id));
                }
                if !origins.insert(player.origin) {
                    return Err(ctx.field("origin").duplicate(player.origin));
                }
                let player = PlayerPiece::restore_state(player, len, tree, &ctx)?;
                if let Some(at) = player.position {
                    if !board
                        .piece_at(at)
                        .ok()
                        .flatten()
                        .is_some_and(|piece| piece.id == player.id && piece.owner == PLAYER)
                    {
                        return Err(ctx.field("position").reference(player.id));
                    }
                }
                Ok(player)
            })
            .collect::<Result<Vec<_>, _>>()?;
        ctx.field("turn.turn").check_side(turn.turn)?;
        if turn.actions_per_turn == 0 || (rules.mana.is_none() && turn.mana != 0) {
            return Err(ctx.field("turn").invalid("invalid action or mana budget"));
        }
        if let BattleResult::Win { winner, .. } = turn.result {
            ctx.field("turn.result").check_side(winner)?;
            if turn.phase != Phase::Finished {
                return Err(ctx
                    .field("turn.phase")
                    .invalid("a battle with a winner is finished"));
            }
        }
        let mut royal_ids = Set::from([objectives.royal_id]);
        for id in &objectives.additional_royal_ids {
            if !royal_ids.insert(*id) {
                return Err(ctx.field("objectives.additional_royal_ids").duplicate(id));
            }
        }
        if !roster_ids.contains(&objectives.king_id) {
            return Err(ctx
                .field("objectives.king_id")
                .reference(objectives.king_id));
        }
        if turn.phase == Phase::Active
            && !board
                .cells()
                .iter()
                .flatten()
                .any(|piece| piece.owner == ENEMY && royal_ids.contains(&piece.id))
        {
            return Err(ctx
                .field("objectives.royal_id")
                .reference(objectives.royal_id));
        }
        for &id in bosses.keys() {
            let piece = board.cells().iter().flatten().find(|piece| piece.id == id);
            if !piece.is_some_and(|piece| catalog.has_boss_rules(piece.kind)) {
                return Err(ctx.field("bosses").index(id).reference(id));
            }
        }
        if turn.phase == Phase::Active && board.cells().iter().flatten().any(|piece| {
            catalog.has_boss_rules(piece.kind) && !bosses.contains_key(&piece.id)
        }) {
            return Err(ctx.field("bosses").invalid("missing state for a deployed boss piece"));
        }
        if objectives.capture_duel && (players.len() != 1 || objectives.enemy_racing_goal.is_some())
        {
            return Err(ctx
                .field("objectives.capture_duel")
                .invalid("invalid duel objectives"));
        }
        let mechanics = Mechanics::restore_state(mechanics, len, &ctx.field("mechanics"))?;
        if mechanics.enemy_bonus_moves != 0 && (turn.turn != ENEMY || bosses.contains_key(&boss_id)) {
            return Err(ctx
                .field("mechanics.enemy_bonus_moves")
                .invalid("allocation requires a non-boss enemy turn"));
        }
        let mut active_layers = Map::new();
        for (id, (kind, layer)) in pieces.active_layers {
            let path = ctx.field("pieces.active_layers").index(id);
            let definition = path.definition(&kind)?;
            if !definition.has_layer(layer) {
                return Err(path.field("layer").reference(layer));
            }
            if !board
                .cells()
                .iter()
                .flatten()
                .any(|piece| piece.id == id && piece.kind == definition.kind)
            {
                return Err(path.reference(id));
            }
            active_layers.insert(id, (definition.kind, layer));
        }
        let (programs, initial_double_step) =
            Battle::compile_programs(catalog).map_err(|(kind, layer, _)| {
                SaveError::InvalidProgram {
                    path: ctx.field("programs").path,
                    piece: kind.map(piece_key),
                    layer,
                }
            })?;
        let limited_cards_played_this_turn = turn
            .limited_cards_played_this_turn
            .iter()
            .map(|key| ctx.field("turn.limited_cards_played_this_turn").card(key))
            .collect::<Result<_, _>>()?;
        let en_passant = turn
            .en_passant
            .map(|(id, cell)| Ok((id, ctx.field("turn.en_passant").position(cell, len)?)))
            .transpose()?;
        Ok(Self {
            board,
            piece_catalog: catalog,
            upgrade_tree: tree,
            rules,
            save_rules: Some((ctx.mode.character.id, profile)),
            mana: turn.mana,
            combat_stats: pieces
                .combat_stats
                .into_iter()
                .map(|(id, stats)| (id, CombatStats::restore_state(stats)))
                .collect(),
            active_layers,
            timed_effects,
            movement_god_this_turn: turn.movement_god_this_turn,
            limited_cards_played_this_turn,
            ppongtta_piece: turn.ppongtta_piece,
            en_passant,
            enemy_racing_goal: objectives.enemy_racing_goal,
            turn: turn.turn,
            result: turn.result,
            phase: turn.phase,
            royal_id: objectives.royal_id,
            additional_royal_ids: objectives.additional_royal_ids,
            king_id: objectives.king_id,
            capture_duel: objectives.capture_duel,
            actions_left: turn.actions_left,
            normal_actions_used: turn.normal_actions_used,
            limiter_turn: turn.limiter_turn,
            forced_turn_end: turn.forced_turn_end,
            arbiter: objectives.arbiter,
            events: save.events,
            combat_events: Vec::new(),
            capture_records: capture_records
                .into_iter()
                .enumerate()
                .map(|(index, record)| {
                    CaptureRecord::restore_state(record, &ctx.field("capture_records").index(index))
                })
                .collect::<Result<_, _>>()?,
            capture_origin: None,
            copied_piece_kind: None,
            record_action_events: true,
            actions_per_turn: turn.actions_per_turn,
            wards: pieces.wards.into_iter().collect(),
            kind_passives: pieces
                .kind_passives
                .into_iter()
                .map(|(id, passive)| {
                    (
                        id,
                        KindPassive {
                            ward: passive.ward,
                        },
                    )
                })
                .collect(),
            gambler_dice: pieces.gambler_dice.into_iter().collect(),
            temporary_upgrades: pieces
                .temporary_upgrades
                .into_iter()
                .map(|(id, key)| {
                    Ok((
                        id,
                        ctx.field("pieces.temporary_upgrades")
                            .index(id)
                            .piece(&key)?,
                    ))
                })
                .collect::<Result<_, SaveError>>()?,
            limiter: pieces
                .limiter
                .into_iter()
                .map(|(id, limiter)| {
                    ctx.field("pieces.limiter")
                        .index(id)
                        .check_side(limiter.owner)?;
                    Ok((
                        id,
                        LimiterState {
                            owner: limiter.owner,
                            moves_left: limiter.moves_left,
                        },
                    ))
                })
                .collect::<Result<_, SaveError>>()?,
            self_defense_target: objectives.self_defense_target,
            initiative_turns_left: turn.initiative_turns_left,
            enemy_initiative_turns_left: turn.enemy_initiative_turns_left,
            absorbed: pieces
                .absorbed
                .into_iter()
                .map(|(id, keys)| {
                    let kinds = keys
                        .iter()
                        .map(|key| ctx.field("pieces.absorbed").index(id).piece(key))
                        .collect::<Result<_, _>>()?;
                    Ok((id, kinds))
                })
                .collect::<Result<_, SaveError>>()?,
            bosses: bosses.into_iter().map(|(id, state)| {
                BossState::restore_state(state, &ctx.field("bosses").index(id)).map(|state| (id, state))
            }).collect::<Result<_, _>>()?,
            boss_id,
            players,
            programs: Arc::new(programs),
            initial_double_step: Arc::new(initial_double_step),
            moved_ids: moved_ids.into_iter().collect(),
            mechanics,
            sandbox: false,
        })
    }

    pub(crate) fn is_capture_duel(&self) -> bool {
        self.capture_duel
    }

    fn export_combat_state(&self) -> PieceCombatSave {
        PieceCombatSave {
            combat_stats: self
                .combat_stats
                .iter()
                .map(|(&id, stats)| (id, stats.export_state()))
                .collect(),
            active_layers: self
                .active_layers
                .iter()
                .map(|(&id, &(kind, layer))| (id, (piece_key(kind), layer)))
                .collect(),
            temporary_upgrades: self
                .temporary_upgrades
                .iter()
                .map(|(&id, &kind)| (id, piece_key(kind)))
                .collect(),
            wards: self.wards.iter().copied().collect(),
            kind_passives: self
                .kind_passives
                .iter()
                .map(|(&id, passive)| {
                    (
                        id,
                        PassiveSave {
                            ward: passive.ward,
                        },
                    )
                })
                .collect(),
            gambler_dice: self
                .gambler_dice
                .iter()
                .map(|(&id, &die)| (id, die))
                .collect(),
            absorbed: self
                .absorbed
                .iter()
                .map(|(&id, kinds)| (id, kinds.iter().copied().map(piece_key).collect()))
                .collect(),
            limiter: self
                .limiter
                .iter()
                .map(|(&id, limiter)| {
                    (
                        id,
                        LimiterSave {
                            owner: limiter.owner,
                            moves_left: limiter.moves_left,
                        },
                    )
                })
                .collect(),
        }
    }
}

impl BoardSave {
    fn restore_state(
        self,
        catalog: &pieces::PieceCatalog,
        extended: bool,
        ctx: &RestoreContext,
    ) -> Result<Board, SaveError> {
        let mut board =
            Battle::empty_board(catalog).map_err(|err| ctx.invalid(format!("{err:?}")))?;
        if extended {
            board
                .set_extra_cells(&super::SUBSPACE_CELLS)
                .map_err(|err| ctx.invalid(format!("{err:?}")))?;
        }
        if board.cells().len() != self.cells.len() {
            return Err(ctx
                .field("cells")
                .invalid("board size disagrees with space expansion"));
        }
        let mut ids = Set::new();
        for (index, cell) in self.cells.into_iter().enumerate() {
            if let Some(piece) = cell {
                let ctx = ctx.field("cells").index(index);
                let piece = piece.restore_state(&ctx)?;
                if !ids.insert(piece.id) {
                    return Err(ctx.field("id").duplicate(piece.id));
                }
                board
                    .set_piece(battle_position(index).expect("validated cell"), Some(piece))
                    .map_err(|err| ctx.invalid(format!("{err:?}")))?;
            }
        }
        Ok(board)
    }
}

impl From<Piece> for PieceSave {
    fn from(piece: Piece) -> Self {
        Self {
            id: piece.id,
            kind: piece_key(piece.kind),
            owner: piece.owner,
        }
    }
}

impl PieceSave {
    pub(in crate::battle) fn restore_state(self, ctx: &RestoreContext) -> Result<Piece, SaveError> {
        if self.owner > ENEMY + 1 {
            return Err(ctx.field("owner").invalid("invalid board owner"));
        }
        Ok(Piece {
            id: self.id,
            kind: ctx.field("kind").piece(&self.kind)?,
            owner: self.owner,
        })
    }
}

impl PlayerPiece {
    fn export_state(&self) -> PlayerPieceSave {
        PlayerPieceSave {
            id: self.id,
            kind: piece_key(self.kind),
            origin: battle_cell(self.origin) as u8,
            position: self.position.map(|at| battle_cell(at) as u8),
            moved: self.moved,
            upgrades: self.upgrades.iter().cloned().map(UpgradeKey).collect(),
            persistent: self.persistent.clone(),
        }
    }

    fn restore_state(
        state: PlayerPieceSave,
        cells: usize,
        tree: crate::modes::UpgradeTree,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let kind = ctx.field("kind").piece(&state.kind)?;
        let mut destination = kind;
        let mut upgrades = Vec::new();
        for (index, key) in state.upgrades.into_iter().enumerate().rev() {
            let edge = tree
                .recorded_edge(ctx.mode.piece_catalog(), destination, &key.0)
                .ok_or_else(|| {
                    ctx.field("upgrades")
                        .index(index)
                        .missing("upgrade_edges", &key.0)
                })?;
            destination = edge.from;
            upgrades.push(key.0);
        }
        upgrades.reverse();
        for key in state.persistent.keys() {
            if !matches!(key.as_str(), "royal" | "hunger_worsened" | "defected")
                && !statuses::DEFINITIONS
                    .iter()
                    .any(|status| status.carry.save_key() == Some(key))
            {
                return Err(ctx
                    .field("persistent")
                    .missing("persistent_piece_keys", key));
            }
        }
        Ok(Self {
            id: state.id,
            kind,
            origin: ctx.field("origin").position(state.origin, 64)?,
            position: state
                .position
                .map(|cell| ctx.field("position").position(cell, cells))
                .transpose()?,
            moved: state.moved,
            upgrades,
            persistent: state.persistent,
        })
    }
}

#[cfg(test)]
mod tests;
