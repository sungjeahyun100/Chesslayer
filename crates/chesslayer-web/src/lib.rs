use chesslayer::game::{Command, ExpeditionDebugConfig, Game, Progress, RunMode, SimulatorConfig};
use chesslayer::map::NodeKind;
use chesslayer::{AbilityAction, ActiveAbilityId, BattleAction, Encounter, Position};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedRun {
    version: u32,
    character: String,
    seed: u32,
    floor: u8,
    #[serde(default)]
    mode: RunMode,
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
    /// Prefix recorded before relocations shared the corrected cell-effect rules.
    #[serde(default)]
    legacy_cell_effect_steps: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    simulator: Option<SimulatorConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expedition_debugger: Option<ExpeditionDebugConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    debug_ops: Vec<DebugOp>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum DebugOp {
    Command { command: Command },
    Jump { floor: u8, row: usize },
    EnterNode { kind: NodeKind, encounter: Option<usize> },
    FinishBattle { winner: u16 },
    EndRun,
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
        }
    }
}

const SAVE_VERSION: u32 = 28;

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
        let mode = match mode {
            "campaign" => RunMode::Campaign,
            "endless" => RunMode::Endless,
            _ => return Err(JsValue::from_str("존재하지 않는 원정 모드입니다.")),
        };
        let progress: Progress = serde_json::from_str(progress)
            .map_err(|_| JsValue::from_str("해금 정보를 읽을 수 없습니다."))?;
        let game = Game::new_run_with_mode(character, seed, floor, progress.clone(), mode)
            .map_err(|e| JsValue::from_str(&e))?;
        Ok(Self {
            game,
            developer_mode: false,
            save: SavedRun {
                version: SAVE_VERSION,
                character: character.into(),
                seed,
                floor,
                mode,
                progress,
                commands: vec![],
                legacy_boss_commands: 0,
                legacy_content_commands: 0,
                legacy_expansion_steps: 0,
                legacy_card_balance_steps: 0,
                legacy_divinity_steps: 0,
                legacy_cell_effect_steps: 0,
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
        Ok(Self {
            game,
            developer_mode: false,
            save: SavedRun {
                version: SAVE_VERSION,
                character: config.squad.clone(),
                seed: config.seed,
                floor: 1,
                mode: RunMode::Campaign,
                progress: Progress::default(),
                commands: vec![],
                legacy_boss_commands: 0,
                legacy_content_commands: 0,
                legacy_expansion_steps: 0,
                legacy_card_balance_steps: 0,
                legacy_divinity_steps: 0,
                legacy_cell_effect_steps: 0,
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
        Ok(Self {
            game,
            developer_mode: true,
            save: SavedRun {
                version: SAVE_VERSION,
                character: config.squad.clone(),
                seed: config.seed,
                floor: config.floor,
                mode: RunMode::Campaign,
                progress: Progress::default(),
                commands: vec![],
                legacy_boss_commands: 0,
                legacy_content_commands: 0,
                legacy_expansion_steps: 0,
                legacy_card_balance_steps: 0,
                legacy_divinity_steps: 0,
                legacy_cell_effect_steps: 0,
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
    fn debug_apply(&mut self, op: DebugOp) -> Result<String, JsValue> {
        if self.save.expedition_debugger.is_none() { return Err(JsValue::from_str("원정 디버거가 아닙니다.")); }
        op.clone().apply(&mut self.game).map_err(|e| JsValue::from_str(&e))?;
        self.save.debug_ops.push(op);
        Ok(self.snapshot())
    }
    pub fn snapshot(&self) -> String {
        serde_json::to_string(&self.game.snapshot()).expect("snapshot is serializable")
    }
    pub fn recommend_enemy(&self) -> Result<String, JsValue> {
        let choice = self
            .game
            .enemy_recommendation()
            .map_err(|e| JsValue::from_str(&e))?;
        Ok(serde_json::to_string(&choice).expect("recommendation is serializable"))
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
    /// The engine's exact blast cells for a piece before its action is dispatched.
    /// This is presentation data only and is never written to the saved run.
    pub fn blast_cells(&self, cell: usize) -> Result<String, JsValue> {
        if cell >= 64 {
            return Err(JsValue::from_str("보드 밖의 칸입니다."));
        }
        let at = Position::new((cell % 8) as i32, (cell / 8) as i32);
        let piece = self
            .game
            .battle
            .board
            .piece_at(at)
            .map_err(|_| JsValue::from_str("기물을 조회할 수 없습니다."))?
            .ok_or_else(|| JsValue::from_str("해당 칸에 기물이 없습니다."))?;
        let cells: Vec<usize> = self
            .game
            .battle
            .blast_preview(piece.kind, at)
            .into_iter()
            .map(|p| (p.rank * 8 + p.file) as usize)
            .collect();
        Ok(serde_json::to_string(&cells).expect("blast cells are serializable"))
    }
    pub fn ability_blast_cells(
        &self,
        from: usize,
        id: &str,
        target: usize,
        copied_kind: Option<u16>,
    ) -> Result<String, JsValue> {
        if from >= 64 || target >= 64 {
            return Err(JsValue::from_str("보드 밖의 칸입니다."));
        }
        let position = |cell: usize| Position::new((cell % 8) as i32, (cell / 8) as i32);
        let ability = AbilityAction {
            from: position(from),
            id: parse_ability_id(id)?,
            targets: vec![position(target)],
            copied_kind,
        };
        let (_, blast, _) = self.game.battle.ability_preview(&ability);
        let cells: Vec<_> = blast
            .into_iter()
            .map(|p| (p.rank * 8 + p.file) as usize)
            .collect();
        Ok(serde_json::to_string(&cells).expect("blast cells are serializable"))
    }
    /// Target of the indexed legal enemy action used by EnemyStepSelected.
    pub fn enemy_action_target(&self, cell: usize, index: usize) -> Result<usize, JsValue> {
        if cell >= 64 {
            return Err(JsValue::from_str("보드 밖의 칸입니다."));
        }
        let from = Position::new((cell % 8) as i32, (cell / 8) as i32);
        let action = self
            .game
            .battle
            .legacy_battle_action(from, index)
            .map_err(|_| JsValue::from_str("적 행동을 조회할 수 없습니다."))?
            .ok_or_else(|| JsValue::from_str("해당 적 행동이 없습니다."))?;
        let target = match action {
            BattleAction::Move(action) => {
                let last = action.steps().last().expect("legal action has a step");
                if last.move_to == from { last.take } else { last.move_to }
            }
            BattleAction::Ability(_) => action.target(),
        };
        Ok((target.rank * 8 + target.file) as usize)
    }
    pub fn dispatch(&mut self, command: &str) -> Result<String, JsValue> {
        let command: Command = serde_json::from_str(command)
            .map_err(|_| JsValue::from_str("잘못된 게임 명령입니다."))?;
        if matches!(&command, Command::DeveloperSetUpgrade { .. }) && !self.developer_mode {
            return Err(JsValue::from_str(
                "개발자 모드에서만 강화 상태를 바꿀 수 있습니다.",
            ));
        }
        // Persist the exact recommendation. Unindexed actions in older saves
        // still replay with their original search behavior.
        let command = if matches!(&command, Command::EnemyStep) {
            self.game
                .enemy_battle_recommendation()
                .map_err(|e| JsValue::from_str(&e))?
                .unwrap_or(Command::EnemyStepSelected { from: None, index: None })
        } else {
            command
        };
        self.game
            .dispatch(command.clone())
            .map_err(|e| JsValue::from_str(&e))?;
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

fn restore_saved_run(saved: &str) -> Result<(Game, SavedRun), String> {
    let header: serde_json::Value =
        serde_json::from_str(saved).map_err(|_| "저장된 원정을 읽을 수 없습니다.")?;
    let version = header.get("version").and_then(|v| v.as_u64());
    if !matches!(version, Some(23..=28)) {
        return Err("이전 게임 규칙으로 저장된 원정입니다. 이어갈 수 없어 새 원정을 시작해야 합니다. 기존 기록은 새 원정을 시작하기 전까지 보존됩니다.".into());
    }
    let mut save: SavedRun =
        serde_json::from_str(saved).map_err(|_| "저장된 원정을 읽을 수 없습니다.")?;
    if save.simulator.is_none() && save.expedition_debugger.is_none() && save.character != "avenger" {
        return Err("이 저장 데이터의 부대는 v1.0.0에서 플레이할 수 없습니다. 새 복수귀 원정을 시작하세요. 기존 저장 데이터는 보존됩니다.".into());
    }
    if version == Some(23) {
        save.legacy_content_commands = save.commands.len();
    }
    let steps = if save.expedition_debugger.is_some() {
        save.debug_ops.len()
    } else {
        save.commands.len()
    };
    if matches!(version, Some(23 | 24)) {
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
    if save.legacy_boss_commands > save.commands.len()
        || save.legacy_content_commands > save.commands.len()
        || save.legacy_expansion_steps > steps
        || save.legacy_card_balance_steps > steps
        || save.legacy_divinity_steps > steps
        || save.legacy_cell_effect_steps > steps
    {
        return Err("저장된 원정의 진행 기록이 올바르지 않습니다.".into());
    }
    save.version = SAVE_VERSION;
    let mut game = if let Some(config) = &save.expedition_debugger {
        Game::new_expedition_debugger(config)?
    } else if let Some(config) = &save.simulator {
        Game::new_simulator(config)?
    } else {
        Game::new_run_with_mode(
            &save.character,
            save.seed,
            save.floor,
            save.progress.clone(),
            save.mode,
        )?
    };
    if save.legacy_expansion_steps > 0 {
        game.begin_legacy_expansion_replay();
    }
    if save.expedition_debugger.is_some() {
        if !save.commands.is_empty() {
            return Err("디버거 기록이 올바르지 않습니다.".into());
        }
        for (index, op) in save.debug_ops.iter().cloned().enumerate() {
            game.legacy_expansion_content = index < save.legacy_expansion_steps;
            game.battle.legacy_card_balance = index < save.legacy_card_balance_steps;
            game.battle.legacy_cell_effects = index < save.legacy_cell_effect_steps;
            game.set_legacy_divinity_replay(index < save.legacy_divinity_steps)?;
            let result = match op {
                DebugOp::Command { command: Command::EnemyStep } => {
                    game.replay_command(Command::EnemyStep)
                }
                _ => op.apply(&mut game),
            };
            result.map_err(|_| "디버거 기록이 올바르지 않습니다.")?;
        }
    }
    for (index, command) in save.commands.iter().enumerate() {
        if index == save.legacy_content_commands {
            game.remove_retired_cards();
        }
        game.legacy_content = index < save.legacy_content_commands;
        game.legacy_expansion_content = index < save.legacy_expansion_steps;
        game.battle.legacy_card_balance = index < save.legacy_card_balance_steps;
        game.battle.legacy_cell_effects = index < save.legacy_cell_effect_steps;
        game.set_legacy_divinity_replay(index < save.legacy_divinity_steps)?;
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
    game.battle.legacy_card_balance = false;
    game.battle.legacy_cell_effects = false;
    game.set_legacy_divinity_replay(false)?;
    Ok((game, save))
}
#[wasm_bindgen]
pub fn catalog() -> String {
    serde_json::to_string(&chesslayer::content::characters()).expect("catalog is serializable")
}

#[wasm_bindgen]
pub fn compendium() -> String {
    serde_json::to_string(&chesslayer::content::compendium::catalog())
        .expect("compendium is serializable")
}

fn formation_pieces(lineup: &Encounter) -> Vec<serde_json::Value> {
    use chesslayer::content::pieces;
    lineup
        .enemies
        .iter()
        .map(|piece| {
            let definition = pieces::definition(piece.kind).expect("registered enemy piece");
            serde_json::json!({
                "id": piece.id, "kind": piece.kind, "key": definition.key, "name": definition.name,
                "cell": piece.position.rank * 8 + piece.position.file,
            })
        })
        .collect()
}

fn encounter_entries(preview_occupied: Option<&[Position]>) -> Vec<serde_json::Value> {
    use chesslayer::content::encounters::{self, RoyalSelection, StartRule, ENCOUNTERS};
    ENCOUNTERS
        .iter()
        .enumerate()
        .map(|(index, definition)| {
            let lineup = encounters::encounter(index);
            let random_royal = definition.royal_selection == RoyalSelection::UniformDeployed;
            let mut entry = serde_json::json!({
                "index": index, "id": definition.id, "name": definition.name,
                "description": definition.description, "floor": definition.floor,
                "final": definition.has_start_rule(StartRule::FinalBoss),
                "tier": format!("{:?}", definition.tier).to_lowercase(),
                "random_royal": random_royal,
                "warehouse_objective": definition.has_start_rule(StartRule::WarehouseObjective),
            });
            if let Some(occupied) = preview_occupied {
                let royal_ids = if random_royal {
                    lineup.enemies.iter().map(|piece| piece.id).collect()
                } else {
                    vec![lineup.royal_id]
                };
                let kind = definition.tier.into();
                let mut formations = Vec::with_capacity(royal_ids.len());
                for royal_id in royal_ids {
                    let mut deployed = lineup.clone();
                    deployed.royal_id = royal_id;
                    encounters::deploy(&mut deployed, kind, occupied, None);
                    formations.push(serde_json::json!({
                        "pieces": formation_pieces(&deployed),
                        "royal_id": deployed.royal_id,
                        "additional_royal_ids": deployed.additional_royal_ids,
                    }));
                }
                entry["formations"] = serde_json::Value::Array(formations);
            } else {
                entry["pieces"] = serde_json::Value::Array(formation_pieces(&lineup));
                entry["royal_id"] = lineup.royal_id.into();
                entry["additional_royal_ids"] = serde_json::json!(lineup.additional_royal_ids);
            }
            entry
        })
        .collect()
}

#[wasm_bindgen]
pub fn encounter_catalog() -> String {
    let occupied: Vec<_> = chesslayer::content::characters::roster("avenger")
        .iter()
        .filter_map(|piece| piece.position)
        .collect();
    serde_json::Value::Array(encounter_entries(Some(&occupied))).to_string()
}

#[wasm_bindgen]
pub fn simulator_catalog() -> String {
    use chesslayer::content::{cards, characters, pieces};
    let squads: Vec<_> = characters::ALL
        .iter()
        .map(|character| {
            let roster: Vec<_> = characters::roster(character.id)
                .iter()
                .map(|piece| {
                    let definition =
                        pieces::definition(piece.kind).expect("registered starting piece");
                    serde_json::json!({
                        "id": piece.id, "kind": piece.kind, "key": definition.key,
                        "name": definition.name, "cell": piece.origin.rank * 8 + piece.origin.file,
                    })
                })
                .collect();
            serde_json::json!({
                "id": character.id, "deck": cards::starting_deck(character.id)
                    .iter().map(|card| card.kind).collect::<Vec<_>>(),
                "relics": [character.relic], "pieces": roster,
            })
        })
        .collect();
    serde_json::json!({"squads": squads, "encounters": encounter_entries(None)}).to_string()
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
    use super::*;
    use chesslayer::content::Relic;

    #[test]
    fn current_avenger_save_replays_and_removed_squad_is_rejected() {
        let progress = Progress::default();
        let save = SavedRun {
            version: SAVE_VERSION,
            character: "avenger".into(),
            seed: 19,
            floor: 1,
            mode: RunMode::Campaign,
            progress,
            commands: vec![],
            legacy_boss_commands: 0,
            legacy_content_commands: 0,
            legacy_expansion_steps: 0,
            legacy_card_balance_steps: 0,
            legacy_divinity_steps: 0,
            legacy_cell_effect_steps: 0,
            simulator: None,
            expedition_debugger: None,
            debug_ops: vec![],
        };
        let encoded = serde_json::to_string(&save).unwrap();
        let (restored, _) = restore_saved_run(&encoded).unwrap();
        assert_eq!(restored.snapshot().squad_id, "avenger");
        let removed = encoded.replace("\"avenger\"", "\"artillery\"");
        assert!(restore_saved_run(&removed)
            .err()
            .unwrap()
            .contains("플레이할 수 없습니다"));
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
        assert_eq!(snapshot(&legacy), snapshot(&typed));
        assert_eq!(snapshot(&typed), snapshot(&typed_restored));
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
            let (restored, _) = restore_saved_run(&serde_json::to_string(&save).unwrap()).unwrap();
            assert_eq!(snapshot(&restored), expected);
        }
    }

    #[test]
    fn migrated_reposition_preserves_recorded_plague_and_applies_entry_on_resume() {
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
        let (mut legacy, mut migrated) = restore_saved_run(&history.to_string()).unwrap();
        let recorded_steps = migrated.commands.len();
        assert_eq!(migrated.version, SAVE_VERSION);
        assert_eq!(migrated.legacy_cell_effect_steps, recorded_steps);
        assert_eq!(legacy.battle.piece_position(11).unwrap().0, Position::new(3, 6));
        assert_eq!(legacy.battle.status(11).pest, 0);

        history["version"] = SAVE_VERSION.into();
        let (modern, _) = restore_saved_run(&history.to_string()).unwrap();
        assert_eq!(modern.battle.status(11).pest, 2);

        // The plague is still active during the next enemy turn. A new swap
        // on the migrated run infects the pawn returning to d2.
        let reposition = migrated.commands.last().unwrap().clone();
        for command in [Command::EndTurn, reposition] {
            legacy.dispatch(command.clone()).unwrap();
            migrated.commands.push(command);
        }
        assert_eq!(legacy.battle.status(12).pest, 2);
        let (restored, resaved) = restore_saved_run(&serde_json::to_string(&migrated).unwrap()).unwrap();
        assert_eq!(resaved.legacy_cell_effect_steps, recorded_steps);
        assert_eq!(restored.battle.status(11).pest, 0);
        assert_eq!(restored.battle.status(12).pest, 2);
        assert_eq!(
            serde_json::to_value(restored.snapshot()).unwrap(),
            serde_json::to_value(legacy.snapshot()).unwrap()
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
        assert_eq!(restored.cards.mana, game.cards.mana);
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
