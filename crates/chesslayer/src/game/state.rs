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
pub struct GameStateSave {
    pub session: SessionSave,
    #[serde(with = "crate::save::tagged")]
    pub mode: RunMode,
    pub campaign_route: RouteSave,
    pub seed: u32,
    pub floor: u32,
    pub final_battle: bool,
    #[serde(with = "crate::save::tagged")]
    pub phase: RunPhase,
    pub progress: ProgressSave,
    pub mode_state: ModeSave,
    pub map: ActMapSave,
    pub traversal: TraversalSave,
    #[serde(deserialize_with = "crate::save::required")]
    pub endless_scaling: Option<ScalingSave>,
    pub resources: ResourcesSave,
    pub inventory: InventorySave,
    pub next_recruit_id: PieceId,
    #[serde(deserialize_with = "crate::save::required")]
    pub card_state: Option<CardRunSave>,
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
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum RouteSave {
    Automatic { encounter_count: u32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProgressSave {
    pub highest_floor: u8,
    pub unlocked_squads: Vec<String>,
    pub final_unlocked: bool,
    pub final_defeated: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum ModeSave {
    Avenger(CustomState),
    Hero(CustomState),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum CustomState {
    Absent,
    Present(Value),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourcesSave {
    pub relics: Vec<RelicKey>,
    #[serde(with = "crate::save::map")]
    pub carried_health: Map<PieceId, (i32, i32)>,
    #[serde(with = "crate::save::map")]
    pub carried_attack: Map<PieceId, i32>,
    #[serde(deserialize_with = "crate::save::required")]
    pub ppongtta_piece: Option<PieceId>,
    pub gold: u32,
    #[serde(deserialize_with = "crate::save::required")]
    pub ammo: Option<u32>,
    pub reinforcement_used: bool,
    pub hunger_protection_used: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardRunSave {
    pub deck: Vec<CardSave>,
    pub next_card_id: CardId,
    pub cards_burned: u32,
    pub combat: CardCombatSave,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunHistorySave {
    pub log: Vec<String>,
    pub upgrades: Vec<UpgradeRecord>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpgradeRecord {
    pub source: UpgradeSource,
    pub id: PieceId,
    pub target: PieceKey,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "type")]
pub enum UpgradeSource {
    Rest,
    Reward,
}

impl From<Option<Value>> for CustomState {
    fn from(state: Option<Value>) -> Self {
        state.map_or(Self::Absent, Self::Present)
    }
}

impl From<CustomState> for Option<Value> {
    fn from(state: CustomState) -> Self {
        match state {
            CustomState::Absent => None,
            CustomState::Present(value) => Some(value),
        }
    }
}

use super::{
    debugger::DebugState, nodes::NodeStates, roster, ActMap, Battle, CampaignRoute, Card,
    CardCombat, CardRunState, EnemyPolicy, Game, Inventory, Phase, Progress, Rng, StandardTier,
};
use crate::content::endless::Scaling;
use crate::PieceType;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpgradeHistoryView {
    pub id: PieceId,
    pub target: PieceType,
}

impl GameSave {
    pub fn from_json(json: &str) -> Result<Self, SaveError> {
        decode_json(json)
    }
}

impl Game {
    /// Capture a registered expedition at a command or debugger operation boundary.
    pub fn export_state(&self) -> GameSave {
        GameSave {
            header: SaveHeader::new(self.mode_id()),
            current: self.export_current(),
            checkpoint: self
                .debug
                .checkpoint()
                .map(|entry| Box::new(entry.export_current())),
        }
    }

    pub fn restore_state(save: GameSave) -> Result<Self, SaveError> {
        let ctx = save.header.context(
            "save",
            matches!(save.current.session, SessionSave::Simulator),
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

    pub fn upgrade_history(&self) -> Vec<UpgradeHistoryView> {
        self.project_upgrades(false)
    }

    pub fn reward_upgrade_history(&self) -> Vec<UpgradeHistoryView> {
        self.project_upgrades(true)
    }

    pub(in crate::game) fn record_upgrade(
        &mut self,
        source: UpgradeSource,
        id: PieceId,
        target: PieceType,
    ) {
        self.upgrade_records.push(UpgradeRecord {
            source,
            id,
            target: piece_key(target),
        });
    }

    fn project_upgrades(&self, include_rewards: bool) -> Vec<UpgradeHistoryView> {
        if self.simulator || self.expedition_debugger {
            return Vec::new();
        }
        self.upgrade_records
            .iter()
            .filter(|entry| include_rewards || entry.source == UpgradeSource::Rest)
            .map(|entry| UpgradeHistoryView {
                id: entry.id,
                target: self
                    .definition
                    .piece_catalog()
                    .definition_for_key(&entry.target.0)
                    .expect("recorded upgrade target is registered")
                    .kind,
            })
            .collect()
    }

    fn export_current(&self) -> GameStateSave {
        let session = if self.expedition_debugger {
            SessionSave::Debugger(Box::new(self.debug.export_state(self)))
        } else if self.simulator {
            SessionSave::Simulator
        } else {
            SessionSave::Run
        };
        let CampaignRoute::Automatic { encounter_count } = self.campaign_route;
        let campaign_route = RouteSave::Automatic {
            encounter_count: encounter_count as u32,
        };
        let mode_state = crate::modes::export_mode_state(self.mode_id(), self.mode_state.clone());
        GameStateSave {
            session,
            mode: self.mode,
            campaign_route,
            seed: self.seed,
            floor: self.floor,
            final_battle: self.final_battle,
            phase: self.phase,
            progress: ProgressSave {
                highest_floor: self.progress.highest_floor,
                unlocked_squads: self.progress.unlocked_squads.clone(),
                final_unlocked: self.progress.final_unlocked,
                final_defeated: self.progress.final_defeated,
            },
            mode_state,
            map: self
                .map
                .export_state(|index| self.encounter_definition(index)),
            traversal: self.export_traversal(),
            endless_scaling: self.endless_scaling.as_ref().map(Scaling::export_state),
            resources: ResourcesSave {
                relics: self
                    .relics
                    .iter()
                    .map(|relic| RelicKey(enum_key(relic)))
                    .collect(),
                carried_health: self.carried_health.clone(),
                carried_attack: self.carried_attack.clone(),
                ppongtta_piece: self.ppongtta_piece,
                gold: self.gold,
                ammo: self.ammo,
                reinforcement_used: self.reinforcement_used,
                hunger_protection_used: self.hunger_protection_used,
            },
            inventory: self.inventory.export_state(),
            next_recruit_id: self.next_recruit_id,
            card_state: self.card_state.as_ref().map(CardRunState::export_state),
            nodes: self.nodes.export_state(),
            battle: self.battle.export_state(),
            enemy: self.export_enemy_turn(),
            rng: self.rng.export_state(),
            history: RunHistorySave {
                log: self.log.clone(),
                upgrades: self.upgrade_records.clone(),
            },
        }
    }

    fn restore_current(state: GameStateSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
        let simulator = matches!(state.session, SessionSave::Simulator);
        let expedition_debugger = matches!(state.session, SessionSave::Debugger(_));
        let definition = ctx.mode;
        let RouteSave::Automatic { encounter_count } = state.campaign_route;
        if encounter_count as usize != definition.encounters().len() {
            return Err(ctx
                .field("campaign_route.encounter_count")
                .invalid("encounter count differs from the registered route"));
        }
        let campaign_route = CampaignRoute::Automatic {
            encounter_count: encounter_count as usize,
        };
        if state.floor == 0
            || state.mode == RunMode::Campaign
                && !simulator
                && state.floor > u32::from((definition.route.last_floor)(campaign_route))
            || state.mode == RunMode::Endless
                && (!definition.supports_endless() || simulator || expedition_debugger)
            || state.final_battle
                && (state.mode != RunMode::Campaign || definition.route.finale.is_none())
        {
            return Err(ctx
                .field("floor")
                .invalid("invalid floor or expedition route"));
        }
        let mode_state =
            crate::modes::restore_mode_state(state.mode_state, &ctx.field("mode_state"))?;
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
        let nodes =
            NodeStates::restore_state(state.nodes, expedition_debugger, &ctx.field("nodes"))?;
        let inventory = Inventory::restore_state(state.inventory, &ctx.field("inventory"))?;
        let card_state = state
            .card_state
            .map(|cards| CardRunState::restore_state(cards, &ctx.field("card_state")))
            .transpose()?;
        if card_state.is_some() != definition.cards.is_some() {
            return Err(ctx
                .field("card_state")
                .invalid("card state disagrees with the mode's card rules"));
        }
        if state.endless_scaling.is_some() && state.mode != RunMode::Endless {
            return Err(ctx
                .field("endless_scaling")
                .invalid("scaling requires an endless expedition"));
        }
        let endless_scaling = state
            .endless_scaling
            .map(|s| Scaling::restore_state(s, &ctx.field("endless_scaling")))
            .transpose()?;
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
            (
                "ppongtta_piece",
                resources.ppongtta_piece.into_iter().collect(),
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
        if state.history.log.len() > 60 {
            return Err(ctx
                .field("history.log")
                .invalid("too many recent log entries"));
        }
        for (index, upgrade) in state.history.upgrades.iter().enumerate() {
            ctx.field("history.upgrades")
                .index(index)
                .field("target")
                .piece(&upgrade.target)?;
        }
        let mut game = Self {
            simulator,
            expedition_debugger,
            debug_log,
            debug_events,
            endless_scaling,
            bosses_defeated: traversal.bosses_defeated,
            battle,
            definition,
            nodes,
            debug,
            mode_state,
            next_recruit_id: state.next_recruit_id,
            card_state,
            inventory,
            relics,
            carried_health: resources.carried_health,
            carried_attack: resources.carried_attack,
            ppongtta_piece: resources.ppongtta_piece,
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
            mode: state.mode,
            campaign_route,
            cleared_stages: traversal.cleared_stages,
            last_counted_node: traversal.last_counted_node.map(|id| id as usize),
            progress: Progress {
                highest_floor: state.progress.highest_floor,
                unlocked_squads: state.progress.unlocked_squads,
                final_unlocked: state.progress.final_unlocked,
                final_defeated: state.progress.final_defeated,
            },
            final_battle: state.final_battle,
            gold: resources.gold,
            ammo: resources.ammo,
            reinforcement_used: resources.reinforcement_used,
            hunger_protection_used: resources.hunger_protection_used,
            log: state.history.log,
            upgrade_records: state.history.upgrades,
            round: 1,
            rng: Rng::restore_state(state.rng),
            last_cleared_node: traversal.last_cleared_node.map(|id| id as usize),
            enemy_policy: EnemyPolicy::Standard(StandardTier::Normal),
            enemy_intent_policy: None,
            enemy_intent_source: None,
            enemy_intents: Vec::new(),
            enemy_intent_step: 0,
            enemy_ability_rounds: Map::new(),
        };
        game.restore_enemy_turn(state.enemy, &ctx.field("enemy"))?;
        game.validate_saved_boundary(ctx)?;
        Ok(game)
    }

    fn validate_saved_boundary(&self, ctx: &RestoreContext) -> Result<(), SaveError> {
        let kind = self.node_kind();
        let visit = self.nodes.event.active.as_ref();
        let hero_shop = visit.is_some_and(|visit| {
            matches!(
                visit.hero.as_ref().map(|hero| &hero.service),
                Some(crate::game::HeroService::Shop)
            )
        });
        let has_duel = self.nodes.duel.is_some();
        let is_battle = matches!(
            kind,
            Some(NodeKind::Combat | NodeKind::Elite | NodeKind::Boss)
        ) || kind == Some(NodeKind::Event)
            && (self.nodes.event.ambush_combat || has_duel);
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
        if self.nodes.event.ambush_combat
            && !visit.is_some_and(|visit| {
                visit.kind == crate::game::EventKind::Ambush
                    && visit.battle.as_ref().is_some_and(|battle| {
                        self.current_node
                            .and_then(|id| self.map.nodes[id].encounter)
                            == Some(battle.index)
                    })
            })
        {
            return Err(ctx
                .field("nodes.event.ambush_combat")
                .invalid("ambush encounter differs from the active visit"));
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
                kind == Some(NodeKind::Shop) || kind == Some(NodeKind::Event) && hero_shop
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

impl CardRunState {
    fn export_state(&self) -> CardRunSave {
        CardRunSave {
            deck: self.deck.iter().map(Card::export_state).collect(),
            next_card_id: self.next_card_id,
            cards_burned: self.cards_burned,
            combat: self.combat.export_state(),
        }
    }

    fn restore_state(state: CardRunSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
        let mut deck_ids = Map::new();
        let deck = state
            .deck
            .into_iter()
            .enumerate()
            .map(|(index, card)| {
                let ctx = ctx.field("deck").index(index);
                let card = Card::restore_state(card, &ctx)?;
                if deck_ids.insert(card.id, card.kind).is_some() {
                    return Err(ctx.field("id").duplicate(card.id));
                }
                Ok(card)
            })
            .collect::<Result<_, _>>()?;
        let combat = CardCombat::restore_state(state.combat, &ctx.field("combat"))?;
        let mut max_id = deck_ids.keys().next_back().copied().unwrap_or(0);
        let mut all_ids: Set<_> = deck_ids.keys().copied().collect();
        for card in combat
            .draw
            .iter()
            .chain(&combat.hand)
            .chain(&combat.discard)
            .chain(&combat.exhausted)
        {
            if deck_ids
                .get(&card.id)
                .is_some_and(|&kind| kind != card.kind)
            {
                return Err(ctx
                    .field("combat")
                    .invalid(format!("card {} has two kinds", card.id)));
            }
            max_id = max_id.max(card.id);
            all_ids.insert(card.id);
        }
        for id in combat.cost_overrides.keys() {
            if !all_ids.contains(id) {
                return Err(ctx.field("combat.cost_overrides").reference(id));
            }
        }
        if state.next_card_id <= max_id {
            return Err(ctx
                .field("next_card_id")
                .invalid("card ID cursor is behind an issued card"));
        }
        Ok(Self {
            combat,
            deck,
            next_card_id: state.next_card_id,
            cards_burned: state.cards_burned,
        })
    }
}
