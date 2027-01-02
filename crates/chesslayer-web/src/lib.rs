use chesslayer::game::{
    Command, DebugResources, ExpeditionDebugConfig, ExpeditionDebugOp, Game, SimulatorConfig,
};
use chesslayer::map::NodeKind;
use chesslayer::content::{dungeons, encounters, pieces};
use chesslayer::profile::Profile;
use chesslayer::{ActiveAbilityId, Encounter, Position};
use chesslayer::save::{
    BattleSearchRequest, GameSave, ProfileSave, SaveError, SearchTicket, SessionSave,
};
use std::sync::atomic::{AtomicU64, Ordering};
use wasm_bindgen::prelude::*;

static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);

/// The only browser state owner. JavaScript sends intentions and renders snapshots.
#[wasm_bindgen]
pub struct WebGame {
    game: Game,
    debugger: bool,
    developer_mode: bool,
    session_id: u64,
    state_revision: u64,
}

#[wasm_bindgen]
impl WebGame {
    pub fn start_expedition(
        seed: u32,
        profile: &mut WebProfile,
        expedition_id: Option<String>,
        ascension: Option<u8>,
        developer_mode: Option<bool>,
    ) -> Result<WebGame, JsValue> {
        let game = profile.profile.start_expedition(
            seed, expedition_id, ascension.unwrap_or_default(),
            developer_mode.unwrap_or_default(),
        )
            .map_err(|e| JsValue::from_str(&e))?;
        Ok(Self::with_game(game, false))
    }

    /// Creates a standalone battle using the normal Game battle flow and UI snapshot.
    pub fn start_simulator(config: &str) -> Result<WebGame, JsValue> {
        let config: SimulatorConfig = serde_json::from_str(config)
            .map_err(|e| JsValue::from_str(&format!("시뮬레이터 설정을 읽을 수 없습니다: {e}")))?;
        let game = Game::new_simulator(&config).map_err(|e| JsValue::from_str(&e))?;
        Ok(Self::with_game(game, false))
    }

    pub fn start_playtest_preset(preset_id: &str, enemy_perspective: bool) -> Result<WebGame, JsValue> {
        let game = Game::start_playtest_preset(preset_id, enemy_perspective)
            .map_err(|e| JsValue::from_str(&e))?;
        Ok(Self::with_game(game, true))
    }

    /// Starts a debugger session whose state can be restored in its own slot.
    pub fn start_expedition_debugger(config: &str) -> Result<WebGame, JsValue> {
        let config: ExpeditionDebugConfig = serde_json::from_str(config)
            .map_err(|e| JsValue::from_str(&format!("원정 디버거 설정 오류: {e}")))?;
        let game = Game::new_expedition_debugger(&config).map_err(|e| JsValue::from_str(&e))?;
        Ok(Self::with_game(game, true))
    }

