use crate::content::relics::{enables as relics_enable, RelicOpening, RunRule};
use crate::{
    ai::{self, EnemyPolicy, StandardTier},
    battle::GeneratedBattleAction,
    cards::*,
    content::*,
    map::*,
    *,
};
use serde::{Deserialize, Serialize};
mod battle_flow;
mod dictator_turn;
mod enemy_turn;
mod card_play;
mod debugger;
mod events;
mod expansion;
mod progression;
mod rewards;
mod shop;
mod snapshot;
pub use snapshot::*;
#[cfg(test)]
mod expansion_tests;
pub use debugger::ExpeditionDebugConfig;
pub use events::{EventKind, EventView};
use std::collections::{BTreeMap, HashSet, VecDeque};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    #[default]
    Campaign,
    Endless,
    FloorOneBeta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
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
    /// Legacy save metadata. Neither field gates floor progression.
    pub highest_floor: u8,
    pub unlocked_squads: Vec<String>,
    pub final_unlocked: bool,
    pub final_defeated: bool,
}
impl Default for Progress {
    fn default() -> Self {
        Self {
            highest_floor: 1,
            unlocked_squads: vec!["avenger".into()],
            final_unlocked: false,
            final_defeated: false,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reward {
    Card(CardKind),
    Relic(Relic),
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
    PlayNamedCard {
        id: u32,
        target: u32,
        name: String,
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
    SpecialAction {
        from: usize,
        to: usize,
    },
    UseAbility {
        from: usize,
        ability: ActiveAbilityId,
        targets: Vec<usize>,
    },
    KingReposition {
        from: usize,
        targets: Vec<usize>,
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
    },
    ShopBuy {
        index: usize,
    },
    ShopBurn {
        id: u32,
    },
    ShopLeave,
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
    ChooseReward {
        index: usize,
    },
    ClaimReward {
        index: usize,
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
/// Disposable setup for a single battle. It is kept in the WASM replay envelope,
/// never in the expedition save slots.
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
#[derive(Clone)]
pub struct Game {
    pub simulator: bool,
    pub expedition_debugger: bool,
    pub debug_log: Vec<String>,
    pub debug_events: Vec<serde_json::Value>,
    event_state: events::EventState,
    pub endless_scaling: Option<content::endless::Scaling>,
    pub bosses_defeated: u32,
    pub battle: Battle,
    pub cards: CardCombat,
    pub deck: Vec<Card>,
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
    pub cleared_stages: u64,
    last_counted_node: Option<usize>,
    pub character: String,
    pub squad_id: String,
    pub progress: Progress,
    pub final_battle: bool,
    pub gold: u32,
    pub cards_burned: u32,
    pub ammo: Option<u32>,
    reinforcement_used: bool,
    hunger_protection_used: bool,
    shop_offers: Vec<CardKind>,
    shop_bought: Vec<usize>,
    pub log: Vec<String>,
    pub round: u32,
    rng: Rng,
    next_card_id: u32,
    rewards: Vec<Reward>,
    reward_node: Option<usize>,
    reward_choice: Option<usize>,
    upgrade_claimed: bool,
    last_cleared_node: Option<usize>,
    enemy_policy: EnemyPolicy,
    boss_plans: Vec<BossPlan>,
    boss_sequence_step: u8,
    replaying_command: bool,
    /// Replay version 23's seeded content before the migration boundary.
    pub legacy_content: bool,
    /// Replay earlier reward pools and upgrade paths.
    pub legacy_expansion_content: bool,
    legacy_boss_turn: bool,
    legacy_boss_choice: bool,
}
#[derive(Clone)]
struct BossPlan {
    action: BattleAction,
    name: String,
    area: Vec<usize>,
    targets: Vec<BossTargetView>,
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
fn enemy_pos(index: usize) -> Result<Position, String> {
    crate::battle_position(index).ok_or_else(|| "보드 밖의 칸입니다.".into())
}
impl Game {
    /// Retain legacy command decoding while retiring cards from the live run.
    pub fn remove_retired_cards(&mut self) {
        let retired = |kind| matches!(kind, CardKind::Rename | CardKind::EnPassant);
        let removed_ids: HashSet<_> = self
            .deck
            .iter()
            .filter(|card| retired(card.kind))
            .map(|card| card.id)
            .collect();
        self.deck.retain(|card| !retired(card.kind));
        self.cards.hand.retain(|card| !retired(card.kind));
        self.cards.draw.retain(|card| !retired(card.kind));
        self.cards.discard.retain(|card| !retired(card.kind));
        self.cards.exhausted.retain(|card| !retired(card.kind));
        self.cards
            .cost_overrides
            .retain(|id, _| !removed_ids.contains(id));
        self.shop_offers.retain(|kind| !retired(*kind));
    }
    pub fn new(character: &str, seed: u32) -> Result<Self, String> {
        let squad = content::characters::definition(character).ok_or("캐릭터를 선택하세요.")?;
        let choice = squad.character;
        let deck = content::cards::starting_deck(character);
        let next_card_id = deck.iter().map(|card| card.id).max().unwrap_or(0) + 1;
        let battle = Battle::new(BattleStart {
            players: content::characters::roster(character),
            encounter: encounter(0),
        })
        .map_err(engine_error)?;
        let mut game = Self {
            simulator: false,
            expedition_debugger: false,
            debug_log: vec![],
            debug_events: vec![],
            event_state: events::EventState::default(),
            endless_scaling: None,
            bosses_defeated: 0,
            battle,
            cards: CardCombat::default(),
            deck,
            relics: vec![choice.relic],
            carried_health: BTreeMap::new(),
            carried_attack: BTreeMap::new(),
            ppongtta_piece: None,
            phase: RunPhase::Map,
            map: ActMap::generate(seed),
            current_node: None,
            path: vec![],
            completed: vec![],
            seed,
            floor: 1,
            mode: RunMode::Campaign,
            cleared_stages: 0,
            last_counted_node: None,
            character: choice.name.into(),
            squad_id: character.into(),
            progress: Progress::default(),
            final_battle: false,
            gold: 0,
            cards_burned: 0,
            ammo: Some(10),
            reinforcement_used: false,
            hunger_protection_used: false,
            shop_offers: vec![],
            shop_bought: vec![],
            log: vec![],
            round: 1,
            rng: Rng::new(seed),
            next_card_id,
            rewards: vec![],
            reward_node: None,
            reward_choice: None,
            upgrade_claimed: false,
            last_cleared_node: None,
            enemy_policy: EnemyPolicy::Standard(StandardTier::Normal),
            boss_plans: vec![],
            boss_sequence_step: 0,
            replaying_command: false,
            legacy_content: false,
            legacy_expansion_content: false,
            legacy_boss_turn: false,
            legacy_boss_choice: false,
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
        let definition = content::ENCOUNTERS
            .get(config.encounter)
            .or_else(|| content::encounters::floor_one_beta::definition(config.encounter))
            .ok_or("등록되지 않은 전투 상대입니다.")?;
        let squad =
            content::characters::definition(&config.squad).ok_or("등록되지 않은 부대입니다.")?;
        let allowed_cards: HashSet<_> = squad
            .starting_deck
            .iter()
            .copied()
            .chain(squad.card_pool.iter().copied())
            .collect();
        if config.deck.iter().any(|kind| !allowed_cards.contains(kind)) {
            return Err("이 부대에서 사용할 수 없는 카드가 있습니다.".into());
        }
        if config.relics.iter().copied().collect::<HashSet<_>>().len() != config.relics.len() {
            return Err("같은 유물을 중복 장착할 수 없습니다.".into());
        }
        if config
            .relics
            .iter()
            .any(|relic| *relic != squad.character.relic && !squad.relic_pool.contains(relic))
        {
            return Err("이 부대에서 획득할 수 없는 유물이 있습니다.".into());
        }
        let mut game = Self::new(&config.squad, config.seed)?;
        game.simulator = true;
        game.deck.clear();
        game.next_card_id = 1;
        for &kind in &config.deck {
            game.add_card(kind);
        }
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
        game.final_battle = config.encounter == content::encounters::DICTATOR_BOSS;
        game.current_node = Some(0);
        game.log.clear();
        game.start_battle()?;
        Ok(game)
    }
    pub fn new_run_with_mode(
        character: &str,
        seed: u32,
        floor: u8,
        progress: Progress,
        mode: RunMode,
    ) -> Result<Self, String> {
        if character != "avenger" {
            return Err("이 버전에서는 복수귀 부대만 플레이할 수 있습니다.".into());
        }
        if floor > 4 {
            return Err("존재하지 않는 층입니다.".into());
        }
        if mode == RunMode::Endless && floor != 1 {
            return Err("무한 원정은 1층에서 시작합니다.".into());
        }
        if mode == RunMode::FloorOneBeta && floor != 1 {
            return Err("1층 리워크 베타는 1층에서만 플레이할 수 있습니다.".into());
        }
        let mut game = Self::new(character, seed)?;
        game.mode = mode;
        if mode != RunMode::FloorOneBeta {
            game.progress = progress;
        }
        game.final_battle = floor == 0;
        game.floor = u32::from(if floor == 0 { 4 } else { floor });
        game.map = if mode == RunMode::FloorOneBeta {
            content::encounters::floor_one_beta::map(seed)
        } else if mode == RunMode::Endless {
            ActMap::generate_endless(seed, game.floor)
        } else if game.final_battle {
            ActMap {
                rows: 1,
                nodes: vec![MapNode {
                    id: 0,
                    row: 0,
                    lane: 2,
                    kind: NodeKind::Boss,
                    encounter: Some(content::encounters::DICTATOR_BOSS),
                    relic: None,
                    next: vec![],
                }],
            }
        } else {
            ActMap::generate_for_floor(seed, floor)
        };
        game.assign_map_relics();
        Ok(game)
    }

    /// Reconstruct the map for a beta save recorded before seeded routes.
    pub fn use_legacy_floor_one_beta_map(&mut self) -> Result<(), String> {
        if self.mode != RunMode::FloorOneBeta
            || self.phase != RunPhase::Map
            || self.current_node.is_some()
        {
            return Err("베타 원정의 진행을 복원하기 전에 지도를 설정해야 합니다.".into());
        }
        self.map = content::encounters::floor_one_beta::legacy_map();
        Ok(())
    }

    fn ammo_capacity(&self) -> Option<u32> {
        self.ammo.map(|_| {
            10 + self
                .battle
                .player_pieces()
                .iter()
                .filter(|p| p.kind == content::pieces::WAREHOUSE && p.position.is_some())
                .count() as u32
                * 200
        })
    }
    fn resource_effects(&mut self) {
        let (draw, mana, ammo) = self.battle.take_resource_effects();
        if self.battle.time_stop().is_none() {
            self.cards.draw_cards(draw as usize, &mut self.rng);
        }
        self.cards.mana = self.cards.mana.saturating_add_signed(mana);
        if let Some(current) = &mut self.ammo {
            *current = current.saturating_add_signed(ammo);
        }
        if let Some(capacity) = self.ammo_capacity() {
            self.ammo = self.ammo.map(|current| current.min(capacity));
        }
        self.battle.set_ammunition(self.ammo.unwrap_or(0));
    }
    fn log(&mut self, message: impl Into<String>) {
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
            "gold": self.gold, "deck": self.deck, "relics": self.relics,
            "roster": self.battle.outcome().iter().map(|p| serde_json::json!({
                "id": p.id, "kind": p.kind, "alive": p.position.is_some(),
                "position": p.position.map(cell), "persistent": p.persistent,
            })).collect::<Vec<_>>(),
            "cards": {"mana": self.cards.mana, "hand": self.cards.hand,
                "draw": self.cards.draw, "discard": self.cards.discard,
                "exhausted": self.cards.exhausted},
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
    ) -> Result<(), String> {
        self.require_player()?;
        let action = AbilityAction {
            from: pos(from)?,
            id,
            targets: targets.into_iter().map(pos).collect::<Result<_, _>>()?,
            copied_kind: None,
        };
        self.perform_action(|battle| battle.generated_ability_action(action).map(Some))?;
        Ok(())
    }

    fn require_player(&self) -> Result<(), String> {
        if self.phase != RunPhase::Combat || self.battle.turn != PLAYER {
            return Err("플레이어의 전투 턴에만 사용할 수 있습니다.".into());
        }
        if self.battle.pending_choice().is_some() {
            return Err("먼저 발동한 효과의 대상을 선택하세요.".into());
        }
        Ok(())
    }
    /// Restore recorded selections without asking a newer AI to choose the past
    /// again. Live commands still enforce the boss's announced action.
    pub fn replay_command(&mut self, command: Command) -> Result<(), String> {
        self.replaying_command = true;
        let result = self.dispatch(command);
        self.replaying_command = false;
        result
    }

    pub fn dispatch(&mut self, command: Command) -> Result<(), String> {
        if self.phase == RunPhase::Combat
            && self.battle.time_stop().is_some()
            && (matches!(command, Command::ResolveEffect { .. })
                || (self.battle.turn == PLAYER && !matches!(command, Command::EndTurn)))
        {
            return Err("시간정지 중에는 턴 종료만 할 수 있습니다.".into());
        }
        if self.ppongtta_choice_pending() && !matches!(command, Command::ChoosePpongttaPiece { .. })
        {
            return Err("뽕따맛 아이스크림을 적용할 기물을 선택하세요.".into());
        }
        // One dispatch owns one presentation batch. Queries and AI clones never
        // drain or append to the live game's resolved effect records.
        if !matches!(
            command,
            Command::PlayCard { .. }
                | Command::PlayNamedCard { .. }
                | Command::PlayCardSelection { .. }
        ) {
            self.battle.combat_events.clear();
        }
        match command {
            Command::Move {
                from,
                to,
                promotion,
            } => {
                self.require_player()?;
                let from = pos(from)?;
                let to = pos(to)?;
                let promotion_key = promotion
                    .map(|kind| {
                        content::pieces::definition(kind)
                            .map(|d| d.key)
                            .ok_or("등록되지 않은 승격 대상입니다.")
                    })
                    .transpose()?;
                if !self.perform_action(|battle| {
                    Ok(battle
                        .generated_battle_actions(from)?
                        .into_iter()
                        .filter_map(|candidate| {
                            let BattleAction::Move(action) = candidate.action() else {
                                return None;
                            };
                            let last = action.steps().last()?;
                            (last.move_to == to && last.transition.as_deref() == promotion_key)
                                .then_some((!action.free_move, candidate))
                        })
                        .min_by_key(|(spends_right, _)| *spends_right)
                        .map(|(_, candidate)| candidate))
                })? {
                    return Err("합법적인 이동이 아닙니다.".into());
                }
            }
            Command::PlayNamedCard { id, target, name } => {
                self.play_card(
                    id,
                    content::cards::CardSelection {
                        name: Some(name),
                        ..content::cards::CardSelection::single(Some(target))
                    },
                )?;
            }
            Command::PlayCard { id, target } => {
                self.play_card(id, content::cards::CardSelection::single(target))?
            }
            Command::ChoosePpongttaPiece { id } => self.choose_ppongtta_piece(id)?,
            Command::PlayCardSelection {
                id,
                targets,
                upgrades,
            } => self.play_card(
                id,
                content::cards::CardSelection {
                    targets,
                    upgrades: upgrades.into_iter().map(|u| (u.id, u.target)).collect(),
                    ..Default::default()
                },
            )?,
            Command::ResolveEffect { target } => self.resolve_effect(target)?,
            Command::SpecialAction { from, to } => {
                self.require_player()?;
                let from = pos(from)?;
                let to = pos(to)?;
                if !self.perform_action(|battle| {
                    Ok(battle
                        .generated_battle_actions(from)?
                        .into_iter()
                        .find(|candidate| {
                            matches!(candidate.action(), BattleAction::Ability(action)
                            if action.id != ActiveAbilityId::KingReposition
                                && action.targets.as_slice() == [to])
                        }))
                })? {
                    return Err("사용할 수 없는 특수 능력 대상입니다.".into());
                }
            }
            Command::UseAbility {
                from,
                ability,
                targets,
            } => {
                self.use_player_ability(from, ability, targets)?;
            }
            Command::KingReposition { from, targets } => {
                self.use_player_ability(from, ActiveAbilityId::KingReposition, targets)?;
            }
            Command::RestConfess { id } => {
                if self.phase != RunPhase::Rest {
                    return Err("쉼터에서만 고해성사할 수 있습니다.".into());
                }
                let mut roster = self.battle.outcome();
                let p = roster
                    .iter_mut()
                    .find(|p| {
                        p.id == id && p.saved_status(StatusId::Incapacitated).unwrap_or(0) > 0
                    })
                    .ok_or("전투불능인 기물을 선택하세요.")?;
                p.set_saved_status(StatusId::Incapacitated, None);
                self.battle
                    .replace_roster_at_rest(roster)
                    .map_err(engine_error)?;
                self.complete_node();
                self.log("고해성사: 전투불능이 해제되었습니다.");
            }
            Command::RestSupply { id: _ } => {
                if self.phase != RunPhase::Rest {
                    return Err("쉼터에서만 포탄을 보충합니다.".into());
                }
                let capacity = self.ammo_capacity().ok_or("포탄 자원이 없습니다.")?;
                let current = self.ammo.unwrap();
                if current >= capacity {
                    return Err("포탄이 이미 가득 찼습니다.".into());
                }
                // The artillery depot restored 10% of current ammunition.
                // A one-shell minimum keeps the scaled 10-shell pool refillable.
                let restored = (current / 10).max(1);
                self.ammo = Some(current.saturating_add(restored).min(capacity));
                self.log(format!("휴식: 포탄량 {} → {}", current, self.ammo.unwrap()));
                self.complete_node();
            }
            Command::Reinforce { id } => {
                if self.phase != RunPhase::Reward
                    || self.reinforcement_used
                    || !relics_enable(&self.relics, RunRule::Reinforce)
                {
                    return Err("지금은 충원할 수 없습니다.".into());
                }
                let mut roster = self.battle.outcome();
                let baseline = content::characters::roster(&self.squad_id);
                let base = baseline
                    .iter()
                    .find(|p| p.id == id)
                    .ok_or("초기 부대 기물만 충원할 수 있습니다.")?;
                if roster.iter().any(|p| p.position == Some(base.origin)) {
                    return Err("초기 칸이 점유되어 있습니다.".into());
                }
                let p = roster
                    .iter_mut()
                    .find(|p| p.id == id && p.position.is_none())
                    .ok_or("사망한 기물을 선택하세요.")?;
                let permanent_incapacitated = p.saved_status(StatusId::Incapacitated);
                *p = base.clone();
                if let Some(value) = permanent_incapacitated {
                    p.set_saved_status(StatusId::Incapacitated, Some(value));
                }
                self.battle
                    .replace_roster_at_rest(roster)
                    .map_err(engine_error)?;
                self.reinforcement_used = true;
                self.log("충원: 선택한 기물이 초기 단계로 돌아왔습니다.");
            }
            Command::ProtectHunger { id } => {
                if self.phase != RunPhase::Reward
                    || self.hunger_protection_used
                    || !relics_enable(&self.relics, RunRule::ProtectHunger)
                {
                    return Err("지금은 마지막 접시를 사용할 수 없습니다.".into());
                }
                let mut roster = self.battle.outcome();
                let p = roster
                    .iter_mut()
                    .find(|p| {
                        p.id == id && p.persistent.get("hunger_worsened").copied().unwrap_or(0) > 0
                    })
                    .ok_or("허기가 악화된 아군을 선택하세요.")?;
                if let Some(hunger) = p.saved_status(StatusId::Hunger) {
                    p.set_saved_status(StatusId::Hunger, Some((hunger - 1).max(0)));
                }
                p.persistent.remove("hunger_worsened");
                self.battle
                    .replace_roster_at_rest(roster)
                    .map_err(engine_error)?;
                self.hunger_protection_used = true;
                self.log("마지막 접시: 선택한 아군의 허기 악화를 방지했습니다.");
            }
            Command::EventChoice { choice } => self.choose_event(&choice)?,
            Command::ShopBuy { index } => {
                if self.phase != RunPhase::Shop || self.shop_bought.contains(&index) {
                    return Err("구입할 수 없는 상품입니다.".into());
                }
                let kind = *self.shop_offers.get(index).ok_or("상품이 없습니다.")?;
                if self.gold < 20 {
                    return Err("금화가 부족합니다.".into());
                }
                self.gold -= 20;
                self.shop_bought.push(index);
                self.add_card(kind);
                self.log(format!("상점: {} 구입 · 금화 20", kind.definition().name));
            }
            Command::ShopBurn { id } => {
                if self.phase != RunPhase::Shop {
                    return Err("상점에 있지 않습니다.".into());
                }
                if !self.deck.iter().any(|card| card.id == id) {
                    return Err("소각할 카드가 없습니다.".into());
                }
                let cost = self.next_burn_cost();
                if self.gold < cost {
                    return Err("금화가 부족합니다.".into());
                }
                self.gold -= cost;
                self.cards_burned = self.cards_burned.saturating_add(1);
                let card = self.burn_card(id)?;
                self.log(format!(
                    "상점: {} 소각 · 금화 {cost}",
                    card.kind.definition().name
                ));
            }
            Command::ShopLeave => {
                if self.phase != RunPhase::Shop {
                    return Err("상점에 있지 않습니다.".into());
                }
                self.complete_node();
            }
            Command::EndTurn => {
                self.require_player()?;
                let frozen = self.battle.time_stop().is_some();
                self.battle.end_turn().map_err(engine_error)?;
                self.events();
                self.check_finish()?;
                if self.phase == RunPhase::Combat {
                    if !frozen {
                        self.cards.end_turn();
                    }
                    self.log("플레이어가 턴을 마쳤습니다.");
                }
            }
            Command::EnemyStep => self.enemy_step()?,
            Command::EnemyStepSelected { from, index } => self.enemy_step_selected(from, index)?,
            Command::EnemyPieceStepSelected { piece_id, index } => {
                self.enemy_piece_step_selected(piece_id, index)?;
            }
            Command::EnemyAbilitySelected {
                from,
                ability,
                targets,
                copied_kind,
            } => {
                self.enemy_battle_step_selected(Some(BattleAction::Ability(AbilityAction {
                    from: enemy_pos(from)?,
                    id: ability,
                    targets: targets.into_iter().map(enemy_pos).collect::<Result<_, _>>()?,
                    copied_kind,
                })))?;
            }
            Command::ChooseReward { index } => {
                // Retain the original one-step command for saved command streams and callers.
                self.claim_reward(index)?;
                self.continue_reward()?;
            }
            Command::ClaimReward { index } => self.claim_reward(index)?,
            Command::ClaimUpgrade { id, target } => self.claim_upgrade(id, target)?,
            Command::ContinueReward => self.continue_reward()?,
            Command::AdvanceFloor => {
                // Older saved command streams could explicitly finish a boss map.
                if self.phase == RunPhase::Map && self.current_node.is_none() {
                    return Ok(());
                }
                let id = self.current_node.ok_or("완료한 보스 노드가 없습니다.")?;
                if self.phase != RunPhase::Map
                    || self.map.nodes[id].kind != NodeKind::Boss
                    || !self.completed.contains(&id)
                {
                    return Err("지금은 다음 층으로 진행할 수 없습니다.".into());
                }
                self.finish_boss()?;
            }
            Command::SelectNode { id } => {
                if self.phase == RunPhase::Map
                    && self.last_cleared_node == Some(id)
                    && self.reward_node == Some(id)
                {
                    self.phase = RunPhase::Reward;
                    return Ok(());
                }
                if !self.available_nodes().contains(&id) {
                    return Err("현재 위치에서 연결된 다음 노드만 선택할 수 있습니다.".into());
                }
                self.current_node = Some(id);
                self.path.push(id);
                match self.map.nodes[id].kind {
                    NodeKind::Combat | NodeKind::Elite | NodeKind::Boss => self.start_battle()?,
                    NodeKind::Rest => {
                        self.phase = RunPhase::Rest;
                        self.log("작은 쉼터 · 강화 또는 부활을 한 번 선택하세요.");
                    }
                    NodeKind::Event => {
                        self.enter_random_event();
                    }
                    NodeKind::Shop => {
                        self.phase = RunPhase::Shop;
                        self.generate_shop_offers();
                    }
                    NodeKind::Treasure => {
                        self.phase = RunPhase::Treasure;
                        self.log("남겨진 보물 · 새로운 힘을 발견했습니다.");
                    }
                }
            }
            Command::ClaimTreasure => {
                if self.phase != RunPhase::Treasure {
                    return Err("지금은 보물을 받을 수 없습니다.".into());
                }
                self.grant_node_relic();
                self.complete_node();
            }
            Command::SkipTreasure => {
                if self.phase != RunPhase::Treasure {
                    return Err("지금은 보물방을 떠날 수 없습니다.".into());
                }
                self.complete_node();
                self.log("보물을 두고 떠났습니다.");
            }
            Command::RestUpgrade { id, target } => {
                if self.phase != RunPhase::Rest {
                    return Err("쉼터에서만 강화할 수 있습니다.".into());
                }
                self.upgrade_piece(id, target, "휴식")?;
                self.complete_node();
            }
            Command::DeveloperSetUpgrade { id, target } => {
                self.developer_set_upgrade(id, target)?;
            }
            Command::RestRevive { id } => {
                if self.phase != RunPhase::Rest {
                    return Err("쉼터에서만 부활할 수 있습니다.".into());
                }
                let mut roster = self.battle.outcome();
                let origin = roster
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| p.origin)
                    .ok_or("잘못된 기물입니다.")?;
                if roster.iter().any(|p| p.position == Some(origin)) {
                    return Err("원래 초기 위치가 점유되어 부활할 수 없습니다.".into());
                }
                let p = roster
                    .iter_mut()
                    .find(|p| p.id == id && p.position.is_none() && p.id != self.battle.king_id)
                    .ok_or("사망한 아군 기물을 선택하세요.")?;
                p.position = Some(origin);
                p.moved = false;
                self.battle
                    .replace_roster_at_rest(roster)
                    .map_err(engine_error)?;
                self.log(format!("휴식: {}에서 아군이 부활했습니다.", square(origin)));
                self.complete_node();
            }
            Command::RestBurn { id } => {
                if self.phase != RunPhase::Rest || self.mode != RunMode::Endless {
                    return Err("무한 원정의 휴식에서만 무료 소각할 수 있습니다.".into());
                }
                let card = self.burn_card(id)?;
                self.log(format!("휴식: {} 무료 소각", card.kind.definition().name));
                self.complete_node();
            }
            Command::RestReplaceRelic { relic } => {
                if self.phase != RunPhase::Rest || self.mode != RunMode::Endless {
                    return Err("무한 원정의 휴식에서만 유물을 교체할 수 있습니다.".into());
                }
                let index = self
                    .relics
                    .iter()
                    .position(|r| *r == relic)
                    .ok_or("보유하지 않은 유물입니다.")?;
                let candidates: Vec<_> = self
                    .relic_pool()
                    .iter()
                    .copied()
                    .filter(|r| !self.relics.contains(r))
                    .collect();
                if candidates.is_empty() {
                    return Err("교체할 미보유 유물이 없습니다.".into());
                }
                let replacement = candidates[self.rng.index(candidates.len())];
                self.relics.remove(index);
                let loses_rule = |rule| {
                    relic.enables(rule)
                        && !replacement.enables(rule)
                        && !relics_enable(&self.relics, rule)
                };
                if loses_rule(RunRule::CarryHealth) {
                    self.carried_health.clear();
                }
                if loses_rule(RunRule::CarryAttack) {
                    self.carried_attack.clear();
                }
                if loses_rule(RunRule::CarrySelectedMoveRights) {
                    self.ppongtta_piece = None;
                }
                self.grant_relic(replacement);
                self.complete_node();
            }
            Command::RestSkip => {
                if self.phase != RunPhase::Rest {
                    return Err("휴식 중이 아닙니다.".into());
                }
                self.complete_node();
                self.log("휴식을 마쳤습니다.");
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod save_tests {
    use super::*;

    #[test]
    fn retired_cards_leave_legacy_deck_combat_piles_and_shop() {
        let mut game = Game::new("avenger", 7).unwrap();
        let retired = [CardKind::Rename, CardKind::EnPassant];
        for (index, kind) in retired.into_iter().enumerate() {
            let card = Card {
                id: 900 + index as u32,
                kind,
            };
            game.deck.push(card.clone());
            game.cards.hand.push(card.clone());
            game.cards.draw.push(card.clone());
            game.cards.discard.push(card.clone());
            game.cards.exhausted.push(card.clone());
            game.cards.cost_overrides.insert(card.id, 0);
            game.shop_offers.push(kind);
        }
        game.remove_retired_cards();
        assert!(game.deck.iter().all(|card| !retired.contains(&card.kind)));
        assert!(game
            .cards
            .hand
            .iter()
            .chain(&game.cards.draw)
            .chain(&game.cards.discard)
            .chain(&game.cards.exhausted)
            .all(|card| !retired.contains(&card.kind)));
        assert!(game.cards.cost_overrides.is_empty());
        assert!(game.shop_offers.iter().all(|kind| !retired.contains(kind)));
    }
}
#[cfg(test)]
mod combat_event_tests {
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
        // including rejected commands that must not replay old effects.
        assert_eq!(game.snapshot().combat_events.len(), 1);
        assert!(game.dispatch(Command::EndTurn).is_err());
        assert!(game.snapshot().combat_events.is_empty());
    }
}

#[cfg(test)]
mod final_boss_tests {
    use super::{enemy_turn::EnemySelection, *};

    #[test]
    fn recorded_boss_selection_replays_without_changing_live_plan_enforcement() {
        let mut game = Game::new_run("avenger", 19, 0, Progress::default()).unwrap();
        game.dispatch(Command::SelectNode { id: 0 }).unwrap();
        game.dispatch(Command::EndTurn).unwrap();
        let announced = game.boss_plans.first().unwrap().action.clone();
        let from = announced.from();
        let (index, recorded) = game
            .battle
            .battle_actions(from)
            .unwrap()
            .into_iter()
            .enumerate()
            .find(|(_, action)| action.destination() != from && action != &announced)
            .unwrap();
        let command = Command::EnemyStepSelected {
            from: Some(cell(from)),
            index: Some(index),
        };
        let empty = Command::EnemyStepSelected { from: None, index: None };
        let before = game.battle.search_hash();
        assert!(game.dispatch_for_history(empty.clone()).is_err());
        let other = game.battle.battle_actions(from).unwrap().into_iter()
            .filter(|choice| choice != &announced)
            .find_map(|choice| match choice { BattleAction::Ability(action) => Some(action), _ => None })
            .unwrap();
        assert!(game.dispatch_for_history(Command::EnemyAbilitySelected {
            from: cell(from),
            ability: other.id,
            targets: other.targets.into_iter().map(cell).collect(),
            copied_kind: other.copied_kind,
        }).is_err());
        assert_eq!(game.battle.search_hash(), before);
        assert_eq!(game.boss_sequence_step, 0);
        game.clone().replay_command(empty).unwrap(); // Recorded forfeits stay reproducible.
        let mut replayed = game.clone();
        replayed.replay_command(command.clone()).unwrap();
        assert_eq!(
            replayed
                .battle
                .piece_position(replayed.battle.royal_id)
                .unwrap()
                .0,
            recorded.destination()
        );
        assert!(!replayed.replaying_command);
        game.dispatch(command).unwrap();
        assert_eq!(
            game.battle.piece_position(game.battle.royal_id).unwrap().0,
            announced.destination()
        );
    }

    #[test]
    fn invalidated_announcement_records_a_replayable_forfeit() {
        let mut game = Game::new_run("avenger", 19, 0, Progress::default()).unwrap();
        game.dispatch(Command::SelectNode { id: 0 }).unwrap();
        game.dispatch(Command::EndTurn).unwrap();
        let from = game.boss_plans.first().unwrap().action.from();
        let empty = Position::new(7, 4);
        game.battle.apply_resolved_card_effect(&DefaultAction::one(ActionStep::new(
            from, empty, empty, Effect::Move,
        ))).unwrap();
        assert!(game.enemy_battle_recommendation().unwrap().is_none());
        let mut restored = game.clone();
        let recorded = game.dispatch_for_history(Command::EnemyStepSelected { from: Some(cell(from)), index: Some(0) }).unwrap();
        assert!(matches!(recorded, Command::EnemyStepSelected { from: None, index: None }));
        restored.replay_command(recorded).unwrap();
        assert_eq!(restored.battle.search_hash(), game.battle.search_hash());
        assert_eq!(restored.boss_sequence_step, game.boss_sequence_step);
    }

    #[test]
    fn final_battle_publishes_and_keeps_the_planned_action_during_player_turn() {
        let mut game = Game::new_run("avenger", 19, 0, Progress::default()).unwrap();
        game.dispatch(Command::SelectNode { id: 0 }).unwrap();
        let announced = game.boss_plans.first().unwrap().action.clone();
        let announced_turn: Vec<_> = game
            .boss_plans
            .iter()
            .map(|plan| plan.action.clone())
            .collect();
        let view = game.snapshot().boss.unwrap();
        assert_eq!(view.hp, 5);
        assert_eq!(view.ammo, 2);
        assert!(view.plan.is_some());
        assert_eq!(view.plans.len(), announced_turn.len());
        assert_eq!(
            game.battle
                .board
                .cells()
                .iter()
                .flatten()
                .filter(|p| p.owner == ENEMY)
                .count(),
            1
        );
        game.battle.grant_move_rights(9, 1).unwrap();
        let move_view = game.snapshot().moves.into_iter().next().unwrap();
        game.dispatch(Command::Move {
            from: move_view.from,
            to: move_view.to,
            promotion: move_view.promotion.map(|p| p.kind),
        })
        .unwrap();
        assert_eq!(game.boss_plans.first().unwrap().action, announced);
        assert_eq!(
            game.boss_plans
                .iter()
                .map(|plan| plan.action.clone())
                .collect::<Vec<_>>(),
            announced_turn
        );
        if game.battle.turn == PLAYER {
            game.dispatch(Command::EndTurn).unwrap();
        }
        if let Some((from, index)) = game.enemy_recommendation().unwrap() {
            let indexed = EnemySelection::Indexed {
                from: pos(from).unwrap(),
                index,
            };
            assert_eq!(
                indexed.resolve(&game.battle).unwrap().into_action(),
                announced
            );
        }
        game.enemy_step().unwrap();
        if game.phase == RunPhase::Combat && game.battle.turn == ENEMY {
            assert_eq!(game.boss_sequence_step, 1);
            assert_eq!(
                game.snapshot().boss.unwrap().plans.len(),
                announced_turn.len() - 1
            );
            game.enemy_step().unwrap();
        }
        assert!(game.phase != RunPhase::Combat || game.battle.turn == PLAYER);
    }

    #[test]
    fn boss_move_and_shot_are_separate_steps_of_the_same_turn() {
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
        let first = Game::describe_boss_action(&projected, movement.clone());
        projected.apply_battle_action(&movement).unwrap();
        let at = projected.piece_position(projected.royal_id).unwrap().0;
        let shot = projected
            .battle_actions(at)
            .unwrap()
            .into_iter()
            .find(|action| matches!(action, BattleAction::Ability(action) if action.id == ActiveAbilityId::BossShot))
            .unwrap();
        let second = Game::describe_boss_action(&projected, shot.clone());
        game.boss_plans = vec![first, second];
        game.dispatch(Command::EndTurn).unwrap();
        let round = game.round;
        assert_eq!(game.battle.actions_left, 2);
        game.enemy_step().unwrap();
        assert_eq!(game.battle.turn, ENEMY);
        assert_eq!(game.round, round);
        assert_eq!(game.battle.actions_left, 1);
        assert_eq!(
            game.battle.piece_position(game.battle.royal_id).unwrap().0,
            at
        );
        assert_eq!(game.battle.boss().unwrap().ammo, 2);
        assert_eq!(game.snapshot().boss.unwrap().plan.unwrap().from, cell(at));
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
}
