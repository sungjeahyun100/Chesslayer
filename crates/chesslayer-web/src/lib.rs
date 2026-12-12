use chesslayer::game::{CampaignRoute, Command, ExpeditionDebugConfig, ExpeditionDebugOp, Game, Progress, RunMode, SimulatorConfig};
use chesslayer::map::NodeKind;
use chesslayer::modes;
use chesslayer::{ActiveAbilityId, Encounter, PlayerMovement, Position};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedRun {
    version: u32,
    character: String,
    #[serde(default)]
    game_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mode_revision: Option<u32>,
    seed: u32,
    floor: u8,
    #[serde(default)]
    mode: RunMode,
    /// Absent in saves that must keep the original four-floor campaign.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    campaign_route: Option<CampaignRoute>,
    progress: Progress,
    commands: Vec<Command>,
    /// Commands recorded before the dictator gained separate movement and
    /// weapon actions. Keep this boundary when appending new commands so a
    /// migrated run can always reproduce its original history.
    #[serde(default)]
    legacy_boss_commands: usize,
    /// Commands saved before the card and event content update.
    #[serde(default)]
    legacy_content_commands: usize,
    /// Prefix of commands or debugger operations recorded before the ice cream expansion.
    #[serde(default)]
    legacy_expansion_steps: usize,
    /// Prefix played before the per-turn card limits and royal protection.
    #[serde(default)]
    legacy_card_balance_steps: usize,
    /// Prefix recorded while Divinity granted permanent roster upgrades.
    #[serde(default)]
    legacy_divinity_steps: usize,
    /// Prefix recorded while summoned card pawns had permanent roster slots.
    #[serde(default)]
    legacy_summon_steps: usize,
    /// Prefix recorded before relocations shared the corrected cell-effect rules.
    #[serde(default)]
    legacy_cell_effect_steps: usize,
    /// Prefix recorded while Gun Barrage removed pieces across four ranks.
    #[serde(default)]
    legacy_gun_barrage_steps: usize,
    /// Prefix recorded before encounter-wide enemy intents constrained enemy turns.
    #[serde(default)]
    legacy_enemy_intent_steps: usize,
    #[serde(default)]
    enemy_intent_history: EnemyIntentHistory,
    /// Earlier histories apply 2F Arbiter only to enemies during this prefix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    legacy_arbiter_steps: Option<usize>,
    /// Prefix where Space Expansion expired after two alternating turns.
    #[serde(default)]
    legacy_subspace_steps: Option<usize>,
    /// Hero revision 1 used the same battle gold on every floor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    legacy_hero_economy_steps: Option<usize>,
    /// Hero revisions 1 and 2 skipped event nodes without consuming a draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    legacy_hero_event_steps: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    simulator: Option<SimulatorConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expedition_debugger: Option<ExpeditionDebugConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    debug_ops: Vec<DebugOp>,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum EnemyIntentHistory {
    #[default]
    Search,
    Patterns,
    /// Original v30 forecasts apply to setup and this many recorded operations.
    SearchPrefix(usize),
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum DebugOp {
    Command { command: Command },
    Jump { floor: u8, row: usize },
    EnterNode { kind: NodeKind, encounter: Option<usize> },
    FinishBattle { winner: u16 },
    EndRun,
    Custom { operation: ExpeditionDebugOp },
}
impl DebugOp {
    fn apply(self, game: &mut Game) -> Result<(), String> {
        match self {
            Self::Command { command } => game.dispatch(command),
            Self::Jump { floor, row } => game.debug_jump(floor, row),
            Self::EnterNode { kind, encounter } => game.debug_enter_node(kind, encounter),
            Self::FinishBattle { winner } if winner <= 1 => game.debug_finish_battle(winner),
            Self::FinishBattle { .. } => Err("승패 값이 올바르지 않습니다.".into()),
            Self::EndRun => game.debug_end_run(),
            Self::Custom { operation } => game.debug_apply(operation),
        }
    }
}

const SAVE_VERSION: u32 = 32;
const EXPLICIT_GAME_MODE_VERSION: u64 = 32;
const RETIRED_BETA_SAVE: &str = "floor_one_beta_retired";

/// The only browser state owner. JavaScript sends intentions and renders snapshots.
#[wasm_bindgen]
pub struct WebGame {
    game: Game,
    save: SavedRun,
    developer_mode: bool,
}
#[wasm_bindgen]
impl WebGame {
    #[wasm_bindgen(constructor)]
    pub fn new(character: &str, seed: u32) -> Result<WebGame, JsValue> {
        Self::start_run(
            character,
            seed,
            1,
            &serde_json::to_string(&Progress::default()).unwrap(),
        )
    }
    pub fn start_run(
        character: &str,
        seed: u32,
        floor: u8,
        progress: &str,
    ) -> Result<WebGame, JsValue> {
        Self::start_run_with_mode(character, seed, floor, progress, "campaign")
    }
    pub fn start_run_with_mode(
        character: &str,
        seed: u32,
        floor: u8,
        progress: &str,
        mode: &str,
    ) -> Result<WebGame, JsValue> {
        Self::start_game_mode(character, seed, floor, progress, mode)
    }
    pub fn start_game_mode(
        game_mode: &str,
        seed: u32,
        floor: u8,
        progress: &str,
        format: &str,
    ) -> Result<WebGame, JsValue> {
        let mode = match format {
            "campaign" => RunMode::Campaign,
            "endless" => RunMode::Endless,
            _ => return Err(JsValue::from_str("존재하지 않는 원정 형식입니다.")),
        };
        let progress: Progress = serde_json::from_str(progress)
            .map_err(|_| JsValue::from_str("해금 정보를 읽을 수 없습니다."))?;
        let game = Game::new_run_with_mode(game_mode, seed, floor, progress.clone(), mode)
            .map_err(|e| JsValue::from_str(&e))?;
        let definition = game.mode_definition();
        let game_mode = definition.character.id;
        let mode_revision = definition.save_revision;
        let campaign_route = (mode == RunMode::Campaign).then_some(game.campaign_route());
        Ok(Self {
            game,
            developer_mode: false,
            save: SavedRun {
                version: SAVE_VERSION,
                character: game_mode.into(),
                game_mode: Some(game_mode.into()),
                mode_revision,
                seed,
                floor,
                mode,
                campaign_route,
                progress,
                commands: vec![],
                legacy_boss_commands: 0,
                legacy_content_commands: 0,
                legacy_expansion_steps: 0,
                legacy_card_balance_steps: 0,
                legacy_divinity_steps: 0,
                legacy_summon_steps: 0,
                legacy_cell_effect_steps: 0,
                legacy_gun_barrage_steps: 0,
                legacy_enemy_intent_steps: 0,
                enemy_intent_history: EnemyIntentHistory::Patterns,
                legacy_arbiter_steps: (mode == RunMode::Campaign).then_some(0),
                legacy_subspace_steps: Some(0),
                legacy_hero_economy_steps: None,
                legacy_hero_event_steps: None,
                simulator: None,
                expedition_debugger: None,
                debug_ops: vec![],
            },
        })
    }
    /// Creates a disposable battle using the normal Game battle flow and UI snapshot.
    pub fn start_simulator(config: &str) -> Result<WebGame, JsValue> {
        let config: SimulatorConfig = serde_json::from_str(config)
            .map_err(|e| JsValue::from_str(&format!("시뮬레이터 설정을 읽을 수 없습니다: {e}")))?;
        let game = Game::new_simulator(&config).map_err(|e| JsValue::from_str(&e))?;
        let definition = game.mode_definition();
        let game_mode = definition.character.id;
        let mode_revision = definition.save_revision;
        Ok(Self {
            game,
            developer_mode: false,
            save: SavedRun {
                version: SAVE_VERSION,
                character: config.squad.clone(),
                game_mode: Some(game_mode.into()),
                mode_revision,
                seed: config.seed,
                floor: 1,
                mode: RunMode::Campaign,
                campaign_route: None,
                progress: Progress::default(),
                commands: vec![],
                legacy_boss_commands: 0,
                legacy_content_commands: 0,
                legacy_expansion_steps: 0,
                legacy_card_balance_steps: 0,
                legacy_divinity_steps: 0,
                legacy_summon_steps: 0,
                legacy_cell_effect_steps: 0,
                legacy_gun_barrage_steps: 0,
                legacy_enemy_intent_steps: 0,
                enemy_intent_history: EnemyIntentHistory::Patterns,
                legacy_arbiter_steps: Some(0),
                legacy_subspace_steps: Some(0),
                legacy_hero_economy_steps: None,
                legacy_hero_event_steps: None,
                simulator: Some(config),
                expedition_debugger: None,
                debug_ops: vec![],
            },
        })
    }
    /// A disposable expedition with its own replay envelope and no account progress writes.
    pub fn start_expedition_debugger(config: &str) -> Result<WebGame, JsValue> {
        let config: ExpeditionDebugConfig = serde_json::from_str(config)
            .map_err(|e| JsValue::from_str(&format!("원정 디버거 설정 오류: {e}")))?;
        let game = Game::new_expedition_debugger(&config).map_err(|e| JsValue::from_str(&e))?;
        let definition = game.mode_definition();
        let game_mode = definition.character.id;
        let mode_revision = definition.save_revision;
        let campaign_route = game.campaign_route();
        Ok(Self {
            game,
            developer_mode: true,
            save: SavedRun {
                version: SAVE_VERSION,
                character: config.squad.clone(),
                game_mode: Some(game_mode.into()),
                mode_revision,
                seed: config.seed,
                floor: config.floor,
                mode: RunMode::Campaign,
                campaign_route: Some(campaign_route),
                progress: Progress::default(),
                commands: vec![],
                legacy_boss_commands: 0,
                legacy_content_commands: 0,
                legacy_expansion_steps: 0,
                legacy_card_balance_steps: 0,
                legacy_divinity_steps: 0,
                legacy_summon_steps: 0,
                legacy_cell_effect_steps: 0,
                legacy_gun_barrage_steps: 0,
                legacy_enemy_intent_steps: 0,
                enemy_intent_history: EnemyIntentHistory::Patterns,
                legacy_arbiter_steps: Some(0),
                legacy_subspace_steps: Some(0),
                legacy_hero_economy_steps: None,
                legacy_hero_event_steps: None,
                simulator: None,
                expedition_debugger: Some(config),
                debug_ops: vec![],
            },
        })
    }
    pub fn debug_inspect(&self) -> Result<String, JsValue> {
        if self.save.expedition_debugger.is_none() { return Err(JsValue::from_str("원정 디버거가 아닙니다.")); }
        Ok(self.game.debug_inspect().to_string())
    }
    pub fn debug_enemy_search(&self) -> Result<String, JsValue> {
        if !self.developer_mode {
            return Err(JsValue::from_str("개발자 모드에서만 적 AI를 진단할 수 있습니다."));
        }
        self.game.debug_enemy_search()
            .map(|report| report.to_string())
            .map_err(|error| JsValue::from_str(&error))
    }
    pub fn debug_jump(&mut self, floor: u8, row: usize) -> Result<String, JsValue> {
        self.debug_apply(DebugOp::Jump { floor, row })
    }
    pub fn debug_enter_node(&mut self, kind: &str, encounter: Option<usize>) -> Result<String, JsValue> {
        let kind: NodeKind = serde_json::from_value(serde_json::Value::String(kind.into()))
            .map_err(|_| JsValue::from_str("등록되지 않은 노드 종류입니다."))?;
        self.debug_apply(DebugOp::EnterNode { kind, encounter })
    }
    pub fn debug_finish_battle(&mut self, victory: bool) -> Result<String, JsValue> {
        self.debug_apply(DebugOp::FinishBattle { winner: if victory { 0 } else { 1 } })
    }
    pub fn debug_end_run(&mut self) -> Result<String, JsValue> {
        self.debug_apply(DebugOp::EndRun)
    }
    pub fn debug_dispatch(&mut self, operation: &str) -> Result<String, JsValue> {
        let operation = serde_json::from_str(operation)
            .map_err(|error| JsValue::from_str(&format!("원정 디버거 조작 오류: {error}")))?;
        self.debug_apply(DebugOp::Custom { operation })
    }
    fn debug_apply(&mut self, op: DebugOp) -> Result<String, JsValue> {
        if self.save.expedition_debugger.is_none() { return Err(JsValue::from_str("원정 디버거가 아닙니다.")); }
        op.clone().apply(&mut self.game).map_err(|e| JsValue::from_str(&e))?;
        self.save.debug_ops.push(op);
        Ok(self.snapshot())
    }
    pub fn snapshot(&self) -> String {
        serde_json::to_string(&self.game.snapshot()).expect("snapshot is serializable")
    }
    pub fn recommend_enemy_battle(&self) -> Result<String, JsValue> {
        let choice = self
            .game
            .enemy_battle_recommendation()
            .map_err(|e| JsValue::from_str(&e))?;
        Ok(serde_json::to_string(&choice).expect("recommendation is serializable"))
    }
    /// Query only: no dispatch, turn advance, or saved command is written.
    pub fn inspect_enemy(&self, cell: usize) -> Result<String, JsValue> {
        let view = self
            .game
            .inspect_enemy(cell)
            .map_err(|e| JsValue::from_str(&e))?;
        Ok(serde_json::to_string(&view).expect("inspection is serializable"))
    }
    pub fn dispatch(&mut self, command: &str) -> Result<String, JsValue> {
        let command: Command = serde_json::from_str(command)
            .map_err(|_| JsValue::from_str("잘못된 게임 명령입니다."))?;
        if matches!(&command, Command::EventChoice { instance_id: None, .. }) {
            return Err(JsValue::from_str("현재 이벤트의 식별자를 함께 보내세요."));
        }
        if matches!(&command, Command::DeveloperSetUpgrade { .. }) && !self.developer_mode {
            return Err(JsValue::from_str(
                "개발자 모드에서만 강화 상태를 바꿀 수 있습니다.",
            ));
        }
        let command = self.game.dispatch_for_history(command).map_err(|e| JsValue::from_str(&e))?;
        if self.save.expedition_debugger.is_some() {
            self.save.debug_ops.push(DebugOp::Command { command });
        } else {
            self.save.commands.push(command);
        }
        Ok(self.snapshot())
    }
    pub fn set_developer_mode(&mut self, enabled: bool) {
        self.developer_mode = enabled;
    }
    pub fn save(&self) -> String {
        serde_json::to_string(&self.save).expect("run history is serializable")
    }
    /// Check whether an ordinary browser slot can offer this save before replay.
    pub fn can_resume(saved: &str, format: &str) -> bool {
        Self::resume_problem(saved, format).is_none()
    }
    /// Returns the reason an ordinary browser slot cannot offer this save.
    pub fn resume_problem(saved: &str, format: &str) -> Option<String> {
        let Ok(header) = serde_json::from_str::<serde_json::Value>(saved) else {
            return Some("저장된 원정을 읽을 수 없습니다.".into());
        };
        if let Err(problem) = saved_run_mode(&header) {
            return Some(if problem == RETIRED_BETA_SAVE {
                "이전 베타 원정입니다. 새 원정을 시작해야 합니다.".into()
            } else {
                problem
            });
        }
        (!matches!(format, "campaign" | "endless")
            || header.get("mode").map_or(Some("campaign"), |mode| mode.as_str()) != Some(format)
            || header.get("simulator").is_some_and(|config| !config.is_null())
            || header.get("expedition_debugger").is_some_and(|config| !config.is_null()))
            .then(|| "저장된 원정의 형식이 이 저장 슬롯과 일치하지 않습니다.".into())
    }
    /// Throws `floor_one_beta_retired` for the retired standalone expedition.
    pub fn restore(saved: &str) -> Result<WebGame, JsValue> {
        let (game, save) = restore_saved_run(saved).map_err(|e| JsValue::from_str(&e))?;
        let developer_mode = save.expedition_debugger.is_some();
        Ok(Self {
            game,
            save,
            developer_mode,
        })
    }
}

fn saved_run_mode(header: &serde_json::Value) -> Result<(u64, &str), String> {
    // Detect the retired mode before parsing commands or applying the campaign default.
    if header.get("mode").and_then(|mode| mode.as_str()) == Some("floor_one_beta") {
        return Err(RETIRED_BETA_SAVE.into());
    }
    let version = header.get("version").and_then(|v| v.as_u64())
        .filter(|version| (23..=u64::from(SAVE_VERSION)).contains(version))
        .ok_or("이전 게임 규칙으로 저장된 원정입니다. 새 원정을 시작해야 합니다.")?;
    let character = header.get("character").and_then(|value| value.as_str());
    let config = header.get("expedition_debugger").filter(|value| !value.is_null())
        .or_else(|| header.get("simulator").filter(|value| !value.is_null()));
    let setup_mode = match config {
        Some(config) => config.get("squad").and_then(|value| value.as_str()),
        None => character,
    };
    let game_mode = match header.get("game_mode") {
        Some(value) => value.as_str(),
        None if version < EXPLICIT_GAME_MODE_VERSION => setup_mode,
        None => None,
    }.ok_or("저장된 원정의 게임 모드를 읽을 수 없습니다.")?;
    let definition = modes::definition(game_mode)
        .filter(|_| version >= EXPLICIT_GAME_MODE_VERSION || game_mode == "avenger")
        .ok_or("이 저장 데이터의 부대는 v1.0.0에서 플레이할 수 없습니다. 새 원정을 시작하세요.")?;
    if Some(game_mode) != setup_mode || (version >= EXPLICIT_GAME_MODE_VERSION && Some(game_mode) != character) {
        return Err("저장된 원정의 게임 모드와 시작 설정이 일치하지 않습니다.".into());
    }
    let revision = header.get("mode_revision").and_then(|value| value.as_u64());
    if revision != definition.save_revision.map(u64::from)
        && !(game_mode == "hero" && matches!(revision, Some(1 | 2)))
    {
        return Err(format!(
            "{}의 규칙이 변경되어 새 원정을 시작해야 합니다.",
            definition.character.name
        ));
    }
    Ok((version, game_mode))
}

fn restore_saved_run(saved: &str) -> Result<(Game, SavedRun), String> {
    let header: serde_json::Value =
        serde_json::from_str(saved).map_err(|_| "저장된 원정을 읽을 수 없습니다.")?;
    let (version, game_mode) = saved_run_mode(&header)?;
    let mut save: SavedRun =
        serde_json::from_str(saved).map_err(|_| "저장된 원정을 읽을 수 없습니다.")?;
    if save.campaign_route.is_some() && (save.mode != RunMode::Campaign || save.simulator.is_some()) {
        return Err("정규 원정 경로 설정이 원정 모드와 일치하지 않습니다.".into());
    }
    if version == 23 {
        save.legacy_content_commands = save.commands.len();
    }
    let steps = if save.expedition_debugger.is_some() {
        save.debug_ops.len()
    } else {
        save.commands.len()
    };
    if game_mode == "hero" && matches!(save.mode_revision, Some(1 | 2)) {
        if save.mode_revision == Some(1) {
            save.legacy_hero_economy_steps = Some(steps);
        }
        save.legacy_hero_event_steps = Some(steps);
        save.mode_revision = modes::definition(game_mode).and_then(|mode| mode.save_revision);
    }
    let legacy_hero_event_steps = save.legacy_hero_event_steps.unwrap_or(0);
    let legacy_hero_economy_steps = save.legacy_hero_economy_steps.unwrap_or(0);
    let legacy_subspace_steps = *save.legacy_subspace_steps.get_or_insert(steps);
    if matches!(version, 23 | 24) {
        save.legacy_expansion_steps = steps;
    }
    if save.version < 26 {
        save.legacy_card_balance_steps = steps;
    }
    if save.version < 27 {
        save.legacy_divinity_steps = steps;
    }
    if save.version < 28 {
        save.legacy_cell_effect_steps = steps;
    }
    if save.version < 29 {
        save.legacy_gun_barrage_steps = steps;
    }
    if save.version < 30 {
        save.legacy_enemy_intent_steps = steps;
    }
    if save.version < 31 {
        save.legacy_summon_steps = steps;
    }
    let legacy_arbiter_steps = if save.campaign_route == Some(CampaignRoute::ThreeFloors)
        || save.simulator.is_some()
        || save.expedition_debugger.is_some()
    {
        *save.legacy_arbiter_steps.get_or_insert(steps)
    } else {
        0
    };
    let search_intent_steps = match save.enemy_intent_history {
        _ if save.version < 30 => Some(steps),
        EnemyIntentHistory::Search => Some(steps),
        EnemyIntentHistory::SearchPrefix(count) => Some(count),
        EnemyIntentHistory::Patterns => None,
    };
    if save.legacy_boss_commands > save.commands.len()
        || save.legacy_content_commands > save.commands.len()
        || save.legacy_expansion_steps > steps
        || save.legacy_card_balance_steps > steps
        || save.legacy_divinity_steps > steps
        || save.legacy_summon_steps > steps
        || save.legacy_cell_effect_steps > steps
        || save.legacy_gun_barrage_steps > steps
        || legacy_arbiter_steps > steps
        || legacy_subspace_steps > steps
        || legacy_hero_event_steps > steps
        || (legacy_hero_event_steps > 0 && game_mode != "hero")
        || legacy_hero_economy_steps > steps
        || (legacy_hero_economy_steps > 0 && game_mode != "hero")
        || !(save.legacy_enemy_intent_steps..=steps).contains(&search_intent_steps.unwrap_or(0))
    {
        return Err("저장된 원정의 진행 기록이 올바르지 않습니다.".into());
    }
    save.version = SAVE_VERSION;
    save.character = game_mode.into();
    save.game_mode = Some(game_mode.into());
    save.enemy_intent_history = search_intent_steps
        .map_or(EnemyIntentHistory::Patterns, EnemyIntentHistory::SearchPrefix);
    let route = save.campaign_route.unwrap_or(CampaignRoute::Legacy);
    let mut game = if let Some(config) = &save.expedition_debugger {
        Game::new_expedition_debugger_with_route(config, route)?
    } else if let Some(config) = &save.simulator {
        Game::new_simulator(config)?
    } else {
        Game::new_run_with_route(
            game_mode,
            save.seed,
            save.floor,
            save.progress.clone(),
            save.mode,
            route,
        )?
    };
    game.set_legacy_arbiter_replay(legacy_arbiter_steps > 0)?;
    game.battle.set_legacy_subspace_replay(legacy_subspace_steps > 0);
    if save.legacy_expansion_steps > 0 {
        game.begin_legacy_expansion_replay();
    }
    if save.legacy_enemy_intent_steps > 0 {
        game.begin_legacy_enemy_intent_replay();
    }
    if search_intent_steps.is_some() {
        game.begin_search_intent_replay();
    }
    if save.expedition_debugger.is_some() {
        if !save.commands.is_empty() {
            return Err("디버거 기록이 올바르지 않습니다.".into());
        }
        for (index, op) in save.debug_ops.iter().cloned().enumerate() {
            if index == legacy_subspace_steps {
                game.battle.set_legacy_subspace_replay(false);
            }
            game.set_legacy_hero_event_replay(index < legacy_hero_event_steps);
            game.set_legacy_hero_economy_replay(index < legacy_hero_economy_steps);
            game.legacy_expansion_content = index < save.legacy_expansion_steps;
            game.battle.legacy_card_balance = index < save.legacy_card_balance_steps;
            game.battle.legacy_cell_effects = index < save.legacy_cell_effect_steps;
            game.battle.legacy_gun_barrage = index < save.legacy_gun_barrage_steps;
            game.set_legacy_divinity_replay(index < save.legacy_divinity_steps)?;
            game.set_legacy_summon_replay(index < save.legacy_summon_steps)?;
            if index > 0 && index == save.legacy_enemy_intent_steps {
                game.finish_legacy_enemy_intent_replay();
            }
            if index == legacy_arbiter_steps {
                game.set_legacy_arbiter_replay(false)?;
            }
            if search_intent_steps == Some(index) {
                game.finish_search_intent_replay();
            }
            let result = match op {
                // Historical empty selections could forfeit a slot even with a legal announcement.
                DebugOp::Command { command: command @ (Command::EnemyStep | Command::EnemyStepSelected { from: None, index: None }) } => game.replay_command(command),
                DebugOp::Command {
                    command: command @ (Command::EnemyStepSelected { .. }
                        | Command::EnemyPieceStepSelected { .. }
                        | Command::EnemyAbilitySelected { .. }),
                } if index >= save.legacy_enemy_intent_steps => game.replay_command(command),
                _ => op.apply(&mut game),
            };
            result.map_err(|_| "디버거 기록이 올바르지 않습니다.")?;
        }
    }
    for (index, command) in save.commands.iter().enumerate() {
        if index == legacy_subspace_steps {
            game.battle.set_legacy_subspace_replay(false);
        }
        game.set_legacy_hero_event_replay(index < legacy_hero_event_steps);
        game.set_legacy_hero_economy_replay(index < legacy_hero_economy_steps);
        if index == save.legacy_content_commands {
            game.remove_retired_cards();
        }
        game.legacy_content = index < save.legacy_content_commands;
        game.legacy_expansion_content = index < save.legacy_expansion_steps;
        game.battle.legacy_card_balance = index < save.legacy_card_balance_steps;
        game.battle.legacy_cell_effects = index < save.legacy_cell_effect_steps;
        game.battle.legacy_gun_barrage = index < save.legacy_gun_barrage_steps;
        game.set_legacy_divinity_replay(index < save.legacy_divinity_steps)?;
        game.set_legacy_summon_replay(index < save.legacy_summon_steps)?;
        if index > 0 && index == save.legacy_enemy_intent_steps {
            game.finish_legacy_enemy_intent_replay();
        }
        if index == legacy_arbiter_steps {
            game.set_legacy_arbiter_replay(false)?;
        }
        if search_intent_steps == Some(index) {
            game.finish_search_intent_replay();
        }
        let result = if index < save.legacy_boss_commands {
            game.replay_legacy_command(command.clone())
        } else {
            game.replay_command(command.clone())
        };
        result.map_err(|_| "저장된 원정의 진행 기록이 올바르지 않습니다.")?;
        if index + 1 == save.legacy_boss_commands {
            game.finish_legacy_replay();
        }
    }
    if save.legacy_content_commands == save.commands.len() {
        game.remove_retired_cards();
    }
    game.legacy_content = false;
    game.legacy_expansion_content = false;
    game.set_legacy_hero_event_replay(false);
    game.set_legacy_hero_economy_replay(false);
    game.battle.set_legacy_subspace_replay(false);
    game.battle.legacy_card_balance = false;
    game.battle.legacy_cell_effects = false;
    game.battle.legacy_gun_barrage = false;
    game.set_legacy_divinity_replay(false)?;
    game.set_legacy_summon_replay(false)?;
    game.set_legacy_arbiter_replay(false)?;
    if steps > 0 && steps == save.legacy_enemy_intent_steps {
        game.finish_legacy_enemy_intent_replay();
    }
    if search_intent_steps == Some(steps) {
        game.finish_search_intent_replay();
    }
    Ok((game, save))
}
#[wasm_bindgen]
pub fn expedition_debug_piece_catalog() -> String {
    chesslayer::game::expedition_debug_piece_catalog().to_string()
}

#[wasm_bindgen]
pub fn expedition_debug_status_catalog() -> String {
    chesslayer::game::expedition_debug_status_catalog().to_string()
}

#[wasm_bindgen]
pub fn expedition_debug_mode_catalog(mode: &str) -> Result<String, JsValue> {
    let mode = modes::definition(mode)
        .ok_or_else(|| JsValue::from_str("등록되지 않은 부대입니다."))?;
    Ok(chesslayer::game::expedition_debug_mode_catalog(mode).to_string())
}

#[wasm_bindgen]
pub fn catalog() -> String {
    #[derive(Serialize)]
    struct ModeCatalogEntry {
        #[serde(flatten)]
        character: modes::ModeInfo,
        supports_endless: bool,
        campaign_floors: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        tactics: Option<&'static str>,
    }
    let characters: Vec<_> = modes::MODES
        .iter()
        .map(|mode| ModeCatalogEntry {
            character: mode.character,
            supports_endless: mode.supports_endless(),
            campaign_floors: mode.campaign_floors(),
            tactics: match mode.player_movement() {
                PlayerMovement::MoveRights => Some("카드 행마권 · 연속 이동 · 수동 턴 종료"),
                PlayerMovement::Mana(_) => Some("마나로 이동 · 수동 턴 종료"),
                PlayerMovement::ActionBudget => None,
            },
        })
        .collect();
    serde_json::to_string(&characters).expect("catalog is serializable")
}

#[wasm_bindgen]
pub fn compendium() -> String {
    serde_json::to_string(&chesslayer::content::compendium::catalog())
        .expect("compendium is serializable")
}

#[wasm_bindgen]
pub fn encounter_status_catalog() -> String {
    serde_json::to_string(chesslayer::content::compendium::ENCOUNTER_STATUSES)
        .expect("encounter status catalog is serializable")
}

fn formation_pieces(mode: &modes::ModeDefinition, lineup: &Encounter) -> Vec<serde_json::Value> {
    lineup
        .enemies
        .iter()
        .map(|piece| {
            let definition = mode.piece_catalog().definition(piece.kind).expect("registered enemy piece");
            serde_json::json!({
                "id": piece.id, "kind": piece.kind, "key": definition.key, "name": definition.name,
                "cell": piece.position.rank * 8 + piece.position.file,
            })
        })
        .collect()
}

fn encounter_entries<'a>(
    mode: &modes::ModeDefinition,
    definitions: impl Iterator<Item = &'a chesslayer::content::encounters::EncounterDefinition>,
    preview_occupied: Option<&[Position]>,
) -> Vec<serde_json::Value> {
    use chesslayer::content::encounters::{RoyalSelection, StartRule};
    use chesslayer::StatusId;
    definitions
        .map(|definition| {
            let lineup = definition.encounter();
            let random_royal = definition.royal_selection == RoyalSelection::UniformDeployed;
            let battle_statuses: &[StatusId] = if definition.has_start_rule(StartRule::Arbiter) {
                &[StatusId::Arbiter]
            } else {
                &[]
            };
            let mut entry = serde_json::json!({
                "index": definition.index, "id": definition.id, "name": definition.name,
                "description": definition.description, "floor": definition.floor,
                "final": definition.has_start_rule(StartRule::FinalBoss),
                "tier": format!("{:?}", definition.tier).to_lowercase(),
                "random_royal": random_royal,
                "warehouse_objective": definition.has_start_rule(StartRule::WarehouseObjective),
                "authored_formation": definition.has_start_rule(StartRule::AuthoredFormation),
                "battle_statuses": battle_statuses,
            });
            if let Some(occupied) = preview_occupied {
                let royal_ids = if random_royal {
                    lineup.enemies.iter().map(|piece| piece.id).collect()
                } else {
                    vec![lineup.royal_id]
                };
                let mut formations = Vec::with_capacity(royal_ids.len());
                for royal_id in royal_ids {
                    let mut deployed = lineup.clone();
                    deployed.royal_id = royal_id;
                    mode.deploy_encounter_preview(definition, &mut deployed, occupied);
                    formations.push(serde_json::json!({
                        "pieces": formation_pieces(mode, &deployed),
                        "royal_id": deployed.royal_id,
                        "additional_royal_ids": deployed.additional_royal_ids,
                    }));
                }
                entry["formations"] = serde_json::Value::Array(formations);
            } else {
                entry["pieces"] = serde_json::Value::Array(formation_pieces(mode, &lineup));
                entry["royal_id"] = lineup.royal_id.into();
                entry["additional_royal_ids"] = serde_json::json!(lineup.additional_royal_ids);
            }
            entry
        })
        .collect()
}

