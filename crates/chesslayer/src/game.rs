use crate::content::relics::{enables as relics_enable, RelicOpening, RunRule};
use crate::{
    ai::{self, EnemyPolicy, IntentPolicy, IntentSlot, StandardTier},
    battle::GeneratedBattleAction,
    content::*,
    map::*,
    *,
};
use crate::profile::{
    ExpeditionSurvivor, RecruitmentSource, StartingPosition, FIRST_STARTING_PIECE_ID,
};
use serde::{Deserialize, Serialize};
mod battle_flow;
pub(crate) mod enemy_turn;
pub(crate) mod debugger;
pub mod economy;
mod expansion;
pub(crate) mod growth;
pub(crate) mod inventory;
pub(crate) mod nodes;
pub(crate) mod progression;
pub(crate) mod rewards;
mod roster;
pub(crate) mod route;
pub(crate) mod shop;
mod snapshot;
pub use route::{ExpeditionKind, ExpeditionOutcome, ExpeditionRoute};
pub use snapshot::*;
#[cfg(test)]
mod expansion_tests;
#[cfg(test)]
mod expedition_tests;
#[cfg(test)]
mod events_tests;
pub use debugger::{expedition_debug_catalog, expedition_debug_piece_catalog, expedition_debug_status_catalog, DebugPosition, DebugResources, DebugRosterEdit, DebugRosterPiece, DebugStatus, ExpeditionDebugConfig, ExpeditionDebugOp};
pub use nodes::event::*;
pub use nodes::{BattleSpec, CustomActMap, CustomBossPolicy, CustomMapNode, DebugReward, DebugShopOffer, DebugShopProduct, NodeSpec};
pub use inventory::{Inventory, InventoryItemView, ItemDefinition, ItemTarget};
pub use growth::{EvolutionStoneKind, GrowthView};
pub use nodes::rest::RestHubView;
pub use roster::{starting_roster, RecruitPlacement};
pub use shop::{ShopIncinerationView, ShopOffer, ShopOfferView, ShopProduct, ShopRosterView};
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunPhase {
    Map,
    Combat,
    Reward,
    Treasure,
    Rest,
    Victory,
    Defeat,
    Event,
    Shop,
}
pub type RewardId = u64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reward {
    Relic(Relic),
    Item {
        id: &'static str,
        name: &'static str,
        description: &'static str,
        image: &'static str,
        quantity: u32,
    },
    Recruit { kind: PieceType },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewardOffer {
    pub id: RewardId,
    pub reward: Reward,
    claimed: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Move {
        from: usize,
        to: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        promotion: Option<PieceType>,
    },
    UseAbility {
        from: usize,
        ability: ActiveAbilityId,
        targets: Vec<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        copied_kind: Option<PieceType>,
    },
    ResolveEffect {
        target: u32,
    },
    Reinforce {
        id: u32,
    },
    ProtectHunger {
        id: u32,
    },
    EventChoice {
        choice: String,
        instance_id: u32,
    },
    ShopBuy {
        index: usize,
    },
    ShopIncinerate {
        id: PieceId,
    },
    ShopReroll,
    ShopLeave,
    UseItem {
        id: String,
        target: ItemTarget,
    },
    EndTurn,
    EnemyStep,
    EnemyStepSelected {
        from: Option<usize>,
        index: Option<usize>,
    },
    EnemyPieceStepSelected {
        piece_id: PieceId,
        index: usize,
    },
    EnemyAbilitySelected {
        from: usize,
        ability: ActiveAbilityId,
        targets: Vec<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        copied_kind: Option<PieceType>,
    },
    ClaimRewardOffer {
        id: RewardId,
    },
    Recruit { offer_id: RewardId, cell: usize, replace_id: Option<PieceId> },
    ContinueReward,
    EventAction { instance_id: u32, revision: u32, action: EventAction },
    Evolve { piece_id: PieceId, target: PieceType, stone: EvolutionStoneKind, count: u32 },
    RestRecruit { offer_index: usize, cell: usize, replace_id: Option<PieceId> },
    RestSkipRecruit,
    RestClearSlot { piece_id: PieceId },
    SelectNode {
        id: usize,
    },
    ClaimTreasure,
    SkipTreasure,
    DeveloperSetUpgrade {
        id: u32,
        target: PieceType,
    },
    RestRevive {
        id: u32,
    },
    RestSkip,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpgradeChoice {
    pub id: PieceId,
    pub target: PieceType,
}
/// Disposable setup for a single battle.
/// The simulator uses its own save slot.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimulatorConfig {
    pub encounter: usize,
    pub seed: u32,
    pub relics: Vec<Relic>,
    pub upgrades: Vec<UpgradeChoice>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecruitedPieceRecord {
    pub piece_id: PieceId,
    pub kind: PieceType,
    pub source: RecruitmentSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecruitedPieceSummary {
    pub piece_id: PieceId,
    pub kind: PieceType,
    pub key: &'static str,
    pub name: &'static str,
    pub source: RecruitmentSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExpeditionSummary {
    pub expedition_id: String,
    pub settlement_id: String,
    pub outcome: Option<ExpeditionOutcome>,
    pub is_product_run: bool,
    pub dungeon_ids: Vec<String>,
    pub recruited_pieces: Vec<RecruitedPieceSummary>,
}

#[derive(Clone)]
pub struct Game {
    pub simulator: bool,
    pub expedition_debugger: bool,
    pub debug_log: Vec<String>,
    pub debug_events: Vec<serde_json::Value>,
    pub bosses_defeated: u32,
    pub battle: Battle,
    expedition_id: String,
    recruited_pieces: Vec<RecruitedPieceRecord>,
    dungeons: &'static content::dungeons::DungeonRegistry,
    route: ExpeditionRoute,
    nodes: nodes::NodeStates,
    debug: debugger::DebugState,
    next_recruit_id: PieceId,
    inventory: Inventory,
    /// Acquisition order, including the starter. Existing relics are never reordered.
    pub relics: Vec<Relic>,
    carried_health: BTreeMap<PieceId, (i32, i32)>,
    carried_attack: BTreeMap<PieceId, i32>,
    pub phase: RunPhase,
    pub map: ActMap,
    pub current_node: Option<usize>,
    pub path: Vec<usize>,
    pub completed: Vec<usize>,
    pub seed: u32,
    pub floor: u32,
    pub cleared_stages: u64,
    last_counted_node: Option<usize>,
    pub gold: u32,
    reinforcement_used: bool,
    hunger_protection_used: bool,
    pub log: Vec<String>,
    pub round: u32,
    pub(crate) rng: Rng,
    last_cleared_node: Option<usize>,
    enemy_policy: EnemyPolicy,
    enemy_intent_policy: Option<IntentPolicy>,
    enemy_intent_source: Option<PieceType>,
    enemy_intents: Vec<IntentSlot>,
    enemy_intent_step: usize,
    enemy_ability_rounds: BTreeMap<ActiveAbilityId, u32>,
}
pub(crate) fn engine_error(e: Error) -> String {
    format!("요청한 행동을 수행할 수 없습니다: {e:?}")
}
fn pos(index: usize) -> Result<Position, String> {
    if index >= 64 {
        return Err("보드 밖의 칸입니다.".into());
    }
    Ok(Position::new((index % 8) as i32, (index / 8) as i32))
}
fn cell(p: Position) -> usize {
    crate::battle_cell(p)
}
fn battle_pos(index: usize) -> Result<Position, String> {
    crate::battle_position(index).ok_or_else(|| "보드 밖의 칸입니다.".into())
}
impl Game {
    pub(crate) fn node_kind(&self) -> Option<NodeKind> {
        self.current_node.map(|id| self.map.nodes[id].kind)
    }

    pub fn new(seed: u32) -> Result<Self, String> {
        Self::new_dungeon(seed, content::dungeons::OPENING_ID)
    }

    pub fn new_dungeon(seed: u32, dungeon_id: &str) -> Result<Self, String> {
        Self::new_dungeon_with_registry(seed, dungeon_id, content::dungeons::registry())
    }

    pub fn new_dungeon_with_registry(
        seed: u32,
        dungeon_id: &str,
        dungeons: &'static content::dungeons::DungeonRegistry,
    ) -> Result<Self, String> {
        Self::new_with_route(seed, ExpeditionRoute::dungeon(dungeon_id), dungeons)
    }

    pub fn new_chronicle(seed: u32) -> Result<Self, String> {
        Self::new_chronicle_with_registry(seed, content::dungeons::registry())
    }

    pub fn new_chronicle_with_registry(
        seed: u32,
        dungeons: &'static content::dungeons::DungeonRegistry,
    ) -> Result<Self, String> {
        Self::new_with_route(seed, ExpeditionRoute::chronicle(dungeons.chronicle_ids()), dungeons)
    }

    pub fn new_with_route(
        seed: u32,
        route: ExpeditionRoute,
        dungeons: &'static content::dungeons::DungeonRegistry,
    ) -> Result<Self, String> {
        Self::new_with_route_and_starting_position(
            seed,
            route,
            dungeons,
            &StartingPosition::default_formation(),
            None,
        )
    }

    pub fn new_dungeon_with_profile(
        seed: u32,
        dungeon_id: &str,
        profile: &crate::profile::Profile,
        expedition_id: Option<String>,
    ) -> Result<Self, String> {
        let roster = profile
            .materialize_starting_roster()
            .map_err(|err| err.to_string())?;
        Self::new_with_route_and_roster(
            seed,
            ExpeditionRoute::dungeon(dungeon_id),
            content::dungeons::registry(),
            roster,
            expedition_id,
        )
    }

    pub fn new_chronicle_with_profile(
        seed: u32,
        profile: &crate::profile::Profile,
        expedition_id: Option<String>,
    ) -> Result<Self, String> {
        let dungeons = content::dungeons::registry();
        let roster = profile
            .materialize_starting_roster()
            .map_err(|err| err.to_string())?;
        Self::new_with_route_and_roster(
            seed,
            ExpeditionRoute::chronicle(dungeons.chronicle_ids()),
            dungeons,
            roster,
            expedition_id,
        )
    }

    pub fn new_dungeon_with_starting_position(
        seed: u32,
        dungeon_id: &str,
        starting_position: &StartingPosition,
        expedition_id: Option<String>,
    ) -> Result<Self, String> {
        Self::new_with_route_and_starting_position(
            seed,
            ExpeditionRoute::dungeon(dungeon_id),
            content::dungeons::registry(),
            starting_position,
            expedition_id,
        )
    }

    pub fn new_chronicle_with_starting_position(
        seed: u32,
        starting_position: &StartingPosition,
        expedition_id: Option<String>,
    ) -> Result<Self, String> {
        let dungeons = content::dungeons::registry();
        Self::new_with_route_and_starting_position(
            seed,
            ExpeditionRoute::chronicle(dungeons.chronicle_ids()),
            dungeons,
            starting_position,
            expedition_id,
        )
    }

    pub fn new_with_route_and_starting_position(
        seed: u32,
        route: ExpeditionRoute,
        dungeons: &'static content::dungeons::DungeonRegistry,
        starting_position: &StartingPosition,
        expedition_id: Option<String>,
    ) -> Result<Self, String> {
        let roster = starting_position
            .materialize_roster()
            .map_err(|err| err.to_string())?;
        Self::new_with_route_and_roster(seed, route, dungeons, roster, expedition_id)
    }

    fn new_with_route_and_roster(
        seed: u32,
        route: ExpeditionRoute,
        dungeons: &'static content::dungeons::DungeonRegistry,
        roster: Vec<PlayerPiece>,
        expedition_id: Option<String>,
    ) -> Result<Self, String> {
        route.validate(dungeons)?;
        let expedition_id = match expedition_id {
            Some(id) => {
                if id.trim().is_empty() {
                    return Err("원정 식별자는 비어 있을 수 없습니다.".into());
                }
                id
            }
            None => format!("seed-{seed}"),
        };
        let floor = route.current_floor();
        let dungeon = dungeons
            .get(route.current_dungeon_id())
            .expect("validated route dungeon");
        let mut battle = Battle::for_roster(roster).map_err(engine_error)?;
        battle.set_mana(0).map_err(engine_error)?;
        let game = Self {
            simulator: false,
            expedition_debugger: false,
            debug_log: vec![],
            debug_events: vec![],
            bosses_defeated: 0,
            battle,
            expedition_id,
            recruited_pieces: vec![],
            dungeons,
            route,
            nodes: nodes::NodeStates::default(),
            debug: debugger::DebugState::default(),
            next_recruit_id: roster::FIRST_RECRUIT_ID,
            inventory: Inventory::default(),
            relics: vec![],
            carried_health: BTreeMap::new(),
            carried_attack: BTreeMap::new(),
            phase: RunPhase::Map,
            map: ActMap::generate_for_dungeon(seed, floor, dungeon),
            current_node: None,
            path: vec![],
            completed: vec![],
            seed,
            floor,
            cleared_stages: 0,
            last_counted_node: None,
            gold: economy::STARTING_GOLD,
            reinforcement_used: false,
            hunger_protection_used: false,
            log: vec![],
            round: 1,
            rng: Rng::new(seed),
            last_cleared_node: None,
            enemy_policy: EnemyPolicy::Standard(StandardTier::Normal),
            enemy_intent_policy: None,
            enemy_intent_source: None,
            enemy_intents: vec![],
            enemy_intent_step: 0,
            enemy_ability_rounds: BTreeMap::new(),
        };
        Ok(game)
    }

    pub fn route(&self) -> &ExpeditionRoute {
        &self.route
    }

    pub fn active_dungeon(&self) -> &'static content::dungeons::DungeonDefinition {
        self.dungeons
            .get(self.route.current_dungeon_id())
            .expect("validated active dungeon")
    }

    pub fn expedition_id(&self) -> &str {
        &self.expedition_id
    }

    pub fn recruited_pieces(&self) -> &[RecruitedPieceRecord] {
        &self.recruited_pieces
    }

    pub fn is_product_run(&self) -> bool {
        !self.simulator && !self.expedition_debugger
    }

    pub fn clear_reward_dungeon_id(&self) -> String {
        match self.route.kind {
            ExpeditionKind::Dungeon => self.route.current_dungeon_id().to_string(),
            ExpeditionKind::Chronicle => "chronicle".to_string(),
        }
    }

    pub fn clear_reward_seed(&self) -> u32 {
        let mut hash = 0x811c_9dc5u32;
        for byte in self.expedition_id.as_bytes() {
            hash ^= u32::from(*byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
        hash ^ self.seed.wrapping_mul(0x9e37_79b9) ^ self.cleared_stages as u32
    }

    pub fn surviving_pieces(&self) -> Vec<ExpeditionSurvivor> {
        let king_id = self.battle.king_id();
        self.battle
            .outcome()
            .into_iter()
            .filter(|piece| piece.position.is_some())
            .map(|piece| {
                let recruited = self
                    .recruited_pieces
                    .iter()
                    .any(|record| record.piece_id == piece.id);
                let is_starting = !recruited
                    && piece.id >= FIRST_STARTING_PIECE_ID
                    && piece.id < roster::FIRST_RECRUIT_ID;
                let royal = piece.id == king_id
                    || piece.persistent.get("royal").copied().unwrap_or(0) > 0;
                ExpeditionSurvivor {
                    source_piece_id: piece.id,
                    kind: piece.kind,
                    random_abilities: piece.random_abilities,
                    royal,
                    is_starting,
                    from_permanent_inventory: false,
                }
            })
            .collect()
    }

    pub fn expedition_summary(&self) -> ExpeditionSummary {
        let registry = pieces::registry();
        let recruited_pieces = self
            .recruited_pieces
            .iter()
            .map(|record| {
                let def = registry.definition(record.kind);
                RecruitedPieceSummary {
                    piece_id: record.piece_id,
                    kind: record.kind,
                    key: def.map_or("unknown", |d| d.key),
                    name: def.map_or("알 수 없는 기물", |d| d.name),
                    source: record.source,
                }
            })
            .collect();
        ExpeditionSummary {
            expedition_id: self.expedition_id.clone(),
            settlement_id: format!("expedition:{}", self.expedition_id),
            outcome: self.outcome(),
            is_product_run: self.is_product_run(),
            dungeon_ids: self.route.dungeons.clone(),
            recruited_pieces,
        }
    }

    pub fn outcome(&self) -> Option<ExpeditionOutcome> {
        match self.phase {
            RunPhase::Victory => Some(ExpeditionOutcome::Victory),
            RunPhase::Defeat => Some(ExpeditionOutcome::Defeat),
            _ => None,
        }
    }

    pub fn new_simulator(config: &SimulatorConfig) -> Result<Self, String> {
        let definition = encounters::simulator_definition(config.encounter)
            .ok_or("등록되지 않은 전투 상대입니다.")?;
        Self::validate_relics(&config.relics)?;
        let dungeons = content::dungeons::registry();
        let dungeon_id = dungeons
            .dungeon_for_encounter_id(definition.id)
            .map_or(content::dungeons::OPENING_ID, |dungeon| dungeon.id);
        let mut game = Self::new_dungeon_with_registry(config.seed, dungeon_id, dungeons)?;
        game.simulator = true;
        game.relics = config.relics.clone();
        let mut upgraded = HashSet::new();
        for upgrade in &config.upgrades {
            if !upgraded.insert(upgrade.id) {
                return Err("같은 기물의 강화가 중복되었습니다.".into());
            }
            game.developer_set_upgrade(upgrade.id, upgrade.target)?;
        }
        game.map = ActMap {
            rows: 1,
            nodes: vec![MapNode {
                id: 0,
                row: 0,
                lane: 2,
                kind: definition.tier.into(),
                encounter: Some(config.encounter),
                relic: None,
                next: vec![],
            }],
        };
        game.floor = u32::from(definition.floor.max(1));
        game.current_node = Some(0);
        game.log.clear();
        game.start_battle()?;
        game.battle.redact_combat_events(&Default::default());
        Ok(game)
    }
    fn generate_map(&self, seed: u32) -> ActMap {
        ActMap::generate_for_dungeon(seed, self.floor, self.active_dungeon())
    }

    fn encounter_definition(&self, index: usize) -> Option<&'static encounters::EncounterDefinition> {
        if self.simulator || self.expedition_debugger {
            self.dungeons
                .encounter_by_index(index)
                .or_else(|| encounters::simulator_definition(index))
        } else {
            self.dungeons
                .encounter_by_index(index)
                .or_else(|| encounters::definition(index))
        }
    }

    fn validate_relics(relics: &[Relic]) -> Result<(), String> {
        if relics.iter().copied().collect::<HashSet<_>>().len() != relics.len() {
            return Err("같은 유물을 중복 장착할 수 없습니다.".into());
        }
        Ok(())
    }

    fn resource_effects(&mut self) {
        let mana = self.battle.take_resource_effects();
        if self.battle.mana().is_some() {
            self.battle.adjust_mana(mana).expect("active mana resource");
        }
    }
    pub(crate) fn log(&mut self, message: impl Into<String>) {
        let message = message.into();
        if self.expedition_debugger {
            self.debug_log.push(message.clone());
            let actor = self
                .relics
                .iter()
                .find(|relic| message.starts_with(&format!("{}:", relic.name())))
                .map(|relic| relic.name().to_string());
            self.debug_event("engine_log", actor, None, &message);
        }
        self.log.push(message);
        if self.log.len() > 60 {
            self.log.remove(0);
        }
    }
    fn debug_event(
        &mut self,
        kind: &str,
        actor: Option<String>,
        target: Option<String>,
        result: &str,
    ) {
        if !self.expedition_debugger {
            return;
        }
        let state = serde_json::json!({
            "phase": self.phase, "floor": self.floor, "current_node": self.current_node,
            "gold": self.gold, "mana": self.battle.mana(), "relics": self.relics,
            "roster": self.battle.outcome().iter().map(|p| serde_json::json!({
                "id": p.id, "kind": p.kind, "alive": p.position.is_some(),
                "position": p.position.map(cell), "persistent": p.persistent,
            })).collect::<Vec<_>>(),
            "battle": self.battle.debug_state(), "round": self.round,
            "cleared_stages": self.cleared_stages,
        });
        self.debug_events.push(serde_json::json!({
            "order": self.debug_events.len() + 1, "kind": kind,
            "actor": actor, "target": target, "result": result, "state": state,
        }));
    }
    fn events(&mut self) {
        self.resource_effects();
        for e in std::mem::take(&mut self.battle.events) {
            self.log(e);
        }
    }
    fn latest_formation(&self) -> Option<Relic> {
        self.relics
            .iter()
            .rev()
            .copied()
            .find(|r| r.formation().is_some())
    }
    fn use_player_ability(
        &mut self,
        from: usize,
        id: ActiveAbilityId,
        targets: Vec<usize>,
        copied_kind: Option<PieceType>,
    ) -> Result<(), String> {
        self.require_player()?;
        let action = AbilityAction {
            from: pos(from)?,
            id,
            targets: targets.into_iter().map(pos).collect::<Result<_, _>>()?,
            copied_kind,
        };
        self.perform_action(|battle| battle.generated_ability_action(action).map(Some))?;
        Ok(())
    }

    /// Includes the last battle's records during rewards and roster cleanup.
    pub fn capture_records(&self) -> &[crate::CaptureRecord] {
        self.battle.capture_records()
    }

    pub fn dispatch(&mut self, command: Command) -> Result<(), String> {
        let before = self.battle.fog_of_war();
        let select_node = self.expedition_debugger && matches!(&command, Command::SelectNode { .. });
        let mana_move = self.battle.uses_mana_movement() && matches!(&command, Command::Move { .. });
        // Commit rules, resource costs and capture records together.
        let mut next = self.clone();
        if let Err(error) = next.dispatch_command(command) {
            // A rejected command can still consume the preceding animation batch.
            if !mana_move && !next.battle.combat_events.starts_with(&self.battle.combat_events) {
                self.battle.combat_events.clear();
            }
            return Err(error);
        }
        next.battle.redact_combat_events(&before);
        if select_node && next.path.len() > self.path.len() {
            next.capture_node_checkpoint();
        }
        *self = next;
        Ok(())
    }

    pub(crate) fn dispatch_command(&mut self, command: Command) -> Result<(), String> {
        self.prepare_node_command(&command)?;
        match command {
            // Event services require a validated visit and revision.
            Command::UseItem { .. } if self.phase == RunPhase::Event
                && self.event_state().active.is_some() => {
                return Err("현재 이벤트의 방문 정보가 필요합니다.".into());
            }
            Command::UseItem { id, target } => self.use_item(&id, target)?,
            Command::SelectNode { id } => self.select_node(id)?,
            Command::DeveloperSetUpgrade { id, target } => {
                self.developer_set_upgrade(id, target)?;
            }
            command => self.dispatch_node(command)?,
        }
        Ok(())
    }
}
#[cfg(test)]
mod save_tests {
    use super::*;

    #[test]
    fn snapshot_serializes_resolved_events_and_next_command_clears_them() {
        let mut game = Game::new(1).unwrap();
        game.battle.combat_events.push(CombatEvent::Shotgun {
            actor_id: 100,
            from: Position::new(4, 4),
            toward: Position::new(4, 3),
            rays: vec![ShotgunRay {
                direction: (0, -1),
                cells: vec![Position::new(4, 3)],
            }],
            hits: vec![ShotgunHit {
                at: Position::new(4, 3),
                piece_id: 2,
                result: ShotgunResult::Ward,
            }],
        });
        let view = serde_json::to_value(game.snapshot()).unwrap();
        let event = &view["combat_events"][0];
        assert_eq!(event["kind"], "shotgun");
        assert_eq!(event["from"], 36);
        assert_eq!(event["toward"], 28);
        assert_eq!(event["area"], serde_json::json!([28]));
        assert_eq!(event["rays"][0]["direction"], serde_json::json!([0, -1]));
        assert_eq!(event["hits"][0]["result"], "ward");
        // Read-only queries cannot consume a batch; commands own its lifetime,
        // including rejected commands that must clear consumed effects.
        assert_eq!(game.snapshot().combat_events.len(), 1);
        assert!(game.dispatch(Command::EndTurn).is_err());
        assert!(game.snapshot().combat_events.is_empty());
    }
}

#[cfg(test)]
mod final_boss_tests {
    use super::*;

    #[test]
    fn boss_executes_ordered_move_and_shot_from_live_positions() {
        let mut game = Game::new_simulator(&SimulatorConfig {
            encounter: encounters::DICTATOR_BOSS,
            seed: 19,
            relics: vec![],
            upgrades: vec![],
        }).unwrap();
        let mut projected = game.battle.clone();
        projected.end_turn().unwrap();
        let from = projected.piece_position(projected.royal_id).unwrap().0;
        let movement = projected
            .battle_actions(from)
            .unwrap()
            .into_iter()
            .find(Battle::boss_battle_action_is_movement)
            .unwrap();
        let first = ai::IntentSlot::from_action(&movement, true);
        projected.apply_battle_action(&movement).unwrap();
        let at = projected.piece_position(projected.royal_id).unwrap().0;
        let shot = projected
            .battle_actions(at)
            .unwrap()
            .into_iter()
            .find(|action| matches!(action, BattleAction::Ability(action) if action.id == ActiveAbilityId::BossShot))
            .unwrap();
        let second = ai::IntentSlot::from_action(&shot, true);
        game.enemy_intents = vec![first, second];
        let intended = intent_snapshot(&game);
        assert_eq!(intended[0]["type"], "move");
        assert_eq!(intended[1]["ability"], "boss_shot");
        let live_from = Position::new(7, 4);
        relocate(&mut game, from, live_from);
        assert_eq!(intent_snapshot(&game), intended);
        game.dispatch(Command::EndTurn).unwrap();
        let round = game.round;
        assert_eq!(game.battle.actions_left, 2);
        assert!(matches!(
            game.enemy_battle_recommendation().unwrap(),
            Some(Command::EnemyStepSelected { from: Some(index), .. }) if index == cell(live_from)
        ));
        game.enemy_step().unwrap();
        assert_eq!(game.battle.turn, ENEMY);
        assert_eq!(game.round, round);
        assert_eq!(game.battle.actions_left, 1);
        let at = game.battle.piece_position(game.battle.royal_id).unwrap().0;
        assert_ne!(at, live_from);
        assert_eq!(game.battle.boss().unwrap().ammo, 2);
        assert_eq!(intent_snapshot(&game), serde_json::json!([intended[1]]));
        game.enemy_step().unwrap();
        assert_eq!(game.battle.turn, PLAYER);
        assert_eq!(game.round, round + 1);
        assert_eq!(game.battle.boss().unwrap().ammo, 1);
        assert!(game
            .battle
            .combat_events
            .iter()
            .any(|event| matches!(event, CombatEvent::Shotgun { from, .. } if *from == at)));
    }

    #[test]
    fn boss_forfeits_only_the_unavailable_slot() {
        let mut game = Game::new_simulator(&SimulatorConfig {
            encounter: encounters::DICTATOR_BOSS,
            seed: 19,
            relics: vec![],
            upgrades: vec![],
        }).unwrap();
        game.enemy_intents = vec![
            ai::IntentSlot {
                intent: ai::EnemyIntent::Ability {
                    ability: ActiveAbilityId::BossReload,
                },
                boss_movement: Some(false),
            },
            ai::IntentSlot {
                intent: ai::EnemyIntent::Move,
                boss_movement: Some(true),
            },
        ];
        game.dispatch(Command::EndTurn).unwrap();
        assert!(game.enemy_battle_recommendation().unwrap().is_none());
        let mut restored = Game::restore_state(game.export_state()).unwrap();
        game.dispatch(Command::EnemyStep).unwrap();
        restored.dispatch(Command::EnemyStepSelected { from: None, index: None }).unwrap();
        assert_eq!(restored.battle.search_hash(), game.battle.search_hash());
        assert_eq!(intent_snapshot(&restored), intent_snapshot(&game));
        assert_eq!(game.battle.turn, ENEMY);
        assert_eq!(game.battle.actions_left, 1);
        let boss = game.battle.boss().unwrap();
        assert!(boss.special_used);
        assert!(!boss.movement_used);
        assert_eq!(boss.ammo, 2);
        assert_eq!(intent_snapshot(&game), serde_json::json!([{"type":"move"}]));
        game.enemy_step().unwrap();
        assert_eq!(game.battle.turn, PLAYER);
    }

    #[test]
    fn standard_move_intent_rejects_a_legal_shot_and_a_premature_pass() {
        let from = Position::new(3, 3);
        let king = Position::new(3, 6);
        let mut game = enemy_battle(content::pieces::RIFLEMAN, from, king, 1);
        game.enemy_intents = vec![ai::IntentSlot {
            intent: ai::EnemyIntent::Move,
            boss_movement: None,
        }];
        game.dispatch(Command::EndTurn).unwrap();
        let shot = game
            .battle
            .battle_actions(from)
            .unwrap()
            .into_iter()
            .find_map(|action| match action {
                BattleAction::Ability(ability) if ability.id == ActiveAbilityId::Shoot => {
                    Some(ability)
                }
                _ => None,
            })
            .unwrap();
        let before = game.battle.search_hash();
        assert!(game
            .dispatch(Command::EnemyAbilitySelected {
                from: cell(from),
                ability: shot.id,
                targets: shot.targets.into_iter().map(cell).collect(),
                copied_kind: shot.copied_kind,
            })
            .is_err());
        assert!(game
            .dispatch(Command::EnemyStepSelected {
                from: None,
                index: None
            })
            .is_err());
        assert_eq!(game.battle.search_hash(), before);
        game.enemy_step().unwrap();
        assert_ne!(game.battle.piece_position(100).unwrap().0, from);
        assert_eq!(game.battle.turn, PLAYER);
    }

    #[test]
    fn standard_ability_retargets_or_forfeits_without_switching_to_movement() {
        let from = Position::new(3, 3);
        let king = Position::new(3, 6);
        let mut game = enemy_battle(content::pieces::RIFLEMAN, from, king, 1);
        game.enemy_intents = vec![ai::IntentSlot {
            intent: ai::EnemyIntent::Ability {
                ability: ActiveAbilityId::Shoot,
            },
            boss_movement: None,
        }];
        let announced = intent_snapshot(&game);
        assert_eq!(announced[0]["ability"], "shoot");

        let mut forfeited = game.clone();
        let in_range = Position::new(5, 5);
        relocate(&mut game, king, in_range);
        game.dispatch(Command::EndTurn).unwrap();
        assert_eq!(intent_snapshot(&game), announced);
        assert!(matches!(
            game.enemy_battle_recommendation().unwrap(),
            Some(Command::EnemyAbilitySelected { ability: ActiveAbilityId::Shoot, targets, .. })
                if targets == vec![cell(in_range)]
        ));

        relocate(&mut forfeited, king, Position::new(7, 6));
        forfeited.dispatch(Command::EndTurn).unwrap();
        assert_eq!(intent_snapshot(&forfeited), announced);
        let index = forfeited
            .battle
            .battle_actions(from)
            .unwrap()
            .into_iter()
            .filter(|action| action.indexed_action().is_some())
            .position(|action| matches!(action, BattleAction::Move(_)))
            .unwrap();
        assert!(forfeited
            .dispatch(Command::EnemyStepSelected {
                from: Some(cell(from)),
                index: Some(index),
            })
            .is_err());
        assert!(forfeited.enemy_battle_recommendation().unwrap().is_none());
        forfeited.enemy_step().unwrap();
        assert_eq!(forfeited.battle.piece_position(100).unwrap().0, from);
        assert_eq!(forfeited.battle.turn, PLAYER);
    }

    #[test]
    fn each_announced_move_uses_one_standard_action() {
        let from = Position::new(0, 0);
        let mut game = enemy_battle(content::pieces::KING, from, Position::new(7, 7), 2);
        game.plan_enemy_turn();
        let movement = serde_json::json!({"type":"move"});
        assert_eq!(
            intent_snapshot(&game),
            serde_json::json!([movement, movement])
        );

        game.dispatch(Command::EndTurn).unwrap();
        game.enemy_step().unwrap();
        assert_eq!(game.battle.turn, ENEMY);
        assert_eq!(game.battle.actions_left, 1);
        assert_eq!(intent_snapshot(&game), serde_json::json!([movement]));
        game.enemy_step().unwrap();
        assert_eq!(game.battle.turn, PLAYER);
        assert_eq!(game.round, 2);
        assert_eq!(
            intent_snapshot(&game),
            serde_json::json!([movement, movement])
        );
    }

    #[test]
    fn fixed_intents_repeat_by_round_even_when_the_ability_is_unavailable() {
        const SHOOT: IntentSlot = IntentSlot {
            intent: EnemyIntent::Ability {
                ability: ActiveAbilityId::Shoot,
            },
            boss_movement: None,
        };
        const WAIT: IntentSlot = IntentSlot {
            intent: EnemyIntent::Wait,
            boss_movement: None,
        };
        let mut game = enemy_battle(
            content::pieces::RIFLEMAN,
            Position::new(3, 3),
            Position::new(7, 6),
            1,
        );
        game.enemy_intent_policy = Some(IntentPolicy::Fixed(&[&[SHOOT], &[WAIT]]));
        game.plan_enemy_turn();
        for (round, slot) in [SHOOT, WAIT, SHOOT, WAIT, SHOOT].into_iter().enumerate() {
            assert_eq!(game.round, round as u32 + 1);
            assert_eq!(game.remaining_enemy_intents().as_ref(), &[slot]);
            game.dispatch(Command::EndTurn).unwrap();
            assert!(game.enemy_battle_recommendation().unwrap().is_none());
            game.enemy_step().unwrap();
            assert_eq!(game.battle.turn, PLAYER);
        }
    }

    #[test]
    fn ability_intent_retargets_after_removal_and_forfeits_instead_of_switching() {
        let from = Position::new(3, 3);
        let king = Position::new(7, 6);
        let mut game = enemy_battle(content::pieces::KILLER_QUEEN, from, king, 2);
        let original = game.battle.spawn_pawn(Position::new(2, 2)).unwrap();
        let reserve = Position::new(5, 5);
        let other = game.battle.spawn_pawn(reserve).unwrap();
        game.battle.plant_explosive(from).unwrap();
        let plant = EnemyIntent::Ability {
            ability: ActiveAbilityId::PlantExplosive,
        };
        let mut opening = game.battle.clone();
        opening.end_turn().unwrap();
        assert_eq!(
            opening
                .battle_actions(from)
                .unwrap()
                .into_iter()
                .filter(|action| plant.matches(action))
                .map(|action| action.target())
                .collect::<Vec<_>>(),
            [Position::new(2, 2)]
        );
        game.enemy_intents = vec![plant.into(), EnemyIntent::Move.into()];
        game.battle.remove_nonroyals(&[original]).unwrap();

        let mut no_target = game.clone();
        let replacement = Position::new(4, 4);
        relocate(&mut game, reserve, replacement);
        game.dispatch(Command::EndTurn).unwrap();
        assert!(matches!(
            game.enemy_battle_recommendation().unwrap(),
            Some(Command::EnemyAbilitySelected { ability: ActiveAbilityId::PlantExplosive, targets, .. })
                if targets == vec![cell(replacement)]
        ));
        game.enemy_step().unwrap();
        assert!(game.battle.status(other).explosive);

        no_target.dispatch(Command::EndTurn).unwrap();
        let ignite = AbilityAction {
            from,
            id: ActiveAbilityId::IgniteExplosives,
            targets: vec![from],
            copied_kind: None,
        };
        assert!(no_target.battle.generated_ability_action(ignite).is_ok());
        assert!(no_target
            .dispatch(Command::EnemyAbilitySelected {
                from: cell(from),
                ability: ActiveAbilityId::IgniteExplosives,
                targets: vec![cell(from)],
                copied_kind: None,
            })
            .is_err());
        assert!(no_target.enemy_battle_recommendation().unwrap().is_none());
        no_target.enemy_step().unwrap();
        assert!(no_target.battle.status(100).explosive);
        assert_eq!(no_target.battle.turn, ENEMY);
        assert_eq!(no_target.battle.actions_left, 1);
        assert_eq!(
            no_target.remaining_enemy_intents().as_ref(),
            &[EnemyIntent::Move.into()]
        );
    }

    fn enemy_battle(kind: PieceType, from: Position, king: Position, actions_per_turn: u8) -> Game {
        let mut game = Game::new(19).unwrap();
        let mut players = Battle::standard_roster();
        for piece in &mut players {
            piece.position = (piece.kind == content::pieces::KING).then_some(king);
        }
        game.battle = Battle::with_options(
            BattleStart {
                players,
                encounter: Encounter {
                    enemies: vec![EnemyPiece {
                        id: 100,
                        kind,
                        position: from,
                    }],
                    royal_id: 100,
                    additional_royal_ids: vec![],
                },
            },
            BattleOptions {
                actions_per_turn,
                ..Default::default()
            },
            &mut Rng::new(19),
        )
        .unwrap();
        game.phase = RunPhase::Combat;
        game
    }

    fn intent_snapshot(game: &Game) -> serde_json::Value {
        serde_json::to_value(game.snapshot()).unwrap()["enemy_intents"].clone()
    }

    fn relocate(game: &mut Game, from: Position, to: Position) {
        game.battle
            .apply_resolved_effect(&DefaultAction::one(ActionStep::new(
                from,
                to,
                to,
                Effect::Move,
            )))
            .unwrap();
    }
}

pub(crate) mod state;
