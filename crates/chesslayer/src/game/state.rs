use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameSave {
    pub header: SaveHeader,
    pub current: GameStateSave,
    #[serde(deserialize_with = "crate::save::required")]
    pub checkpoint: Option<Box<GameStateSave>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecruitedPieceSave {
    pub piece_id: PieceId,
    pub piece: PieceKey,
    pub source: RecruitmentSource,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameStateSave {
    pub session: SessionSave,
    pub expedition_id: String,
    #[serde(default)]
    pub ascension: u8,
    #[serde(default)]
    pub battle_time_remaining_ms: Option<u32>,
    pub route: RouteSave,
    pub seed: u32,
    pub floor: u32,
    #[serde(with = "crate::save::tagged")]
    pub phase: RunPhase,
    pub map: ActMapSave,
    pub traversal: TraversalSave,
    pub resources: ResourcesSave,
    pub inventory: InventorySave,
    pub next_recruit_id: PieceId,
    pub recruited_pieces: Vec<RecruitedPieceSave>,
    pub nodes: NodeStatesSave,
    pub battle: BattleSave,
    pub enemy: EnemyTurnSave,
    pub rng: RngSave,
    pub history: RunHistorySave,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum SessionSave {
    Run,
    Simulator,
    Debugger(Box<DebugSave>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourcesSave {
    pub relics: Vec<RelicKey>,
    #[serde(with = "crate::save::map")]
    pub carried_health: Map<PieceId, (i32, i32)>,
    #[serde(with = "crate::save::map")]
    pub carried_attack: Map<PieceId, i32>,
    pub gold: u32,
    pub reinforcement_used: bool,
    pub hunger_protection_used: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunHistorySave {
    pub log: Vec<String>,
}

use super::*;
use super::{debugger::DebugState, nodes::NodeStates};

impl GameSave {
    pub fn from_json(json: &str) -> Result<Self, SaveError> {
        decode_json(json)
    }
}

impl Game {
    /// Capture a registered expedition at a command or debugger operation boundary.
    pub fn export_state(&self) -> GameSave {
        GameSave {
            header: SaveHeader::new(),
            current: self.export_current(),
            checkpoint: self
                .debug
                .checkpoint()
                .map(|entry| Box::new(entry.export_current())),
        }
    }

    pub fn restore_state(save: GameSave) -> Result<Self, SaveError> {
        Self::restore_state_with_registry(save, content::dungeons::registry())
    }

    pub fn restore_state_with_registry(
        save: GameSave,
        dungeons: &'static content::dungeons::DungeonRegistry,
    ) -> Result<Self, SaveError> {
        let ctx = save.header.context_with_dungeons(
            "save",
            !matches!(save.current.session, SessionSave::Run),
            dungeons,
        )?;
        let mut current = Self::restore_current(save.current, &ctx.field("current"))?;
        if let Some(checkpoint) = save.checkpoint {
            let ctx = ctx.field("checkpoint");
            if !current.expedition_debugger
                || !matches!(checkpoint.session, SessionSave::Debugger(_))
            {
                return Err(ctx.invalid("only a debugger can restore a debugger checkpoint"));
            }
            let entry = Self::restore_current(*checkpoint, &ctx)?;
            if entry.current_node.is_none() {
                return Err(ctx.invalid("checkpoint requires a node entry"));
            }
            current.debug.set_checkpoint(Some(entry));
        }
        Ok(current)
    }

    fn export_current(&self) -> GameStateSave {
        let session = if self.expedition_debugger {
            SessionSave::Debugger(Box::new(self.debug.export_state(self)))
        } else if self.simulator {
            SessionSave::Simulator
        } else {
            SessionSave::Run
        };
        GameStateSave {
            session,
            expedition_id: self.expedition_id.clone(),
            ascension: self.ascension,
            battle_time_remaining_ms: self.battle_time_remaining_ms,
            route: self.route.export_state(),
            seed: self.seed,
            floor: self.floor,
            phase: self.phase,
            map: self
                .map
                .export_state(|index| self.encounter_definition(index)),
            traversal: self.export_traversal(),
            resources: ResourcesSave {
                relics: self
                    .relics
                    .iter()
                    .map(|relic| RelicKey(enum_key(relic)))
                    .collect(),
                carried_health: self.carried_health.clone(),
                carried_attack: self.carried_attack.clone(),
                gold: self.gold,
                reinforcement_used: self.reinforcement_used,
                hunger_protection_used: self.hunger_protection_used,
            },
            inventory: self.inventory.export_state(),
            next_recruit_id: self.next_recruit_id,
            recruited_pieces: self
                .recruited_pieces
                .iter()
                .map(|record| RecruitedPieceSave {
                    piece_id: record.piece_id,
                    piece: piece_key(record.kind),
                    source: record.source,
                })
                .collect(),
            nodes: self.nodes.export_state(),
            battle: self.battle.export_state(),
            enemy: self.export_enemy_turn(),
            rng: self.rng.export_state(),
            history: RunHistorySave {
                log: self.log.clone(),
            },
        }
    }

    fn restore_current(state: GameStateSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
        let simulator = matches!(state.session, SessionSave::Simulator);
        let expedition_debugger = matches!(state.session, SessionSave::Debugger(_));
        if state.expedition_id.trim().is_empty() {
            return Err(ctx
                .field("expedition_id")
                .invalid("expedition_id cannot be empty"));
        }
        let route = ExpeditionRoute::restore_state(state.route, &ctx.field("route"))?;
        if state.floor == 0 || (!simulator && state.floor != route.current_floor()) {
            return Err(ctx.field("floor").invalid("invalid expedition floor"));
        }
        let battle = Battle::restore_in_context(state.battle, &ctx.field("battle"))?;
        let map = ActMap::restore_state(state.map, &ctx.field("map"))?;
        let traversal = state.traversal;
        traversal.validate(&map, expedition_debugger, &ctx.field("traversal"))?;
        let current_node = traversal.current_node.map(|id| id as usize);
        let (debug, debug_log, debug_events) = match state.session {
            SessionSave::Debugger(debug) => {
                DebugState::restore_state(*debug, &map, &ctx.field("session"))?
            }
            _ => Default::default(),
        };
        let nodes = NodeStates::restore_state(state.nodes, &ctx.field("nodes"))?;
        let inventory = Inventory::restore_state(state.inventory, &ctx.field("inventory"))?;
        let resources = state.resources;
        let relics = resources
            .relics
            .iter()
            .enumerate()
            .map(|(index, key)| ctx.field("resources.relics").index(index).relic(key))
            .collect::<Result<_, _>>()?;
        let roster = nodes
            .duel
            .as_ref()
            .map_or(&battle, |duel| &duel.expedition)
            .player_pieces();
        if state.next_recruit_id < roster::FIRST_RECRUIT_ID
            || !expedition_debugger && roster.iter().any(|piece| piece.id >= state.next_recruit_id)
        {
            return Err(ctx
                .field("next_recruit_id")
                .invalid("invalid recruit ID cursor"));
        }
        for (field, ids) in [
            (
                "carried_health",
                resources.carried_health.keys().copied().collect::<Vec<_>>(),
            ),
            (
                "carried_attack",
                resources.carried_attack.keys().copied().collect(),
            ),
        ] {
            for id in ids {
                if !roster.iter().any(|piece| piece.id == id) {
                    return Err(ctx.field("resources").field(field).reference(id));
                }
            }
        }
        if resources
            .carried_health
            .values()
            .any(|&(health, max)| health < 1 || health > max)
        {
            return Err(ctx
                .field("resources.carried_health")
                .invalid("invalid carried health"));
        }
        let mut recruited_ids = Set::new();
        let recruited_pieces = state
            .recruited_pieces
            .into_iter()
            .enumerate()
            .map(|(index, entry)| {
                if !recruited_ids.insert(entry.piece_id) {
                    return Err(ctx
                        .field("recruited_pieces")
                        .index(index)
                        .field("piece_id")
                        .duplicate(entry.piece_id));
                }
                let kind = ctx
                    .field("recruited_pieces")
                    .index(index)
                    .field("piece")
                    .piece(&entry.piece)?;
                Ok(RecruitedPieceRecord {
                    piece_id: entry.piece_id,
                    kind,
                    source: entry.source,
                })
            })
            .collect::<Result<Vec<_>, SaveError>>()?;
        if state.history.log.len() > 60 {
            return Err(ctx
                .field("history.log")
                .invalid("too many recent log entries"));
        }
        let mut game = Self {
            simulator,
            expedition_debugger,
            debug_log,
            debug_events,
            bosses_defeated: traversal.bosses_defeated,
            battle,
            expedition_id: state.expedition_id,
            ascension: state.ascension,
            battle_time_remaining_ms: state.battle_time_remaining_ms,
            recruited_pieces,
            dungeons: ctx.dungeons,
            route,
            nodes,
            debug,
            next_recruit_id: state.next_recruit_id,
            inventory,
            relics,
            carried_health: resources.carried_health,
            carried_attack: resources.carried_attack,
            phase: state.phase,
            map,
            current_node,
            path: traversal.path.into_iter().map(|id| id as usize).collect(),
            completed: traversal
                .completed
                .into_iter()
                .map(|id| id as usize)
                .collect(),
            seed: state.seed,
            floor: state.floor,
            cleared_stages: traversal.cleared_stages,
            last_counted_node: traversal.last_counted_node.map(|id| id as usize),
            gold: resources.gold,
            reinforcement_used: resources.reinforcement_used,
            hunger_protection_used: resources.hunger_protection_used,
            log: state.history.log,
            round: 1,
            rng: Rng::restore_state(state.rng),
            last_cleared_node: traversal.last_cleared_node.map(|id| id as usize),
            enemy_policy: EnemyPolicy::Standard(StandardTier::Normal),
            enemy_intent_policy: None,
            enemy_intent_source: None,
            enemy_intents: Vec::new(),
            enemy_intent_step: 0,
            enemy_ability_rounds: Map::new(),
            battle_undo_stack: Vec::new(),
            battle_start_checkpoint: None,
        };
        game.restore_enemy_turn(state.enemy, &ctx.field("enemy"))?;
        game.validate_saved_boundary(ctx)?;
        Ok(game)
    }

    fn validate_saved_boundary(&self, ctx: &RestoreContext) -> Result<(), SaveError> {
        if self.ascension > MAX_ASCENSION
            || (!self.is_product_run() && self.ascension != 0)
            || (self.route.kind != ExpeditionKind::Chronicle && self.ascension != 0)
        {
            return Err(ctx.field("ascension").invalid("invalid ascension level"));
        }
        let limit = AscensionRules::for_level(self.ascension).battle_time_limit_ms;
        let valid_timer = match (self.phase, limit, self.battle_time_remaining_ms) {
            (RunPhase::Combat, Some(limit), Some(remaining)) => (1..=limit).contains(&remaining),
            (RunPhase::Combat, Some(_), None) => false,
            (_, _, None) => true,
            _ => false,
        };
        if !valid_timer {
            return Err(ctx.field("battle_time_remaining_ms").invalid("invalid battle timer"));
        }
        let kind = self.node_kind();
        let visit = self.nodes.event.active.as_ref();
        let has_duel = self.nodes.duel.is_some();
        let is_battle = matches!(
            kind,
            Some(NodeKind::Combat | NodeKind::Elite | NodeKind::Boss)
        ) || kind == Some(NodeKind::Event)
            && has_duel;
        if !self.simulator && self.current_node != self.path.last().copied() {
            return Err(ctx
                .field("traversal.current_node")
                .invalid("current node disagrees with path"));
        }
        if let Some(node) = self.nodes.reward.node {
            let kind = self
                .map
                .nodes
                .get(node)
                .ok_or_else(|| ctx.field("nodes.reward.node").reference(node))?
                .kind;
            if !matches!(
                kind,
                NodeKind::Combat | NodeKind::Elite | NodeKind::Boss | NodeKind::Event
            ) {
                return Err(ctx
                    .field("nodes.reward.node")
                    .invalid("node cannot own combat rewards"));
            }
        }
        let coherent = match self.phase {
            RunPhase::Combat => {
                is_battle
                    && self.battle.phase == Phase::Active
                    && self.battle.result == BattleResult::Ongoing
            }
            RunPhase::Reward => {
                self.current_node.is_some()
                    && self.battle.phase == Phase::Finished
                    && self.nodes.reward.node == self.current_node
                    && matches!(
                        kind,
                        Some(NodeKind::Combat | NodeKind::Elite | NodeKind::Boss | NodeKind::Event)
                    )
            }
            RunPhase::Shop => {
                kind == Some(NodeKind::Shop)
                    || kind == Some(NodeKind::Event)
                        && visit.is_some_and(|visit| matches!(visit.service, EventService::Shop))
            }
            RunPhase::Event => {
                kind == Some(NodeKind::Event)
                    && visit.is_some_and(|visit| visit.stage != crate::game::EventStage::Completed)
            }
            RunPhase::Rest => kind == Some(NodeKind::Rest),
            RunPhase::Treasure => kind == Some(NodeKind::Treasure),
            _ => true,
        };
        if !coherent
            || has_duel != self.battle.is_capture_duel()
            || has_duel && self.phase != RunPhase::Combat
            || visit.is_some() && kind != Some(NodeKind::Event)
        {
            return Err(ctx
                .field("phase")
                .invalid("phase disagrees with the current node or battle"));
        }
        if self.simulator {
            let encounter = self
                .map
                .nodes
                .first()
                .and_then(|node| node.encounter)
                .and_then(|index| self.encounter_definition(index));
            if self.map.nodes.len() != 1
                || self.current_node != Some(0)
                || !matches!(
                    self.phase,
                    RunPhase::Combat | RunPhase::Victory | RunPhase::Defeat
                )
                || !encounter
                    .is_some_and(|encounter| self.floor == u32::from(encounter.floor.max(1)))
            {
                return Err(ctx.field("session").invalid("invalid simulator state"));
            }
        }
        Ok(())
    }
}