#[wasm_bindgen]
pub fn encounter_catalog() -> String {
    modes::MODES.first().map_or_else(|| "[]".into(), |mode| mode_encounter_catalog(mode))
}

#[wasm_bindgen]
pub fn encounter_catalog_for_mode(mode_id: &str) -> Result<String, JsValue> {
    let mode = modes::definition(mode_id).ok_or_else(|| JsValue::from_str("등록되지 않은 부대입니다."))?;
    Ok(mode_encounter_catalog(mode))
}

fn mode_encounter_catalog(mode: &modes::ModeDefinition) -> String {
    let occupied: Vec<_> = mode.starting_roster()
        .iter()
        .filter_map(|piece| piece.position)
        .collect();
    serde_json::Value::Array(encounter_entries(mode, mode.campaign_encounters(), Some(&occupied))).to_string()
}

#[wasm_bindgen]
pub fn simulator_catalog() -> String {
    let squads: Vec<_> = modes::MODES
        .iter()
        .map(|mode| {
            let character = mode.character;
            let roster: Vec<_> = mode.starting_roster()
                .iter()
                .map(|piece| {
                    let definition = mode.piece_catalog().definition(piece.kind)
                        .expect("registered starting piece");
                    serde_json::json!({
                        "id": piece.id, "kind": piece.kind, "key": definition.key,
                        "name": definition.name, "cell": piece.origin.rank * 8 + piece.origin.file,
                    })
                })
                .collect();
            serde_json::json!({
                "id": character.id, "deck": mode.starting_deck(),
                "relics": character.relic.into_iter().collect::<Vec<_>>(), "pieces": roster,
            })
        })
        .collect();
    let entries = modes::MODES.first().map_or_else(Vec::new, |mode| {
        encounter_entries(mode, mode.encounters().iter(), None)
    });
    serde_json::json!({"squads": squads, "encounters": entries}).to_string()
}

