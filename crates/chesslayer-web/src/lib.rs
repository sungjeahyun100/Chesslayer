use chesslayer::game::{
    Command, DebugResources, ExpeditionDebugConfig, ExpeditionDebugOp, Game, SimulatorConfig,
};
use chesslayer::map::NodeKind;
use chesslayer::content::{dungeons, encounters, pieces};
use chesslayer::profile::{
    AcquisitionSource, ClearRewardPolicy, ContractExchangeRates, ContractKind, FormationPolicy,
    PermanentRewardGrant, PieceGrant, Profile, ProfileCurrencies,
};
use chesslayer::{ActiveAbilityId, Encounter, Position, RandomAbilityId};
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
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32) -> Result<WebGame, JsValue> {
        Self::start_dungeon(seed, dungeons::OPENING_ID)
    }

    pub fn start_dungeon(seed: u32, dungeon_id: &str) -> Result<WebGame, JsValue> {
        let game = Game::new_dungeon(seed, dungeon_id).map_err(|e| JsValue::from_str(&e))?;
        Ok(Self::with_game(game, false))
    }

    pub fn start_dungeon_with_profile(
        seed: u32,
        dungeon_id: &str,
        profile: &WebProfile,
        expedition_id: Option<String>,
    ) -> Result<WebGame, JsValue> {
        let game = Game::new_dungeon_with_profile(
            seed,
            dungeon_id,
            &profile.profile,
            expedition_id,
        )
        .map_err(|e| JsValue::from_str(&e))?;
        Ok(Self::with_game(game, false))
    }

    pub fn start_chronicle(seed: u32) -> Result<WebGame, JsValue> {
        let game = Game::new_chronicle(seed).map_err(|e| JsValue::from_str(&e))?;
        Ok(Self::with_game(game, false))
    }

    pub fn start_chronicle_with_profile(
        seed: u32,
        profile: &WebProfile,
        expedition_id: Option<String>,
        ascension: Option<u8>,
        developer_mode: Option<bool>,
    ) -> Result<WebGame, JsValue> {
        let game = Game::new_chronicle_with_profile(
            seed, &profile.profile, expedition_id, ascension.unwrap_or_default(),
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

    pub fn use_join_contract(
        &mut self,
        owned_piece_id: u64,
        cell: usize,
        request_id: Option<String>,
    ) -> Result<String, JsValue> {
        let target = base_board_position(cell)?;
        self.profile
            .use_join_contract(
                owned_piece_id,
                target,
                &FormationPolicy::default(),
                request_id.as_deref(),
            )
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(self.snapshot())
    }

    pub fn use_position_swap(
        &mut self,
        from_cell: usize,
        to_cell: usize,
        request_id: Option<String>,
    ) -> Result<String, JsValue> {
        let from = base_board_position(from_cell)?;
        let to = base_board_position(to_cell)?;
        self.profile
            .use_position_swap(from, to, &FormationPolicy::default(), request_id.as_deref())
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(self.snapshot())
    }

    pub fn return_starting_piece(
        &mut self,
        cell: usize,
        request_id: Option<String>,
    ) -> Result<String, JsValue> {
        let position = base_board_position(cell)?;
        self.profile
            .return_starting_piece(position, request_id.as_deref())
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(self.snapshot())
    }

    pub fn apply_reward_grant(&mut self, grant_json: &str) -> Result<String, JsValue> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct GrantPieceInput {
            key: String,
            #[serde(default)]
            random_abilities: Vec<String>,
            #[serde(default)]
            source: Option<AcquisitionSource>,
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct RewardGrantInput {
            grant_id: String,
            #[serde(default)]
            pieces: Vec<GrantPieceInput>,
            #[serde(default)]
            join_shards: u32,
            #[serde(default)]
            position_shards: u32,
            #[serde(default)]
            join_contracts: u32,
            #[serde(default)]
            position_swaps: u32,
        }

        let input: RewardGrantInput = serde_json::from_str(grant_json)
            .map_err(|err| JsValue::from_str(&format!("보상 지급 요청을 읽을 수 없습니다: {err}")))?;
        let registry = pieces::registry();
        let mut pieces = Vec::with_capacity(input.pieces.len());
        for entry in input.pieces {
            let def = registry
                .definition_for_key(&entry.key)
                .ok_or_else(|| JsValue::from_str(&format!("등록되지 않은 기물입니다: {}", entry.key)))?;
            let mut random_abilities = Vec::with_capacity(entry.random_abilities.len());
            for key in entry.random_abilities {
                let ability = RandomAbilityId::from_key(&key).ok_or_else(|| {
                    JsValue::from_str(&format!("등록되지 않은 랜덤 특수능력입니다: {key}"))
                })?;
                random_abilities.push(ability);
            }
            pieces.push(PieceGrant {
                kind: def.kind,
                random_abilities,
                source: entry.source,
            });
        }
        let receipt = self
            .profile
            .apply_reward_grant(PermanentRewardGrant {
                grant_id: input.grant_id,
                pieces,
                join_shards: input.join_shards,
                position_shards: input.position_shards,
                join_contracts: input.join_contracts,
                position_swaps: input.position_swaps,
            })
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(serde_json::to_string(&receipt).expect("settlement receipt is serializable"))
    }

    pub fn register_owned_piece(&mut self, piece_key: &str) -> Result<String, JsValue> {
        let def = pieces::registry()
            .definition_for_key(piece_key)
            .ok_or_else(|| JsValue::from_str(&format!("등록되지 않은 기물입니다: {piece_key}")))?;
        self.profile
            .register_owned_piece(def.kind, None)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(self.snapshot())
    }

    pub fn prepare_clear_reward(&mut self, game: &WebGame) -> Result<String, JsValue> {
        self.profile
            .prepare_clear_reward_from_game(&game.game, &ClearRewardPolicy::default())
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(self.snapshot())
    }

    pub fn claim_clear_reward(
        &mut self,
        expedition_id: &str,
        source_piece_id: u32,
    ) -> Result<String, JsValue> {
        let owned_piece_id = self
            .profile
            .claim_clear_reward(expedition_id, source_piece_id)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        let payload = serde_json::json!({
            "owned_piece_id": owned_piece_id,
            "snapshot": self.profile.snapshot(),
        });
        Ok(payload.to_string())
    }

    pub fn reroll_random_abilities(
        &mut self,
        target_piece_id: u64,
        sacrifice_piece_ids_json: &str,
        seed: Option<u32>,
        request_id: Option<String>,
    ) -> Result<String, JsValue> {
        let sacrifice_ids: Vec<u64> = serde_json::from_str(sacrifice_piece_ids_json)
            .map_err(|err| JsValue::from_str(&format!("제물 기물 목록을 읽을 수 없습니다: {err}")))?;
        let resolved_seed = seed.unwrap_or_else(|| {
            let mut acc = (self.profile.revision() as u32).wrapping_mul(0x9e37_79b9)
                ^ target_piece_id as u32;
            for (idx, id) in sacrifice_ids.iter().enumerate() {
                acc ^= (*id as u32).wrapping_add((idx as u32) << 16);
            }
            acc
        });
        let result = self
            .profile
            .reroll_random_abilities(
                target_piece_id,
                &sacrifice_ids,
                resolved_seed,
                request_id.as_deref(),
            )
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(serde_json::json!({
            "result": result,
            "snapshot": self.profile.snapshot(),
        })
        .to_string())
    }

    pub fn sacrifice_piece(
        &mut self,
        owned_piece_id: u64,
        request_id: Option<String>,
    ) -> Result<String, JsValue> {
        let result = self
            .profile
            .sacrifice_piece(owned_piece_id, request_id.as_deref())
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        let payload = serde_json::json!({
            "result": result,
            "snapshot": self.profile.snapshot(),
        });
        Ok(payload.to_string())
    }

    pub fn exchange_shards_for_contract(
        &mut self,
        contract_kind: &str,
        request_id: Option<String>,
    ) -> Result<String, JsValue> {
        let contract = match contract_kind {
            "join_contract" => ContractKind::JoinContract,
            "position_contract" => ContractKind::PositionContract,
            _ => return Err(JsValue::from_str("알 수 없는 계약서 종류입니다.")),
        };
        let result = self
            .profile
            .exchange_shards_for_contract(
                contract,
                &ContractExchangeRates::default(),
                request_id.as_deref(),
            )
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        let payload = serde_json::json!({
            "result": result,
            "snapshot": self.profile.snapshot(),
        });
        Ok(payload.to_string())
    }

    pub fn enhance_piece(
        &mut self,
        target_piece_id: u64,
        target_kind: u16,
        material_piece_ids_json: &str,
        seed: Option<u32>,
        request_id: Option<String>,
    ) -> Result<String, JsValue> {
        let material_ids: Vec<u64> = serde_json::from_str(material_piece_ids_json)
            .map_err(|err| JsValue::from_str(&format!("강화 재료 목록을 읽을 수 없습니다: {err}")))?;
        let resolved_seed = seed.unwrap_or_else(|| {
            let mut acc = (self.profile.revision() as u32)
                .wrapping_mul(0x9e37_79b9)
                ^ (target_piece_id as u32)
                ^ u32::from(target_kind);
            for (idx, id) in material_ids.iter().enumerate() {
                acc ^= (*id as u32).wrapping_add((idx as u32) << 16);
            }
            acc
        });
        let result = self
            .profile
            .enhance_piece(
                target_piece_id,
                target_kind,
                &material_ids,
                resolved_seed,
                request_id.as_deref(),
            )
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        let payload = serde_json::json!({
            "result": result,
            "snapshot": self.profile.snapshot(),
        });
        Ok(payload.to_string())
    }

    pub fn developer_set_currencies(
        &mut self,
        join_contracts: u32,
        position_swaps: u32,
        join_shards: u32,
        position_shards: u32,
    ) -> String {
        self.profile.developer_set_currencies(ProfileCurrencies {
            join_shards,
            position_shards,
            join_contracts,
            position_swaps,
        });
        self.snapshot()
    }

    pub fn developer_add_owned_pieces(
        &mut self,
        piece_key: &str,
        count: u32,
    ) -> Result<String, JsValue> {
        if count == 0 || count > 64 {
            return Err(JsValue::from_str("추가 수량은 1~64 사이여야 합니다."));
        }
        let def = pieces::registry()
            .definition_for_key(piece_key)
            .ok_or_else(|| JsValue::from_str(&format!("등록되지 않은 기물입니다: {piece_key}")))?;
        for _ in 0..count {
            self.profile
                .register_owned_piece(def.kind, None)
                .map_err(|err| JsValue::from_str(&err.to_string()))?;
        }
        Ok(self.snapshot())
    }

    pub fn developer_return_starting_piece(&mut self, cell: usize) -> Result<String, JsValue> {
        let position = base_board_position(cell)?;
        self.profile
            .developer_return_starting_piece(position)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(self.snapshot())
    }

    pub fn developer_remove_starting_piece(&mut self, cell: usize) -> Result<String, JsValue> {
        let position = base_board_position(cell)?;
        self.profile
            .developer_remove_starting_piece(position)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(self.snapshot())
    }

    pub fn developer_remove_owned_piece(&mut self, owned_piece_id: u64) -> Result<String, JsValue> {
        self.profile
            .developer_remove_owned_piece(owned_piece_id)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(self.snapshot())
    }

    pub fn developer_clear_inventory(&mut self) -> String {
        self.profile.developer_clear_inventory();
        self.snapshot()
    }

    pub fn developer_clear_starting_position(&mut self) -> String {
        self.profile.developer_clear_starting_position();
        self.snapshot()
    }

    pub fn developer_delete_starting_pieces(&mut self) -> String {
        self.profile.developer_delete_starting_pieces();
        self.snapshot()
    }

    pub fn developer_reset_starting_position(&mut self) -> String {
        self.profile.developer_reset_starting_position();
        self.snapshot()
    }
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
pub fn expedition_debug_catalog() -> String {
    chesslayer::game::expedition_debug_catalog().to_string()
}

#[wasm_bindgen]
pub fn dungeon_catalog() -> String {
    serde_json::to_string(&dungeons::catalog()).expect("dungeon catalog is serializable")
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
                "dungeon_id": dungeon.map(|d| d.id),
                "dungeon_name": dungeon.map(|d| d.name),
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
    fn dungeon_and_chronicle_restore_the_current_state() {
        let mut web = WebGame::start_dungeon(29, dungeons::POLY_ID).unwrap();
        let node = web.game.available_nodes()[0];
        let command = serde_json::json!({"type": "select_node", "id": node});
        web.dispatch(&command.to_string()).unwrap();
        let serialized = web.export_state();
        let restored = WebGame::restore_state(&serialized).unwrap();
        assert_eq!(restored.snapshot(), web.snapshot());

        let chronicle = WebGame::start_chronicle(29).unwrap();
        let snapshot: serde_json::Value = serde_json::from_str(&chronicle.snapshot()).unwrap();
        assert_eq!(snapshot["expedition"]["kind"], "chronicle");
        assert_eq!(snapshot["expedition"]["total_floors"], 3);
        let restored_chronicle = WebGame::restore_state(&chronicle.export_state()).unwrap();
        assert_eq!(restored_chronicle.snapshot(), chronicle.snapshot());

        let catalog: serde_json::Value = serde_json::from_str(&dungeon_catalog()).unwrap();
        assert_eq!(catalog["dungeons"].as_array().unwrap().len(), 3);
        assert_eq!(catalog["chronicle"]["dungeon_ids"], serde_json::json!(["opening", "poly", "mono"]));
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
    fn web_profile_api_round_trips_and_connects_to_expedition() {
        use serde_json::{json, Value};

        let mut profile = WebProfile::new();
        let initial: Value = serde_json::from_str(&profile.snapshot()).unwrap();
        assert_eq!(initial["starting_position"].as_array().unwrap().len(), 2);

        profile
            .apply_reward_grant(
                &json!({
                    "grant_id": "web-grant-1",
                    "pieces": [{"key": "knight", "random_abilities": ["max_mana_plus_1"], "source": {"type": "grant", "label": "테스트"}}],
                    "join_shards": 10,
                    "position_shards": 5,
                    "join_contracts": 1,
                    "position_swaps": 1
                })
                .to_string(),
            )
            .unwrap();
        let granted_val: Value = serde_json::from_str(&profile.snapshot()).unwrap();
        let knight_id = granted_val["inventory"][0]["id"].as_u64().unwrap();
        assert_eq!(granted_val["inventory"][0]["random_abilities"][0]["key"], "max_mana_plus_1");
        assert_eq!(granted_val["currencies"]["join_shards"], 10);
        assert_eq!(granted_val["currencies"]["position_shards"], 5);

        // Invalid out-of-bounds join and duplicate grant must fail on inner Profile without touching state.
        let policy = chesslayer::profile::FormationPolicy::default();
        assert!(profile
            .profile
            .use_join_contract(
                knight_id,
                chesslayer::Position::new(8, 0),
                &policy,
                Some("bad-join"),
            )
            .is_err());
        assert!(profile
            .profile
            .apply_reward_grant(chesslayer::profile::PermanentRewardGrant {
                grant_id: " web-grant-1 ".into(),
                pieces: vec![],
                join_shards: 0,
                position_shards: 0,
                join_contracts: 1,
                position_swaps: 0,
            })
            .is_err());

        // Join knight at B1 (cell 57) and swap Queen from D1 (cell 59) to D2 (cell 51).
        profile
            .use_join_contract(knight_id, 57, Some("join-knight".into()))
            .unwrap();
        assert!(profile
            .profile
            .use_join_contract(
                knight_id,
                chesslayer::Position::new(2, 7),
                &policy,
                Some(" join-knight "),
            )
            .is_err());
        profile
            .use_position_swap(59, 51, Some("swap-queen".into()))
            .unwrap();

        let saved = profile.export_state();
        let restored = WebProfile::restore_state(&saved).unwrap();
        assert_eq!(restored.snapshot(), profile.snapshot());

        let game = WebGame::start_dungeon_with_profile(
            17,
            dungeons::OPENING_ID,
            &restored,
            Some("web-exp-1".into()),
        )
        .unwrap();
        let game_snap: Value = serde_json::from_str(&game.snapshot()).unwrap();
        assert_eq!(game_snap["next_battle_pieces"].as_array().unwrap().len(), 3);
        let summary: Value = serde_json::from_str(&game.expedition_summary()).unwrap();
        assert_eq!(summary["expedition_id"], "web-exp-1");
        assert_eq!(summary["dungeon_ids"], json!([dungeons::OPENING_ID]));

        let chronicle = WebGame::start_chronicle_with_profile(
            17,
            &restored,
            Some("web-chronicle-1".into()),
            None,
            None,
        )
        .unwrap();
        let c_snap: Value = serde_json::from_str(&chronicle.snapshot()).unwrap();
        assert_eq!(c_snap["next_battle_pieces"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn web_profile_prepares_and_claims_clear_reward_once() {
        use chesslayer::map::NodeKind;
        use serde_json::Value;

        let mut profile = WebProfile::new();
        let mut game = WebGame::start_dungeon_with_profile(
            41,
            dungeons::OPENING_ID,
            &profile,
            Some("web-clear-exp".into()),
        )
        .unwrap();
        let boss_encounter = game
            .game
            .map
            .nodes
            .iter()
            .find(|node| node.kind == NodeKind::Boss)
            .and_then(|node| node.encounter);
        game.game
            .debug_enter_node(NodeKind::Boss, boss_encounter)
            .unwrap();
        game.game.debug_finish_battle(chesslayer::PLAYER).unwrap();
        game.game.dispatch(Command::ContinueReward).unwrap();

        let snap_json = profile.prepare_clear_reward(&game).unwrap();
        let snap: Value = serde_json::from_str(&snap_json).unwrap();
        let candidates = snap["pending_clear_reward"]["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 2); // Default Queen + King
        let chosen_source_id = candidates[0]["source_piece_id"].as_u64().unwrap() as u32;

        let claim_json = profile
            .claim_clear_reward("web-clear-exp", chosen_source_id)
            .unwrap();
        let claim: Value = serde_json::from_str(&claim_json).unwrap();
        let owned_id = claim["owned_piece_id"].as_u64().unwrap();
        assert_eq!(claim["snapshot"]["inventory"].as_array().unwrap().len(), 1);
        assert_eq!(claim["snapshot"]["inventory"][0]["id"].as_u64(), Some(owned_id));
        assert_eq!(claim["snapshot"]["pending_clear_reward"]["claimed"], true);

        // Reload and verify prepare_clear_reward keeps claimed state and re-claim fails.
        let mut restored = WebProfile::restore_state(&profile.export_state()).unwrap();
        let restored_snap: Value =
            serde_json::from_str(&restored.prepare_clear_reward(&game).unwrap()).unwrap();
        assert_eq!(restored_snap["pending_clear_reward"]["claimed"], true);
        assert!(restored
            .profile
            .claim_clear_reward("web-clear-exp", chosen_source_id)
            .is_err());
    }

    #[test]
    fn web_profile_sacrifices_piece_and_exchanges_contracts() {
        use serde_json::{json, Value};

        let mut profile = WebProfile::new();
        profile
            .apply_reward_grant(
                &json!({
                    "grant_id": "web-sac-grant",
                    "pieces": [{"key": "queen"}],
                    "join_shards": 50,
                    "position_shards": 30
                })
                .to_string(),
            )
            .unwrap();
        let snap: Value = serde_json::from_str(&profile.snapshot()).unwrap();
        assert_eq!(snap["exchange_rates"]["join_contract_cost"], 50);
        assert_eq!(snap["exchange_rates"]["position_contract_cost"], 30);
        let queen_id = snap["inventory"][0]["id"].as_u64().unwrap();

        let sac_payload: Value = serde_json::from_str(
            &profile
                .sacrifice_piece(queen_id, Some("web-sac-1".into()))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(sac_payload["result"]["sacrificed_piece_id"], queen_id);
        assert_eq!(sac_payload["result"]["shard_amount"], 9);
        assert_eq!(sac_payload["snapshot"]["inventory"].as_array().unwrap().len(), 0);

        let ex1: Value = serde_json::from_str(
            &profile
                .exchange_shards_for_contract("join_contract", Some("web-ex-1".into()))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(ex1["result"]["shards_spent"], 50);
        assert_eq!(ex1["snapshot"]["currencies"]["join_contracts"], 1);

        let ex2: Value = serde_json::from_str(
            &profile
                .exchange_shards_for_contract("position_contract", Some("web-ex-2".into()))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(ex2["result"]["shards_spent"], 30);
        assert_eq!(ex2["snapshot"]["currencies"]["position_swaps"], 1);
    }

    #[test]
    fn web_profile_enhances_piece_and_updates_snapshot() {
        use serde_json::{json, Value};

        let mut profile = WebProfile::new();
        profile
            .apply_reward_grant(
                &json!({
                    "grant_id": "web-enh-grant",
                    "pieces": [
                        {"key": "knight"},
                        {"key": "queen"},
                        {"key": "queen"},
                        {"key": "queen"}
                    ]
                })
                .to_string(),
            )
            .unwrap();
        let snap: Value = serde_json::from_str(&profile.snapshot()).unwrap();
        assert_eq!(snap["enhancement_enabled"], true);
        assert!(!snap["upgrade_paths"].as_array().unwrap().is_empty());

        let inv = snap["inventory"].as_array().unwrap();
        let knight_id = inv[0]["id"].as_u64().unwrap();
        let mat_ids: Vec<u64> = inv[1..4].iter().map(|p| p["id"].as_u64().unwrap()).collect();
        let knightrider_kind = chesslayer::content::pieces::KNIGHTRIDER;

        let mat_ids_json = serde_json::to_string(&mat_ids).unwrap();
        let winning_seed = (0u32..500)
            .find(|&s| {
                let mut probe = WebProfile::restore_state(&profile.export_state()).unwrap();
                let payload: Value = serde_json::from_str(
                    &probe
                        .enhance_piece(knight_id, knightrider_kind, &mat_ids_json, Some(s), None)
                        .unwrap(),
                )
                .unwrap();
                payload["result"]["succeeded"] == true
            })
            .expect("a seed should succeed at 27%");

        let enh_payload: Value = serde_json::from_str(
            &profile
                .enhance_piece(
                    knight_id,
                    knightrider_kind,
                    &mat_ids_json,
                    Some(winning_seed),
                    Some("web-enh-1".into()),
                )
                .unwrap(),
        )
        .unwrap();
        assert_eq!(enh_payload["result"]["succeeded"], true);
        assert_eq!(enh_payload["result"]["chance_percent"], 54);
        assert_eq!(enh_payload["snapshot"]["inventory"].as_array().unwrap().len(), 1);
        assert_eq!(
            enh_payload["snapshot"]["inventory"][0]["kind"],
            knightrider_kind
        );
        assert_eq!(
            enh_payload["snapshot"]["inventory"][0]["random_abilities"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn catalogs_report_arbiter_from_dungeon_settings() {
        use serde_json::{json, Value};

        let entries: Vec<Value> = serde_json::from_str(&encounter_catalog()).unwrap();
        for entry in &entries {
            let expected = if entry["dungeon_id"] == dungeons::POLY_ID {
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
            let dungeon_id = entry["dungeon_id"].as_str();
            if matches!(
                dungeon_id,
                Some(dungeons::OPENING_ID) | Some(dungeons::POLY_ID) | Some(dungeons::MONO_ID)
            ) {
                let expected = if dungeon_id == Some(dungeons::POLY_ID) {
                    json!(["arbiter"])
                } else {
                    json!([])
                };
                assert_eq!(
                    entry["battle_statuses"], expected,
                    "simulator_catalog mismatch for {:?}",
                    entry["id"]
                );
            }
        }
    }

}
