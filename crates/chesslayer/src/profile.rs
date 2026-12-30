//! Account progression and consumable expedition preparation.
use crate::ascension::{AscensionRules, MAX_ASCENSION};
use crate::battle::timed_effects::{base_cell, battle_cell};
use crate::content::{pieces, upgrades, Rng};
use crate::game::{ExpeditionOutcome, Game};
use crate::map::EXPEDITION_FLOORS;
use crate::save::{piece_key, PieceKey};
use crate::{PieceId, PieceType, PlayerPiece, Position, RandomAbilityId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub mod state;

const FIRST_STARTING_PIECE_ID: PieceId = 4;
const QUEEN_HOME: Position = Position::new(3, 7);
const ROYAL_HOME: Position = Position::new(4, 7);
const FLOOR_REWARDS: [u32; EXPEDITION_FLOORS as usize] =
    [20, 45, 75, 110, 150, 195, 245, 300, 360, 420];
const ENHANCEMENT_COST: usize = 2;
const DRAW_TIERS: [(u16, u16, usize); 4] = [(10, 45, 58), (50, 65, 26), (70, 90, 12), (95, 160, 4)];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecruitmentSource {
    BattleCapture,
    Rest,
    Shop,
    Event,
    Direct,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartingSlot {
    pub position: Position,
    pub kind: PieceType,
    pub royal: bool,
    pub lobby_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartingPosition {
    slots: Vec<StartingSlot>,
}

impl Default for StartingPosition {
    fn default() -> Self {
        Self::default_formation()
    }
}

impl StartingPosition {
    pub fn default_formation() -> Self {
        Self {
            slots: vec![
                StartingSlot {
                    position: QUEEN_HOME,
                    kind: pieces::QUEEN,
                    lobby_id: None,
                    royal: false,
                },
                StartingSlot {
                    position: ROYAL_HOME,
                    kind: pieces::KING,
                    lobby_id: None,
                    royal: true,
                },
            ],
        }
    }

    pub fn empty() -> Self {
        Self { slots: vec![] }
    }

    pub fn from_slots(slots: Vec<StartingSlot>) -> Result<Self, ProfileError> {
        let starting_position = Self::from_prepared_slots(slots)?;
        if starting_position.slots.iter().filter(|slot| slot.royal).count() != 1 {
            return Err(ProfileError::InvalidFormation);
        }
        Ok(starting_position)
    }

    pub(crate) fn from_prepared_slots(slots: Vec<StartingSlot>) -> Result<Self, ProfileError> {
        let mut occupied = BTreeSet::new();
        for slot in &slots {
            if !base_cell(slot.position) {
                return Err(ProfileError::InvalidPosition);
            }
            if !occupied.insert(battle_cell(slot.position)) {
                return Err(ProfileError::InvalidFormation);
            }
            if pieces::definition(slot.kind).is_none() || slot.kind == pieces::CORPSE {
                return Err(ProfileError::UnknownPiece);
            }
        }
        if slots.iter().filter(|slot| slot.royal).count() > 1 {
            return Err(ProfileError::InvalidFormation);
        }
        Ok(Self { slots })
    }

    pub fn slots(&self) -> &[StartingSlot] {
        &self.slots
    }

    pub fn slot_at(&self, position: Position) -> Option<&StartingSlot> {
        self.slots.iter().find(|slot| slot.position == position)
    }

    pub fn materialize_roster(&self) -> Result<Vec<PlayerPiece>, ProfileError> {
        if self.slots.iter().filter(|slot| slot.royal).count() != 1 {
            return Err(ProfileError::InvalidFormation);
        }
        Ok(self
            .slots
            .iter()
            .enumerate()
            .map(|(index, slot)| PlayerPiece {
                id: FIRST_STARTING_PIECE_ID + index as PieceId,
                kind: slot.kind,
                origin: slot.position,
                position: Some(slot.position),
                moved: false,
                upgrades: vec![],
                persistent: BTreeMap::from([("royal".into(), i32::from(slot.royal))]),
                random_abilities: vec![],
            })
            .collect())
    }

    fn put(&mut self, position: Position, id: u32, kind: PieceType, royal: bool) {
        let prepared = StartingSlot {
            position,
            kind,
            royal,
            lobby_id: Some(id),
        };
        if let Some(slot) = self.slots.iter_mut().find(|slot| slot.position == position) {
            *slot = prepared;
        } else {
            self.slots.push(prepared);
        }
    }

    fn placement(&self, id: u32) -> Option<usize> {
        self.slots
            .iter()
            .find(|slot| slot.lobby_id == Some(id))
            .map(|slot| battle_cell(slot.position))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileError {
    UnknownPiece,
    InvalidPosition,
    InvalidFormation,
    RoyalProtected,
    AlreadyRoyal,
    NoPreparedPiece,
    CraftUnavailable,
    CraftLocked,
    InsufficientCurrency,
    InvalidInventorySelection,
    AlreadyPlaced,
    InvalidUpgrade,
    InventoryIdExhausted,
    CurrencyOverflow,
    EmptyDrawPool,
    ExpeditionInProgress,
    NonProductRun,
    DuplicateTransaction,
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnknownPiece => "등록되지 않은 기물입니다.",
            Self::InvalidPosition => "아군 1~2랭크의 칸을 선택하세요.",
            Self::InvalidFormation => "출정 진형에는 중복된 칸 없이 로얄이 한 기 있어야 합니다.",
            Self::RoyalProtected => "로얄 기물은 희생하거나 제거할 수 없습니다.",
            Self::AlreadyRoyal => "이미 로얄 기물입니다.",
            Self::NoPreparedPiece => "이 칸에 제거할 준비 기물이 없습니다.",
            Self::CraftUnavailable => "제작할 수 없는 기물입니다.",
            Self::CraftLocked => "아직 제작이 해금되지 않았습니다.",
            Self::InsufficientCurrency => "C가 부족합니다.",
            Self::InvalidInventorySelection => "보관 중인 서로 다른 기물을 선택하세요.",
            Self::AlreadyPlaced => "출정 보드에 배치된 기물은 먼저 해제하세요.",
            Self::InvalidUpgrade => "선택한 기물의 다음 강화 단계를 확인하세요.",
            Self::InventoryIdExhausted => "기물 번호를 더 발급할 수 없습니다.",
            Self::CurrencyOverflow => "환급 후 C가 보유 한도를 초과합니다.",
            Self::EmptyDrawPool => "해당 등급에 뽑을 수 있는 기물이 없습니다.",
            Self::ExpeditionInProgress => "종료된 원정만 정산할 수 있습니다.",
            Self::NonProductRun => "연습 원정에는 메타 보상이 지급되지 않습니다.",
            Self::DuplicateTransaction => "이미 정산한 원정입니다.",
        })
    }
}

impl std::error::Error for ProfileError {}

pub fn craft_cost(spawn_cost: u16) -> u32 {
    (2.2 * f64::from(spawn_cost).powf(1.5) / 10.0).round() as u32 * 10
}

pub fn discovery_requirement(spawn_cost: u16) -> Option<u32> {
    Some(match spawn_cost {
        10..=45 => 3,
        50..=65 => 5,
        70..=90 => 6,
        95..=125 => 8,
        130..=160 => 10,
        _ => return None,
    })
}

fn craft_terms(kind: PieceType) -> Option<(u32, u32)> {
    let cost = pieces::spawn::metadata(kind)?.spawn_cost;
    Some((discovery_requirement(cost)?, craft_cost(cost)))
}

pub(crate) fn roster_spawn_cost(roster: &[PlayerPiece]) -> u32 {
    roster
        .iter()
        .filter_map(|piece| pieces::spawn::metadata(piece.kind))
        .map(|meta| u32::from(meta.spawn_cost))
        .sum()
}

fn draw_price(draw_count: u32) -> u32 {
    match draw_count {
        0 => 80,
        1 => 150,
        count => 250u32.saturating_add((count - 2).saturating_mul(150)),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetaReward {
    pub reached_floor: u32,
    pub floor_reward: u32,
    pub elites_defeated: u32,
    pub elite_bonus: u32,
    pub bosses_defeated: u32,
    pub boss_bonus: u32,
    pub growth_bonus: u32,
    pub completion_bonus: u32,
    #[serde(default)]
    pub abandoned: bool,
    #[serde(default)]
    pub abandon_penalty: u32,
    pub total: u32,
}

impl MetaReward {
    fn from_game(game: &Game, outcome: ExpeditionOutcome) -> Self {
        let reached_floor = game.floor.clamp(1, EXPEDITION_FLOORS);
        let floor_reward = FLOOR_REWARDS[reached_floor as usize - 1];
        let elites_defeated = game.elites_defeated();
        let elite_bonus = elites_defeated * 15;
        let boss_bonus = game.bosses_defeated * 50;
        let growth =
            roster_spawn_cost(&game.battle.outcome()).saturating_sub(game.starting_spawn_cost());
        let growth_bonus = (growth / 5).min(100);
        let completion_bonus =
            if outcome == ExpeditionOutcome::Victory && reached_floor == EXPEDITION_FLOORS {
                150
            } else {
                0
            };
        let base_total = floor_reward + elite_bonus + boss_bonus + growth_bonus + completion_bonus;
        let abandoned = game.abandoned();
        let (total, abandon_penalty) = if !abandoned {
            (base_total, 0)
        } else if game.cleared_stages == 0 {
            (0, base_total)
        } else {
            let penalized = base_total * 80 / 100;
            (penalized, base_total - penalized)
        };
        Self {
            reached_floor,
            floor_reward,
            elites_defeated,
            elite_bonus,
            bosses_defeated: game.bosses_defeated,
            boss_bonus,
            growth_bonus,
            completion_bonus,
            abandoned,
            abandon_penalty,
            total,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiscoveryProgress {
    pub key: PieceKey,
    pub gained: u32,
    pub count: u32,
    pub required: Option<u32>,
    pub newly_unlocked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpeditionSettlement {
    pub reward: MetaReward,
    pub discoveries: Vec<DiscoveryProgress>,
    pub ascension_unlocked: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DrawResult {
    pub key: &'static str,
    pub name: &'static str,
    pub id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LobbyPiece {
    pub id: u32,
    pub kind: PieceType,
    pub royal: bool,
    pub bound: bool,
    pub random_abilities: Vec<RandomAbilityId>,
}

impl LobbyPiece {
    fn refund(&self) -> u32 {
        let cost = pieces::spawn::metadata(self.kind).map_or(0, |meta| craft_cost(meta.spawn_cost));
        (cost * 3 / 100 * 10).max(20)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    max_ascension_unlocked: u8,
    revision: u64,
    meta_currency: u32,
    discovery_counts: BTreeMap<PieceKey, u32>,
    lobby_inventory: Vec<LobbyPiece>,
    next_lobby_id: u32,
    starting_position: StartingPosition,
    draw_count: u32,
    applied_transactions: BTreeSet<String>,
    settlements: BTreeMap<String, ExpeditionSettlement>,
}

impl Default for Profile {
    fn default() -> Self {
        Self::new()
    }
}

impl Profile {
    pub fn new() -> Self {
        Self {
            max_ascension_unlocked: 0,
            revision: 0,
            meta_currency: 0,
            discovery_counts: BTreeMap::new(),
            lobby_inventory: vec![
                LobbyPiece {
                    id: 1,
                    kind: pieces::KING,
                    royal: true,
                    bound: true,
                    random_abilities: vec![],
                },
                LobbyPiece {
                    id: 2,
                    kind: pieces::QUEEN,
                    royal: false,
                    bound: true,
                    random_abilities: vec![],
                },
            ],
            next_lobby_id: 3,
            starting_position: StartingPosition::empty(),
            draw_count: 0,
            applied_transactions: BTreeSet::new(),
            settlements: BTreeMap::new(),
        }
    }

    pub fn royal_count(&self) -> usize {
        self.lobby_inventory.iter().filter(|p| p.royal).count()
    }

    fn check_royal_protected(&self, ids: &BTreeSet<u32>) -> Result<(), ProfileError> {
        if self
            .lobby_inventory
            .iter()
            .any(|piece| piece.royal && ids.contains(&piece.id))
        {
            return Err(ProfileError::RoyalProtected);
        }
        Ok(())
    }

    fn can_remove_lobby_piece(&self, id: u32) -> bool {
        if self.starting_position.placement(id).is_some() {
            return false;
        }
        self.lobby_inventory
            .iter()
            .any(|p| p.id == id && !p.royal)
    }

    fn can_delete_lobby_piece(&self, id: u32) -> bool {
        self.lobby_inventory
            .iter()
            .any(|p| p.id == id && !p.royal)
    }

    pub fn max_ascension_unlocked(&self) -> u8 {
        self.max_ascension_unlocked
    }

    pub fn meta_currency(&self) -> u32 {
        self.meta_currency
    }

    pub fn discovery_count(&self, kind: PieceType) -> u32 {
        pieces::definition(kind)
            .and_then(|piece| self.discovery_counts.get(&PieceKey::from(piece.key)))
            .copied()
            .unwrap_or(0)
    }

    pub fn starting_position(&self) -> &StartingPosition {
        &self.starting_position
    }

    pub fn next_draw_price(&self) -> u32 {
        draw_price(self.draw_count)
    }

    pub fn lobby_inventory(&self) -> &[LobbyPiece] {
        &self.lobby_inventory
    }

    fn store_piece(&mut self, kind: PieceType) -> Result<u32, ProfileError> {
        let id = self.next_lobby_id;
        self.next_lobby_id = id
            .checked_add(1)
            .ok_or(ProfileError::InventoryIdExhausted)?;
        self.lobby_inventory.push(LobbyPiece {
            id,
            kind,
            royal: false,
            bound: false,
            random_abilities: vec![],
        });
        Ok(id)
    }

    pub fn craft(&mut self, kind: PieceType) -> Result<u32, ProfileError> {
        let (required, cost) = craft_terms(kind).ok_or(ProfileError::CraftUnavailable)?;
        if self.discovery_count(kind) < required {
            return Err(ProfileError::CraftLocked);
        }
        if self.meta_currency < cost {
            return Err(ProfileError::InsufficientCurrency);
        }
        let id = self.store_piece(kind)?;
        self.meta_currency -= cost;
        self.changed();
        Ok(id)
    }

    pub fn draw(&mut self, seed: u32) -> Result<DrawResult, ProfileError> {
        let cost = self.next_draw_price();
        if self.meta_currency < cost {
            return Err(ProfileError::InsufficientCurrency);
        }
        let mut rng = Rng::new(seed);
        let mut roll = rng.index(100);
        let (min, max, _) = DRAW_TIERS
            .into_iter()
            .find(|&(_, _, weight)| {
                if roll < weight {
                    return true;
                }
                roll -= weight;
                false
            })
            .expect("draw weights sum to 100");
        let pool: Vec<_> = pieces::spawn::pool()
            .filter(|(_, metadata)| (min..=max).contains(&metadata.spawn_cost))
            .map(|(kind, _)| kind)
            .collect();
        let kind = *pool
            .get(rng.index(pool.len()))
            .ok_or(ProfileError::EmptyDrawPool)?;
        let definition = pieces::definition(kind).expect("draw pool contains registered pieces");
        let id = self.store_piece(kind)?;
        self.add_discovery(piece_key(kind), 1);
        self.meta_currency -= cost;
        self.draw_count = self.draw_count.saturating_add(1);
        self.changed();
        Ok(DrawResult {
            key: definition.key,
            name: definition.name,
            id,
        })
    }

    fn stored_piece(&self, id: u32) -> Result<&LobbyPiece, ProfileError> {
        if self.starting_position.placement(id).is_some() {
            return Err(ProfileError::AlreadyPlaced);
        }
        self.lobby_inventory
            .iter()
            .find(|piece| piece.id == id)
            .ok_or(ProfileError::InvalidInventorySelection)
    }

    pub fn place_piece(&mut self, id: u32, position: Position) -> Result<(), ProfileError> {
        self.check_placement(position)?;
        let piece = self.stored_piece(id)?;
        let (kind, royal) = (piece.kind, piece.royal);
        self.starting_position.put(position, id, kind, royal);
        self.changed();
        Ok(())
    }

    pub fn remove_prepared_piece(&mut self, position: Position) -> Result<(), ProfileError> {
        self.check_placement(position)?;
        let slots = &mut self.starting_position.slots;
        let index = slots
            .iter()
            .position(|slot| slot.position == position && slot.lobby_id.is_some())
            .ok_or(ProfileError::NoPreparedPiece)?;
        slots.remove(index);
        self.changed();
        Ok(())
    }

    pub fn transfer_royal(&mut self, target_id: u32) -> Result<(), ProfileError> {
        let target = self
            .lobby_inventory
            .iter()
            .find(|piece| piece.id == target_id)
            .ok_or(ProfileError::InvalidInventorySelection)?;
        if target.royal {
            return Err(ProfileError::AlreadyRoyal);
        }
        for piece in &mut self.lobby_inventory {
            piece.royal = piece.id == target_id;
        }
        for slot in &mut self.starting_position.slots {
            if let Some(id) = slot.lobby_id {
                slot.royal = id == target_id;
            }
        }
        self.changed();
        Ok(())
    }

    pub fn sacrifice(&mut self, ids: &[u32]) -> Result<u32, ProfileError> {
        let selected: BTreeSet<_> = ids.iter().copied().collect();
        if selected.is_empty() || selected.len() != ids.len() {
            return Err(ProfileError::InvalidInventorySelection);
        }
        let mut refund = 0u32;
        let mut found = 0;
        for piece in self
            .lobby_inventory
            .iter()
            .filter(|piece| selected.contains(&piece.id))
        {
            if self.starting_position.placement(piece.id).is_some() {
                return Err(ProfileError::AlreadyPlaced);
            }
            refund = refund
                .checked_add(piece.refund())
                .ok_or(ProfileError::CurrencyOverflow)?;
            found += 1;
        }
        if found != selected.len() {
            return Err(ProfileError::InvalidInventorySelection);
        }
        self.check_royal_protected(&selected)?;
        self.meta_currency = self
            .meta_currency
            .checked_add(refund)
            .ok_or(ProfileError::CurrencyOverflow)?;
        self.lobby_inventory
            .retain(|piece| !selected.contains(&piece.id));
        self.changed();
        Ok(refund)
    }

    pub fn enhance(
        &mut self,
        id: u32,
        target: PieceType,
        offerings: &[u32],
    ) -> Result<(), ProfileError> {
        let kind = self.stored_piece(id)?.kind;
        if !upgrades::upgrade_tree()
            .permanent_from(kind)
            .any(|edge| edge.to == target)
        {
            return Err(ProfileError::InvalidUpgrade);
        }
        if offerings.len() != ENHANCEMENT_COST
            || offerings.contains(&id)
            || offerings.iter().collect::<BTreeSet<_>>().len() != ENHANCEMENT_COST
        {
            return Err(ProfileError::InvalidInventorySelection);
        }
        for &offering in offerings {
            self.stored_piece(offering)?;
        }
        let offering_set: BTreeSet<_> = offerings.iter().copied().collect();
        self.check_royal_protected(&offering_set)?;
        self.lobby_inventory.retain_mut(|piece| {
            if piece.id == id {
                piece.kind = target;
            }
            !offerings.contains(&piece.id)
        });
        self.add_discovery(piece_key(target), 1);
        self.changed();
        Ok(())
    }

    pub(crate) fn materialize_roster(&self) -> Result<Vec<PlayerPiece>, ProfileError> {
        let mut roster = self.starting_position.materialize_roster()?;
        for (piece, slot) in roster.iter_mut().zip(self.starting_position.slots()) {
            if let Some(id) = slot.lobby_id {
                let owned = self
                    .lobby_inventory
                    .iter()
                    .find(|owned| owned.id == id)
                    .ok_or(ProfileError::InvalidFormation)?;
                piece.random_abilities.clone_from(&owned.random_abilities);
            }
        }
        Ok(roster)
    }

    pub fn start_expedition(
        &mut self,
        seed: u32,
        expedition_id: Option<String>,
        ascension: u8,
        developer_mode: bool,
    ) -> Result<Game, String> {
        let game = Game::new_with_profile(seed, self, expedition_id, ascension, developer_mode)?;
        let consumed: BTreeSet<u32> = self
            .lobby_inventory
            .iter()
            .filter(|piece| {
                !piece.bound
                    && !piece.royal
                    && self.starting_position.placement(piece.id).is_some()
            })
            .map(|piece| piece.id)
            .collect();
        if !consumed.is_empty() || self.draw_count != 0 {
            self.lobby_inventory
                .retain(|piece| !consumed.contains(&piece.id));
            self.starting_position
                .slots
                .retain(|slot| !slot.lobby_id.is_some_and(|id| consumed.contains(&id)));
            self.draw_count = 0;
            self.changed();
        }
        Ok(game)
    }

    pub fn settle_expedition(&mut self, game: &Game) -> Result<ExpeditionSettlement, ProfileError> {
        if !game.earns_meta_rewards() {
            return Err(ProfileError::NonProductRun);
        }
        let outcome = game.outcome().ok_or(ProfileError::ExpeditionInProgress)?;
        let id = format!("expedition:{}", game.expedition_id());
        if let Some(receipt) = self.settlements.get(&id) {
            return Ok(receipt.clone());
        }
        if self.applied_transactions.contains(&id) {
            return Err(ProfileError::DuplicateTransaction);
        }
        let reward = MetaReward::from_game(game, outcome);
        let mut acquisitions = game.evolution_discoveries().clone();
        for recruited in game
            .recruited_pieces()
            .iter()
            .filter(|piece| piece.kind != pieces::CORPSE)
        {
            let count = acquisitions.entry(piece_key(recruited.kind)).or_default();
            *count = count.saturating_add(1);
        }
        let discoveries = acquisitions
            .into_iter()
            .map(|(key, gained)| {
                let kind = pieces::registry()
                    .definition_for_key(&key.0)
                    .expect("expedition discoveries contain registered kinds")
                    .kind;
                let required = craft_terms(kind).map(|(required, _)| required);
                let previous = self.discovery_counts.get(&key).copied().unwrap_or(0);
                let count = self.add_discovery(key.clone(), gained);
                DiscoveryProgress {
                    key,
                    gained,
                    count,
                    required,
                    newly_unlocked: required.is_some_and(|n| previous < n && count >= n),
                }
            })
            .collect();
        let ascension_unlocked = (reward.completion_bonus > 0
            && game.ascension() == self.max_ascension_unlocked
            && self.max_ascension_unlocked < MAX_ASCENSION)
            .then(|| {
                self.max_ascension_unlocked += 1;
                self.max_ascension_unlocked
            });
        self.meta_currency = self.meta_currency.saturating_add(reward.total);
        let receipt = ExpeditionSettlement {
            reward,
            discoveries,
            ascension_unlocked,
        };
        self.applied_transactions.insert(id.clone());
        self.settlements.insert(id, receipt.clone());
        self.changed();
        Ok(receipt)
    }

    pub fn snapshot(&self) -> ProfileSnapshot {
        ProfileSnapshot {
            max_ascension_unlocked: self.max_ascension_unlocked,
            ascension_entries: (0..=MAX_ASCENSION).map(AscensionRules::for_level).collect(),
            meta_currency: self.meta_currency,
            starting_position: self
                .starting_position
                .slots()
                .iter()
                .map(|slot| {
                    let definition =
                        pieces::definition(slot.kind).expect("registered starting piece");
                    StartingSlotView {
                        cell: battle_cell(slot.position),
                        key: definition.key,
                        name: definition.name,
                        royal: slot.royal,
                        removable: slot.lobby_id.is_some(),
                    }
                })
                .collect(),
            workshop: pieces::registry()
                .battle_definitions()
                .map(|piece| {
                    let count = self.discovery_count(piece.kind);
                    let terms = craft_terms(piece.kind);
                    CraftView {
                        key: piece.key,
                        count,
                        required: terms.map(|(required, _)| required),
                        cost: terms.map(|(_, cost)| cost),
                        unlocked: terms.is_some_and(|(required, _)| count >= required),
                    }
                })
                .collect(),
            next_draw_price: self.next_draw_price(),
            enhancement_cost: ENHANCEMENT_COST,
            draw_count: self.draw_count,
            lobby_inventory: self
                .lobby_inventory
                .iter()
                .map(|piece| {
                    let definition =
                        pieces::definition(piece.kind).expect("registered lobby piece");
                    let upgrades: Vec<_> = upgrades::upgrade_tree()
                        .permanent_from(piece.kind)
                        .map(|edge| pieces::definition(edge.to).expect("registered upgrade").key)
                        .collect();
                    LobbyPieceView {
                        id: piece.id,
                        key: definition.key,
                        name: definition.name,
                        royal: piece.royal,
                        bound: piece.bound,
                        cell: self.starting_position.placement(piece.id),
                        random_abilities: piece
                            .random_abilities
                            .iter()
                            .map(|id| id.view())
                            .collect(),
                        refund: piece.refund(),
                        can_enhance: !upgrades.is_empty(),
                        can_sacrifice: self.can_remove_lobby_piece(piece.id),
                        can_delete: self.can_delete_lobby_piece(piece.id),
                        upgrades,
                    }
                })
                .collect(),
        }
    }

    pub fn developer_set_meta_currency(&mut self, amount: u32) {
        self.meta_currency = amount;
        self.changed();
    }

    pub fn developer_add_discoveries(
        &mut self,
        kind: PieceType,
        count: u32,
    ) -> Result<(), ProfileError> {
        if pieces::definition(kind).is_none() || kind == pieces::CORPSE {
            return Err(ProfileError::UnknownPiece);
        }
        if count > 0 {
            self.add_discovery(piece_key(kind), count);
            self.changed();
        }
        Ok(())
    }

    pub fn developer_add_lobby_piece(&mut self, kind: PieceType) -> Result<u32, ProfileError> {
        if pieces::definition(kind).is_none()
            || kind == pieces::CORPSE
            || pieces::registry().is_monster_only(kind)
        {
            return Err(ProfileError::UnknownPiece);
        }
        let id = self.store_piece(kind)?;
        self.changed();
        Ok(id)
    }

    pub fn developer_remove_lobby_pieces(&mut self, ids: &[u32]) -> Result<(), ProfileError> {
        let selected: BTreeSet<_> = ids.iter().copied().collect();
        if selected.is_empty() || selected.len() != ids.len() {
            return Err(ProfileError::InvalidInventorySelection);
        }
        let found = self
            .lobby_inventory
            .iter()
            .filter(|piece| selected.contains(&piece.id))
            .count();
        if found != selected.len() {
            return Err(ProfileError::InvalidInventorySelection);
        }
        self.check_royal_protected(&selected)?;
        self.starting_position
            .slots
            .retain(|slot| !slot.lobby_id.is_some_and(|id| selected.contains(&id)));
        self.lobby_inventory
            .retain(|piece| !selected.contains(&piece.id));
        self.changed();
        Ok(())
    }

    fn check_placement(&self, position: Position) -> Result<(), ProfileError> {
        if !base_cell(position) || !matches!(position.rank, 6 | 7) {
            return Err(ProfileError::InvalidPosition);
        }
        Ok(())
    }

    fn add_discovery(&mut self, key: PieceKey, amount: u32) -> u32 {
        let count = self.discovery_counts.entry(key).or_default();
        *count = count.saturating_add(amount);
        *count
    }

    fn changed(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct StartingSlotView {
    pub cell: usize,
    pub key: &'static str,
    pub name: &'static str,
    pub royal: bool,
    pub removable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CraftView {
    pub key: &'static str,
    pub count: u32,
    pub required: Option<u32>,
    pub cost: Option<u32>,
    pub unlocked: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileSnapshot {
    pub max_ascension_unlocked: u8,
    pub ascension_entries: Vec<AscensionRules>,
    pub meta_currency: u32,
    pub starting_position: Vec<StartingSlotView>,
    pub workshop: Vec<CraftView>,
    pub next_draw_price: u32,
    pub enhancement_cost: usize,
    pub draw_count: u32,
    pub lobby_inventory: Vec<LobbyPieceView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LobbyPieceView {
    pub id: u32,
    pub key: &'static str,
    pub name: &'static str,
    pub royal: bool,
    pub bound: bool,
    pub cell: Option<usize>,
    pub random_abilities: Vec<crate::RandomAbilityView>,
    pub refund: u32,
    pub can_enhance: bool,
    pub can_sacrifice: bool,
    pub can_delete: bool,
    pub upgrades: Vec<&'static str>,
}