    fn with_game(game: Game, debugger: bool) -> Self {
        Self {
            game,
            debugger,
            developer_mode: debugger,
            session_id: NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed),
            state_revision: 0,
        }
    }

    pub fn debug_inspect(&self) -> Result<String, JsValue> {
        self.require_debugger()?;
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
        self.debug_apply(|game| game.debug_jump(floor, row))
    }

    pub fn debug_enter_node(&mut self, kind: &str, encounter: Option<usize>) -> Result<String, JsValue> {
        let kind: NodeKind = serde_json::from_value(serde_json::Value::String(kind.into()))
            .map_err(|_| JsValue::from_str("등록되지 않은 노드 종류입니다."))?;
        self.debug_apply(|game| game.debug_enter_node(kind, encounter))
    }

    pub fn debug_finish_battle(&mut self, victory: bool) -> Result<String, JsValue> {
        self.debug_apply(|game| game.debug_finish_battle(if victory { 0 } else { 1 }))
    }

    pub fn debug_end_run(&mut self) -> Result<String, JsValue> {
        self.debug_apply(Game::debug_end_run)
    }

    pub fn debug_dispatch(&mut self, operation: &str) -> Result<String, JsValue> {
        let operation: ExpeditionDebugOp = serde_json::from_str(operation)
            .map_err(|error| JsValue::from_str(&format!("원정 디버거 조작 오류: {error}")))?;
        self.debug_apply(|game| game.debug_apply(operation))
    }

    fn require_debugger(&self) -> Result<(), JsValue> {
        if self.debugger {
            Ok(())
        } else {
            Err(JsValue::from_str("원정 디버거가 아닙니다."))
        }
    }

    fn debug_apply(&mut self, operation: impl FnOnce(&mut Game) -> Result<(), String>) -> Result<String, JsValue> {
        self.require_debugger()?;
        operation(&mut self.game).map_err(|error| JsValue::from_str(&error))?;
        self.state_revision += 1;
        Ok(self.snapshot())
    }

    pub fn snapshot(&self) -> String {
        serde_json::to_string(&self.game.snapshot()).expect("snapshot is serializable")
    }

    #[wasm_bindgen(getter)]
    pub fn session_id(&self) -> u64 {
        self.session_id
    }

    #[wasm_bindgen(getter)]
    pub fn state_revision(&self) -> u64 {
        self.state_revision
    }

    pub fn battle_search_request(&self, request_id: u64) -> Result<String, JsValue> {
        let ticket = SearchTicket {
            session_id: self.session_id,
            revision: self.state_revision,
            request_id,
        };
        let request = self
            .game
            .battle_search_request(ticket)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        Ok(serde_json::to_string(&request).expect("battle search request is serializable"))
    }

    pub fn recommend_enemy_battle(&self) -> Result<String, JsValue> {
        let choice = self
            .game
            .enemy_battle_recommendation()
            .map_err(|e| JsValue::from_str(&e))?;
        Ok(serde_json::to_string(&choice).expect("recommendation is serializable"))
    }
    /// Query only: no dispatch or turn advance.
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
        if matches!(&command, Command::DeveloperSetUpgrade { .. }) && !self.developer_mode {
            return Err(JsValue::from_str(
                "개발자 모드에서만 강화 상태를 바꿀 수 있습니다.",
            ));
        }
        self.game.dispatch(command).map_err(|error| JsValue::from_str(&error))?;
        self.state_revision += 1;
        Ok(self.snapshot())
    }

    pub fn set_developer_mode(&mut self, enabled: bool) {
        self.developer_mode = enabled;
    }

    pub fn developer_set_resources(&mut self, resources_json: &str) -> Result<String, JsValue> {
        if !self.developer_mode {
            return Err(JsValue::from_str("개발자 모드에서만 자원을 조절할 수 있습니다."));
        }
        let resources: DebugResources = serde_json::from_str(resources_json)
            .map_err(|error| JsValue::from_str(&format!("자원 설정 오류: {error}")))?;
        self.game
            .debug_apply(ExpeditionDebugOp::SetResources(resources))
            .map_err(|error| JsValue::from_str(&error))?;
        self.state_revision += 1;
        Ok(self.snapshot())
    }

    pub fn export_state(&self) -> String {
        serde_json::to_string(&self.game.export_state()).expect("game state is serializable")
    }

    pub fn expedition_summary(&self) -> String {
        serde_json::to_string(&self.game.expedition_summary())
            .expect("expedition summary is serializable")
    }

    pub fn restore_state(saved: &str) -> Result<WebGame, JsValue> {
        Self::decode_state(saved, None).map_err(|message| JsValue::from_str(&message))
    }

    pub fn restore_slot(saved: &str, slot: &str) -> Result<WebGame, JsValue> {
        Self::decode_state(saved, Some(slot)).map_err(|message| JsValue::from_str(&message))
    }

    pub fn resume_problem(saved: &str, slot: &str) -> Option<String> {
        Self::decode_state(saved, Some(slot)).err()
    }
}

#[wasm_bindgen]
pub fn recommend_battle_search(request: &str) -> Result<String, JsValue> {
    let response = BattleSearchRequest::from_json(request)
        .and_then(BattleSearchRequest::recommend)
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    Ok(serde_json::to_string(&response).expect("battle search response is serializable"))
}

