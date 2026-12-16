use crate::content::relics::{enables as relics_enable, RelicOpening, RunRule};
use crate::{
    ai::{self, EnemyPolicy, IntentPolicy, IntentSlot, StandardTier},
    battle::GeneratedBattleAction,
    cards::*,
    content::*,
    map::*,
    modes::{self, ModeDefinition},
    *,
};
use serde::{Deserialize, Serialize};
mod battle_flow;
pub(crate) mod enemy_turn;
mod card_play;
pub(crate) mod debugger;
pub mod economy;
mod expansion;
pub(crate) mod inventory;
pub(crate) mod nodes;
pub(crate) mod progression;
pub(crate) mod rewards;
mod roster;
pub(crate) mod shop;
mod snapshot;
pub use snapshot::*;
pub use state::UpgradeHistoryView;
#[cfg(test)]
mod expansion_tests;
pub use debugger::{expedition_debug_mode_catalog, expedition_debug_piece_catalog, expedition_debug_status_catalog, DebugPosition, DebugResources, DebugRosterEdit, DebugRosterPiece, DebugStatus, ExpeditionDebugConfig, ExpeditionDebugOp};
pub use nodes::event::*;
pub use crate::modes::{HeroCategory, HeroEventKind, HeroEventView, HeroService, RecruitPlacement};
pub use nodes::{BattleSpec, CustomActMap, CustomBossPolicy, CustomMapNode, DebugReward, DebugShopOffer, DebugShopProduct, NodeSpec};
pub(crate) use nodes::NodeDefinitions;
pub use inventory::{Inventory, InventoryItemView, ItemDefinition, ItemTarget};
pub use shop::{ShopIncinerationView, ShopOffer, ShopOfferView, ShopProduct, ShopRosterView};
#[cfg(test)]
pub(crate) use inventory::TEST_ITEM;
use std::collections::{BTreeMap, HashSet, VecDeque};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    #[default]
    Campaign,
    Endless,
}