/// Sandbox state is never saved with an expedition.
#[wasm_bindgen]
pub struct WebSandbox {
    sandbox: chesslayer::sandbox::Sandbox,
}
#[wasm_bindgen]
impl WebSandbox {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<WebSandbox, JsValue> {
        Ok(Self {
            sandbox: chesslayer::sandbox::Sandbox::new().map_err(|e| JsValue::from_str(&e))?,
        })
    }
    pub fn for_mode(mode_id: &str) -> Result<WebSandbox, JsValue> {
        Ok(Self {
            sandbox: chesslayer::sandbox::Sandbox::for_mode(mode_id)
                .map_err(|e| JsValue::from_str(&e))?,
        })
    }
    pub fn snapshot(&self, selected: Option<usize>) -> String {
        serde_json::to_string(&self.sandbox.snapshot(selected))
            .expect("sandbox snapshot is serializable")
    }
    pub fn place(&mut self, kind: u16, owner: u16, cell: usize) -> Result<(), JsValue> {
        self.sandbox
            .place(kind, owner, cell)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn remove(&mut self, cell: usize) -> Result<(), JsValue> {
        self.sandbox.remove(cell).map_err(|e| JsValue::from_str(&e))
    }
    pub fn change_kind(&mut self, cell: usize, kind: u16) -> Result<(), JsValue> {
        self.sandbox
            .change_kind(cell, kind)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn progress_effects(&mut self) -> Result<(), JsValue> {
        self.sandbox
            .progress_effects()
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn act(&mut self, from: usize, index: usize) -> Result<(), JsValue> {
        self.sandbox
            .act(from, index)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn use_ability(&mut self, from: usize, id: &str, targets: &str) -> Result<(), JsValue> {
        let targets = serde_json::from_str(targets)
            .map_err(|_| JsValue::from_str("능력 대상 선택이 올바르지 않습니다."))?;
        self.sandbox
            .use_ability(from, parse_ability_id(id)?, targets)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn detonate(&mut self, from: usize) -> Result<(), JsValue> {
        self.sandbox
            .detonate(from)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn resolve_choice(&mut self, target: u32) -> Result<(), JsValue> {
        self.sandbox
            .resolve_choice(target)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn clear(&mut self) -> Result<(), JsValue> {
        self.sandbox.clear().map_err(|e| JsValue::from_str(&e))
    }
    pub fn set_relic(&mut self, relic: &str, enabled: bool) -> Result<(), JsValue> {
        let relic = serde_json::from_value(serde_json::Value::String(relic.into()))
            .map_err(|_| JsValue::from_str("등록되지 않은 유물입니다."))?;
        self.sandbox
            .set_relic(relic, enabled)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn add_card(&mut self, kind: &str) -> Result<(), JsValue> {
        self.sandbox.add_card(parse_card_kind(kind)?);
        Ok(())
    }
    pub fn remove_card(&mut self, id: u32) -> Result<(), JsValue> {
        self.sandbox
            .remove_card(id)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn clear_deck(&mut self) {
        self.sandbox.clear_deck();
    }
    pub fn reset_cards(&mut self) {
        self.sandbox.reset_cards();
    }
    pub fn draw_card(&mut self) -> Result<(), JsValue> {
        self.sandbox.draw_card().map_err(|e| JsValue::from_str(&e))
    }
    pub fn redraw_hand(&mut self) {
        self.sandbox.redraw_hand();
    }
    pub fn add_to_hand(&mut self, kind: &str) -> Result<(), JsValue> {
        self.sandbox.add_to_hand(parse_card_kind(kind)?);
        Ok(())
    }
    pub fn set_mana(&mut self, amount: u32) {
        self.sandbox.set_mana(amount);
    }
    pub fn play_card(&mut self, id: u32, selection: &str) -> Result<(), JsValue> {
        let selection = serde_json::from_str(selection)
            .map_err(|_| JsValue::from_str("카드 대상 선택이 올바르지 않습니다."))?;
        self.sandbox
            .play_card(id, selection)
            .map_err(|e| JsValue::from_str(&e))
    }
}

fn parse_card_kind(kind: &str) -> Result<chesslayer::content::cards::CardKind, JsValue> {
    serde_json::from_value(serde_json::Value::String(kind.into()))
        .map_err(|_| JsValue::from_str("등록되지 않은 카드입니다."))
}

fn parse_ability_id(id: &str) -> Result<ActiveAbilityId, JsValue> {
    serde_json::from_value(serde_json::Value::String(id.into()))
        .map_err(|_| JsValue::from_str("등록되지 않은 능력입니다."))
}

#[cfg(test)]
mod save_tests {
    mod hero_events;
    use super::*;

    #[test]
    fn extended_debugger_operations_replay_with_the_node_checkpoint() {
        use chesslayer::content::pieces::PAWN;
        use serde_json::{json, Value};

        let catalog: Value = serde_json::from_str(&expedition_debug_mode_catalog("hero").unwrap()).unwrap();
        assert_eq!(catalog["events"].as_array().unwrap().len(), 8);
        let item = catalog["items"][0]["id"].as_str().unwrap();
        let config = json!({
            "squad": "hero", "seed": 17, "floor": 1, "gold": 90,
            "inventory": { (item): 2 },
            "mode_state": {"debug_example": 1},
            "statuses": [{"id": 4, "status": "pest", "stacks": 8, "ignore_cap": true}],
            "map": {"nodes": [
                {"id": 0, "row": 0, "lane": 0, "kind": "combat", "next": [],
                 "spec": {"type": "battle", "rewards": [{"type": "item", "id": item, "quantity": 4}]}}
            ]}
        });
        let mut live = WebGame::start_expedition_debugger(&config.to_string()).unwrap();
        let debug = |web: &mut WebGame, operation: Value| web.debug_dispatch(&operation.to_string()).unwrap();
        debug(&mut live, json!({"type": "edit_roster", "upsert": [
            {"id": 77, "kind": PAWN, "position": {"file": 7, "rank": 7}}
        ]}));
        debug(&mut live, json!({"type": "set_status", "id": 77, "status": "hunger", "stacks": 2}));
        let opening = debug(&mut live, json!({
            "type": "enter_node",
            "kind": "combat",
            "spec": config["map"]["nodes"][0]["spec"].clone(),
        }));
        assert_eq!(live.game.battle.status(4).pest, 8);
        assert_eq!(live.game.battle.status(77).hunger, 2);
        let royal = live.game.battle.royal_id;
        debug(&mut live, json!({"type": "set_status", "id": royal, "status": "ward", "stacks": 1}));
        assert!(live.game.battle.has_ward(royal));
        debug(&mut live, json!({"type": "set_status", "id": royal, "status": "ward", "stacks": 0}));
        assert!(!live.game.battle.has_ward(royal));
        debug(&mut live, json!({"type": "set_resources", "gold": 19, "mana": 6, "inventory": { (item): 7 }}));
        assert_eq!(live.game.battle.mana(), Some(6));
        assert_eq!(live.game.inventory().quantity(item), 7);
        assert_eq!(live.snapshot(), WebGame::restore(&live.save()).unwrap().snapshot());

        debug(&mut live, json!({"type": "finish_battle", "victory": false}));
        assert_eq!(live.game.phase, chesslayer::game::RunPhase::Defeat);
        assert_eq!(debug(&mut live, json!({"type": "restart_node"})), opening);
        assert_eq!(live.game.inventory().quantity(item), 2);
        assert_eq!(live.game.mode_state().unwrap()["debug_example"], 1);

        debug(&mut live, json!({"type": "finish_battle", "victory": true}));
        let id = live.game.reward_offers()[0].id;
        live.dispatch(&json!({"type": "claim_reward_offer", "id": id}).to_string()).unwrap();
        assert_eq!(live.game.inventory().quantity(item), 6);
        live.dispatch(r#"{"type":"continue_reward"}"#).unwrap();
        assert_eq!(live.game.phase, chesslayer::game::RunPhase::Victory);
        let mut restored = WebGame::restore(&live.save()).unwrap();
        assert_eq!(restored.snapshot(), live.snapshot());
        assert_eq!(debug(&mut restored, json!({"type": "restart_node"})), opening);
    }

    #[test]
    fn debugger_catalogs_report_supported_modes_and_the_full_piece_registry() {
        use chesslayer::content::pieces::{registry, NOVA_PHOENIX};
        use serde_json::Value;
        let pieces: Value = serde_json::from_str(&expedition_debug_piece_catalog()).unwrap();
        let pieces = pieces.as_array().unwrap();
        assert_eq!(pieces.len(), registry().battle_definitions().count());
        assert!(pieces.iter().any(|piece| piece["kind"] == NOVA_PHOENIX && piece["monopiece"] == true));
        let avenger: Value = serde_json::from_str(&expedition_debug_mode_catalog("avenger").unwrap()).unwrap();
        assert!(avenger["events"].as_array().unwrap().iter().any(|event| event["id"] == "ambush"));
        assert!(avenger["nodes"].as_array().unwrap().iter().any(|node| node == "event"));
        assert!(!avenger["cards"].as_array().unwrap().is_empty());
        assert!(!avenger["relics"].as_array().unwrap().is_empty());
        let statuses: Value = serde_json::from_str(&expedition_debug_status_catalog()).unwrap();
        assert!(statuses.as_array().unwrap().iter().any(|status| status["id"] == "ward"
            && status["scope"] == "battle_only"));
    }

    #[test]
    fn automatic_campaign_saves_the_selected_catalog_length_and_restores_commands() {
        let original = modes::definition("avenger").unwrap().encounters().len();
        let mut web = WebGame::start_game_mode("avenger", 29, 2, "{}", "campaign").unwrap();
        let node = web.game.available_nodes()[0];
        let command = serde_json::json!({"type": "select_node", "id": node});
        web.dispatch(&command.to_string()).unwrap();
        let serialized = web.save();
        let value: serde_json::Value = serde_json::from_str(&serialized).unwrap();
        assert_eq!(value["campaign_route"]["automatic"]["encounter_count"], original);
        let restored = WebGame::restore(&serialized).unwrap();
        assert_eq!(restored.game.campaign_route(), CampaignRoute::Automatic { encounter_count: original });
        assert_eq!(restored.snapshot(), web.snapshot());
    }

    #[test]
    fn legacy_phoenix_history_restores_egg_then_replays_hatch_captures() {
        use chesslayer::content::pieces::{
            NOVA_PHOENIX, NOVA_PHOENIX_BODY_LAYER, NOVA_PHOENIX_EGG_LAYER,
        };
        use chesslayer::{CaptureCause, ENEMY, PLAYER};
        use serde_json::json;

        // Recorded on v32 before layers: the royal captured the protected a1 rook
        // and was saved as the Divine Egg with one enemy turn remaining.
        let history = json!({
            "version": 32, "character": "avenger", "game_mode": "avenger",
            "seed": 11, "floor": 1, "progress": {}, "enemy_intent_history": "patterns",
            "legacy_arbiter_steps": 0,
            "simulator": {
                "squad": "avenger", "encounter": 62, "seed": 11,
                "deck": ["pawn_order"], "relics": ["self_defense"], "upgrades": []
            },
            "commands": [
                {"type": "end_turn"}, {"type": "enemy_step_selected", "from": 3, "index": 6},
                {"type": "end_turn"}, {"type": "enemy_step_selected", "from": 24, "index": 8},
                {"type": "end_turn"}, {"type": "enemy_step_selected", "from": 32, "index": 8},
                {"type": "end_turn"}, {"type": "enemy_step_selected", "from": 40, "index": 8},
                {"type": "end_turn"}, {"type": "enemy_step_selected", "from": 48, "index": 9}
            ]
        });
        let (game, save) = restore_saved_run(&history.to_string()).unwrap();
        let mut web = WebGame {
            game,
            save,
            developer_mode: false,
        };
        let royal = web.game.battle.royal_id;
        let (at, egg) = web.game.battle.piece_position(royal).unwrap();
        assert_eq!(
            (royal, at, egg.kind, egg.owner),
            (100, Position::new(0, 7), NOVA_PHOENIX, ENEMY)
        );
        assert_eq!(web.game.battle.active_layer(egg), NOVA_PHOENIX_EGG_LAYER);
        assert_eq!(web.game.battle.hatch_turns_remaining(egg), Some(1));
        assert_eq!(web.game.battle.piece_image_key(egg), Some("divine_egg"));
        let [pawn, rook] = web.game.battle.capture_records() else {
            panic!("the Phoenix should capture the a2 pawn and a1 rook before hatching");
        };
        assert_eq!(pawn.victim_id, 9);
        assert_eq!(
            (rook.victim_id, rook.victim_owner, rook.captor_id),
            (1, PLAYER, Some(royal))
        );

        web.dispatch(r#"{"type":"end_turn"}"#).unwrap();
        web.dispatch(r#"{"type":"enemy_step_selected","from":null,"index":null}"#)
            .unwrap();
        let (restored, _) = restore_saved_run(&web.save()).unwrap();
        let (at, phoenix) = restored.battle.piece_position(royal).unwrap();
        assert_eq!((at, phoenix), (Position::new(0, 7), egg));
        assert_eq!(restored.battle.active_layer(phoenix), NOVA_PHOENIX_BODY_LAYER);
        assert_eq!(restored.battle.stats(royal).health, 2);
        assert_eq!(restored.battle.hatch_turns_remaining(phoenix), None);
        assert_eq!(
            restored.battle.capture_records(),
            web.game.battle.capture_records()
        );
        let [_, _, knight] = restored.battle.capture_records() else {
            panic!("the hatch should add one capture");
        };
        assert_eq!(knight.victim_id, 2);
        assert_eq!(knight.captor_id, Some(royal));
        assert_eq!(knight.captor_owner, Some(ENEMY));
        assert_eq!(knight.cause, CaptureCause::FollowUp);
    }

    #[test]
    fn avenger_elite_rewards_and_card_mana_replay_with_both_reward_commands() {
        use chesslayer::content::pieces::TEMPEST_PAWN;
        use serde_json::{json, Value};

        // Recorded with the v32 Avenger rules before reward and mana ownership moved.
        let mut history = json!({
            "version": 32, "character": "avenger", "game_mode": "avenger",
            "seed": 8, "floor": 1, "campaign_route": "three_floors", "progress": {},
            "commands": [], "enemy_intent_history": "patterns", "legacy_arbiter_steps": 0,
            "expedition_debugger": {
                "squad": "avenger", "seed": 8, "floor": 1, "gold": 0,
                "deck": ["pawn_order"], "relics": [], "upgrades": []
            },
            "debug_ops": [
                {"type": "enter_node", "kind": "elite", "encounter": 4},
                {"type": "command", "command": {"type": "play_card", "id": 1, "target": 9}}
            ]
        });
        let combat = WebGame::restore(&history.to_string()).unwrap();
        let snapshot: Value = serde_json::from_str(&combat.snapshot()).unwrap();
        assert_eq!(snapshot["mana"], 2);
        assert_eq!(snapshot["mode_state"]["cards"]["mana"], snapshot["mana"]);
        assert_eq!(snapshot["resources"]["mana"]["amount"], snapshot["mana"]);

        history["debug_ops"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type": "finish_battle", "winner": 0}));
        let mut current = WebGame::restore(&history.to_string()).unwrap();
        let reward: Value = serde_json::from_str(&current.snapshot()).unwrap();
        assert_eq!(reward["gold"], 30);
        assert_eq!(reward["mana"], 0);
        let kinds: Vec<_> = reward["rewards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|offer| offer["definition"]["kind"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["anaerobics", "alekhine_gun", "royal_revolution"]);

        let id = reward["reward_offers"][0]["id"].as_u64().unwrap();
        let claim = json!({"type": "claim_reward_offer", "id": id});
        let upgrade = json!({"type": "claim_upgrade", "id": 9, "target": TEMPEST_PAWN});
        current.dispatch(&claim.to_string()).unwrap();
        current.dispatch(&upgrade.to_string()).unwrap();

        let ops = history["debug_ops"].as_array_mut().unwrap();
        ops.push(json!({"type": "command", "command": {"type": "claim_reward", "index": 0}}));
        ops.push(json!({"type": "command", "command": upgrade}));
        let legacy = WebGame::restore(&history.to_string()).unwrap();
        let claimed: Value = serde_json::from_str(&legacy.snapshot()).unwrap();
        assert_eq!(claimed["reward_choice"], 0);
        assert_eq!(claimed["upgrade_claimed"], true);
        assert_eq!(claimed["reward_offers"][0]["claimed"], true);
        assert_eq!(legacy.snapshot(), current.snapshot());
        assert_eq!(
            WebGame::restore(&current.save()).unwrap().snapshot(),
            current.snapshot()
        );
    }

    #[test]
    fn legacy_ambush_replays_the_reserved_encounter_and_original_rewards() {
        use serde_json::json;

        let mut history = json!({
            "version": 31, "character": "avenger", "seed": 0, "floor": 2,
            "campaign_route": "three_floors", "progress": {}, "commands": [],
            "enemy_intent_history": "patterns", "legacy_arbiter_steps": 0,
            "expedition_debugger": {
                "squad": "avenger", "seed": 0, "floor": 2, "gold": 11,
                "deck": ["pawn_order", "pawn_order", "pot_of_greed"], "relics": [], "upgrades": []
            },
            "debug_ops": [{ "type": "enter_node", "kind": "event", "encounter": null }]
        });
        let before = WebGame::restore(&history.to_string()).unwrap();
        let event = before.game.snapshot().event.unwrap();
        let opponent = event.battle.unwrap();
        assert!(event.choices.iter().any(|choice| choice.id == "bypass"));

        let ops = history["debug_ops"].as_array_mut().unwrap();
        ops.push(json!({ "type": "command", "command": { "type": "event_choice", "choice": "fight" }}));
        ops.push(json!({ "type": "finish_battle", "winner": 0 }));
        let old = WebGame::restore(&history.to_string()).unwrap();
        let node = &old.game.map.nodes[old.game.current_node.unwrap()];
        assert_eq!(node.encounter, Some(opponent.index));
        assert_eq!(old.game.gold, 56);
        let snapshot: serde_json::Value = serde_json::from_str(&old.snapshot()).unwrap();
        let rewards: Vec<_> = snapshot["rewards"].as_array().unwrap().iter()
            .map(|reward| reward["definition"]["kind"].as_str().unwrap()).collect();
        assert_eq!(rewards, ["wealth_offering", "blood_offering", "elitist"]);
        assert_eq!(WebGame::restore(&old.save()).unwrap().snapshot(), old.snapshot());
    }

    #[test]
    fn event_burn_results_and_pending_selections_survive_restore() {
        use chesslayer::game::{EventKind, EventStage};
        use serde_json::json;

        for (seed, kind) in [(5, EventKind::DoubleBurn), (20, EventKind::RandomBurn)] {
            let config = json!({
                "squad": "avenger", "seed": seed, "floor": 2, "gold": 11,
                "deck": ["pawn_order", "pawn_order", "pot_of_greed"], "relics": [], "upgrades": []
            });
            let mut web = WebGame::start_expedition_debugger(&config.to_string()).unwrap();
            web.debug_enter_node("event", None).unwrap();
            let event = web.game.snapshot().event.unwrap();
            assert_eq!(event.kind, kind);
            let choose = |web: &mut WebGame, choice| {
                web.dispatch(&json!({ "type": "event_choice", "instance_id": event.instance_id, "choice": choice }).to_string())
                    .unwrap();
            };
            if kind == EventKind::DoubleBurn {
                choose(&mut web, "1");
                let partial = web.snapshot();
                web = WebGame::restore(&web.save()).unwrap();
                assert_eq!(web.snapshot(), partial);
                assert_eq!(web.game.snapshot().event.unwrap().burn.unwrap().remaining, 1);
                choose(&mut web, "2");
            }
            let resolved = web.snapshot();
            web = WebGame::restore(&web.save()).unwrap();
            assert_eq!(web.snapshot(), resolved);
            assert_eq!(web.game.snapshot().event.unwrap().stage, EventStage::Resolved);
            choose(&mut web, "continue");
            assert_eq!(web.game.snapshot().event.unwrap().stage, EventStage::Completed);
            assert_eq!(WebGame::restore(&web.save()).unwrap().snapshot(), web.snapshot());
        }
    }

    #[test]
    fn campaign_save_distinguishes_the_new_route_from_existing_commands() {
        use chesslayer::content::encounters::{self, ENCOUNTERS};
        use chesslayer::map::ActMap;
        use serde_json::{json, Value};

        let automatic_route = json!({"automatic": {"encounter_count": 63}});
        let mut current = WebGame::restore(&json!({
            "version": 32, "character": "avenger", "game_mode": "avenger",
            "seed": 19, "floor": 2, "progress": {}, "commands": [],
            "enemy_intent_history": "patterns", "legacy_arbiter_steps": 0,
            "campaign_route": automatic_route
        }).to_string()).unwrap();
        let id = current.game.available_nodes()[0];
        let node = json!({"type": "select_node", "id": id});
        let combat = current.dispatch(&node.to_string()).unwrap();
        let snapshot: Value = serde_json::from_str(&combat).unwrap();
        assert_eq!(snapshot["game_mode"], "avenger");
        assert_eq!(snapshot["mode_state"]["cards"]["hand"], snapshot["hand"]);
        let pieces = snapshot["pieces"].as_array().unwrap();
        assert!(pieces.iter().any(|piece| piece["owner"] == 1));
        for piece in pieces {
            let has_arbiter = piece["statuses"].as_array().is_some_and(|statuses| {
                statuses.iter().any(|status| {
                    status
                        == &json!({
                            "id": "arbiter", "stacks": 1, "label": "아비터"
                        })
                })
            });
            assert!(has_arbiter);
        }
        assert_eq!(snapshot["campaign_last_floor"], 3);
        let pawn = current
            .game
            .snapshot()
            .pieces
            .into_iter()
            .find(|piece| piece.owner == chesslayer::PLAYER && piece.kind == chesslayer::PAWN)
            .unwrap();
        let order = current
            .game
            .card_state()
            .unwrap()
            .combat
            .hand
            .iter()
            .find(|card| card.kind == chesslayer::cards::CardKind::PawnOrder)
            .unwrap();
        let order = json!({"type": "play_card", "id": order.id, "target": pawn.id});
        let mode_command = json!({"type": "mode", "game_mode": "avenger", "command": &order});
        current.dispatch(&mode_command.to_string()).unwrap();
        let move_to = current
            .game
            .snapshot()
            .moves
            .into_iter()
            .find(|movement| movement.from == pawn.cell)
            .unwrap()
            .to;
        let movement = json!({"type": "move", "from": pawn.cell, "to": move_to});
        current.dispatch(&movement.to_string()).unwrap();
        assert_eq!(current.game.battle.turn, chesslayer::ENEMY);
        assert!(current.game.snapshot().hand.is_empty());
        current.dispatch(r#"{"type":"enemy_step"}"#).unwrap();
        let saved = current.save();
        assert_eq!(
            serde_json::from_str::<Value>(&saved).unwrap()["campaign_route"],
            automatic_route
        );
        assert_eq!(
            WebGame::restore(&saved).unwrap().snapshot(),
            current.snapshot()
        );

        let previous_arbiter_save = json!({
            "version": 30, "character": "avenger", "seed": 19, "floor": 2,
            "campaign_route": "three_floors", "enemy_intent_history": "patterns",
            "progress": {}, "commands": [node, order, movement, {"type": "end_turn"}]
        });
        let mut resumed = WebGame::restore(&previous_arbiter_save.to_string()).unwrap();
        assert_eq!(resumed.game.battle.turn, chesslayer::ENEMY);
        assert!(resumed.game.battle.status(pawn.id).arbiter);
        assert_eq!(resumed.save.legacy_arbiter_steps, Some(4));
        resumed.dispatch(r#"{"type":"enemy_step"}"#).unwrap();
        assert_eq!(
            WebGame::restore(&resumed.save()).unwrap().snapshot(),
            resumed.snapshot()
        );

        let legacy_map = ActMap::generate_for_floor(19, 2);
        let old_encounter = ENCOUNTERS[legacy_map.nodes[id].encounter.unwrap()];
        let original = json!({
            "version": 30, "character": "avenger", "seed": 19, "floor": 2,
            "progress": {}, "commands": [node, {"type": "end_turn"}]
        });
        let mut legacy = WebGame::restore(&original.to_string()).unwrap();
        assert_eq!(legacy.game.snapshot().encounter, old_encounter.name);
        assert_eq!(legacy.game.snapshot().campaign_last_floor, Some(4));
        assert!(
            !legacy
                .game
                .battle
                .status(legacy.game.battle.royal_id)
                .arbiter
        );
        legacy.dispatch(r#"{"type":"enemy_step"}"#).unwrap();
        let saved = legacy.save();
        assert!(serde_json::from_str::<Value>(&saved)
            .unwrap()
            .get("campaign_route")
            .is_none());
        assert_eq!(
            WebGame::restore(&saved).unwrap().snapshot(),
            legacy.snapshot()
        );

        // The new definitions use appended slots and retain all old handles.
        assert_eq!(ENCOUNTERS[encounters::HERETIC_BOSS].id, "2F-B03");
        assert_eq!(ENCOUNTERS[encounters::ARTILLERY_BOSS].id, "3F-B01");
        assert_eq!(ENCOUNTERS[encounters::SPECIAL_BOSS].id, "4F-B01");
    }

    #[test]
    fn campaign_debugger_replays_floor_transitions_for_both_routes_after_resave() {
        use chesslayer::{
            content::encounters::{ARTILLERY_BOSS, DICTATOR_BOSS, SPECIAL_BOSS},
            map::MAP_ROWS,
        };
        use serde_json::{json, Value};

        let config = json!({
            "squad": "avenger", "seed": 19, "floor": 3, "gold": 0,
            "deck": [], "relics": [], "upgrades": []
        });
        let mut current = WebGame::start_expedition_debugger(&config.to_string()).unwrap();
        let enter_boss = |web: &mut WebGame, index| {
            web.debug_enter_node("boss", Some(index)).unwrap();
            web.debug_finish_battle(true).unwrap();
            web.dispatch(r#"{"type":"continue_reward"}"#).unwrap();
        };
        current.debug_jump(3, MAP_ROWS).unwrap();
        let boss = current.game.map.nodes[current.game.available_nodes()[0]]
            .encounter
            .unwrap();
        enter_boss(&mut current, boss);
        let restored = WebGame::restore(&current.save()).unwrap();
        assert_eq!(restored.snapshot(), current.snapshot());
        assert!(restored.game.final_battle);
        assert_eq!(restored.game.floor, 3);
        assert_eq!(restored.game.map.nodes[0].encounter, Some(DICTATOR_BOSS));

        let old_history = json!({
            "version": 30, "character": "avenger", "seed": 19, "floor": 3,
            "progress": {}, "commands": [], "expedition_debugger": config,
            "debug_ops": [
                {"type": "enter_node", "kind": "boss", "encounter": ARTILLERY_BOSS},
                {"type": "finish_battle", "winner": 0},
                {"type": "command", "command": {"type": "continue_reward"}}
            ]
        });
        let mut legacy = WebGame::restore(&old_history.to_string()).unwrap();
        assert_eq!(legacy.game.floor, 4);
        assert!(!legacy.game.final_battle);
        assert_eq!(
            legacy.game.map.nodes.last().unwrap().encounter,
            Some(SPECIAL_BOSS)
        );
        enter_boss(&mut legacy, SPECIAL_BOSS);
        let saved = legacy.save();
        let history: Value = serde_json::from_str(&saved).unwrap();
        assert!(history.get("campaign_route").is_none());
        let restored = WebGame::restore(&saved).unwrap();
        assert_eq!(restored.snapshot(), legacy.snapshot());
        assert!(restored.game.final_battle);
        assert_eq!(restored.game.floor, 4);
        assert_eq!(restored.game.map.nodes[0].encounter, Some(DICTATOR_BOSS));
    }

    #[test]
    fn stealth_bishop_visibility_replays_old_and_position_free_moves() {
        use serde_json::{json, Value};

        let history = json!({
            "version": 29, "character": "avenger", "seed": 19, "floor": 1,
            "progress": {},
            "simulator": {
                "squad": "avenger", "seed": 19, "encounter": 1005,
                "relics": [], "upgrades": [], "deck": []
            },
            "commands": [
                {"type": "end_turn"},
                {"type": "enemy_step_selected", "from": 4, "index": 5},
                {"type": "end_turn"},
                {"type": "enemy_step_selected", "from": 25, "index": 4}
            ]
        });
        let mut web = WebGame::restore(&history.to_string()).unwrap();
        let visible: Value = serde_json::from_str(&web.snapshot()).unwrap();
        assert!(visible["pieces"].as_array().unwrap().iter().any(|piece| {
            piece["key"] == "stealth_bishop" && piece["cell"] == 43
        }));
        assert!(visible.get("concealed_enemies").is_none());
        assert_eq!(visible["combat_events"], json!([]));
        let inspection: Value = serde_json::from_str(&web.inspect_enemy(43).unwrap()).unwrap();
        assert_eq!(inspection["piece_id"], 100);

        web.dispatch(r#"{"type":"end_turn"}"#).unwrap();
        let recommendation: Value = serde_json::from_str(&web.recommend_enemy_battle().unwrap()).unwrap();
        assert_eq!(recommendation["type"], "enemy_piece_step_selected");
        assert!(recommendation.get("from").is_none());
        let hidden = web.dispatch(r#"{"type":"enemy_piece_step_selected","piece_id":100,"index":6}"#).unwrap();
        let snapshot: Value = serde_json::from_str(&hidden).unwrap();
        assert_eq!(snapshot["concealed_enemies"][0]["id"], 100);
        assert!(snapshot["concealed_enemies"][0].get("cell").is_none());
        assert_eq!(snapshot["combat_events"], json!([]));
        assert_eq!(WebGame::restore(&web.save()).unwrap().snapshot(), hidden);
    }
    use chesslayer::content::Relic;

    #[test]
    fn campaign_compendium_exports_plain_and_monopiece_formations() {
        use chesslayer::content::encounters::{ENCOUNTERS, DICTATOR_BOSS};
        use serde_json::{json, Value};

        let avenger = modes::definition("avenger").unwrap();
        let entries: Vec<Value> = serde_json::from_str(&encounter_catalog()).unwrap();
        let entries: Vec<_> = entries.into_iter().filter(|entry| entry["index"].as_u64().unwrap() < 63).collect();
        assert_eq!(entries.len(), 8 + 16 + 10 + 1);
        for (floor, prefix, expected_tiers) in [
            (2, "plain-2F-", [5, 10, 1]),
            (3, "mono-3F-", [5, 4, 1]),
        ] {
            let mut tiers = [0; 3];
            for entry in entries.iter().filter(|entry| entry["floor"] == floor) {
                let index = entry["index"].as_u64().unwrap() as usize;
                let definition = &ENCOUNTERS[index];
                assert!(entry["id"].as_str().unwrap().starts_with(prefix));
                assert_eq!(entry["id"], definition.id);
                assert_eq!(entry["description"], definition.description);
                for (offset, tier) in ["normal", "elite", "boss"].iter().enumerate() {
                    tiers[offset] += usize::from(entry["tier"] == *tier);
                }
                assert_eq!(entry["authored_formation"], true);
                assert_eq!(entry["random_royal"], false);
                let statuses = if floor == 2 { json!(["arbiter"]) } else { json!([]) };
                assert_eq!(entry["battle_statuses"], statuses);
                assert_eq!(entry["formations"], json!([{
                    "pieces": formation_pieces(avenger, &definition.encounter()),
                    "royal_id": definition.royal_id,
                    "additional_royal_ids": definition.additional_royal_ids,
                }]));
            }
            assert_eq!(tiers, expected_tiers);
        }
        assert_eq!(
            entries.iter().find(|entry| entry["final"] == true).unwrap()["index"],
            DICTATOR_BOSS
        );
        assert!(entries.iter().all(|entry| entry.get("beta").is_none()
            && !entry["id"].as_str().unwrap().starts_with("beta-")));
        let statuses: Vec<Value> = serde_json::from_str(&encounter_status_catalog()).unwrap();
        assert!(statuses.iter().any(|status| status["kind"] == "arbiter"
            && status["name"] == "아비터" && status["effect"].as_str().unwrap().contains("후속 효과")));
    }

    #[test]
    fn legacy_simulator_handles_keep_the_original_lineups() {
        use chesslayer::content::encounters::{simulator_definition, ENCOUNTERS};
        use serde_json::{json, Value};

        let catalog: Value = serde_json::from_str(&simulator_catalog()).unwrap();
        let entries = catalog["encounters"].as_array().unwrap();
        assert_eq!(entries.len(), ENCOUNTERS.len());
        for (offset, (suffix, campaign_index)) in [
            ("N02", 54), ("B01", 62), ("N01", 53), ("N03", 55), ("N04", 56),
            ("N05", 57), ("E01", 58), ("E02", 59), ("E03", 60), ("E04", 61),
        ].into_iter().enumerate() {
            let index = 1_000 + offset;
            let legacy = simulator_definition(index).unwrap();
            assert_eq!((legacy.index, legacy.floor), (index, 1));
            assert_eq!(legacy.id, format!("beta-1F-{suffix}"));
            assert_eq!(legacy.placements, ENCOUNTERS[campaign_index].placements);
            assert_eq!(legacy.royal_id, ENCOUNTERS[campaign_index].royal_id);
            let config = json!({
                "squad": "avenger", "seed": 19, "encounter": index,
                "relics": [], "upgrades": [], "deck": []
            });
            let game = WebGame::start_simulator(&config.to_string()).unwrap();
            let resumed = WebGame::restore(&game.save()).unwrap();
            assert_eq!(resumed.snapshot(), game.snapshot());
            assert_eq!(resumed.save.simulator.unwrap().encounter, index);
        }
    }

    #[test]
    fn legacy_simulator_replays_killer_queen_marks_and_ignition() {
        use serde_json::{json, Value};
        let mut old_save = json!({
            "version": 29, "character": "avenger", "seed": 19, "floor": 1,
            "progress": {}, "commands": [],
            "simulator": {
                "squad": "avenger", "seed": 19, "encounter": 1000,
                "relics": ["self_defense"], "upgrades": [], "deck": []
            }
        });
        let mut web = WebGame::restore(&old_save.to_string()).unwrap();
        let send = |web: &mut WebGame, history: &mut Value, command: Value| -> Value {
            history["commands"].as_array_mut().unwrap().push(command);
            let (game, save) = restore_saved_run(&history.to_string()).unwrap();
            *web = WebGame { game, save, developer_mode: false };
            serde_json::from_str(&web.snapshot()).unwrap()
        };
        let restored = |web: &WebGame, expected: &Value| {
            let resumed = WebGame::restore(&web.save()).unwrap();
            assert_eq!(serde_json::from_str::<Value>(&resumed.snapshot()).unwrap(), *expected);
        };
        let move_enemy = |web: &mut WebGame, history: &mut Value, from: usize, to: usize| {
            send(web, history, json!({"type":"end_turn"}));
            let inspection: Value = serde_json::from_str(&web.inspect_enemy(from).unwrap()).unwrap();
            let index = inspection["moves"].as_array().unwrap().iter()
                .position(|m| m["to"] == to).unwrap();
            send(web, history, json!({"type":"enemy_step_selected","from":from,"index":index}))
        };

        move_enemy(&mut web, &mut old_save, 3, 43);
        send(&mut web, &mut old_save, json!({"type":"end_turn"}));
        let marked = send(&mut web, &mut old_save, json!({
            "type":"enemy_ability_selected","from":43,"ability":"plant_explosive","targets":[51]
        }));
        let inspection: Value = serde_json::from_str(&web.inspect_enemy(43).unwrap()).unwrap();
        let preview = inspection["effects"].as_array().unwrap().iter()
            .find(|effect| effect["effect_id"] == "ignite_explosives").unwrap();
        assert_eq!(preview["targets"], json!([51]));
        assert_eq!(marked["progress"]["final_defeated"], false);
        restored(&web, &marked);
        send(&mut web, &mut old_save, json!({"type":"end_turn"}));
        let ignited = send(&mut web, &mut old_save, json!({
            "type":"enemy_ability_selected","from":43,"ability":"ignite_explosives","targets":[43]
        }));
        let ignition = &ignited["combat_events"][0];
        assert_eq!(ignition["targets"], json!([{"cell":51,"piece_id":12}]));
        assert_eq!(ignition["area"], preview["area"]);
        assert_eq!(ignition["hits"][0], json!({"cell":43,"piece_id":100,"hp_before":3,"hp_after":0}));
    }

    #[test]
    fn retired_beta_saves_are_rejected_before_campaign_replay() {
        use serde_json::json;

        let mut save = json!({
            "version": 29, "character": "avenger", "seed": 19, "floor": 1,
            "mode": "floor_one_beta", "progress": {"final_defeated": true},
            "commands": [{"type": "select_node", "id": 0}]
        });
        assert_eq!(restore_saved_run(&save.to_string()).err().as_deref(), Some(RETIRED_BETA_SAVE));

        save["version"] = json!(SAVE_VERSION);
        save["game_mode"] = json!("avenger");
        save["floor_one_beta_map"] = json!("generated");
        assert_eq!(restore_saved_run(&save.to_string()).err().as_deref(), Some(RETIRED_BETA_SAVE));

        // A map marker with an omitted mode must also fail the strict save schema.
        save.as_object_mut().unwrap().remove("mode");
        assert!(restore_saved_run(&save.to_string()).is_err());
        save.as_object_mut().unwrap().remove("floor_one_beta_map");
        assert!(restore_saved_run(&save.to_string()).is_ok());
    }

    #[test]
    fn endless_save_still_replays_the_seeded_encounter() {
        use serde_json::json;

        let mut game = WebGame::start_run_with_mode("avenger", 19, 1, "{}", "endless").unwrap();
        let id = game.game.available_nodes()[0];
        let state = game.dispatch(&json!({"type": "select_node", "id": id}).to_string()).unwrap();
        let restored = WebGame::restore(&game.save()).unwrap();
        assert_eq!(restored.save.mode, RunMode::Endless);
        assert_eq!(restored.snapshot(), state);
    }

    #[test]
    fn beta_simulator_replays_subspace_and_time_stop_across_intent_migration() {
        use serde_json::{json, Value};
        for (index, ability, field, duration, after_player_turn) in [
            (1007, "space_expansion", "subspace", 2, 2),
            (1008, "time_stop", "time_stop", 3, 2),
        ] {
            let history = json!({
                "version": 29, "character": "avenger", "seed": 19, "floor": 1,
                "progress": {},
                "simulator": {
                    "squad":"avenger", "seed":19, "encounter":index,
                    "relics":[], "upgrades":[], "deck":[]
                },
                "commands": [
                    {"type":"end_turn"},
                    {"type":"enemy_ability_selected","from":4,"ability":ability,"targets":[]}
                ]
            });
            let mut web = WebGame::restore(&history.to_string()).unwrap();
            let opened = web.snapshot();
            let snapshot = serde_json::from_str::<Value>(&opened).unwrap();
            assert_eq!(snapshot[field]["remaining"], duration);
            assert_eq!(WebGame::restore(&web.save()).unwrap().snapshot(), opened);
            let advanced = web.dispatch(r#"{"type":"end_turn"}"#).unwrap();
            let snapshot = serde_json::from_str::<Value>(&advanced).unwrap();
            assert_eq!(snapshot[field]["remaining"], after_player_turn);
            assert_eq!(WebGame::restore(&web.save()).unwrap().snapshot(), advanced);
        }
    }

    #[test]
    fn subspace_preserves_recorded_collapses_and_migrates_before_entry() {
        use serde_json::json;
        let mut history = json!({
            "version": 32, "character": "avenger", "game_mode": "avenger",
            "seed": 17, "floor": 1, "progress": {}, "enemy_intent_history": "patterns",
            "simulator": {
                "squad":"avenger", "seed":17, "encounter":59,
                "relics":[], "upgrades":[], "deck":[]
            },
            "commands": [
                {"type":"end_turn"},
                {"type":"enemy_ability_selected","from":4,"ability":"space_expansion","targets":[]},
                {"type":"end_turn"}
            ]
        });
        let mut resumed = WebGame::restore(&history.to_string()).unwrap();
        let enter = json!({"type":"enemy_step_selected", "from":4, "index":6});
        let inside = resumed.dispatch(&enter.to_string()).unwrap();
        assert_eq!(resumed.game.inspect_enemy(69).unwrap().piece_id, 100);
        assert_eq!(resumed.game.battle.subspace().unwrap().remaining, 1);
        assert_eq!(WebGame::restore(&resumed.save()).unwrap().snapshot(), inside);

        // The exact same move, if already recorded, returned the actor to d8.
        history["commands"].as_array_mut().unwrap().push(enter);
        let mut old = WebGame::restore(&history.to_string()).unwrap();
        assert!(old.game.battle.subspace().is_none());
        assert_eq!(old.game.inspect_enemy(3).unwrap().piece_id, 100);
        old.dispatch(r#"{"type":"end_turn"}"#).unwrap();
        old.dispatch(&old.recommend_enemy_battle().unwrap()).unwrap();
        assert_eq!(WebGame::restore(&old.save()).unwrap().snapshot(), old.snapshot());
    }

    #[test]
    fn hero_revision_rejects_draft_saves_before_replay_and_restores_new_runs() {
        use serde_json::{json, Value};

        let mut current = WebGame::start_game_mode("hero", 19, 1, "{}", "campaign").unwrap();
        let node = current.game.available_nodes()[0];
        current.dispatch(&json!({"type": "select_node", "id": node}).to_string()).unwrap();
        let opening = current.game.snapshot();
        let movement = opening.moves.iter().find(|m| m.from == 59 && m.promotion.is_none()).unwrap();
        let after = current.dispatch(&json!({
            "type": "move", "from": movement.from, "to": movement.to
        }).to_string()).unwrap();
        assert_eq!(current.game.battle.mana(), Some(2));

        let encoded = current.save();
        assert!(WebGame::can_resume(&encoded, "campaign"));
        let restored = WebGame::restore(&encoded).unwrap();
        assert_eq!(restored.snapshot(), after);

        let mut draft: Value = serde_json::from_str(&encoded).unwrap();
        draft.as_object_mut().unwrap().remove("mode_revision");
        draft["commands"] = json!([{"type": "old_hero_command"}]);
        let draft = draft.to_string();
        let reason = WebGame::resume_problem(&draft, "campaign").unwrap();
        assert!(reason.contains("영웅 부대") && reason.contains("새 원정"));
        assert_eq!(restore_saved_run(&draft).err().unwrap(), reason);
    }

    #[test]
    fn hero_shop_replays_after_migrating_flat_gold_history() {
        use chesslayer::content::encounters::EncounterTier;
        use serde_json::{json, Value};

        let encounter = modes::definition("hero").unwrap().campaign_encounters()
            .find(|encounter| encounter.floor == 2 && encounter.tier == EncounterTier::Normal)
            .unwrap().index;
        let config = json!({"squad": "hero", "seed": 17, "floor": 2, "gold": 1_000});
        let mut old = WebGame::start_expedition_debugger(&config.to_string()).unwrap();
        old.debug_enter_node("combat", Some(encounter)).unwrap();
        old.debug_finish_battle(true).unwrap();
        let mut old_save: Value = serde_json::from_str(&old.save()).unwrap();
        old_save["mode_revision"] = json!(1);

        let mut resumed = WebGame::restore(&old_save.to_string()).unwrap();
        assert_eq!(resumed.game.gold, 1_014);
        assert_eq!(resumed.save.mode_revision, Some(3));
        assert_eq!(resumed.save.legacy_hero_economy_steps, Some(2));
        resumed.dispatch(r#"{"type":"continue_reward"}"#).unwrap();
        resumed.debug_enter_node("shop", None).unwrap();
        resumed.dispatch(r#"{"type":"shop_buy","index":0}"#).unwrap();
        resumed.dispatch(r#"{"type":"shop_buy","index":3}"#).unwrap();
        resumed.dispatch(r#"{"type":"shop_incinerate","id":4}"#).unwrap();
        resumed.dispatch(r#"{"type":"shop_reroll"}"#).unwrap();
        assert_eq!(WebGame::restore(&resumed.save()).unwrap().snapshot(), resumed.snapshot());

        resumed.dispatch(r#"{"type":"shop_leave"}"#).unwrap();
        let gold = resumed.game.gold;
        resumed.debug_enter_node("combat", Some(encounter)).unwrap();
        resumed.debug_finish_battle(true).unwrap();
        assert_eq!(resumed.game.gold, gold + 21);
        assert_eq!(WebGame::restore(&resumed.save()).unwrap().snapshot(), resumed.snapshot());
    }

    #[test]
    fn current_avenger_save_replays_and_removed_squad_is_rejected() {
        use serde_json::{json, Value};
        let current = WebGame::start_game_mode("avenger", 19, 1, "{}", "campaign").unwrap();
        let encoded = current.save();
        assert!(WebGame::can_resume(&encoded, "campaign"));
        assert!(!WebGame::can_resume(&encoded, "endless"));
        let (restored, saved) = restore_saved_run(&encoded).unwrap();
        assert_eq!(restored.mode_id(), "avenger");
        assert_eq!(saved.game_mode.as_deref(), Some("avenger"));

        let mut save: Value = serde_json::from_str(&encoded).unwrap();
        assert!(save.get("mode_revision").is_none());
        save["character"] = json!("guardian");
        assert!(!WebGame::can_resume(&save.to_string(), "campaign"));
        assert!(restore_saved_run(&save.to_string())
            .err()
            .unwrap()
            .contains("일치하지 않습니다"));
        save["character"] = json!("avenger");
        save.as_object_mut().unwrap().remove("game_mode");
        assert!(!WebGame::can_resume(&save.to_string(), "campaign"));
        assert!(restore_saved_run(&save.to_string()).is_err());

        save["version"] = json!(31);
        let (_, migrated) = restore_saved_run(&save.to_string()).unwrap();
        assert_eq!(migrated.version, SAVE_VERSION);
        assert_eq!(migrated.game_mode.as_deref(), Some("avenger"));
        save["character"] = json!("guardian");
        assert!(!WebGame::can_resume(&save.to_string(), "campaign"));
        assert!(restore_saved_run(&save.to_string()).err().unwrap().contains("플레이할 수 없습니다"));
    }

    #[test]
    fn unselected_enemy_history_replays_with_the_original_standard_policy() {
        use serde_json::json;

        let mut history = json!({
            "version": 28, "character": "avenger", "seed": 19, "floor": 1,
            "progress": Progress::default(),
            "simulator": {
                "squad": "avenger", "seed": 19, "encounter": 4,
                "deck": [], "relics": [], "upgrades": []
            },
            "commands": []
        });
        for expected in [Position::new(0, 0), Position::new(7, 0), Position::new(0, 0)] {
            let commands = history["commands"].as_array_mut().unwrap();
            commands.extend([json!({"type": "end_turn"}), json!({"type": "enemy_step"})]);
            let (restored, _) = restore_saved_run(&history.to_string()).unwrap();
            assert_eq!(restored.battle.piece_position(100).unwrap().0, expected);
        }
    }

    #[test]
    fn replaying_a_legacy_special_command_matches_its_typed_ability_command() {
        use chesslayer::content::pieces::DRONE;
        let mut history = serde_json::json!({
            "version": 27, "character": "avenger", "seed": 8, "floor": 1,
            "progress": Progress::default(),
            "simulator": {
                "squad": "avenger", "seed": 8, "encounter": 0, "relics": [],
                "upgrades": [{"id": 2, "target": DRONE}], "deck": ["major_order"]
            },
            "commands": [
                {"type": "play_card", "id": 1, "target": 2},
                {"type": "special_action", "from": 57, "to": 57}
            ]
        });
        let (legacy, _) = restore_saved_run(&history.to_string()).unwrap();
        assert!(legacy.battle.piece_position(2).is_none());

        history["commands"][1] = serde_json::json!({
            "type": "use_ability", "from": 57, "ability": "self_destruct", "targets": [57]
        });
        let (typed, replay) = restore_saved_run(&history.to_string()).unwrap();
        let (typed_restored, _) = restore_saved_run(&serde_json::to_string(&replay).unwrap()).unwrap();
        let snapshot = |game: &Game| serde_json::to_value(game.snapshot()).unwrap();
        let expected = snapshot(&typed);
        let blast = expected["combat_events"].as_array().unwrap().iter()
            .find(|event| event["kind"] == "action_resolved").unwrap();
        assert_eq!(blast["action_id"], "self_destruct");
        assert_eq!(blast["actor_id"], 2);
        assert_eq!(blast["from"], 57);
        assert!(blast["destination"].is_null());
        assert!(!blast["area"].as_array().unwrap().is_empty());
        assert_eq!(snapshot(&legacy), expected);
        assert_eq!(snapshot(&typed_restored), expected);
    }

    #[test]
    fn enemy_worker_restores_intents_and_save_records_the_resolved_command() {
        let mut web = WebGame::start_run("avenger", 19, 0, &serde_json::to_string(&Progress::default()).unwrap()).unwrap();
        let opened = web.dispatch(r#"{"type":"select_node","id":0}"#).unwrap();
        assert_eq!(WebGame::restore(&web.save()).unwrap().snapshot(), opened);
        let before: serde_json::Value = serde_json::from_str(&opened).unwrap();
        let ended = web.dispatch(r#"{"type":"end_turn"}"#).unwrap();
        let after: serde_json::Value = serde_json::from_str(&ended).unwrap();
        assert!(!before["enemy_intents"].as_array().unwrap().is_empty());
        assert_eq!(before["enemy_intents"], after["enemy_intents"]);

        let worker = WebGame::restore(&web.save()).unwrap();
        assert_eq!(worker.snapshot(), ended);
        let recommendation = worker.recommend_enemy_battle().unwrap();
        let expected: serde_json::Value = serde_json::from_str(&recommendation).unwrap();
        assert!(!expected.is_null());

        let live = web.dispatch(r#"{"type":"enemy_step"}"#).unwrap();
        let saved = web.save();
        let envelope: serde_json::Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(envelope["commands"].as_array().unwrap().last(), Some(&expected));
        let restored = WebGame::restore(&saved).unwrap();
        let snapshot: serde_json::Value = serde_json::from_str(&live).unwrap();
        assert_eq!(serde_json::to_value(restored.game.snapshot()).unwrap(), snapshot);
    }

    #[test]
    fn original_v30_forecasts_survive_resume_and_resave() {
        use serde_json::{json, Value};

        let mut original = WebGame::start_run("avenger", 19, 0, "{}").unwrap();
        original.game.begin_search_intent_replay();
        original.dispatch(r#"{"type":"select_node","id":0}"#).unwrap();
        original.dispatch(r#"{"type":"end_turn"}"#).unwrap();
        let expected = original.dispatch(r#"{"type":"enemy_step"}"#).unwrap();
        let mut history: Value = serde_json::from_str(&original.save()).unwrap();
        history.as_object_mut().unwrap().remove("enemy_intent_history");

        let (mut resumed, mut save) = restore_saved_run(&history.to_string()).unwrap();
        let snapshot = |game: &Game| serde_json::to_string(&game.snapshot()).unwrap();
        assert_eq!(snapshot(&resumed), expected);
        for command in [Command::EndTurn, Command::EnemyStep] {
            save.commands.push(resumed.dispatch_for_history(command).unwrap());
        }
        let saved = serde_json::to_string(&save).unwrap();
        let history: Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(history["enemy_intent_history"], json!({"search_prefix": 3}));
        let (restored, _) = restore_saved_run(&saved).unwrap();
        assert_eq!(snapshot(&restored), snapshot(&resumed));
    }

    #[test]
    fn replaying_an_indexed_enemy_ability_matches_its_typed_command() {
        let mut history = serde_json::json!({
            "version": 27, "character": "avenger", "seed": 19, "floor": 0,
            "progress": Progress::default(),
            "commands": [
                {"type": "select_node", "id": 0},
                {"type": "end_turn"},
                {"type": "enemy_step_selected", "from": 4, "index": 7}
            ]
        });
        let (indexed, saved_indexed) = restore_saved_run(&history.to_string()).unwrap();
        assert_eq!(indexed.battle.boss().unwrap().ammo, 1);

        // The historical index selects the dictator's shot from e8 toward e7.
        history["commands"][2] = serde_json::json!({
            "type": "enemy_ability_selected", "from": 4, "ability": "boss_shot", "targets": [12]
        });
        let (typed, saved_typed) = restore_saved_run(&history.to_string()).unwrap();
        let snapshot = |game: &Game| serde_json::to_value(game.snapshot()).unwrap();
        let expected = snapshot(&typed);
        assert_eq!(snapshot(&indexed), expected);

        for save in [saved_indexed, saved_typed] {
            assert_eq!(save.legacy_enemy_intent_steps, save.commands.len());
            let (restored, _) = restore_saved_run(&serde_json::to_string(&save).unwrap()).unwrap();
            assert_eq!(snapshot(&restored), expected);
        }
    }

    #[test]
    fn migrated_reposition_preserves_recorded_plague_and_applies_entry_after_cell_migration() {
        use chesslayer::content::pieces::{MASKED_LADY, SLAUGHTER_CART};
        let mut history = serde_json::json!({
            "version": 27, "character": "avenger", "seed": 8, "floor": 1,
            "progress": Progress::default(),
            "simulator": {
                "squad": "avenger", "seed": 8, "encounter": 13, "relics": [],
                "upgrades": [{"id": 1, "target": SLAUGHTER_CART}, {"id": 4, "target": MASKED_LADY}],
                "deck": ["all_charge"]
            },
            "commands": [
                {"type": "play_card", "id": 1, "target": null},
                {"type": "move", "from": 49, "to": 33},
                {"type": "move", "from": 50, "to": 34},
                {"type": "move", "from": 59, "to": 41},
                {"type": "use_ability", "from": 41, "ability": "sacrifice", "targets": [48]},
                {"type": "move", "from": 56, "to": 48},
                {"type": "end_turn"},
                {"type": "enemy_step_selected", "from": 8, "index": 0},
                {"type": "use_ability", "from": 48, "ability": "corpse_throw", "targets": [51]},
                {"type": "end_turn"},
                {"type": "enemy_ability_selected", "from": 4, "ability": "king_reposition", "targets": [51, 34]}
            ]
        });
        let (legacy, mut migrated) = restore_saved_run(&history.to_string()).unwrap();
        let recorded_steps = migrated.commands.len();
        assert_eq!(migrated.version, SAVE_VERSION);
        assert_eq!(migrated.legacy_cell_effect_steps, recorded_steps);
        assert_eq!(legacy.battle.piece_position(11).unwrap().0, Position::new(3, 6));
        assert_eq!(legacy.battle.status(11).pest, 0);

        history["version"] = 29.into();
        let (modern, _) = restore_saved_run(&history.to_string()).unwrap();
        assert_eq!(modern.battle.status(11).pest, 2);
        let snapshot = modern.snapshot();
        let actions = serde_json::to_value(snapshot.combat_events).unwrap();
        let swap = actions.as_array().unwrap().iter()
            .find(|event| event["action_id"] == "king_reposition").unwrap();
        assert_eq!(swap["targets"], serde_json::json!([
            {"cell": 51, "piece_id": 12},
            {"cell": 34, "piece_id": 11},
        ]));
        assert_eq!(swap["path"], serde_json::json!([4]));
        let pawn = snapshot.pieces.into_iter().find(|p| p.id == 11).unwrap();
        let badges = serde_json::to_value(pawn.statuses).unwrap();
        assert!(badges.as_array().unwrap().iter()
            .any(|s| s["id"] == "pest" && s["stacks"] == 2));

        // The next swap was recorded with corrected cell effects before enemy intents.
        let reposition = migrated.commands.last().unwrap().clone();
        migrated.commands.extend([Command::EndTurn, reposition]);
        migrated.legacy_enemy_intent_steps = migrated.commands.len();
        migrated.enemy_intent_history = EnemyIntentHistory::SearchPrefix(migrated.commands.len());
        let (mut restored, mut resaved) = restore_saved_run(&serde_json::to_string(&migrated).unwrap()).unwrap();
        assert_eq!(resaved.legacy_cell_effect_steps, recorded_steps);
        assert_eq!(restored.battle.status(11).pest, 0);
        assert_eq!(restored.battle.status(12).pest, 2);

        let ended = restored.dispatch_for_history(Command::EndTurn).unwrap();
        resaved.commands.push(ended);
        let (replayed, _) = restore_saved_run(&serde_json::to_string(&resaved).unwrap()).unwrap();
        assert_eq!(
            serde_json::to_value(restored.snapshot()).unwrap(),
            serde_json::to_value(replayed.snapshot()).unwrap()
        );
    }

    #[test]
    fn migrated_turn_preserves_repeated_card_plays_and_applies_limits_on_resume() {
        let history = serde_json::json!({
            "version": 25, "character": "avenger", "seed": 8, "floor": 1,
            "progress": Progress::default(),
            "simulator": {
                "squad": "avenger", "seed": 8, "encounter": 0, "relics": [], "upgrades": [],
                "deck": ["exile", "anarchist", "elitist", "major_order", "anarchist"]
            },
            "commands": [
                {"type": "play_card", "id": 1, "target": null},
                {"type": "play_card", "id": 2, "target": 5},
                {"type": "play_card", "id": 3, "target": null},
                {"type": "play_card", "id": 2, "target": 5}
            ]
        });
        let (mut game, mut save) = restore_saved_run(&history.to_string()).unwrap();
        assert_eq!(game.battle.stats(5).move_rights, 2);
        assert!(game.dispatch(Command::PlayCard { id: 5, target: Some(5) }).is_err());

        let order = Command::PlayCard { id: 4, target: Some(5) };
        game.dispatch(order.clone()).unwrap();
        save.commands.push(order);
        let (restored, _) = restore_saved_run(&serde_json::to_string(&save).unwrap()).unwrap();
        assert_eq!(restored.battle.stats(5).move_rights, 3);
        assert_eq!(restored.snapshot().mana, game.snapshot().mana);
    }

    #[test]
    fn migrated_gun_barrage_uses_the_new_effect_only_after_resume() {
        use chesslayer::content::encounters::DICTATOR_BOSS;
        use serde_json::json;

        let history = json!({
            "version": 28, "character": "avenger", "seed": 8, "floor": 1,
            "progress": Progress::default(),
            "simulator": {
                "squad": "avenger", "seed": 8, "encounter": DICTATOR_BOSS,
                "deck": ["gun_barrage", "gun_barrage"],
                "relics": [Relic::AlekhineMuzzle], "upgrades": []
            },
            "commands": [{"type": "play_card", "id": 1, "target": 8}]
        });
        let (mut game, mut migrated) = restore_saved_run(&history.to_string()).unwrap();
        assert_eq!(migrated.version, SAVE_VERSION);
        assert_eq!(migrated.legacy_gun_barrage_steps, 1);
        assert_eq!(game.battle.boss().unwrap().hp, 5);

        let barrage = Command::PlayCard {
            id: 2,
            target: Some(8),
        };
        game.dispatch(barrage.clone()).unwrap();
        migrated.commands.push(barrage);
        assert_eq!(game.battle.boss().unwrap().hp, 3);

        let (restored, resaved) =
            restore_saved_run(&serde_json::to_string(&migrated).unwrap()).unwrap();
        assert_eq!(resaved.legacy_gun_barrage_steps, 1);
        assert_eq!(restored.battle.boss().unwrap().hp, 3);
    }

    #[test]
    fn migrated_divinity_expires_and_preserves_an_upgrade_earned_after_the_old_battle() {
        use chesslayer::content::pieces::{AXE_INFANTRY, SPEAR_INFANTRY, SWORD_INFANTRY};
        let mut history = serde_json::json!({
            "version": 26, "character": "avenger", "seed": 8, "floor": 1,
            "progress": Progress::default(), "commands": [],
            "expedition_debugger": {
                "squad": "avenger", "seed": 8, "floor": 1, "gold": 0,
                "deck": ["divinity"], "relics": [],
                "upgrades": [{"id": 9, "target": AXE_INFANTRY}, {"id": 10, "target": AXE_INFANTRY}]
            },
            "debug_ops": [
                {"type": "enter_node", "kind": "combat", "encounter": 0},
                {"type": "command", "command": {"type": "play_card", "id": 1, "target": null}}
            ]
        });
        let (game, mut migrated) = restore_saved_run(&history.to_string()).unwrap();
        assert_eq!(migrated.legacy_cell_effect_steps, migrated.debug_ops.len());
        assert_eq!(game.battle.piece_position(9).unwrap().1.kind, SPEAR_INFANTRY);
        assert!(game.battle.has_temporary_upgrade(9));
        let pawn = game.battle.player_pieces().iter().find(|p| p.id == 9).unwrap();
        assert_eq!(pawn.kind, AXE_INFANTRY);
        assert_eq!(pawn.upgrades, ["axe_infantry"]);

        migrated.debug_ops.push(DebugOp::FinishBattle { winner: 0 });
        let (resumed, _) = restore_saved_run(&serde_json::to_string(&migrated).unwrap()).unwrap();
        assert_eq!(resumed.battle.piece_position(9).unwrap().1.kind, AXE_INFANTRY);
        assert!(!resumed.battle.has_temporary_upgrade(9));

        // This rest upgrade was legal only with the old permanent Divinity result.
        history["debug_ops"].as_array_mut().unwrap().extend([
            serde_json::json!({"type": "finish_battle", "winner": 0}),
            serde_json::json!({"type": "command", "command": {"type": "continue_reward"}}),
            serde_json::json!({"type": "enter_node", "kind": "rest"}),
            serde_json::json!({"type": "command", "command": {"type": "rest_upgrade", "id": 10, "target": SWORD_INFANTRY}}),
            serde_json::json!({"type": "enter_node", "kind": "combat", "encounter": 0}),
            serde_json::json!({"type": "finish_battle", "winner": 0}),
        ]);
        let (after, _) = restore_saved_run(&history.to_string()).unwrap();
        assert_eq!(after.battle.piece_position(9).unwrap().1.kind, AXE_INFANTRY);
        assert_eq!(after.battle.piece_position(10).unwrap().1.kind, SWORD_INFANTRY);

        history["debug_ops"].as_array_mut().unwrap().pop();
        let (in_next_battle, _) = restore_saved_run(&history.to_string()).unwrap();
        assert_eq!(
            in_next_battle.battle.piece_position(9).unwrap().1.kind,
            AXE_INFANTRY
        );
        assert!(!in_next_battle.battle.has_temporary_upgrade(9));
        assert_eq!(
            in_next_battle.battle.piece_position(10).unwrap().1.kind,
            SWORD_INFANTRY
        );
    }

    #[test]
    fn divinity_round_trips_during_combat_then_restores_the_permanent_upgrade() {
        use chesslayer::content::pieces::{AXE_INFANTRY, SPEAR_INFANTRY};
        use serde_json::json;

        let config = json!({
            "squad": "avenger", "seed": 8, "floor": 1, "gold": 0,
            "deck": ["divinity"], "relics": [], "upgrades": [{"id": 9, "target": AXE_INFANTRY}]
        });
        let mut web = WebGame::start_expedition_debugger(&config.to_string()).unwrap();
        let (id, permanent) = (9, AXE_INFANTRY);
        let assert_upgrade = |web: &WebGame, kind| {
            let ally = web
                .game
                .battle
                .player_pieces()
                .iter()
                .find(|p| p.id == id)
                .unwrap();
            assert_eq!(ally.kind, permanent);
            assert_eq!(ally.upgrades, ["axe_infantry"]);
            assert_eq!(web.game.battle.piece_position(id).unwrap().1.kind, kind);
            assert_eq!(web.game.battle.has_temporary_upgrade(id), kind != permanent);
        };
        web.debug_enter_node("combat", Some(0)).unwrap();
        web.dispatch(r#"{"type":"play_card","id":1,"target":null}"#)
            .unwrap();
        let mut resumed = WebGame::restore(&web.save()).unwrap();
        assert_eq!(resumed.snapshot(), web.snapshot());
        assert_upgrade(&resumed, SPEAR_INFANTRY);

        resumed.debug_finish_battle(true).unwrap();
        let mut resumed = WebGame::restore(&resumed.save()).unwrap();
        assert_upgrade(&resumed, permanent);
        resumed.dispatch(r#"{"type":"continue_reward"}"#).unwrap();
        resumed.debug_enter_node("combat", Some(0)).unwrap();
        assert_upgrade(&WebGame::restore(&resumed.save()).unwrap(), permanent);
    }

    #[test]
    fn battle_card_summons_round_trip_only_during_the_battle() {
        use chesslayer::game::RunPhase;
        use serde_json::json;

        for (card, count) in [("make_baby", 1), ("baby_rank", 8)] {
            let config = json!({
                "squad": "avenger", "seed": 8, "floor": 1, "gold": 0,
                "deck": [card], "relics": [Relic::PalaceFamily], "upgrades": []
            });
            let mut web = WebGame::start_expedition_debugger(&config.to_string()).unwrap();
            let original = web.game.battle.outcome();
            web.debug_enter_node("combat", Some(0)).unwrap();
            let target = web.game.snapshot().hand[0].targets[0];
            web.dispatch(&json!({"type": "play_card", "id": 1, "target": target}).to_string())
                .unwrap();
            let summoned: Vec<_> = web
                .game
                .snapshot()
                .pieces
                .into_iter()
                .filter(|p| {
                    p.owner == chesslayer::PLAYER && !original.iter().any(|ally| ally.id == p.id)
                })
                .map(|p| p.id)
                .collect();
            assert_eq!(summoned.len(), count);
            let mut resumed = WebGame::restore(&web.save()).unwrap();
            assert_eq!(resumed.snapshot(), web.snapshot());
            assert!(summoned
                .iter()
                .all(|&id| resumed.game.battle.piece_position(id).is_some()));

            resumed.debug_finish_battle(true).unwrap();
            assert_eq!(resumed.game.phase, RunPhase::Reward);
            assert_eq!(resumed.game.battle.outcome(), original);
            let mut web = WebGame::restore(&resumed.save()).unwrap();
            assert_eq!(web.game.battle.outcome(), original);
            web.dispatch(r#"{"type":"continue_reward"}"#).unwrap();
            web.debug_enter_node("combat", Some(0)).unwrap();
            assert!(summoned
                .iter()
                .all(|&id| web.game.battle.piece_position(id).is_none()));
            assert_eq!(
                WebGame::restore(&web.save()).unwrap().snapshot(),
                web.snapshot()
            );
        }
    }

    #[test]
    fn migrated_summons_keep_only_current_battle_pawns_and_the_adopted_royal() {
        use serde_json::{json, Value};

        let config = json!({
            "squad": "avenger", "seed": 8, "floor": 1, "gold": 0,
            "deck": ["make_baby", "royal_revolution"], "relics": [Relic::PalaceFamily],
            "upgrades": []
        });
        let mut web = WebGame::start_expedition_debugger(&config.to_string()).unwrap();
        web.debug_enter_node("combat", Some(0)).unwrap();
        let target = web
            .game
            .snapshot()
            .hand
            .into_iter()
            .find(|c| c.id == 1)
            .unwrap()
            .targets[0];
        let summon =
            json!({"type": "command", "command": {"type": "play_card", "id": 1, "target": target}});
        let mut history: Value = serde_json::from_str(&web.save()).unwrap();
        history["version"] = 30.into();
        history["debug_ops"].as_array_mut().unwrap().extend([
            summon.clone(),
            json!({"type": "finish_battle", "winner": 0}),
            json!({"type": "command", "command": {"type": "continue_reward"}}),
            json!({"type": "enter_node", "kind": "combat", "encounter": 0}),
            summon,
        ]);
        let (game, migrated) = restore_saved_run(&history.to_string()).unwrap();
        let (old, current) = (1_000_000, 1_000_001);
        assert_eq!(migrated.legacy_summon_steps, migrated.debug_ops.len());
        assert!(game.battle.piece_position(old).is_none());
        assert!(game.battle.piece_position(current).is_some());
        assert!(game
            .battle
            .player_pieces()
            .iter()
            .all(|p| p.id != old && p.id != current));

        let mut resumed = WebGame::restore(&serde_json::to_string(&migrated).unwrap()).unwrap();
        resumed.debug_finish_battle(true).unwrap();
        let resumed = WebGame::restore(&resumed.save()).unwrap();
        assert!(resumed.game.battle.piece_position(current).is_none());

        // A recorded permanent adoption could legally target the old pawn in battle two.
        history["debug_ops"].as_array_mut().unwrap().push(json!({
            "type": "command", "command": {"type": "play_card", "id": 2, "target": old}
        }));
        let mut adopted = WebGame::restore(&history.to_string()).unwrap();
        adopted.debug_finish_battle(true).unwrap();
        let adopted = WebGame::restore(&adopted.save()).unwrap();
        assert_eq!(adopted.game.battle.king_id, old);
        assert!(adopted
            .game
            .battle
            .player_pieces()
            .iter()
            .any(|p| p.id == old));
        assert!(adopted.game.battle.piece_position(current).is_none());
    }

    #[test]
    fn debugger_replays_royal_removal_only_for_pre_patch_history() {
        let mut history = serde_json::json!({
            "version": 25, "character": "avenger", "seed": 8, "floor": 1,
            "progress": Progress::default(), "commands": [],
            "expedition_debugger": {
                "squad": "avenger", "seed": 8, "floor": 1, "gold": 0,
                "deck": ["exile"], "relics": [], "upgrades": []
            },
            "debug_ops": [
                {"type": "enter_node", "kind": "combat", "encounter": 1},
                {"type": "command", "command": {"type": "play_card", "id": 1, "target": null}}
            ]
        });
        let (old, _) = restore_saved_run(&history.to_string()).unwrap();
        assert!(old.battle.piece_position(old.battle.royal_id).is_none());
        history["version"] = SAVE_VERSION.into();
        history["game_mode"] = "avenger".into();
        let (current, _) = restore_saved_run(&history.to_string()).unwrap();
        assert!(current.battle.piece_position(current.battle.royal_id).is_some());
    }

    #[test]
    fn restores_old_treasure_rolls_and_the_new_relic_target() {
        let mut history = serde_json::json!({
            "version": 24, "character": "avenger", "seed": 54, "floor": 1,
            "progress": Progress::default(), "commands": [],
            "expedition_debugger": {
                "squad": "avenger", "seed": 54, "floor": 1, "gold": 0,
                "deck": [], "relics": [], "upgrades": []
            },
            "debug_ops": [{ "type": "enter_node", "kind": "treasure", "encounter": null }]
        });
        let (mut old_run, mut migrated) = restore_saved_run(&history.to_string()).unwrap();
        assert_eq!(
            old_run.snapshot().node_reward.unwrap().id,
            Relic::KingsIndian
        );
        assert_eq!(migrated.version, SAVE_VERSION);
        assert_eq!(migrated.legacy_expansion_steps, 1);
        let claim = DebugOp::Command {
            command: Command::ClaimTreasure,
        };
        claim.clone().apply(&mut old_run).unwrap();
        migrated.debug_ops.push(claim.clone());
        let (old_run, _) = restore_saved_run(&serde_json::to_string(&migrated).unwrap()).unwrap();
        assert_eq!(old_run.relics, vec![Relic::KingsIndian]);

        history["version"] = SAVE_VERSION.into();
        history["game_mode"] = "avenger".into();
        history["debug_ops"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::to_value(claim).unwrap());
        let (mut current, mut save) = restore_saved_run(&history.to_string()).unwrap();
        assert_eq!(current.relics, vec![Relic::PpongttaIceCream]);
        assert_eq!(current.snapshot().ppongtta_options.len(), 16);
        let select = DebugOp::Command {
            command: Command::ChoosePpongttaPiece { id: 9 },
        };
        select.clone().apply(&mut current).unwrap();
        save.debug_ops.push(select);
        let (restored, _) = restore_saved_run(&serde_json::to_string(&save).unwrap()).unwrap();
        assert!(restored.snapshot().ppongtta_options.is_empty());
        assert_eq!(
            restored.snapshot().relics[0].status,
            Some("지정 기물 · 폰 #9".into())
        );
    }
}