impl WebGame {
    fn decode_state(saved: &str, slot: Option<&str>) -> Result<Self, String> {
        let state = GameSave::from_json(saved).map_err(save_problem)?;
        let session = &state.current.session;
        let debugger = matches!(session, SessionSave::Debugger(_));
        let matches_slot = match slot {
            None => true,
            Some("campaign") => matches!(session, SessionSave::Run),
            Some("debugger") => debugger,
            Some("simulator") => matches!(session, SessionSave::Simulator),
            Some(_) => false,
        };
        if !matches_slot {
            return Err("저장된 원정의 형식이 이 저장 슬롯과 일치하지 않습니다.".into());
        }
        let game = Game::restore_state(state).map_err(save_problem)?;
        Ok(Self::with_game(game, debugger))
    }
}

fn save_problem(error: SaveError) -> String {
    match error {
        SaveError::UnsupportedSchema { .. } => {
            "저장 형식 버전이 현재 게임과 호환되지 않습니다. 새 원정을 시작하세요.".into()
        }
        SaveError::RulesetMismatch { .. } => {
            "저장된 원정의 규칙이 현재 게임과 호환되지 않습니다. 새 원정을 시작하세요.".into()
        }
        _ => "저장된 원정을 읽을 수 없습니다. 저장 데이터가 손상되었을 수 있습니다.".into(),
    }
}

fn profile_save_problem(error: SaveError) -> String {
    match error {
        SaveError::UnsupportedSchema { .. } => {
            "영구 프로필 저장 형식 버전이 현재 게임과 호환되지 않습니다.".into()
        }
        _ => "영구 프로필을 읽을 수 없습니다. 저장 데이터가 손상되었을 수 있습니다.".into(),
    }
}

fn base_board_position(cell: usize) -> Result<Position, JsValue> {
    if cell >= 64 {
        return Err(JsValue::from_str("보드 밖의 칸입니다."));
    }
    Ok(Position::new((cell % 8) as i32, (cell / 8) as i32))
}

/// Account-wide persistent profile exposed to the browser host.
#[wasm_bindgen]
pub struct WebProfile {
    profile: Profile,
}

impl Default for WebProfile {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl WebProfile {
    #[wasm_bindgen(constructor)]
    pub fn new() -> WebProfile {
        Self {
            profile: Profile::new(),
        }
    }

    pub fn restore_state(saved: &str) -> Result<WebProfile, JsValue> {
        let save = ProfileSave::from_json(saved)
            .map_err(|err| JsValue::from_str(&profile_save_problem(err)))?;
        let profile = Profile::restore_state(save)
            .map_err(|err| JsValue::from_str(&profile_save_problem(err)))?;
        Ok(Self { profile })
    }

    pub fn export_state(&self) -> String {
        serde_json::to_string(&self.profile.export_state()).expect("profile state is serializable")
    }

    pub fn snapshot(&self) -> String {
        serde_json::to_string(&self.profile.snapshot()).expect("profile snapshot is serializable")
    }

