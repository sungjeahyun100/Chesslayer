use chesslayer::game::{Command, ExpeditionDebugConfig, ExpeditionDebugOp, Game, Progress, RunMode, SimulatorConfig};
use chesslayer::map::NodeKind;
use chesslayer::modes;
use chesslayer::{ActiveAbilityId, Encounter, PlayerMovement, Position};
use chesslayer::save::{BattleSearchRequest, GameSave, SaveError, SearchTicket, SessionSave};
use serde::Serialize;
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
        let game = Game::new_run_with_mode(game_mode, seed, floor, progress, mode)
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

    pub fn export_state(&self) -> String {
        serde_json::to_string(&self.game.export_state()).expect("game state is serializable")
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
            Some("campaign") => matches!(session, SessionSave::Run) && state.current.mode == RunMode::Campaign,
            Some("endless") => matches!(session, SessionSave::Run) && state.current.mode == RunMode::Endless,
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
        SaveError::MissingDefinition { ref registry, .. } if registry == "modes" => {
            "저장된 원정의 부대가 현재 게임과 호환되지 않습니다. 새 원정을 시작하세요.".into()
        }
        _ => "저장된 원정을 읽을 수 없습니다. 저장 데이터가 손상되었을 수 있습니다.".into(),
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
                PlayerMovement::Mana(_) | PlayerMovement::ManaByKind(_) => {
                    Some("마나로 이동 · 수동 턴 종료")
                }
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

    use chesslayer::content::Relic;
    use chesslayer::game::CampaignRoute;

    #[test]
    fn extended_debugger_operations_restore_with_the_node_checkpoint() {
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
        assert_eq!(live.game.mode_state().unwrap()["debug_example"], 1);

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
    fn automatic_campaign_restores_the_selected_catalog_length_and_current_state() {
        let original = modes::definition("avenger").unwrap().encounters().len();
        let mut web = WebGame::start_game_mode("avenger", 29, 2, "{}", "campaign").unwrap();
        let node = web.game.available_nodes()[0];
        let command = serde_json::json!({"type": "select_node", "id": node});
        web.dispatch(&command.to_string()).unwrap();
        let serialized = web.export_state();
        let value: serde_json::Value = serde_json::from_str(&serialized).unwrap();
        assert_eq!(value["current"]["campaign_route"]["data"]["encounter_count"], original);
        let restored = WebGame::restore_state(&serialized).unwrap();
        assert_eq!(restored.game.campaign_route(), CampaignRoute::Automatic { encounter_count: original });
        assert_eq!(restored.snapshot(), web.snapshot());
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
                web = WebGame::restore_state(&web.export_state()).unwrap();
                assert_eq!(web.snapshot(), partial);
                assert_eq!(web.game.snapshot().event.unwrap().burn.unwrap().remaining, 1);
                choose(&mut web, "2");
            }
            let resolved = web.snapshot();
            web = WebGame::restore_state(&web.export_state()).unwrap();
            assert_eq!(web.snapshot(), resolved);
            assert_eq!(web.game.snapshot().event.unwrap().stage, EventStage::Resolved);
            choose(&mut web, "continue");
            assert_eq!(web.game.snapshot().event.unwrap().stage, EventStage::Completed);
            assert_eq!(WebGame::restore_state(&web.export_state()).unwrap().snapshot(), web.snapshot());
        }
    }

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
    fn registered_simulator_handles_round_trip_with_the_original_lineups() {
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
            let definition = simulator_definition(index).unwrap();
            assert_eq!((definition.index, definition.floor), (index, 1));
            assert_eq!(definition.id, format!("beta-1F-{suffix}"));
            assert_eq!(definition.placements, ENCOUNTERS[campaign_index].placements);
            assert_eq!(definition.royal_id, ENCOUNTERS[campaign_index].royal_id);
            let config = json!({
                "squad": "avenger", "seed": 19, "encounter": index,
                "relics": [], "upgrades": [], "deck": []
            });
            let game = WebGame::start_simulator(&config.to_string()).unwrap();
            let resumed = WebGame::restore_state(&game.export_state()).unwrap();
            assert_eq!(resumed.snapshot(), game.snapshot());
        }
    }

    #[test]
    fn endless_state_restores_the_seeded_encounter() {
        use serde_json::json;

        let mut game = WebGame::start_run_with_mode("avenger", 19, 1, "{}", "endless").unwrap();
        let id = game.game.available_nodes()[0];
        let state = game.dispatch(&json!({"type": "select_node", "id": id}).to_string()).unwrap();
        let restored = WebGame::restore_state(&game.export_state()).unwrap();
        assert_eq!(restored.game.snapshot().mode, RunMode::Endless);
        assert_eq!(restored.snapshot(), state);
    }

    #[test]
    fn battle_search_matches_live_recommendation_and_next_snapshot() {
        let mut web = WebGame::start_run("avenger", 19, 0, &serde_json::to_string(&Progress::default()).unwrap()).unwrap();
        let opened = web.dispatch(r#"{"type":"select_node","id":0}"#).unwrap();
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
        assert!(!before["enemy_intents"].as_array().unwrap().is_empty());
        assert_eq!(before["enemy_intents"], after["enemy_intents"]);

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
        assert_eq!(restored.dispatch(&recommendation).unwrap(), live);
        assert_eq!(restored.export_state(), web.export_state());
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
        let mut resumed = WebGame::restore_state(&web.export_state()).unwrap();
        assert_eq!(resumed.snapshot(), web.snapshot());
        assert_upgrade(&resumed, SPEAR_INFANTRY);

        resumed.debug_finish_battle(true).unwrap();
        let mut resumed = WebGame::restore_state(&resumed.export_state()).unwrap();
        assert_upgrade(&resumed, permanent);
        resumed.dispatch(r#"{"type":"continue_reward"}"#).unwrap();
        resumed.debug_enter_node("combat", Some(0)).unwrap();
        assert_upgrade(&WebGame::restore_state(&resumed.export_state()).unwrap(), permanent);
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
            let mut resumed = WebGame::restore_state(&web.export_state()).unwrap();
            assert_eq!(resumed.snapshot(), web.snapshot());
            assert!(summoned
                .iter()
                .all(|&id| resumed.game.battle.piece_position(id).is_some()));

            resumed.debug_finish_battle(true).unwrap();
            assert_eq!(resumed.game.phase, RunPhase::Reward);
            assert_eq!(resumed.game.battle.outcome(), original);
            let mut web = WebGame::restore_state(&resumed.export_state()).unwrap();
            assert_eq!(web.game.battle.outcome(), original);
            web.dispatch(r#"{"type":"continue_reward"}"#).unwrap();
            web.debug_enter_node("combat", Some(0)).unwrap();
            assert!(summoned
                .iter()
                .all(|&id| web.game.battle.piece_position(id).is_none()));
            assert_eq!(
                WebGame::restore_state(&web.export_state()).unwrap().snapshot(),
                web.snapshot()
            );
        }
    }
}