/// The campaign route is fixed at run creation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CampaignRoute {
    /// Existing entries stay in order. New entries are appended for future runs.
    Automatic { encounter_count: usize },
}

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
/// Campaign unlocks are independent of the disposable run and are saved by the host.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    /// Account progress metadata for the host.
    pub highest_floor: u8,
    pub unlocked_squads: Vec<String>,
    pub final_unlocked: bool,
    pub final_defeated: bool,
}
impl Default for Progress {
    fn default() -> Self {
        Self {
            highest_floor: 1,
            unlocked_squads: vec![modes::DEFAULT_MODE.character.id.into()],
            final_unlocked: false,
            final_defeated: false,
        }
    }
}
pub type RewardId = u64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reward {
    Card(CardKind),
    Relic(Relic),
    Custom(CustomReward),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CustomReward {
    pub kind: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<&'static str>,
    pub data: serde_json::Value,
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
    Mode {
        game_mode: String,
        command: serde_json::Value,
    },
    Move {
        from: usize,
        to: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        promotion: Option<PieceType>,
    },
    PlayCard {
        id: u32,
        target: Option<u32>,
    },
    PlayCardSelection {
        id: u32,
        #[serde(default)]
        targets: Vec<u32>,
        #[serde(default)]
        upgrades: Vec<CardUpgradeChoice>,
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
    RestConfess {
        id: u32,
    },
    RestSupply {
        id: u32,
    },
    Reinforce {
        id: u32,
    },
    ProtectHunger {
        id: u32,
    },
    ChoosePpongttaPiece {
        id: PieceId,
    },
    EventChoice {
        choice: String,
        instance_id: u32,
    },
    ShopBuy {
        index: usize,
    },
    ShopBurn {
        id: u32,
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
    ClaimUpgrade {
        id: u32,
        target: PieceType,
    },
    ContinueReward,
    AdvanceFloor,
    SelectNode {
        id: usize,
    },
    ClaimTreasure,
    SkipTreasure,
    RestUpgrade {
        id: u32,
        target: PieceType,
    },
    DeveloperSetUpgrade {
        id: u32,
        target: PieceType,
    },
    RestRevive {
        id: u32,
    },
    RestSkip,
    RestBurn {
        id: u32,
    },
    RestReplaceRelic {
        relic: Relic,
    },
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardUpgradeChoice {
    pub id: PieceId,
    pub target: PieceType,
}
/// Disposable setup for a single battle.
/// The simulator uses its own save slot.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimulatorConfig {
    pub squad: String,
    pub encounter: usize,
    pub seed: u32,
    pub deck: Vec<CardKind>,
    pub relics: Vec<Relic>,
    pub upgrades: Vec<CardUpgradeChoice>,
}
/// State allocated only for modes that use cards.
#[derive(Clone)]
pub struct CardRunState {
    pub combat: CardCombat,
    pub deck: Vec<Card>,
    next_card_id: u32,
    cards_burned: u32,
}

impl CardRunState {
    fn new(starting_deck: &[CardKind]) -> Self {
        let deck = starting_deck.iter().enumerate()
            .map(|(index, &kind)| Card { id: index as u32 + 1, kind })
            .collect();
        Self {
            combat: CardCombat::default(),
            deck,
            next_card_id: starting_deck.len() as u32 + 1,
            cards_burned: 0,
        }
    }
}

#[derive(Clone)]
pub struct Game {
    pub simulator: bool,
    pub expedition_debugger: bool,
    pub debug_log: Vec<String>,
    pub debug_events: Vec<serde_json::Value>,
    pub endless_scaling: Option<content::endless::Scaling>,
    pub bosses_defeated: u32,
    pub battle: Battle,
    definition: &'static ModeDefinition,
    nodes: nodes::NodeStates,
    debug: debugger::DebugState,
    mode_state: Option<serde_json::Value>,
    next_recruit_id: PieceId,
    card_state: Option<CardRunState>,
    inventory: Inventory,
    /// Acquisition order, including the starter. Existing relics are never reordered.
    pub relics: Vec<Relic>,
    carried_health: BTreeMap<PieceId, (i32, i32)>,
    carried_attack: BTreeMap<PieceId, i32>,
    ppongtta_piece: Option<PieceId>,
    pub phase: RunPhase,
    pub map: ActMap,
    pub current_node: Option<usize>,
    pub path: Vec<usize>,
    pub completed: Vec<usize>,
    pub seed: u32,
    pub floor: u32,
    pub mode: RunMode,
    campaign_route: CampaignRoute,
    pub cleared_stages: u64,
    last_counted_node: Option<usize>,
    pub progress: Progress,
    pub final_battle: bool,
    pub gold: u32,
    pub ammo: Option<u32>,
    reinforcement_used: bool,
    hunger_protection_used: bool,
    pub log: Vec<String>,
    upgrade_records: Vec<crate::save::UpgradeRecord>,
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
    /// Stable mode identity, independent of the expedition format in `mode`.
    pub fn mode_id(&self) -> &'static str {
        self.definition.character.id
    }

    pub fn mode_definition(&self) -> &'static ModeDefinition {
        self.definition
    }

    pub fn mode_state(&self) -> Option<&serde_json::Value> {
        self.mode_state.as_ref()
    }

    /// Change the mode's persisted state from a command or its effects.
    pub fn mode_state_mut(&mut self) -> Option<&mut serde_json::Value> {
        self.mode_state.as_mut()
    }

    pub fn card_state(&self) -> Option<&CardRunState> {
        self.card_state.as_ref()
    }

    pub fn card_state_mut(&mut self) -> Option<&mut CardRunState> {
        self.card_state.as_mut()
    }

    pub(crate) fn deck(&self) -> &[Card] {
        self.card_state().map_or(&[], |state| state.deck.as_slice())
    }

    pub(crate) fn node_kind(&self) -> Option<NodeKind> {
        self.current_node.map(|id| self.map.nodes[id].kind)
    }

    pub(crate) fn is_ambush(&self) -> bool {
        self.nodes.event.ambush_combat
    }

    pub fn new(character: &str, seed: u32) -> Result<Self, String> {
        let definition = modes::definition(character).ok_or("캐릭터를 선택하세요.")?;
        Self::from_definition(definition, seed, definition.current_campaign_route())
    }

    fn from_definition(
        definition: &'static ModeDefinition,
        seed: u32,
        campaign_route: CampaignRoute,
    ) -> Result<Self, String> {
        let players = (definition.starting_roster)();
        let mut battle = if let Some(index) = definition.setup_encounter {
            let encounter = definition.encounter(index).ok_or("등록된 전투 상대가 없습니다.")?;
            Battle::with_registered_rules(
                BattleStart { players, encounter: encounter.encounter() },
                BattleOptions::default(),
                &mut Rng::new(0),
                definition,
                crate::save::BattleRulesSave::for_mode(definition, crate::save::RulesProfile::Setup, false),
                crate::battle::BattleSetup::Combat,
            )
        } else {
            Battle::for_roster(players, definition)
        }.map_err(engine_error)?;
        if battle.mana().is_some() {
            battle.set_mana(0).map_err(engine_error)?;
        }
        let ammo = definition.ammo_capacity.map(|capacity| capacity(&battle));
        let mut game = Self {
            simulator: false,
            expedition_debugger: false,
            debug_log: vec![],
            debug_events: vec![],
            endless_scaling: None,
            bosses_defeated: 0,
            battle,
            definition,
            nodes: nodes::NodeStates::default(),
            debug: debugger::DebugState::default(),
            mode_state: definition.starting_mode_state.map(|initialize| initialize(seed)),
            next_recruit_id: roster::FIRST_RECRUIT_ID,
            card_state: definition.cards.as_ref().map(|rules| CardRunState::new(rules.starting_deck)),
            inventory: Inventory::default(),
            relics: definition.character.relic.into_iter().collect(),
            carried_health: BTreeMap::new(),
            carried_attack: BTreeMap::new(),
            ppongtta_piece: None,
            phase: RunPhase::Map,
            map: definition.campaign_map(campaign_route, seed, 1)?,
            current_node: None,
            path: vec![],
            completed: vec![],
            seed,
            floor: 1,
            mode: RunMode::Campaign,
            campaign_route,
            cleared_stages: 0,
            last_counted_node: None,
            progress: Progress::default(),
            final_battle: false,
            gold: economy::STARTING_GOLD,
            ammo,
            reinforcement_used: false,
            hunger_protection_used: false,
            log: vec![],
            upgrade_records: vec![],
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
        game.assign_map_relics();
        Ok(game)
    }
    pub fn new_run(
        character: &str,
        seed: u32,
        floor: u8,
        progress: Progress,
    ) -> Result<Self, String> {
        Self::new_run_with_mode(character, seed, floor, progress, RunMode::Campaign)
    }
    pub fn new_simulator(config: &SimulatorConfig) -> Result<Self, String> {
        let mode = modes::definition(&config.squad).ok_or("등록되지 않은 부대입니다.")?;
        let definition = mode.simulator_encounter(config.encounter)
            .ok_or("등록되지 않은 전투 상대입니다.")?;
        Self::validate_config(mode, &config.deck, &config.relics)?;
        let mut game = Self::from_definition(mode, config.seed, mode.current_campaign_route())?;
        game.simulator = true;
        game.configure_deck(&config.deck, 0);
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
        game.final_battle = mode.route.finale.as_ref().is_some_and(|finale| finale.encounter == config.encounter);
        game.current_node = Some(0);
        game.log.clear();
        game.start_battle()?;
        game.battle.redact_combat_events(&Default::default());
        Ok(game)
    }
    pub fn new_run_with_mode(
        character: &str,
        seed: u32,
        floor: u8,
        progress: Progress,
        mode: RunMode,
    ) -> Result<Self, String> {
        let definition = modes::definition(character).ok_or("등록되지 않은 부대입니다.")?;
        Self::new_run_with_route(
            character,
            seed,
            floor,
            progress,
            mode,
            definition.current_campaign_route(),
        )
    }

    pub fn new_run_with_route(
        character: &str,
        seed: u32,
        floor: u8,
        progress: Progress,
        mode: RunMode,
        campaign_route: CampaignRoute,
    ) -> Result<Self, String> {
        let definition = modes::definition(character).ok_or("등록되지 않은 부대입니다.")?;
        let last_floor = (definition.route.last_floor)(campaign_route);
        if floor > last_floor || (floor == 0 && definition.route.finale.is_none()) {
            return Err("존재하지 않는 층입니다.".into());
        }
        if mode == RunMode::Endless && floor != 1 {
            return Err("무한 원정은 1층에서 시작합니다.".into());
        }
        let mut game = Self::from_definition(definition, seed, campaign_route)?;
        game.mode = mode;
        game.progress = progress;
        game.final_battle = floor == 0;
        game.floor = u32::from(if game.final_battle { last_floor } else { floor });
        game.map = game.generate_map(seed)?;
        game.assign_map_relics();
        Ok(game)
    }

    fn campaign_last_floor(&self) -> u8 {
        (self.definition.route.last_floor)(self.campaign_route)
    }

    pub fn campaign_route(&self) -> CampaignRoute {
        self.campaign_route
    }

    fn generate_map(&self, seed: u32) -> Result<ActMap, String> {
        let route = &self.definition.route;
        if self.mode == RunMode::Endless {
            return route.endless.map(|generate| generate(seed, self.floor))
                .ok_or_else(|| "이 게임 모드는 무한 원정을 지원하지 않습니다.".into());
        }
        if self.final_battle {
            return route.finale.as_ref().map(|finale| ActMap::single_boss(finale.encounter))
                .ok_or_else(|| "이 게임 모드에 최종 결전이 없습니다.".into());
        }
        self.definition.campaign_map(self.campaign_route, seed, self.floor as u8)
    }

    fn scaling_for_node(&self, stage: u64, kind: NodeKind) -> Option<content::endless::Scaling> {
        if self.mode == RunMode::Endless {
            self.definition.route.endless_scaling.map(|scale| scale(self.seed, stage, kind))
        } else {
            None
        }
    }

    fn encounter_definition(&self, index: usize) -> Option<&'static content::encounters::EncounterDefinition> {
        if self.simulator {
            self.definition.simulator_encounter(index)
        } else {
            self.definition.encounter(index)
        }
    }

    fn validate_config(mode: &ModeDefinition, deck: &[CardKind], relics: &[Relic]) -> Result<(), String> {
        if deck.iter().any(|kind| mode.cards.as_ref().is_none_or(|rules| {
            !rules.starting_deck.contains(kind) && !rules.pool.contains(kind)
        })) {
            return Err("이 부대에서 사용할 수 없는 카드가 있습니다.".into());
        }
        if relics.iter().copied().collect::<HashSet<_>>().len() != relics.len() {
            return Err("같은 유물을 중복 장착할 수 없습니다.".into());
        }
        if relics.iter().any(|relic| Some(*relic) != mode.character.relic
            && !mode.rewards.relics.contains(relic))
        {
            return Err("이 부대에서 획득할 수 없는 유물이 있습니다.".into());
        }
        Ok(())
    }

    fn configure_deck(&mut self, deck: &[CardKind], cards_burned: u32) {
        if let Some(state) = &mut self.card_state {
            *state = CardRunState::new(deck);
            state.cards_burned = cards_burned;
        }
    }

    fn ammo_capacity(&self) -> Option<u32> {
        self.ammo.and(self.definition.ammo_capacity.map(|capacity| capacity(&self.battle)))
    }

    fn resource_effects(&mut self) {
        let (draw, mana, ammo) = self.battle.take_resource_effects();
        if let Some(state) = &mut self.card_state {
            if !self.battle.is_time_stopped(PLAYER) {
                state.combat.draw_cards(draw as usize, &mut self.rng);
            }
        }
        if self.battle.mana().is_some() {
            self.battle.adjust_mana(mana).expect("active mana resource");
        }
        if let Some(current) = &mut self.ammo {
            *current = current.saturating_add_signed(ammo);
        }
        if let Some(capacity) = self.ammo_capacity() {
            self.ammo = self.ammo.map(|current| current.min(capacity));
        }
        self.battle.set_ammunition(self.ammo.unwrap_or(0));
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
        let cards = self.card_state().map(|state| &state.combat);
        let state = serde_json::json!({
            "phase": self.phase, "floor": self.floor, "current_node": self.current_node,
            "gold": self.gold, "deck": self.deck(), "relics": self.relics,
            "roster": self.battle.outcome().iter().map(|p| serde_json::json!({
                "id": p.id, "kind": p.kind, "alive": p.position.is_some(),
                "position": p.position.map(cell), "persistent": p.persistent,
            })).collect::<Vec<_>>(),
            "cards": cards.map(|cards| serde_json::json!({
                "mana": self.battle.mana().unwrap_or_default(), "hand": cards.hand, "draw": cards.draw,
                "discard": cards.discard, "exhausted": cards.exhausted,
            })),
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
        if let Command::Mode { game_mode, command } = command {
            if game_mode != self.mode_id() {
                return Err("활성 게임 모드의 명령이 아닙니다.".into());
            }
            let dispatch = self.definition.dispatch.ok_or("이 게임 모드에 전용 명령이 없습니다.")?;
            return dispatch(self, command);
        }
        self.prepare_node_command(&command)?;
        match command {
            Command::Mode { .. } => unreachable!("mode commands are dispatched above"),
            Command::ChoosePpongttaPiece { id } => self.choose_ppongtta_piece(id)?,
            // Event services use the visit and revision checked by the mode command.
            Command::UseItem { .. } if self.phase == RunPhase::Event
                && self.event_state().active.as_ref().is_some_and(|event| self.event_uses_mode_commands(event)) => {
                return Err("현재 이벤트의 방문 정보가 필요합니다.".into());
            }
            Command::UseItem { id, target } => self.use_item(&id, target)?,
            Command::AdvanceFloor => self.advance_floor()?,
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
        let mut game = Game::new("avenger", 1).unwrap();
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
    fn final_battle_keeps_target_free_intents_during_cards_and_moves() {
        let mut game = Game::new_simulator(&SimulatorConfig {
            squad: "avenger".into(),
            encounter: content::encounters::DICTATOR_BOSS,
            seed: 19,
            deck: vec![CardKind::MajorOrder],
            relics: vec![],
            upgrades: vec![],
        })
        .unwrap();
        assert_eq!(game.battle.turn, PLAYER);
        let snapshot = serde_json::to_value(game.snapshot()).unwrap();
        let intents = snapshot["enemy_intents"].as_array().unwrap();
        assert_eq!(intents.len(), 2);
        assert!(intents.iter().any(|intent| intent["type"] == "move"));
        assert!(intents.iter().any(|intent| intent["ability"] == "boss_shot"));
        for intent in intents {
            let fields = intent.as_object().unwrap();
            match fields["type"].as_str().unwrap() {
                "move" | "wait" => assert_eq!(fields.len(), 1),
                "ability" => {
                    assert_eq!(fields.len(), 3);
                    assert!(!fields["ability"].as_str().unwrap().is_empty());
                    assert!(!fields["name"].as_str().unwrap().is_empty());
                }
                kind => panic!("unknown intent type {kind}"),
            }
        }
        assert_eq!(snapshot["boss"]["hp"], 5);
        assert_eq!(snapshot["boss"]["ammo"], 2);
        assert!(snapshot["boss"]["plan"].is_null());
        assert!(
            snapshot["boss"]["plans"] == serde_json::json!([])
                || snapshot["boss"]["plans"].is_null()
        );

        let playable = game.card_state().unwrap().combat.hand.first().unwrap().id;
        game.dispatch(Command::PlayCard {
            id: playable,
            target: Some(game.battle.king_id),
        })
        .unwrap();
        assert_eq!(intent_snapshot(&game), snapshot["enemy_intents"]);

        // Give a front-line piece a legal move even with the initial king blocked.
        game.battle.grant_move_rights(9, 1).unwrap();
        let move_view = game.snapshot().moves.into_iter().next().unwrap();
        game.dispatch(Command::Move {
            from: move_view.from,
            to: move_view.to,
            promotion: move_view.promotion.map(|p| p.kind),
        })
        .unwrap();
        assert_eq!(intent_snapshot(&game), snapshot["enemy_intents"]);
    }

    #[test]
    fn boss_executes_ordered_move_and_shot_from_live_positions() {
        let mut game = Game::new_run("avenger", 19, 0, Progress::default()).unwrap();
        game.dispatch(Command::SelectNode { id: 0 }).unwrap();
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
        let mut game = Game::new_run("avenger", 19, 0, Progress::default()).unwrap();
        game.dispatch(Command::SelectNode { id: 0 }).unwrap();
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
        let mut game = Game::new("avenger", 19).unwrap();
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
            .apply_resolved_card_effect(&DefaultAction::one(ActionStep::new(
                from,
                to,
                to,
                Effect::Move,
            )))
            .unwrap();
    }
}

pub(crate) mod state;