    pub fn craft(&mut self, piece_key: &str) -> Result<u32, JsValue> {
        let kind = profile_piece_kind(piece_key)?;
        self.profile.craft(kind)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    pub fn place_piece(&mut self, id: u32, cell: usize) -> Result<(), JsValue> {
        self.profile.place_piece(id, base_board_position(cell)?)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    pub fn sacrifice(&mut self, ids: &[u32]) -> Result<u32, JsValue> {
        self.profile.sacrifice(ids)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    pub fn enhance(&mut self, id: u32, target: &str, offerings: &[u32]) -> Result<(), JsValue> {
        self.profile.enhance(id, profile_piece_kind(target)?, offerings)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    pub fn transfer_royal(&mut self, target_id: u32) -> Result<(), JsValue> {
        self.profile
            .transfer_royal(target_id)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    pub fn draw(&mut self, seed: u32) -> Result<String, JsValue> {
        let receipt = self.profile.draw(seed)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        Ok(serde_json::to_string(&receipt).expect("draw result is serializable"))
    }

    pub fn remove_prepared_piece(&mut self, cell: usize) -> Result<(), JsValue> {
        self.profile.remove_prepared_piece(base_board_position(cell)?)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    pub fn settle_expedition(&mut self, saved_run: &str) -> Result<String, JsValue> {
        let game = WebGame::decode_state(saved_run, Some("campaign"))
            .map_err(|message| JsValue::from_str(&message))?;
        let receipt = self.profile.settle_expedition(&game.game)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        Ok(serde_json::to_string(&receipt).expect("expedition receipt is serializable"))
    }

    pub fn developer_set_meta_currency(&mut self, amount: u32) {
        self.profile.developer_set_meta_currency(amount);
    }

    pub fn developer_add_discoveries(&mut self, piece_key: &str, count: u32) -> Result<(), JsValue> {
        self.profile.developer_add_discoveries(profile_piece_kind(piece_key)?, count)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    pub fn developer_add_lobby_piece(&mut self, piece_key: &str) -> Result<u32, JsValue> {
        self.profile
            .developer_add_lobby_piece(profile_piece_kind(piece_key)?)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    pub fn developer_remove_lobby_pieces(&mut self, ids: &[u32]) -> Result<(), JsValue> {
        self.profile
            .developer_remove_lobby_pieces(ids)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }
}

fn profile_piece_kind(key: &str) -> Result<u16, JsValue> {
    pieces::registry().definition_for_key(key).map(|piece| piece.kind)
        .ok_or_else(|| JsValue::from_str("등록되지 않은 기물입니다."))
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
pub fn playtest_preset_catalog() -> String {
    chesslayer::game::playtest_preset_catalog().to_string()
}

#[wasm_bindgen]
pub fn expedition_debug_catalog() -> String {
    chesslayer::game::expedition_debug_catalog().to_string()
}

#[wasm_bindgen]
pub fn expedition_debug_boss_lineup(seed: u32) -> String {
    serde_json::to_string(&encounters::generate_boss_lineup(seed))
        .expect("boss lineup is serializable")
}

#[wasm_bindgen]
pub fn expedition_total_floors() -> u32 {
    chesslayer::map::EXPEDITION_FLOORS
}

#[wasm_bindgen]
pub fn compendium() -> String {
    serde_json::to_string(&chesslayer::content::compendium::catalog())
        .expect("compendium is serializable")
}

#[wasm_bindgen]
pub fn piece_movement_preview(kind: u16, origin: usize, owner: u16) -> String {
    serde_json::to_string(&chesslayer::content::compendium::preview_at(kind, origin, owner))
        .expect("movement preview is serializable")
}

#[wasm_bindgen]
pub fn lobby_movement_preview(
    kind: u16,
    width: usize,
    height: usize,
    origin_file: usize,
    origin_rank: usize,
    targets_json: &str,
) -> String {
    let parsed: Vec<[usize; 2]> = serde_json::from_str(targets_json).unwrap_or_default();
    let targets: Vec<(usize, usize)> = parsed.into_iter().map(|[f, r]| (f, r)).collect();
    serde_json::to_string(&chesslayer::content::compendium::lobby_movement_at(
        kind,
        width,
        height,
        origin_file,
        origin_rank,
        &targets,
    ))
    .expect("lobby movement preview is serializable")
}

#[wasm_bindgen]
pub fn status_catalog() -> String {
    serde_json::to_string(chesslayer::content::compendium::statuses::STATUS_CATALOG)
        .expect("status catalog is serializable")
}

#[wasm_bindgen]
pub fn relic_catalog() -> String {
    serde_json::to_string(&chesslayer::content::compendium::relic_catalog())
        .expect("relic catalog is serializable")
}

#[wasm_bindgen]
pub fn encounter_status_catalog() -> String {
    serde_json::to_string(chesslayer::content::compendium::ENCOUNTER_STATUSES)
        .expect("encounter status catalog is serializable")
}

fn formation_pieces(lineup: &Encounter) -> Vec<serde_json::Value> {
    lineup
        .enemies
        .iter()
        .map(|piece| {
            let definition = pieces::registry().definition(piece.kind).expect("registered enemy piece");
            serde_json::json!({
                "id": piece.id, "kind": piece.kind, "key": definition.key, "name": definition.name,
                "cell": piece.position.rank * 8 + piece.position.file,
            })
        })
        .collect()
}

fn encounter_entries<'a>(
    definitions: impl Iterator<Item = &'a chesslayer::content::encounters::EncounterDefinition>,
    preview_occupied: Option<&[Position]>,
) -> Vec<serde_json::Value> {
    use chesslayer::content::encounters::{RoyalSelection, StartRule};
    use chesslayer::StatusId;
    definitions
        .map(|definition| {
            let lineup = definition.encounter();
            let random_royal = definition.royal_selection == RoyalSelection::UniformDeployed;
            let dungeon = dungeons::registry().dungeon_for_encounter_id(definition.id);
            let has_arbiter = dungeon.is_some_and(|d| d.settings.arbiter)
                || definition.has_start_rule(StartRule::Arbiter);
            let battle_statuses: &[StatusId] = if has_arbiter {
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
                    definition.deploy(&mut deployed, definition.tier.into(), occupied);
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
    let occupied: Vec<_> = chesslayer::game::starting_roster()
        .iter()
        .filter_map(|piece| piece.position)
        .collect();
    serde_json::Value::Array(encounter_entries(encounters::campaign_definitions(), Some(&occupied))).to_string()
}

#[wasm_bindgen]
pub fn simulator_catalog() -> String {
    let roster: Vec<_> = chesslayer::game::starting_roster()
        .iter()
        .map(|piece| {
            let definition = pieces::registry().definition(piece.kind).expect("registered starting piece");
            serde_json::json!({
                "id": piece.id, "kind": piece.kind, "key": definition.key,
                "name": definition.name, "cell": piece.origin.rank * 8 + piece.origin.file,
                "royal": piece.is_royal(),
            })
        })
        .collect();
    let mut encounters: Vec<_> = encounters::ENCOUNTERS.iter().collect();
    let mut seen_indices: std::collections::HashSet<_> =
        encounters.iter().map(|definition| definition.index).collect();
    for definition in dungeons::registry().all_encounters() {
        if seen_indices.insert(definition.index) {
            encounters.push(definition);
        }
    }
    serde_json::json!({
        "pieces": roster,
        "encounters": encounter_entries(encounters.into_iter(), None),
    }).to_string()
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
    pub fn set_mana(&mut self, amount: u32) {
        self.sandbox.set_mana(amount);
    }
}

fn parse_ability_id(id: &str) -> Result<ActiveAbilityId, JsValue> {
    serde_json::from_value(serde_json::Value::String(id.into()))
        .map_err(|_| JsValue::from_str("등록되지 않은 능력입니다."))
}

#[cfg(test)]
mod save_tests {
    mod events;
    use super::*;


    #[test]
    fn extended_debugger_operations_restore_with_the_node_checkpoint() {
        use chesslayer::content::pieces::PAWN;
        use serde_json::{json, Value};

        let catalog: Value = serde_json::from_str(&expedition_debug_catalog()).unwrap();
        assert_eq!(catalog["events"].as_array().unwrap().len(), 8);
        let item = catalog["items"][0]["id"].as_str().unwrap();
        let config = json!({
            "seed": 17, "floor": 1, "gold": 90,
            "inventory": { (item): 2 },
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
        let royal = live.game.battle.royal_id();
        debug(&mut live, json!({"type": "set_status", "id": royal, "status": "ward", "stacks": 1}));
        assert!(live.game.battle.has_ward(royal));
        debug(&mut live, json!({"type": "set_status", "id": royal, "status": "ward", "stacks": 0}));
        assert!(!live.game.battle.has_ward(royal));
        debug(&mut live, json!({"type": "set_resources", "gold": 19, "mana": 6, "inventory": { (item): 7 }}));
        assert_eq!(live.game.battle.mana(), Some(6));
        assert_eq!(live.game.inventory().quantity(item), 7);
        assert_eq!(live.snapshot(), WebGame::restore_state(&live.export_state()).unwrap().snapshot());

        debug(&mut live, json!({"type": "finish_battle", "victory": false}));
        assert_eq!(live.game.phase, chesslayer::game::RunPhase::Defeat);
        let revision = live.state_revision();
        assert_eq!(debug(&mut live, json!({"type": "restart_node"})), opening);
        assert_eq!(live.state_revision(), revision + 1);
        assert_eq!(live.game.inventory().quantity(item), 2);

        debug(&mut live, json!({"type": "finish_battle", "victory": true}));
        let id = live.game.reward_offers()[0].id;
        live.dispatch(&json!({"type": "claim_reward_offer", "id": id}).to_string()).unwrap();
        assert_eq!(live.game.inventory().quantity(item), 6);
        live.dispatch(r#"{"type":"continue_reward"}"#).unwrap();
        assert_eq!(live.game.phase, chesslayer::game::RunPhase::Victory);
        let mut restored = WebGame::restore_state(&live.export_state()).unwrap();
        assert_eq!(restored.snapshot(), live.snapshot());
        assert_eq!(debug(&mut restored, json!({"type": "restart_node"})), opening);
    }

    #[test]
    fn debugger_catalogs_report_the_full_piece_registry() {
        use chesslayer::content::pieces::{registry, NOVA_PHOENIX};
        use serde_json::Value;
        let pieces: Value = serde_json::from_str(&expedition_debug_piece_catalog()).unwrap();
        let pieces = pieces.as_array().unwrap();
        assert_eq!(pieces.len(), registry().battle_definitions().count());
        assert!(pieces.iter().any(|piece| piece["kind"] == NOVA_PHOENIX && piece["monopiece"] == true));
        let catalog: Value = serde_json::from_str(&expedition_debug_catalog()).unwrap();
        assert!(catalog["events"].as_array().unwrap().iter().any(|event| event["id"] == "ambush"));
        assert!(catalog["nodes"].as_array().unwrap().iter().any(|node| node == "event"));
        assert!(!catalog["relics"].as_array().unwrap().is_empty());
        let statuses: Value = serde_json::from_str(&expedition_debug_status_catalog()).unwrap();
        assert!(statuses.as_array().unwrap().iter().any(|status| status["id"] == "ward"
            && status["scope"] == "battle_only"));
    }

    #[test]
    fn expedition_restores_the_current_state() {
        let mut profile = WebProfile::new();
        profile.place_piece(1, 60).unwrap();
        profile.place_piece(2, 59).unwrap();
        let mut web = WebGame::start_expedition(29, &mut profile, None, None, None).unwrap();
        let snapshot: serde_json::Value = serde_json::from_str(&web.snapshot()).unwrap();
        assert_eq!(snapshot["expedition"]["floor"], 1);
        assert_eq!(snapshot["expedition"]["total_floors"], expedition_total_floors());
        let node = web.game.available_nodes()[0];
        let command = serde_json::json!({"type": "select_node", "id": node});
        web.dispatch(&command.to_string()).unwrap();
        let serialized = web.export_state();
        let restored = WebGame::restore_state(&serialized).unwrap();
        assert_eq!(restored.snapshot(), web.snapshot());

    }

    #[test]
    fn campaign_compendium_exports_plain_and_monopiece_formations() {
        use chesslayer::content::encounters::encounter_definition;
        use serde_json::{json, Value};

        let entries: Vec<Value> = serde_json::from_str(&encounter_catalog()).unwrap();
        assert_eq!(entries.len(), 8 + 16 + 17);
        for (floor, prefix, expected_tiers) in [
            (2, "plain-2F-", [5, 10, 1]),
            (3, "mono-3F-", [8, 8, 1]),
        ] {
            let mut tiers = [0; 3];
            for entry in entries.iter().filter(|entry| entry["floor"] == floor) {
                let index = entry["index"].as_u64().unwrap() as usize;
                let definition = encounter_definition(index).unwrap();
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
                    "pieces": formation_pieces(&definition.encounter()),
                    "royal_id": definition.royal_id,
                    "additional_royal_ids": definition.additional_royal_ids,
                }]));
            }
            assert_eq!(tiers, expected_tiers);
        }
        assert!(entries.iter().all(|entry| entry["final"] == false));
        assert!(entries.iter().all(|entry| entry.get("beta").is_none()
            && !entry["id"].as_str().unwrap().starts_with("beta-")));
        let statuses: Vec<Value> = serde_json::from_str(&encounter_status_catalog()).unwrap();
        assert!(statuses.iter().any(|status| status["kind"] == "arbiter"
            && status["name"] == "아비터" && status["effect"].as_str().unwrap().contains("후속 효과")));
    }

    #[test]
    fn registered_simulator_handles_round_trip_with_the_original_lineups() {
        use chesslayer::content::encounters::{simulator_definition, ENCOUNTERS};
        use serde_json::{json, Value};

        let catalog: Value = serde_json::from_str(&simulator_catalog()).unwrap();
        let entries = catalog["encounters"].as_array().unwrap();
        assert_eq!(entries.len(), ENCOUNTERS.len());
        assert!(simulator_definition(1006).is_none());
        for (index, suffix, campaign_index) in [
            (1000, "N02", 54), (1001, "B01", 62), (1002, "N01", 53),
            (1003, "N03", 55), (1004, "N04", 56), (1005, "N05", 57),
            (1007, "E02", 59), (1008, "E03", 60), (1009, "E04", 61),
        ] {
            let definition = simulator_definition(index).unwrap();
            assert_eq!((definition.index, definition.floor), (index, 1));
            assert_eq!(definition.id, format!("beta-1F-{suffix}"));
            assert_eq!(definition.placements, chesslayer::content::encounters::encounter_definition(campaign_index).unwrap().placements);
            assert_eq!(definition.royal_id, chesslayer::content::encounters::encounter_definition(campaign_index).unwrap().royal_id);
            let config = json!({
                "seed": 19, "encounter": index,
                "relics": [], "upgrades": []
            });
            let game = WebGame::start_simulator(&config.to_string()).unwrap();
            let resumed = WebGame::restore_state(&game.export_state()).unwrap();
            assert_eq!(resumed.snapshot(), game.snapshot());
        }
    }

    #[test]
    fn battle_search_matches_live_recommendation_and_next_snapshot() {
        let mut web = WebGame::start_simulator(r#"{"seed":19,"encounter":22,"relics":[],"upgrades":[]}"#).unwrap();
        let opened = web.snapshot();
        assert_eq!(WebGame::restore_state(&web.export_state()).unwrap().snapshot(), opened);
        let before: serde_json::Value = serde_json::from_str(&opened).unwrap();
        assert!(before.get("checkpoint").is_none());
        assert!(before.get("rng").is_none());
        for board in ["pieces", "next_battle_pieces"] {
            let pieces = before[board].as_array().unwrap();
            assert!(!pieces.is_empty());
            for piece in pieces {
                let stats = piece["stats"].as_object().unwrap();
                for field in ["score_bonus", "score_multiplier", "temporary_health", "temporary_attack", "dies_next_turn"] {
                    assert!(!stats.contains_key(field), "{board} exposes {field}");
                }
            }
        }
        let revision = web.state_revision();
        let ended = web.dispatch(r#"{"type":"end_turn"}"#).unwrap();
        assert_eq!(web.state_revision(), revision + 1);
        let after: serde_json::Value = serde_json::from_str(&ended).unwrap();
        assert!(before.get("enemy_intents").is_none());
        assert!(after.get("enemy_intents").is_none());

        let mut restored = WebGame::restore_state(&web.export_state()).unwrap();
        assert_ne!(restored.session_id(), web.session_id());
        assert_eq!(restored.state_revision(), 0);
        assert_eq!(restored.snapshot(), ended);

        let request_id = u64::MAX;
        let request = web.battle_search_request(request_id).unwrap();
        let response = recommend_battle_search(&request).unwrap();
        let response: chesslayer::save::BattleSearchResponse = serde_json::from_str(&response).unwrap();
        assert_eq!(response.ticket, SearchTicket {
            session_id: web.session_id(),
            revision: web.state_revision(),
            request_id,
        });
        let recommendation = serde_json::to_string(&response.recommendation.unwrap()).unwrap();
        assert_eq!(recommendation, web.recommend_enemy_battle().unwrap());
        assert_eq!(web.snapshot(), ended);

        let live = web.dispatch(r#"{"type":"enemy_step"}"#).unwrap();
        assert_ne!(response.ticket.revision, web.state_revision());
        let loaded = restored.dispatch(&recommendation).unwrap();
        let without_undo = |snapshot: &str| {
            let mut snapshot: serde_json::Value = serde_json::from_str(snapshot).unwrap();
            snapshot.as_object_mut().unwrap().remove("can_undo");
            snapshot
        };
        assert_eq!(without_undo(&loaded), without_undo(&live));
        assert_eq!(restored.export_state(), web.export_state());
    }

    #[test]
    fn battle_restores_advance_revision_and_keep_session_settings() {
        let mut game = WebGame::start_expedition_debugger(r#"{"seed":41,"floor":1,"gold":90}"#).unwrap();
        game.debug_enter_node("combat", Some(0)).unwrap();
        let opening = game.export_state();
        let session_id = game.session_id();
        let movement = game.game.snapshot().moves.into_iter().find(|m| m.promotion.is_none()).unwrap();
        let command = serde_json::json!({"type":"move", "from":movement.from, "to":movement.to});
        game.dispatch(&command.to_string()).unwrap();
        let restored = WebGame::restore_slot(&game.export_state(), "debugger").unwrap();
        assert!(game.game.snapshot().can_undo);
        assert!(!restored.game.snapshot().can_undo);
        assert_eq!(restored.export_state(), game.export_state());

        let revision = game.state_revision();
        game.dispatch(r#"{"type":"undo_battle_action"}"#).unwrap();
        assert_eq!(game.state_revision(), revision + 1);
        assert_eq!(game.export_state(), opening);

        game.debug_finish_battle(false).unwrap();
        assert!(game.game.snapshot().can_retry_battle);
        let restored = WebGame::restore_state(&game.export_state()).unwrap();
        assert!(!restored.game.snapshot().can_retry_battle);
        let revision = game.state_revision();
        game.dispatch(r#"{"type":"retry_battle"}"#).unwrap();
        assert_eq!(game.state_revision(), revision + 1);
        assert_eq!(game.session_id(), session_id);
        assert!(game.developer_mode && game.debugger);
        assert_eq!(game.export_state(), opening);
    }

    #[test]
    fn web_profile_round_trips_preparation_and_settles_once() {
        use serde_json::Value;

        let mut profile = WebProfile::new();
        profile.developer_set_meta_currency(200);
        profile.developer_add_discoveries("pawn", 3).unwrap();
        profile.place_piece(1, 60).unwrap();
        profile.place_piece(2, 59).unwrap();
        let pawn = profile.craft("pawn").unwrap();
        profile.place_piece(pawn, 48).unwrap();
        let draw: Value = serde_json::from_str(&profile.draw(9).unwrap()).unwrap();
        assert_ne!(draw["id"], pawn);

        let mut profile = WebProfile::restore_state(&profile.export_state()).unwrap();
        let mut game = WebGame::start_expedition(19, &mut profile, Some("web-meta".into()), None, None).unwrap();
        let snapshot: Value = serde_json::from_str(&profile.snapshot()).unwrap();
        assert_eq!(snapshot["starting_position"].as_array().unwrap().len(), 2);
        assert_eq!(snapshot["next_draw_price"], 80);
        assert_eq!(game.game.battle.player_pieces().len(), 3);
        assert!(snapshot["lobby_inventory"].as_array().unwrap().iter().any(|p| p["id"] == draw["id"]));
        assert!(snapshot["lobby_inventory"].as_array().unwrap().iter().all(|p| p["id"] != pawn));

        game.dispatch(r#"{"type":"abandon_expedition"}"#).unwrap();
        let result = profile.settle_expedition(&game.export_state()).unwrap();
        let receipt: Value = serde_json::from_str(&result).unwrap();
        assert_eq!(receipt["reward"]["abandoned"], true);
        assert_eq!(receipt["reward"]["abandon_penalty"], 20);
        assert_eq!(receipt["reward"]["total"], 0);
        let saved = profile.export_state();
        let mut profile = WebProfile::restore_state(&saved).unwrap();
        assert_eq!(profile.settle_expedition(&game.export_state()).unwrap(), result);
        assert_eq!(profile.export_state(), saved);
    }

    #[test]
    fn training_catalogs_report_arbiter_for_registered_encounters() {
        use serde_json::{json, Value};

        let entries: Vec<Value> = serde_json::from_str(&encounter_catalog()).unwrap();
        for entry in &entries {
            let expected = if entry["floor"] == 2 {
                json!(["arbiter"])
            } else {
                json!([])
            };
            assert_eq!(
                entry["battle_statuses"], expected,
                "encounter_catalog mismatch for {:?}",
                entry["id"]
            );
        }

        let sim: Value = serde_json::from_str(&simulator_catalog()).unwrap();
        for entry in sim["encounters"].as_array().unwrap() {
            if let Some(training) = entries.iter().find(|training| training["index"] == entry["index"]) {
                assert_eq!(
                    entry["battle_statuses"], training["battle_statuses"],
                    "simulator_catalog mismatch for {:?}",
                    entry["id"]
                );
            }
        }
    }

}
