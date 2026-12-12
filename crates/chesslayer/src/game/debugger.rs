//! Developer-only entry points into the ordinary expedition state machine.
use super::*;

use content::encounters::FIRST_ENCOUNTER_PIECE_ID;
use std::sync::Arc;

mod catalog;
#[cfg(test)]
mod tests;

pub use catalog::{
    expedition_debug_mode_catalog, expedition_debug_piece_catalog, expedition_debug_status_catalog,
};

#[derive(Clone, Default)]
pub(super) struct DebugState {
    map: Option<Arc<CustomActMap>>,
    node_override: Option<(usize, Option<NodeSpec>)>,
    checkpoint: Option<Arc<Game>>,
    custom_roster: bool,
    opening_statuses: Vec<DebugStatus>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugPosition {
    pub file: i32,
    pub rank: i32,
}

impl From<DebugPosition> for Position {
    fn from(at: DebugPosition) -> Self {
        Self::new(at.file, at.rank)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugRosterPiece {
    pub id: PieceId,
    pub kind: PieceType,
    pub origin: Option<DebugPosition>,
    pub position: Option<DebugPosition>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugRosterEdit {
    #[serde(default)]
    pub replace_all: bool,
    #[serde(default)]
    pub upsert: Vec<DebugRosterPiece>,
    #[serde(default)]
    pub remove: Vec<PieceId>,
    pub king_id: Option<PieceId>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugStatus {
    pub id: PieceId,
    pub status: StatusId,
    pub stacks: u8,
    #[serde(default)]
    pub ignore_cap: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugResources {
    pub gold: Option<u32>,
    pub mana: Option<u32>,
    #[serde(default)]
    pub inventory: BTreeMap<String, u32>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExpeditionDebugOp {
    EditRoster(DebugRosterEdit),
    SetStatus(DebugStatus),
    SetResources(DebugResources),
    RestartNode,
    EnterNode {
        kind: NodeKind,
        spec: Option<NodeSpec>,
    },
    FinishBattle {
        victory: bool,
    },
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpeditionDebugConfig {
    pub squad: String,
    pub seed: u32,
    pub floor: u8,
    #[serde(default)]
    pub gold: u32,
    #[serde(default)]
    pub deck: Vec<CardKind>,
    #[serde(default)]
    pub relics: Vec<Relic>,
    #[serde(default)]
    pub upgrades: Vec<CardUpgradeChoice>,
    #[serde(default)]
    pub dead: Vec<PieceId>,
    #[serde(default)]
    pub cleared_stages: u64,
    #[serde(default)]
    pub bosses_defeated: u32,
    #[serde(default)]
    pub ammo: Option<u32>,
    #[serde(default)]
    pub cards_burned: u32,
    #[serde(default)]
    pub reinforcement_used: bool,
    #[serde(default)]
    pub hunger_protection_used: bool,
    #[serde(default)]
    pub next_battle_penalty: bool,
    #[serde(default)]
    pub ambushed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_event: Option<EventKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roster: Option<DebugRosterEdit>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inventory: BTreeMap<String, u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode_state: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub statuses: Vec<DebugStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map: Option<CustomActMap>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub carried_health: BTreeMap<PieceId, (i32, i32)>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub carried_attack: BTreeMap<PieceId, i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ppongtta_piece: Option<PieceId>,
}

impl Game {
    pub fn new_expedition_debugger(config: &ExpeditionDebugConfig) -> Result<Self, String> {
        let mode = modes::definition(&config.squad).ok_or("등록되지 않은 부대입니다.")?;
        Self::new_expedition_debugger_with_route(config, mode.current_campaign_route())
    }

    pub fn new_expedition_debugger_with_route(
        config: &ExpeditionDebugConfig,
        campaign_route: CampaignRoute,
    ) -> Result<Self, String> {
        let mode = modes::definition(&config.squad).ok_or("등록되지 않은 부대입니다.")?;
        let last_floor = (mode.route.last_floor)(campaign_route);
        if !(1..=last_floor).contains(&config.floor) {
            return Err(format!("시작 층은 1~{last_floor}여야 합니다."));
        }
        Self::validate_config(mode, &config.deck, &config.relics)?;
        let mut game = Self::from_definition(mode, config.seed, campaign_route)?;
        game.expedition_debugger = true;
        game.floor = config.floor.into();
        if let Some(map) = &config.map {
            game.map = map.build(&game)?;
            game.debug.map = Some(Arc::new(map.clone()));
        } else {
            game.map = game.generate_map(config.seed)?;
            game.assign_map_relics();
        }
        if let Some(edit) = &config.roster {
            game.edit_debug_roster(edit.clone())?;
        }
        if let Some(state) = &config.mode_state {
            game.mode_state = Some(state.clone());
        }
        for (id, quantity) in &config.inventory {
            game.set_item_quantity(id, *quantity)?;
        }
        game.gold = config.gold;
        game.cleared_stages = config.cleared_stages;
        game.bosses_defeated = config.bosses_defeated;
        game.reinforcement_used = config.reinforcement_used;
        game.hunger_protection_used = config.hunger_protection_used;
        game.nodes.event.next_battle_penalty = config.next_battle_penalty;
        game.nodes.event.ambushed = config.ambushed;
        game.nodes.event.last = config.last_event;
        if let Some(ammo) = config.ammo {
            game.ammo = Some(ammo);
        }
        game.configure_deck(&config.deck, config.cards_burned);
        game.relics = config.relics.clone();
        let mut upgraded = HashSet::new();
        for upgrade in &config.upgrades {
            if !upgraded.insert(upgrade.id) {
                return Err("같은 기물의 강화가 중복되었습니다.".into());
            }
            game.developer_set_upgrade(upgrade.id, upgrade.target)?;
        }
        if !config.dead.is_empty() {
            let mut roster = game.battle.outcome();
            for id in &config.dead {
                let piece = roster
                    .iter_mut()
                    .find(|p| p.id == *id)
                    .ok_or("등록되지 않은 사망 기물입니다.")?;
                if piece.id == game.battle.king_id {
                    return Err("로얄 기물은 시작 전에 사망시킬 수 없습니다.".into());
                }
                piece.position = None;
            }
            game.battle.phase = Phase::Finished;
            game.battle
                .replace_roster_at_rest(roster)
                .map_err(engine_error)?;
        }
        let roster_ids: HashSet<_> = game
            .battle
            .player_pieces()
            .iter()
            .map(|piece| piece.id)
            .collect();
        if config
            .carried_health
            .keys()
            .chain(config.carried_attack.keys())
            .chain(config.ppongtta_piece.iter())
            .any(|id| !roster_ids.contains(id))
        {
            return Err("계승 스탯에 등록되지 않은 기물 ID가 있습니다.".into());
        }
        if config
            .carried_health
            .values()
            .any(|(health, max)| *max < 1 || *health < 1 || health > max)
        {
            return Err("계승 체력은 1 이상, 최대 체력 이하여야 합니다.".into());
        }
        game.carried_health = config.carried_health.clone();
        game.carried_attack = config.carried_attack.clone();
        game.ppongtta_piece = config.ppongtta_piece;
        for status in &config.statuses {
            game.set_debug_status(*status)?;
        }
        game.log.clear();
        game.debug_log.clear();
        game.debug_events.clear();
        Ok(game)
    }

    pub fn debug_apply(&mut self, operation: ExpeditionDebugOp) -> Result<(), String> {
        if !self.expedition_debugger {
            return Err("원정 디버거가 아닙니다.".into());
        }
        let mut next = self.clone();
        match operation {
            ExpeditionDebugOp::EditRoster(edit) => next.edit_debug_roster(edit)?,
            ExpeditionDebugOp::SetStatus(status) => next.set_debug_status(status)?,
            ExpeditionDebugOp::SetResources(resources) => next.set_debug_resources(resources)?,
            ExpeditionDebugOp::RestartNode => next.restart_debug_node()?,
            ExpeditionDebugOp::EnterNode { kind, spec } => {
                next.enter_debug_node_with_spec(kind, spec)?
            }
            ExpeditionDebugOp::FinishBattle { victory } => {
                next.debug_finish_battle(if victory { PLAYER } else { ENEMY })?
            }
        }
        *self = next;
        Ok(())
    }

    fn edit_debug_roster(&mut self, edit: DebugRosterEdit) -> Result<(), String> {
        if matches!(
            self.phase,
            RunPhase::Combat | RunPhase::Victory | RunPhase::Defeat
        ) {
            return Err("전투 사이에만 로스터를 편집할 수 있습니다.".into());
        }
        if edit.replace_all && !edit.remove.is_empty() {
            return Err("전체 교체와 개별 제거를 함께 지정할 수 없습니다.".into());
        }
        let mut roster = if edit.replace_all {
            vec![]
        } else {
            self.battle.outcome()
        };
        let mut edited = HashSet::new();
        for id in edit.remove {
            let index = roster
                .iter()
                .position(|piece| piece.id == id)
                .filter(|_| edited.insert(id))
                .ok_or("제거할 기물 ID가 유효하지 않습니다.")?;
            roster.remove(index);
            self.clear_debug_piece_growth(id);
        }
        if edit.replace_all {
            self.carried_health.clear();
            self.carried_attack.clear();
            self.ppongtta_piece = None;
            self.debug.opening_statuses.clear();
        }
        for input in edit.upsert {
            let at = input.position.map(Position::from);
            let old = roster.iter().position(|piece| piece.id == input.id);
            if !edited.insert(input.id)
                || input.id == 0
                || input.id == PieceId::MAX
                || (old.is_none()
                    && ((FIRST_ENCOUNTER_PIECE_ID..FIRST_ENCOUNTER_PIECE_ID + 64)
                        .contains(&input.id)
                        || (1_000_000..roster::FIRST_RECRUIT_ID).contains(&input.id)))
            {
                return Err(format!("사용할 수 없는 아군 기물 ID입니다: {}", input.id));
            }
            if pieces::registry().definition(input.kind).is_none() {
                return Err("전역 레지스트리에 없는 기물입니다.".into());
            }
            let previous = old.map(|index| &roster[index]);
            let origin = input
                .origin
                .map(Position::from)
                .or(at)
                .or_else(|| previous.map(|piece| piece.origin))
                .ok_or("새 사망 기물에는 origin을 지정하세요.")?;
            let piece = if let Some(previous) = previous.filter(|piece| piece.kind == input.kind) {
                PlayerPiece {
                    origin,
                    position: at,
                    moved: false,
                    ..previous.clone()
                }
            } else {
                self.clear_debug_piece_growth(input.id);
                PlayerPiece {
                    id: input.id,
                    kind: input.kind,
                    origin,
                    position: at,
                    moved: false,
                    upgrades: vec![],
                    persistent: BTreeMap::new(),
                }
            };
            if let Some(index) = old {
                roster[index] = piece;
            } else {
                roster.push(piece);
            }
        }

        let king_id = edit
            .king_id
            .or_else(|| {
                roster
                    .iter()
                    .find(|piece| piece.id == self.battle.king_id && piece.position.is_some())
                    .or_else(|| {
                        roster.iter().find(|piece| {
                            piece.position.is_some()
                                && (pieces::registry().is_royal(piece.kind)
                                    || piece.kind == pieces::WAREHOUSE)
                        })
                    })
                    .map(|piece| piece.id)
            })
            .ok_or("생존한 로얄 기물을 지정하세요.")?;
        if !roster
            .iter()
            .any(|piece| piece.id == king_id && piece.position.is_some())
        {
            return Err("지정한 로얄 기물이 살아 있어야 합니다.".into());
        }
        let mut origins = HashSet::new();
        for piece in &mut roster {
            if !self.battle.board.contains_base(piece.origin) || !origins.insert(piece.origin) {
                return Err("기물의 시작 칸이 보드를 벗어나거나 중복되었습니다.".into());
            }
            if piece
                .position
                .is_some_and(|at| !self.battle.board.contains_base(at))
            {
                return Err("기물의 위치가 보드를 벗어났습니다.".into());
            }
            piece
                .persistent
                .insert("royal".into(), i32::from(piece.id == king_id));
        }
        self.battle.phase = Phase::Finished;
        self.battle
            .replace_roster_at_rest(roster)
            .map_err(engine_error)?;
        self.battle.king_id = king_id;
        self.debug.custom_roster = true;
        Ok(())
    }

    fn clear_debug_piece_growth(&mut self, id: PieceId) {
        self.carried_health.remove(&id);
        self.carried_attack.remove(&id);
        self.debug.opening_statuses.retain(|status| status.id != id);
        if self.ppongtta_piece == Some(id) {
            self.ppongtta_piece = None;
        }
    }

    fn set_debug_status(&mut self, setup: DebugStatus) -> Result<(), String> {
        let DebugStatus {
            id,
            status,
            stacks,
            ignore_cap,
        } = setup;
        if self.phase == RunPhase::Combat {
            self.battle
                .debug_set_status(id, status, stacks, ignore_cap)
                .map_err(engine_error)?;
            self.plan_enemy_turn();
            return Ok(());
        }
        if matches!(self.phase, RunPhase::Victory | RunPhase::Defeat) {
            return Err("이미 종료된 원정입니다.".into());
        }
        let mut roster = self.battle.outcome();
        let piece = roster
            .iter_mut()
            .find(|piece| piece.id == id)
            .ok_or("등록되지 않은 아군입니다.")?;
        let carry = status.definition().carry;
        self.debug
            .opening_statuses
            .retain(|queued| (queued.id, queued.status) != (id, status));
        if carry.save_key().is_none() {
            self.debug.opening_statuses.push(setup);
        } else {
            let stacks = status.definition().stacking.normalize(stacks);
            piece.set_saved_status(status, (stacks > 0).then_some(i32::from(stacks)));
            self.battle.phase = Phase::Finished;
            self.battle
                .replace_roster_at_rest(roster)
                .map_err(engine_error)?;
            if ignore_cap {
                self.debug.opening_statuses.push(setup);
            }
        }
        Ok(())
    }

    pub(super) fn apply_debug_opening_statuses(&mut self) -> Result<(), String> {
        for setup in std::mem::take(&mut self.debug.opening_statuses) {
            if self.battle.piece_position(setup.id).is_some() {
                self.battle
                    .debug_set_status(setup.id, setup.status, setup.stacks, setup.ignore_cap)
                    .map_err(engine_error)?;
            } else if self.nodes.duel.is_some() {
                // Nonparticipants still have their original opening pending.
                self.debug.opening_statuses.push(setup);
            }
        }
        Ok(())
    }

    fn set_debug_resources(&mut self, resources: DebugResources) -> Result<(), String> {
        if let Some(gold) = resources.gold {
            self.gold = gold;
        }
        if let Some(mana) = resources.mana {
            if self.phase != RunPhase::Combat {
                return Err("전투 중에만 마나를 설정할 수 있습니다.".into());
            }
            self.battle.set_mana(mana).map_err(engine_error)?;
            self.plan_enemy_turn();
        }
        for (id, quantity) in resources.inventory {
            self.set_item_quantity(&id, quantity)?;
        }
        Ok(())
    }

    pub(super) fn node_spec(&self, id: usize) -> Option<&NodeSpec> {
        if let Some((_, spec)) = self
            .debug
            .node_override
            .as_ref()
            .filter(|(node, _)| *node == id)
        {
            return spec.as_ref();
        }
        self.debug.map.as_ref()?.nodes.get(id)?.spec.as_ref()
    }

    pub(super) fn custom_boss_policy(&self) -> Option<CustomBossPolicy> {
        self.debug.map.as_ref().map(|map| map.boss_policy)
    }

    pub(super) fn capture_node_checkpoint(&mut self) {
        if self.expedition_debugger {
            let mut entry = self.clone();
            entry.debug.checkpoint = None;
            self.debug.checkpoint = Some(Arc::new(entry));
        }
    }

    fn restart_debug_node(&mut self) -> Result<(), String> {
        let entry = self
            .debug
            .checkpoint
            .clone()
            .ok_or("재시작할 노드 진입 기록이 없습니다.")?;
        let mut restored = (*entry).clone();
        restored.debug.checkpoint = Some(entry);
        // The checkpoint can precede a history-format boundary. The adapter's
        // current replay policy still governs commands after a restart.
        if restored.legacy_content && !self.legacy_content {
            restored.remove_retired_cards();
        }
        restored.legacy_hero_events = self.legacy_hero_events;
        restored.legacy_hero_economy = self.legacy_hero_economy;
        restored.legacy_content = self.legacy_content;
        restored.legacy_expansion_content = self.legacy_expansion_content;
        restored.battle.legacy_card_balance = self.battle.legacy_card_balance;
        restored.battle.legacy_cell_effects = self.battle.legacy_cell_effects;
        restored.battle.legacy_gun_barrage = self.battle.legacy_gun_barrage;
        restored.battle.set_legacy_subspace_replay(self.battle.legacy_subspace);
        restored.set_legacy_divinity_replay(self.battle.legacy_divinity.is_some())?;
        restored.set_legacy_summon_replay(self.battle.legacy_summons.is_some())?;
        restored.set_legacy_arbiter_replay(self.battle.legacy_enemy_only_arbiter)?;
        if restored.legacy_enemy_intent && !self.legacy_enemy_intent {
            restored.finish_legacy_enemy_intent_replay();
        }
        restored.replay_search_intents = self.replay_search_intents;
        *self = restored;
        Ok(())
    }

    fn enter_debug_node_with_spec(
        &mut self,
        kind: NodeKind,
        spec: Option<NodeSpec>,
    ) -> Result<(), String> {
        let id = *self
            .available_nodes()
            .first()
            .ok_or("지도에서 진입 가능한 노드가 없습니다.")?;
        let mut rng = Rng::new(self.seed ^ (id as u32).wrapping_mul(0x9e37_79b9));
        let (encounter, relic) = nodes::node_content(self, kind, spec.as_ref(), &mut rng)?;
        self.debug.node_override = Some((id, spec));
        let node = &mut self.map.nodes[id];
        node.kind = kind;
        node.encounter = encounter;
        node.relic = relic;
        if kind == NodeKind::Event {
            self.battle.phase = Phase::Finished;
        }
        self.log(format!("디버거 강제 노드: {kind:?}"));
        self.dispatch(Command::SelectNode { id })
    }

    pub(super) fn uses_debug_roster(&self) -> bool {
        self.debug.custom_roster
    }

    /// Explicit debugger jump: preserve run resources, but replace traversal position.
    pub fn debug_jump(&mut self, floor: u8, row: usize) -> Result<(), String> {
        let last_floor = self.campaign_last_floor();
        if !(1..=last_floor).contains(&floor) {
            return Err(format!("층은 1~{last_floor}여야 합니다."));
        }
        if self.phase == RunPhase::Combat {
            return Err("전투 중에는 강제 이동할 수 없습니다.".into());
        }
        let custom = self.debug.map.is_some();
        let (floor, map) = if custom {
            if u32::from(floor) != self.floor {
                return Err("커스텀 지도는 현재 층에서만 이동할 수 있습니다.".into());
            }
            (floor, self.map.clone())
        } else {
            (
                floor,
                self.definition.campaign_map(
                    self.campaign_route,
                    self.seed ^ u32::from(floor).wrapping_mul(0x9e37_79b9),
                    floor,
                )?,
            )
        };
        if row >= map.rows {
            return Err("해당 진행 단계가 없습니다.".into());
        }
        let previous = if row > 0 {
            Some(
                map.nodes
                    .iter()
                    .find(|node| {
                        node.row == row - 1
                            && (!custom || node.next.iter().any(|&id| map.nodes[id].row == row))
                    })
                    .map(|node| node.id)
                    .ok_or("이전 단계가 없습니다.")?,
            )
        } else {
            None
        };
        self.floor = floor.into();
        self.final_battle = false;
        self.map = map;
        if !custom {
            self.assign_map_relics();
            self.debug.node_override = None;
        }
        self.current_node = previous;
        self.path = previous.into_iter().collect();
        self.completed = self.path.clone();
        self.last_cleared_node = None;
        self.last_counted_node = None;
        self.nodes.reward.clear();
        self.nodes.hero_rest.clear();
        self.clear_event();
        self.debug.checkpoint = None;
        self.phase = RunPhase::Map;
        self.log(format!("디버거 강제 이동: {floor}층 {row}단계"));
        Ok(())
    }

    /// Replace an available node's definition, then enter through SelectNode.
    pub fn debug_enter_node(
        &mut self,
        kind: NodeKind,
        encounter_index: Option<usize>,
    ) -> Result<(), String> {
        if self.phase != RunPhase::Map {
            return Err("지도 화면에서만 노드를 생성할 수 있습니다.".into());
        }
        let id = *self
            .available_nodes()
            .first()
            .ok_or("진입 가능한 다음 노드가 없습니다.")?;
        let encounter_index = if matches!(kind, NodeKind::Combat | NodeKind::Elite | NodeKind::Boss)
        {
            let index = encounter_index.ok_or("전투 상대를 선택하세요.")?;
            let definition = self
                .encounter_definition(index)
                .ok_or("등록되지 않은 전투 상대입니다.")?;
            let expected = match kind {
                NodeKind::Combat => content::encounters::EncounterTier::Normal,
                NodeKind::Elite => content::encounters::EncounterTier::Elite,
                _ => content::encounters::EncounterTier::Boss,
            };
            if definition.tier != expected {
                return Err("노드 종류와 전투 상대 등급이 다릅니다.".into());
            }
            Some(index)
        } else {
            None
        };
        let previous = self.clone();
        if self.debug.map.is_some() {
            let spec = encounter_index.map(|index| {
                NodeSpec::Battle(BattleSpec {
                    encounter: Some(index),
                    ..BattleSpec::default()
                })
            });
            let result = self.enter_debug_node_with_spec(kind, spec);
            if result.is_err() {
                *self = previous;
            }
            return result;
        }
        self.debug.node_override = None;
        if self
            .definition
            .route
            .finale
            .as_ref()
            .is_some_and(|finale| encounter_index == Some(finale.encounter))
        {
            self.floor = self.campaign_last_floor().into();
            self.final_battle = true;
        }
        let relic = self.relic_pool().first().copied();
        let node = &mut self.map.nodes[id];
        node.kind = kind;
        node.encounter = encounter_index;
        node.relic = if kind == NodeKind::Treasure {
            relic
        } else {
            None
        };
        if kind == NodeKind::Event {
            // A forced first node has no preceding battle to close the setup board.
            self.battle.phase = Phase::Finished;
        }
        self.assign_map_relics();
        self.log(format!("디버거 강제 노드: {:?}", kind));
        match self.dispatch(Command::SelectNode { id }) {
            Ok(()) => Ok(()),
            Err(error) => {
                *self = previous;
                Err(error)
            }
        }
    }

    /// The override sets only the result; check_finish remains the sole cleanup/reward path.
    pub fn debug_finish_battle(&mut self, winner: PlayerId) -> Result<(), String> {
        if self.phase != RunPhase::Combat {
            return Err("진행 중인 전투가 없습니다.".into());
        }
        let previous = self.clone();
        self.battle.result = GameResult::Win {
            winner,
            reason: ResultReason::RoyalCaptured,
        };
        self.battle.phase = Phase::Finished;
        self.log(if winner == PLAYER {
            "디버거: 강제 승리"
        } else {
            "디버거: 강제 패배"
        });
        match self.check_finish() {
            Ok(()) => Ok(()),
            Err(error) => {
                *self = previous;
                Err(error)
            }
        }
    }

    pub fn debug_end_run(&mut self) -> Result<(), String> {
        if self.phase == RunPhase::Combat {
            return Err("전투 중에는 강제 승패로 종료하세요.".into());
        }
        self.exit_node(nodes::NodeExit::Departed);
        self.phase = RunPhase::Defeat;
        self.log("디버거: 원정 종료");
        Ok(())
    }

    pub fn debug_inspect(&self) -> serde_json::Value {
        let card_state = self.card_state();
        let cards = card_state.map(|state| &state.combat);
        let (shop_offers, shop_bought) = self.legacy_card_shop();
        let ice_cream = serde_json::json!({
            "carried_health": self.carried_health,
            "carried_attack": self.carried_attack,
            "ppongtta_piece": self.ppongtta_piece,
        });
        let mut view = serde_json::json!({
            "phase": self.phase, "floor": self.floor, "current_node": self.current_node,
            "path": self.path, "completed": self.completed,
            "last_cleared_node": self.last_cleared_node, "last_counted_node": self.last_counted_node,
            "reward_node": self.nodes.reward.node, "gold": self.gold,
            "seed": self.seed, "mode": self.mode, "final_battle": self.final_battle,
            "progress": self.progress,
            "cleared_stages": self.cleared_stages, "bosses_defeated": self.bosses_defeated,
            "cards_burned": card_state.map(|state| state.cards_burned), "ammo": self.ammo,
            "ice_cream": ice_cream,
            "reinforcement_used": self.reinforcement_used,
            "hunger_protection_used": self.hunger_protection_used,
            "event": {"active": self.event_view(), "last": self.nodes.event.last,
                "ambushed": self.nodes.event.ambushed,
                "ambush_combat": self.nodes.event.ambush_combat,
                "next_battle_penalty": self.nodes.event.next_battle_penalty},
            "reward_choice": self.nodes.reward.legacy_choice(),
            "upgrade_claimed": self.reward_upgrades_claimed() > 0,
            "shop_offers": card_state.map(|_| shop_offers), "shop_bought": card_state.map(|_| shop_bought),
            "next_card_id": card_state.map(|state| state.next_card_id), "enemy_intent_step": self.enemy_intent_step,
            "endless_scaling": self.endless_scaling,
            "rewards": self.snapshot().rewards,
            "roster": self.battle.outcome().iter().map(|p| serde_json::json!({
                "id": p.id, "kind": p.kind, "alive": p.position.is_some(),
                "origin": cell(p.origin), "position": p.position.map(cell),
                "upgrades": p.upgrades, "persistent": p.persistent
            })).collect::<Vec<_>>(),
            "cards": cards.map(|cards| serde_json::json!({
                "mana": self.battle.mana().unwrap_or_default(), "draw_locked": cards.draw_locked,
                "cost_overrides": cards.cost_overrides, "hand": cards.hand, "draw": cards.draw,
                "discard": cards.discard, "exhausted": cards.exhausted,
            })),
            "deck": self.deck(), "relics": self.relics,
            "round": self.round, "actions_left": self.battle.actions_left,
            "battle_result": format!("{:?}", self.battle.result),
            "battle": self.battle.debug_state(),
            "log": self.log,
            "trace_log": self.debug_log,
            "trace_events": self.debug_events,
        });
        view["mode_state"] = serde_json::json!(self.mode_state());
        view["inventory"] = serde_json::json!(self.inventory_view());
        view["king_id"] = serde_json::json!(self.battle.king_id);
        view["opening_statuses"] = serde_json::json!(self.debug.opening_statuses);
        view
    }
}
