//! Persistent player profile, permanent piece inventory, starting formation, and meta-currencies.
use crate::battle::timed_effects::{base_cell, battle_cell};
use crate::content::{pieces, random_abilities, Rng};
use crate::{PieceId, PieceType, PlayerPiece, Position, RandomAbilityId, RandomAbilityView};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub mod state;

pub use crate::content::random_abilities::MAX_RANDOM_ABILITIES_PER_PIECE;

pub type OwnedPieceId = u64;
pub const MAX_SACRIFICE_PIECES: usize = 3;
pub(crate) const FIRST_STARTING_PIECE_ID: PieceId = 4;

/// Origin of a recruited piece within an expedition, kept separate from permanent export rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecruitmentSource {
    BattleCapture,
    Rest,
    Shop,
    Event,
    Direct,
}

/// Provenance recorded when a piece enters the permanent inventory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum AcquisitionSource {
    ExpeditionRecruit {
        expedition_id: String,
        source: RecruitmentSource,
    },
    DungeonClear {
        expedition_id: String,
        dungeon_id: String,
    },
    Grant {
        label: String,
    },
}

/// Reserved extension point for future permanent piece enhancements.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermanentEnhancement {}

/// Individual piece instance owned in the player's permanent inventory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedPiece {
    pub id: OwnedPieceId,
    pub kind: PieceType,
    pub random_abilities: Vec<RandomAbilityId>,
    pub permanent_enhancement: PermanentEnhancement,
    pub source: Option<AcquisitionSource>,
}

/// Account-wide collection of permanently owned pieces, keyed by unique instance ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermanentInventory {
    next_piece_id: OwnedPieceId,
    pieces: BTreeMap<OwnedPieceId, OwnedPiece>,
}

impl Default for PermanentInventory {
    fn default() -> Self {
        Self {
            next_piece_id: 1,
            pieces: BTreeMap::new(),
        }
    }
}

impl PermanentInventory {
    pub fn next_piece_id(&self) -> OwnedPieceId {
        self.next_piece_id
    }

    pub fn get(&self, id: OwnedPieceId) -> Option<&OwnedPiece> {
        self.pieces.get(&id)
    }

    pub fn pieces(&self) -> impl Iterator<Item = &OwnedPiece> {
        self.pieces.values()
    }

    pub fn len(&self) -> usize {
        self.pieces.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    pub fn count_kind(&self, kind: PieceType) -> usize {
        self.pieces.values().filter(|piece| piece.kind == kind).count()
    }

    fn insert_with_details(
        &mut self,
        kind: PieceType,
        random_abilities: Vec<RandomAbilityId>,
        permanent_enhancement: PermanentEnhancement,
        source: Option<AcquisitionSource>,
    ) -> OwnedPieceId {
        let id = self.next_piece_id;
        self.next_piece_id += 1;
        self.pieces.insert(
            id,
            OwnedPiece {
                id,
                kind,
                random_abilities,
                permanent_enhancement,
                source,
            },
        );
        id
    }

    #[allow(dead_code)]
    pub(crate) fn remove(&mut self, id: OwnedPieceId) -> Option<OwnedPiece> {
        self.pieces.remove(&id)
    }
}

/// A single slot in the player's persistent starting formation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartingSlot {
    pub position: Position,
    pub kind: PieceType,
    pub owned_piece_id: Option<OwnedPieceId>,
    pub royal: bool,
}

/// Persistent starting formation used to materialize independent expedition rosters.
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
    /// Returns the baseline d1 Queen + e1 King starting formation.
    pub fn default_formation() -> Self {
        Self {
            slots: vec![
                StartingSlot {
                    position: Position::new(3, 7),
                    kind: pieces::QUEEN,
                    owned_piece_id: None,
                    royal: false,
                },
                StartingSlot {
                    position: Position::new(4, 7),
                    kind: pieces::KING,
                    owned_piece_id: None,
                    royal: true,
                },
            ],
        }
    }

    /// Validates and constructs a starting position from explicit slots.
    pub fn from_slots(slots: Vec<StartingSlot>) -> Result<Self, ProfileError> {
        validate_slots(&slots)?;
        Ok(Self { slots })
    }

    pub fn slots(&self) -> &[StartingSlot] {
        &self.slots
    }

    pub fn slot_at(&self, position: Position) -> Option<&StartingSlot> {
        self.slots.iter().find(|slot| slot.position == position)
    }

    pub fn contains_owned(&self, owned_piece_id: OwnedPieceId) -> bool {
        self.slots
            .iter()
            .any(|slot| slot.owned_piece_id == Some(owned_piece_id))
    }

    /// Materializes fresh, independent `PlayerPiece` instances for a new expedition.
    pub fn materialize_roster(&self) -> Result<Vec<PlayerPiece>, ProfileError> {
        self.materialize_roster_with_inventory(None)
    }

    pub(crate) fn materialize_roster_with_inventory(
        &self,
        inventory: Option<&PermanentInventory>,
    ) -> Result<Vec<PlayerPiece>, ProfileError> {
        validate_slots(&self.slots)?;
        // IDs start at 4 (Queen=4, King=5 on default formation) and stay below enemy ID 100.
        self.slots
            .iter()
            .enumerate()
            .map(|(index, slot)| {
                let id = FIRST_STARTING_PIECE_ID + index as PieceId;
                let random_abilities = slot
                    .owned_piece_id
                    .and_then(|owned_id| inventory.and_then(|inv| inv.get(owned_id)))
                    .map(|owned| owned.random_abilities.clone())
                    .unwrap_or_default();
                Ok(PlayerPiece {
                    id,
                    kind: slot.kind,
                    origin: slot.position,
                    position: Some(slot.position),
                    moved: false,
                    upgrades: vec![],
                    persistent: BTreeMap::from([("royal".into(), i32::from(slot.royal))]),
                    random_abilities,
                })
            })
            .collect()
    }
}

/// Policy constraints for formation edits; player starting pieces are restricted to ranks 1 and 2 (internal ranks 7 and 6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormationPolicy {
    pub max_pieces: Option<usize>,
    pub allowed_ranks: Option<Vec<i32>>,
    pub allow_duplicate_kinds: bool,
}

impl Default for FormationPolicy {
    fn default() -> Self {
        Self {
            max_pieces: None,
            allowed_ranks: Some(vec![6, 7]),
            allow_duplicate_kinds: true,
        }
    }
}

impl FormationPolicy {
    fn check_position(&self, position: Position) -> Result<(), ProfileError> {
        if !base_cell(position) {
            return Err(ProfileError::InvalidPosition(position));
        }
        if let Some(ranks) = &self.allowed_ranks {
            if !ranks.contains(&position.rank) {
                return Err(ProfileError::PositionOutsidePolicy(position));
            }
        }
        Ok(())
    }
}

/// Permanent meta-progression currencies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileCurrencies {
    pub join_shards: u32,
    pub position_shards: u32,
    pub join_contracts: u32,
    pub position_swaps: u32,
}

/// Shard currency type granted by sacrificing an owned piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShardKind {
    JoinShard,
    PositionShard,
}

/// Contract currency type obtained by exchanging shards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContractKind {
    JoinContract,
    PositionContract,
}

/// Configurable shard costs required to exchange for contracts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractExchangeRates {
    pub join_contract_cost: u32,
    pub position_contract_cost: u32,
}

impl Default for ContractExchangeRates {
    fn default() -> Self {
        Self {
            join_contract_cost: 50,
            position_contract_cost: 30,
        }
    }
}

impl ContractExchangeRates {
    pub fn cost_for(&self, contract: ContractKind) -> u32 {
        match contract {
            ContractKind::JoinContract => self.join_contract_cost,
            ContractKind::PositionContract => self.position_contract_cost,
        }
    }
}

/// Authoritative result of sacrificing a permanent piece in the Sacrifice Room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SacrificeResult {
    pub sacrificed_piece_id: OwnedPieceId,
    pub kind: PieceType,
    pub key: &'static str,
    pub name: &'static str,
    pub shard_kind: ShardKind,
    pub shard_amount: u32,
}

/// Summary of a single permanent piece consumed as a sacrifice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SacrificedPieceSummary {
    pub id: OwnedPieceId,
    pub key: &'static str,
    pub name: &'static str,
}

/// Authoritative result of rerolling an owned piece's random abilities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RerollAbilityResult {
    pub target_piece_id: OwnedPieceId,
    pub sacrificed_pieces: Vec<SacrificedPieceSummary>,
    pub previous_abilities: Vec<RandomAbilityView>,
    pub new_abilities: Vec<RandomAbilityView>,
}

/// Authoritative result of exchanging shards for a contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ContractExchangeResult {
    pub contract: ContractKind,
    pub shard_kind: ShardKind,
    pub shards_spent: u32,
    pub contracts_gained: u32,
}

/// Authoritative result of enhancing an owned piece in the Enhancement Room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EnhancePieceResult {
    pub target_piece_id: OwnedPieceId,
    pub before_kind: PieceType,
    pub before_key: &'static str,
    pub before_name: &'static str,
    pub target_kind: PieceType,
    pub target_key: &'static str,
    pub target_name: &'static str,
    pub succeeded: bool,
    pub chance_percent: u32,
    pub consumed_piece_ids: Vec<OwnedPieceId>,
    pub granted_ability: Option<RandomAbilityView>,
}

/// Extension point separating permanent enhancement rules from core state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermanentEnhancementPolicy {
    pub enabled: bool,
}

impl Default for PermanentEnhancementPolicy {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// Execution context for contract usage once expedition or additional hub effects are defined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContractUseContext {
    HubFormation,
    Expedition,
}

/// Extension point separating future contract activation contexts from shard exchange rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContractUsePolicy {
    pub hub_formation_enabled: bool,
    pub expedition_item_bridge_enabled: bool,
}

impl Default for ContractUsePolicy {
    fn default() -> Self {
        Self {
            hub_formation_enabled: true,
            expedition_item_bridge_enabled: false,
        }
    }
}

/// Piece reward entry included in a `PermanentRewardGrant`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceGrant {
    pub kind: PieceType,
    pub random_abilities: Vec<RandomAbilityId>,
    pub source: Option<AcquisitionSource>,
}

impl PieceGrant {
    pub fn new(kind: PieceType, source: Option<AcquisitionSource>) -> Self {
        Self {
            kind,
            random_abilities: Vec::new(),
            source,
        }
    }
}

/// Idempotent permanent reward bundle applied to a `Profile` under a unique `grant_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermanentRewardGrant {
    pub grant_id: String,
    pub pieces: Vec<PieceGrant>,
    pub join_shards: u32,
    pub position_shards: u32,
    pub join_contracts: u32,
    pub position_swaps: u32,
}

/// Receipt describing what a committed `PermanentRewardGrant` registered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettlementReceipt {
    pub grant_id: String,
    pub registered_piece_ids: Vec<OwnedPieceId>,
    pub join_shards_added: u32,
    pub position_shards_added: u32,
    pub join_contracts_added: u32,
    pub position_swaps_added: u32,
}

/// Candidate survivor presented for permanent extraction upon clearing a dungeon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClearRewardCandidate {
    pub source_piece_id: PieceId,
    pub kind: PieceType,
    pub random_abilities: Vec<RandomAbilityId>,
}

/// Living player piece snapshot extracted at the end of a cleared expedition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpeditionSurvivor {
    pub source_piece_id: PieceId,
    pub kind: PieceType,
    pub random_abilities: Vec<RandomAbilityId>,
    pub royal: bool,
    pub is_starting: bool,
    pub from_permanent_inventory: bool,
}

/// Policy separating undecided dungeon-clear reward eligibility rules from core engine logic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClearRewardPolicy {
    pub candidate_count: usize,
    pub include_royal: bool,
    pub include_starting_pieces: bool,
    pub include_deployed_owned_pieces: bool,
    pub random_ability_policy: crate::RandomAbilityPolicy,
}

impl Default for ClearRewardPolicy {
    fn default() -> Self {
        Self {
            candidate_count: 3,
            include_royal: true,
            include_starting_pieces: true,
            include_deployed_owned_pieces: true,
            random_ability_policy: crate::RandomAbilityPolicy::default(),
        }
    }
}

/// Pending or claimed dungeon clear reward state persisted across reloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingClearReward {
    pub ascension_unlocked: Option<u8>,
    pub expedition_id: String,
    pub dungeon_id: String,
    pub candidates: Vec<ClearRewardCandidate>,
    pub claimed: bool,
}

/// Errors produced by `Profile` validation and currency operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileError {
    UnknownPiece(PieceType),
    PieceNotOwned(OwnedPieceId),
    PieceAlreadyDeployed(OwnedPieceId),
    InsufficientCurrency,
    InvalidPosition(Position),
    PositionOutsidePolicy(Position),
    CellOccupied(Position),
    CellEmpty(Position),
    NoOpMove(Position),
    MaxPiecesReached(usize),
    DuplicateKindNotAllowed(PieceType),
    InvalidFormation(String),
    DuplicateTransaction(String),
    EmptyTransactionId,
    CurrencyOverflow,
    InvalidSource(String),
    InvalidRandomAbility(String),
    ExpeditionNotVictorious,
    NonProductRun,
    NoPendingClearReward,
    ClearRewardMismatch { expected: String, found: String },
    ClearRewardAlreadyClaimed(String),
    InvalidClearRewardCandidate(PieceId),
    InvalidUpgradeTarget { from: PieceType, to: PieceType },
    UpgradeRequirementNotMet(PieceType),
    InvalidEnhancementMaterials(String),
    CannotRemoveRoyal,
    CannotSacrificeTarget,
    InvalidSacrificePieces(String),
    EmptyRandomAbilityPool,
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownPiece(kind) => write!(f, "등록되지 않은 기물입니다: {kind}"),
            Self::PieceNotOwned(id) => write!(f, "영구 인벤토리에 보유하지 않은 기물입니다: {id}"),
            Self::PieceAlreadyDeployed(id) => {
                write!(f, "이미 시작 포지션에 배치된 기물입니다: {id}")
            }
            Self::InsufficientCurrency => write!(f, "필요한 재화가 부족합니다."),
            Self::InvalidPosition(pos) => {
                write!(f, "보드 밖의 좌표입니다: ({}, {})", pos.file, pos.rank)
            }
            Self::PositionOutsidePolicy(pos) => {
                write!(f, "배치가 허용되지 않은 위치입니다: ({}, {})", pos.file, pos.rank)
            }
            Self::CellOccupied(pos) => {
                write!(f, "이미 다른 기물이 배치된 칸입니다: ({}, {})", pos.file, pos.rank)
            }
            Self::CellEmpty(pos) => {
                write!(f, "선택한 칸에 배치된 기물이 없습니다: ({}, {})", pos.file, pos.rank)
            }
            Self::NoOpMove(pos) => {
                write!(f, "같은 위치로는 이동하거나 교환할 수 없습니다: ({}, {})", pos.file, pos.rank)
            }
            Self::MaxPiecesReached(max) => {
                write!(f, "시작 포지션 최대 기물 수({max})에 도달했습니다.")
            }
            Self::DuplicateKindNotAllowed(kind) => {
                write!(f, "동일한 기물 종류({kind})를 중복 배치할 수 없습니다.")
            }
            Self::InvalidFormation(reason) => write!(f, "유효하지 않은 시작 포지션입니다: {reason}"),
            Self::DuplicateTransaction(id) => {
                write!(f, "이미 처리된 요청 또는 정산입니다: {id}")
            }
            Self::EmptyTransactionId => write!(f, "거래 식별자가 비어 있습니다."),
            Self::CurrencyOverflow => write!(f, "재화 수량 한도를 초과했습니다."),
            Self::InvalidSource(reason) => write!(f, "유효하지 않은 획득 출처입니다: {reason}"),
            Self::InvalidRandomAbility(reason) => {
                write!(f, "유효하지 않은 랜덤 특수능력입니다: {reason}")
            }
            Self::ExpeditionNotVictorious => {
                write!(f, "승리한 원정에 대해서만 던전 클리어 보상을 준비할 수 있습니다.")
            }
            Self::NonProductRun => {
                write!(f, "시뮬레이터나 디버거 원정에서는 영구 클리어 보상을 받을 수 없습니다.")
            }
            Self::NoPendingClearReward => {
                write!(f, "선택할 수 있는 던전 클리어 보상이 없습니다.")
            }
            Self::ClearRewardMismatch { expected, found } => {
                write!(f, "클리어 보상 원정이 일치하지 않습니다: 기대={expected}, 요청={found}")
            }
            Self::ClearRewardAlreadyClaimed(expedition_id) => {
                write!(f, "이미 수령한 던전 클리어 보상입니다: {expedition_id}")
            }
            Self::InvalidClearRewardCandidate(piece_id) => {
                write!(f, "클리어 보상 후보에 존재하지 않는 기물입니다: {piece_id}")
            }
            Self::InvalidUpgradeTarget { from, to } => {
                write!(f, "해당 기물({from})에서 대상 기물({to})로의 영구 강화 경로가 없습니다.")
            }
            Self::UpgradeRequirementNotMet(target) => {
                write!(f, "강화 대상({target})의 선행 보유 조건을 충족하지 못했습니다.")
            }
            Self::InvalidEnhancementMaterials(reason) => {
                write!(f, "유효하지 않은 강화 재료입니다: {reason}")
            }
            Self::CannotRemoveRoyal => {
                write!(f, "로얄 기물은 시작 포지션에서 제거할 수 없습니다.")
            }
            Self::CannotSacrificeTarget => write!(f, "재추첨 대상 기물은 제물로 사용할 수 없습니다."),
            Self::InvalidSacrificePieces(reason) => {
                write!(f, "유효하지 않은 제물 기물입니다: {reason}")
            }
            Self::EmptyRandomAbilityPool => write!(f, "재추첨할 랜덤 특수능력이 없습니다."),
        }
    }
}

impl std::error::Error for ProfileError {}

/// Account-wide persistent profile, independent of active or past `Game` runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    max_ascension_unlocked: u8,
    revision: u64,
    currencies: ProfileCurrencies,
    inventory: PermanentInventory,
    starting_position: StartingPosition,
    pending_clear_reward: Option<PendingClearReward>,
    applied_transactions: BTreeSet<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self::new()
    }
}

impl Profile {
    pub fn new() -> Self {
        Self {
            revision: 0,
            max_ascension_unlocked: 0,
            currencies: ProfileCurrencies::default(),
            inventory: PermanentInventory::default(),
            starting_position: StartingPosition::default_formation(),
            pending_clear_reward: None,
            applied_transactions: BTreeSet::new(),
        }
    }

    pub fn max_ascension_unlocked(&self) -> u8 {
        self.max_ascension_unlocked
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn currencies(&self) -> ProfileCurrencies {
        self.currencies
    }

    /// Developer-only direct override of permanent currencies.
    pub fn developer_set_currencies(&mut self, currencies: ProfileCurrencies) {
        self.currencies = currencies;
        self.revision = self.revision.saturating_add(1);
    }

    /// Returns a formation piece through the developer controls without a transaction ID.
    pub fn developer_return_starting_piece(&mut self, position: Position) -> Result<(), ProfileError> {
        self.return_starting_piece(position, None)
    }

    /// Returns a non-royal formation piece to the permanent inventory for free.
    pub fn return_starting_piece(
        &mut self,
        position: Position,
        request_id: Option<&str>,
    ) -> Result<(), ProfileError> {
        let request_id = self.check_request_id(request_id)?;
        let index = self
            .starting_position
            .slots
            .iter()
            .position(|slot| slot.position == position)
            .ok_or(ProfileError::CellEmpty(position))?;
        self.preserve_removed_starting_piece(index)?;
        self.starting_position.slots.remove(index);
        if let Some(id) = request_id {
            self.applied_transactions.insert(id.to_string());
        }
        self.revision += 1;
        Ok(())
    }

    fn preserve_removed_starting_piece(&mut self, index: usize) -> Result<(), ProfileError> {
        let slot = &self.starting_position.slots[index];
        if slot.royal {
            return Err(ProfileError::CannotRemoveRoyal);
        }
        if slot.owned_piece_id.is_none() {
            ensure_registered_piece(slot.kind)?;
            self.inventory.insert_with_details(
                slot.kind,
                Vec::new(),
                PermanentEnhancement::default(),
                None,
            );
        }
        Ok(())
    }

    /// Developer-only deletion of a formation slot. Owned pieces are removed from the inventory too.
    pub fn developer_remove_starting_piece(&mut self, position: Position) -> Result<(), ProfileError> {
        let index = self
            .starting_position
            .slots
            .iter()
            .position(|slot| slot.position == position)
            .ok_or(ProfileError::CellEmpty(position))?;
        let slot = self.starting_position.slots[index].clone();
        if slot.royal {
            return Err(ProfileError::CannotRemoveRoyal);
        }
        if let Some(owned_id) = slot.owned_piece_id {
            if self.inventory.get(owned_id).is_none() {
                return Err(ProfileError::PieceNotOwned(owned_id));
            }
        }
        self.starting_position.slots.remove(index);
        if let Some(owned_id) = slot.owned_piece_id {
            self.inventory.remove(owned_id);
        }
        self.revision += 1;
        Ok(())
    }

    /// Developer-only deletion of an owned piece from the permanent inventory. Deployed pieces are
    /// removed from the starting formation too; royal slots remain protected.
    pub fn developer_remove_owned_piece(
        &mut self,
        owned_piece_id: OwnedPieceId,
    ) -> Result<(), ProfileError> {
        if self.inventory.get(owned_piece_id).is_none() {
            return Err(ProfileError::PieceNotOwned(owned_piece_id));
        }
        if self
            .starting_position
            .slots
            .iter()
            .any(|slot| slot.royal && slot.owned_piece_id == Some(owned_piece_id))
        {
            return Err(ProfileError::CannotRemoveRoyal);
        }
        self.starting_position
            .slots
            .retain(|slot| slot.owned_piece_id != Some(owned_piece_id));
        self.inventory.remove(owned_piece_id);
        self.revision += 1;
        Ok(())
    }

    /// Developer-only deletion of every owned piece in the permanent inventory. Non-royal deployed
    /// slots referencing deleted pieces are removed; baseline and royal slots remain.
    pub fn developer_clear_inventory(&mut self) {
        let protected_ids: BTreeSet<OwnedPieceId> = self
            .starting_position
            .slots
            .iter()
            .filter(|slot| slot.royal)
            .filter_map(|slot| slot.owned_piece_id)
            .collect();
        let removable_ids: Vec<OwnedPieceId> = self
            .inventory
            .pieces()
            .map(|piece| piece.id)
            .filter(|id| !protected_ids.contains(id))
            .collect();
        if removable_ids.is_empty() {
            return;
        }
        self.starting_position.slots.retain(|slot| {
            slot.owned_piece_id
                .is_none_or(|id| protected_ids.contains(&id))
        });
        for id in removable_ids {
            self.inventory.remove(id);
        }
        self.revision += 1;
    }

    /// Developer-only clearing of the starting formation, returning every non-royal deployed piece to
    /// the inventory while preserving royal slots.
    pub fn developer_clear_starting_position(&mut self) {
        if !self.starting_position.slots.iter().any(|slot| !slot.royal) {
            return;
        }
        let slots = std::mem::take(&mut self.starting_position.slots);
        for slot in slots {
            if slot.royal {
                self.starting_position.slots.push(slot);
                continue;
            }
            if slot.owned_piece_id.is_none() {
                self.inventory.insert_with_details(
                    slot.kind,
                    Vec::new(),
                    PermanentEnhancement::default(),
                    None,
                );
            }
        }
        self.revision += 1;
    }

    /// Developer-only deletion of every non-royal piece in the starting formation. Deployed owned
    /// pieces are removed from the permanent inventory too; royal slots remain.
    pub fn developer_delete_starting_pieces(&mut self) {
        let slots = std::mem::take(&mut self.starting_position.slots);
        let mut removed_any = false;
        for slot in slots {
            if slot.royal {
                self.starting_position.slots.push(slot);
                continue;
            }
            removed_any = true;
            if let Some(owned_id) = slot.owned_piece_id {
                self.inventory.remove(owned_id);
            }
        }
        if removed_any {
            self.revision += 1;
        }
    }

    /// Developer-only reset of the starting formation to the baseline D1 Queen + E1 King layout.
    /// Previously deployed owned pieces remain in the permanent inventory.
    pub fn developer_reset_starting_position(&mut self) {
        self.starting_position = StartingPosition::default_formation();
        self.revision += 1;
    }

    pub fn inventory(&self) -> &PermanentInventory {
        &self.inventory
    }

    pub fn starting_position(&self) -> &StartingPosition {
        &self.starting_position
    }

    pub fn pending_clear_reward(&self) -> Option<&PendingClearReward> {
        self.pending_clear_reward.as_ref()
    }

    /// Materializes the profile's starting position with per-instance random abilities attached.
    pub fn materialize_starting_roster(&self) -> Result<Vec<PlayerPiece>, ProfileError> {
        self.starting_position
            .materialize_roster_with_inventory(Some(&self.inventory))
    }

    pub fn has_applied_transaction(&self, transaction_id: &str) -> bool {
        self.applied_transactions.contains(transaction_id)
    }

    /// Registers a single piece directly into the permanent inventory.
    pub fn register_owned_piece(
        &mut self,
        kind: PieceType,
        source: Option<AcquisitionSource>,
    ) -> Result<OwnedPieceId, ProfileError> {
        self.register_owned_piece_with_abilities(kind, Vec::new(), source)
    }

    /// Registers a piece with per-instance random abilities into the permanent inventory.
    pub fn register_owned_piece_with_abilities(
        &mut self,
        kind: PieceType,
        random_abilities: Vec<RandomAbilityId>,
        source: Option<AcquisitionSource>,
    ) -> Result<OwnedPieceId, ProfileError> {
        ensure_registered_piece(kind)?;
        validate_acquisition_source(source.as_ref())?;
        let id = self.inventory.insert_with_details(
            kind,
            random_abilities,
            PermanentEnhancement::default(),
            source,
        );
        self.revision += 1;
        Ok(id)
    }

    /// Atomically applies an idempotent reward bundle (pieces and/or currencies).
    pub fn apply_reward_grant(
        &mut self,
        grant: PermanentRewardGrant,
    ) -> Result<SettlementReceipt, ProfileError> {
        let grant_id = grant.grant_id.trim();
        if grant_id.is_empty() {
            return Err(ProfileError::EmptyTransactionId);
        }
        if self.applied_transactions.contains(grant_id) {
            return Err(ProfileError::DuplicateTransaction(grant_id.to_string()));
        }
        for piece in &grant.pieces {
            ensure_registered_piece(piece.kind)?;
            validate_acquisition_source(piece.source.as_ref())?;
        }
        let next_join_shards = self
            .currencies
            .join_shards
            .checked_add(grant.join_shards)
            .ok_or(ProfileError::CurrencyOverflow)?;
        let next_position_shards = self
            .currencies
            .position_shards
            .checked_add(grant.position_shards)
            .ok_or(ProfileError::CurrencyOverflow)?;
        let next_contracts = self
            .currencies
            .join_contracts
            .checked_add(grant.join_contracts)
            .ok_or(ProfileError::CurrencyOverflow)?;
        let next_swaps = self
            .currencies
            .position_swaps
            .checked_add(grant.position_swaps)
            .ok_or(ProfileError::CurrencyOverflow)?;

        let mut registered_piece_ids = Vec::with_capacity(grant.pieces.len());
        for piece in grant.pieces {
            registered_piece_ids.push(self.inventory.insert_with_details(
                piece.kind,
                piece.random_abilities,
                PermanentEnhancement::default(),
                piece.source,
            ));
        }
        self.currencies.join_shards = next_join_shards;
        self.currencies.position_shards = next_position_shards;
        self.currencies.join_contracts = next_contracts;
        self.currencies.position_swaps = next_swaps;
        self.applied_transactions.insert(grant_id.to_string());
        self.revision += 1;

        Ok(SettlementReceipt {
            grant_id: grant_id.to_string(),
            registered_piece_ids,
            join_shards_added: grant.join_shards,
            position_shards_added: grant.position_shards,
            join_contracts_added: grant.join_contracts,
            position_swaps_added: grant.position_swaps,
        })
    }

    /// Deploys an owned piece for free, returning any non-royal occupant to the inventory.
    pub fn use_join_contract(
        &mut self,
        owned_piece_id: OwnedPieceId,
        target: Position,
        policy: &FormationPolicy,
        request_id: Option<&str>,
    ) -> Result<(), ProfileError> {
        let request_id = self.check_request_id(request_id)?;
        let kind = self
            .inventory
            .get(owned_piece_id)
            .ok_or(ProfileError::PieceNotOwned(owned_piece_id))?
            .kind;
        ensure_registered_piece(kind)?;
        if self.starting_position.contains_owned(owned_piece_id) {
            return Err(ProfileError::PieceAlreadyDeployed(owned_piece_id));
        }
        policy.check_position(target)?;
        let target_index = self
            .starting_position
            .slots
            .iter()
            .position(|slot| slot.position == target);
        if target_index.is_some_and(|index| self.starting_position.slots[index].royal) {
            return Err(ProfileError::CannotRemoveRoyal);
        }
        if let Some(max) = policy.max_pieces.filter(|_| target_index.is_none()) {
            if self.starting_position.slots.len() >= max {
                return Err(ProfileError::MaxPiecesReached(max));
            }
        }
        if !policy.allow_duplicate_kinds
            && self
                .starting_position
                .slots
                .iter()
                .any(|slot| slot.position != target && slot.kind == kind)
        {
            return Err(ProfileError::DuplicateKindNotAllowed(kind));
        }

        let slot = StartingSlot {
            position: target,
            kind,
            owned_piece_id: Some(owned_piece_id),
            royal: false,
        };
        if let Some(index) = target_index {
            self.preserve_removed_starting_piece(index)?;
            self.starting_position.slots[index] = slot;
        } else {
            self.starting_position.slots.push(slot);
        }
        if let Some(id) = request_id {
            self.applied_transactions.insert(id.to_string());
        }
        self.revision += 1;
        Ok(())
    }

    /// Moves a deployed piece to an empty cell or swaps two deployed pieces for free.
    pub fn use_position_swap(
        &mut self,
        from: Position,
        to: Position,
        policy: &FormationPolicy,
        request_id: Option<&str>,
    ) -> Result<(), ProfileError> {
        let request_id = self.check_request_id(request_id)?.map(str::to_string);
        if !base_cell(from) {
            return Err(ProfileError::InvalidPosition(from));
        }
        policy.check_position(to)?;
        if from == to {
            return Err(ProfileError::NoOpMove(from));
        }
        let from_index = self
            .starting_position
            .slots
            .iter()
            .position(|slot| slot.position == from)
            .ok_or(ProfileError::CellEmpty(from))?;
        let to_index = self
            .starting_position
            .slots
            .iter()
            .position(|slot| slot.position == to);

        if let Some(to_idx) = to_index {
            self.starting_position.slots[from_index].position = to;
            self.starting_position.slots[to_idx].position = from;
        } else {
            self.starting_position.slots[from_index].position = to;
        }
        if let Some(id) = request_id {
            self.applied_transactions.insert(id);
        }
        self.revision += 1;
        Ok(())
    }

    /// Deterministically selects and stores up to `policy.candidate_count` unique surviving
    /// candidates for a cleared expedition. Reloading or re-entering never re-rolls candidates.
    pub fn prepare_clear_reward(
        &mut self,
        expedition_id: &str,
        dungeon_id: &str,
        survivors: &[ExpeditionSurvivor],
        selection_seed: u32,
        policy: &ClearRewardPolicy,
    ) -> Result<&PendingClearReward, ProfileError> {
        let expedition_id = expedition_id.trim();
        if expedition_id.is_empty() {
            return Err(ProfileError::EmptyTransactionId);
        }
        let dungeon_id = dungeon_id.trim();
        if dungeon_id.is_empty() {
            return Err(ProfileError::InvalidSource(
                "던전 식별자가 비어 있습니다.".into(),
            ));
        }
        if self
            .pending_clear_reward
            .as_ref()
            .is_some_and(|pending| pending.expedition_id == expedition_id)
        {
            return Ok(self
                .pending_clear_reward
                .as_ref()
                .expect("matching pending clear reward"));
        }
        let tx_id = clear_reward_tx_id(expedition_id);
        if self.applied_transactions.contains(&tx_id) {
            return Err(ProfileError::ClearRewardAlreadyClaimed(
                expedition_id.to_string(),
            ));
        }

        let _ = &policy.random_ability_policy;
        let registry = pieces::registry();
        let mut seen_piece_ids = BTreeSet::new();
        let mut pool = Vec::new();
        for survivor in survivors {
            if survivor.kind == pieces::CORPSE || registry.definition(survivor.kind).is_none() {
                continue;
            }
            if !policy.include_royal && survivor.royal {
                continue;
            }
            if !policy.include_starting_pieces && survivor.is_starting {
                continue;
            }
            if !policy.include_deployed_owned_pieces && survivor.from_permanent_inventory {
                continue;
            }
            if !seen_piece_ids.insert(survivor.source_piece_id) {
                continue;
            }
            pool.push(ClearRewardCandidate {
                source_piece_id: survivor.source_piece_id,
                kind: survivor.kind,
                random_abilities: survivor.random_abilities.clone(),
            });
        }

        let mut rng = crate::content::Rng::new(selection_seed);
        rng.shuffle(&mut pool);
        pool.truncate(policy.candidate_count);

        let claimed = pool.is_empty();
        if claimed {
            self.applied_transactions.insert(tx_id);
        }
        self.pending_clear_reward = Some(PendingClearReward {
            ascension_unlocked: None,
            expedition_id: expedition_id.to_string(),
            dungeon_id: dungeon_id.to_string(),
            candidates: pool,
            claimed,
        });
        self.revision += 1;
        Ok(self
            .pending_clear_reward
            .as_ref()
            .expect("pending clear reward stored"))
    }

    /// Extracts living pieces from a victorious product `Game` and prepares clear reward candidates.
    pub fn prepare_clear_reward_from_game(
        &mut self,
        game: &crate::game::Game,
        policy: &ClearRewardPolicy,
    ) -> Result<&PendingClearReward, ProfileError> {
        if !game.is_product_run() {
            return Err(ProfileError::NonProductRun);
        }
        if game.outcome() != Some(crate::game::ExpeditionOutcome::Victory) {
            return Err(ProfileError::ExpeditionNotVictorious);
        }
        let mut survivors = game.surviving_pieces();
        for survivor in &mut survivors {
            if survivor.is_starting && survivor.source_piece_id >= FIRST_STARTING_PIECE_ID {
                let slot_index = (survivor.source_piece_id - FIRST_STARTING_PIECE_ID) as usize;
                if let Some(slot) = self.starting_position.slots().get(slot_index) {
                    if slot.owned_piece_id.is_some() {
                        survivor.from_permanent_inventory = true;
                    }
                }
            }
        }
        self.prepare_clear_reward(
            game.expedition_id(),
            &game.clear_reward_dungeon_id(),
            &survivors,
            game.clear_reward_seed(),
            policy,
        )?;
        if game.route().kind == crate::game::ExpeditionKind::Chronicle
            && self.applied_transactions.insert(format!("ascension_clear:{}", game.expedition_id().trim()))
        {
            self.revision += 1;
            if game.ascension() == self.max_ascension_unlocked
                && self.max_ascension_unlocked < crate::ascension::MAX_ASCENSION
            {
                self.max_ascension_unlocked += 1;
                self.pending_clear_reward.as_mut().unwrap().ascension_unlocked =
                    Some(self.max_ascension_unlocked);
            }
        }
        Ok(self.pending_clear_reward.as_ref().expect("pending clear reward stored"))
    }

    /// Claims one candidate from `pending_clear_reward` and registers it into permanent inventory.
    pub fn claim_clear_reward(
        &mut self,
        expedition_id: &str,
        source_piece_id: PieceId,
    ) -> Result<OwnedPieceId, ProfileError> {
        let expedition_id = expedition_id.trim();
        if expedition_id.is_empty() {
            return Err(ProfileError::EmptyTransactionId);
        }
        let pending = self
            .pending_clear_reward
            .as_ref()
            .ok_or(ProfileError::NoPendingClearReward)?;
        if pending.expedition_id != expedition_id {
            return Err(ProfileError::ClearRewardMismatch {
                expected: pending.expedition_id.clone(),
                found: expedition_id.to_string(),
            });
        }
        let tx_id = clear_reward_tx_id(expedition_id);
        if pending.claimed || self.applied_transactions.contains(&tx_id) {
            return Err(ProfileError::ClearRewardAlreadyClaimed(
                expedition_id.to_string(),
            ));
        }
        let candidate = pending
            .candidates
            .iter()
            .find(|candidate| candidate.source_piece_id == source_piece_id)
            .ok_or(ProfileError::InvalidClearRewardCandidate(source_piece_id))?
            .clone();
        ensure_registered_piece(candidate.kind)?;
        let dungeon_id = pending.dungeon_id.clone();

        let owned_id = self.inventory.insert_with_details(
            candidate.kind,
            candidate.random_abilities,
            PermanentEnhancement::default(),
            Some(AcquisitionSource::DungeonClear {
                expedition_id: expedition_id.to_string(),
                dungeon_id,
            }),
        );
        self.pending_clear_reward
            .as_mut()
            .expect("pending clear reward verified")
            .claimed = true;
        self.applied_transactions.insert(tx_id);
        self.revision += 1;
        Ok(owned_id)
    }

    /// Rerolls an owned piece's random abilities in exchange for 1..=3 distinct undeployed pieces.
    pub fn reroll_random_abilities(
        &mut self,
        target_piece_id: OwnedPieceId,
        sacrifice_piece_ids: &[OwnedPieceId],
        seed: u32,
        request_id: Option<&str>,
    ) -> Result<RerollAbilityResult, ProfileError> {
        let request_id = self.check_request_id(request_id)?.map(str::to_string);
        if sacrifice_piece_ids.is_empty() || sacrifice_piece_ids.len() > MAX_SACRIFICE_PIECES {
            return Err(ProfileError::InvalidSacrificePieces(
                "제물 기물은 1기 이상 3기 이하만 투입할 수 있습니다.".into(),
            ));
        }
        let target = self
            .inventory
            .get(target_piece_id)
            .ok_or(ProfileError::PieceNotOwned(target_piece_id))?;
        ensure_registered_piece(target.kind)?;
        let previous_ability_ids = target.random_abilities.clone();

        let registry = pieces::registry();
        let mut seen_sacrifices = BTreeSet::new();
        let mut sacrificed_pieces = Vec::with_capacity(sacrifice_piece_ids.len());
        for &sacrifice_id in sacrifice_piece_ids {
            if sacrifice_id == target_piece_id {
                return Err(ProfileError::CannotSacrificeTarget);
            }
            if !seen_sacrifices.insert(sacrifice_id) {
                return Err(ProfileError::InvalidSacrificePieces(format!(
                    "중복된 제물 기물입니다: {sacrifice_id}"
                )));
            }
            let sacrifice = self
                .inventory
                .get(sacrifice_id)
                .ok_or(ProfileError::PieceNotOwned(sacrifice_id))?;
            ensure_registered_piece(sacrifice.kind)?;
            if self.starting_position.contains_owned(sacrifice_id) {
                return Err(ProfileError::PieceAlreadyDeployed(sacrifice_id));
            }
            let definition = registry
                .definition(sacrifice.kind)
                .expect("sacrifice piece kind was validated");
            sacrificed_pieces.push(SacrificedPieceSummary {
                id: sacrifice_id,
                key: definition.key,
                name: definition.name,
            });
        }

        let mut context = self.revision ^ target_piece_id.rotate_left(17);
        for (idx, &sacrifice_id) in sacrifice_piece_ids.iter().enumerate() {
            context ^= sacrifice_id.rotate_left(((idx as u32) * 13 + 39) % 64);
        }
        let mut rng = Rng::new(seed ^ context as u32 ^ (context >> 32) as u32);
        let count = sacrifice_piece_ids.len().min(MAX_RANDOM_ABILITIES_PER_PIECE);
        let abilities = random_abilities::reroll(&previous_ability_ids, count, &mut rng)
            .ok_or(ProfileError::EmptyRandomAbilityPool)?;
        let result = RerollAbilityResult {
            target_piece_id,
            sacrificed_pieces,
            previous_abilities: previous_ability_ids
                .iter()
                .copied()
                .map(RandomAbilityId::view)
                .collect(),
            new_abilities: abilities
                .iter()
                .copied()
                .map(RandomAbilityId::view)
                .collect(),
        };

        self.inventory
            .pieces
            .get_mut(&target_piece_id)
            .expect("target piece was validated")
            .random_abilities = abilities;
        for &sacrifice_id in sacrifice_piece_ids {
            self.inventory.remove(sacrifice_id);
        }
        if let Some(id) = request_id {
            self.applied_transactions.insert(id);
        }
        self.revision += 1;
        Ok(result)
    }

    /// Atomically removes an undeployed permanent piece and grants shards equal to its piece score.
    pub fn sacrifice_piece(
        &mut self,
        owned_piece_id: OwnedPieceId,
        request_id: Option<&str>,
    ) -> Result<SacrificeResult, ProfileError> {
        let request_id = self.check_request_id(request_id)?.map(str::to_string);
        let piece = self
            .inventory
            .get(owned_piece_id)
            .ok_or(ProfileError::PieceNotOwned(owned_piece_id))?
            .clone();
        ensure_registered_piece(piece.kind)?;
        if self.starting_position.contains_owned(owned_piece_id) {
            return Err(ProfileError::PieceAlreadyDeployed(owned_piece_id));
        }

        let (_, raw_score) = crate::battle::combat_state::classification(piece.kind);
        let shard_amount = u32::try_from(raw_score.max(0)).unwrap_or(0);
        let shard_kind = determine_sacrifice_shard_kind(owned_piece_id, piece.kind);

        let next_shard_total = match shard_kind {
            ShardKind::JoinShard => self
                .currencies
                .join_shards
                .checked_add(shard_amount)
                .ok_or(ProfileError::CurrencyOverflow)?,
            ShardKind::PositionShard => self
                .currencies
                .position_shards
                .checked_add(shard_amount)
                .ok_or(ProfileError::CurrencyOverflow)?,
        };

        let def = pieces::registry().definition(piece.kind);
        let removed = self
            .inventory
            .remove(owned_piece_id)
            .ok_or(ProfileError::PieceNotOwned(owned_piece_id))?;
        match shard_kind {
            ShardKind::JoinShard => self.currencies.join_shards = next_shard_total,
            ShardKind::PositionShard => self.currencies.position_shards = next_shard_total,
        }
        if let Some(id) = request_id {
            self.applied_transactions.insert(id);
        }
        self.revision += 1;

        Ok(SacrificeResult {
            sacrificed_piece_id: removed.id,
            kind: removed.kind,
            key: def.map_or("unknown", |d| d.key),
            name: def.map_or("알 수 없는 기물", |d| d.name),
            shard_kind,
            shard_amount,
        })
    }

    /// Atomically spends shards according to `rates` to grant 1 contract of `contract`.
    pub fn exchange_shards_for_contract(
        &mut self,
        contract: ContractKind,
        rates: &ContractExchangeRates,
        request_id: Option<&str>,
    ) -> Result<ContractExchangeResult, ProfileError> {
        let request_id = self.check_request_id(request_id)?.map(str::to_string);
        let cost = rates.cost_for(contract);
        let (shard_kind, current_shards, current_contracts) = match contract {
            ContractKind::JoinContract => (
                ShardKind::JoinShard,
                self.currencies.join_shards,
                self.currencies.join_contracts,
            ),
            ContractKind::PositionContract => (
                ShardKind::PositionShard,
                self.currencies.position_shards,
                self.currencies.position_swaps,
            ),
        };
        let next_shards = current_shards
            .checked_sub(cost)
            .ok_or(ProfileError::InsufficientCurrency)?;
        let next_contracts = current_contracts
            .checked_add(1)
            .ok_or(ProfileError::CurrencyOverflow)?;

        match contract {
            ContractKind::JoinContract => {
                self.currencies.join_shards = next_shards;
                self.currencies.join_contracts = next_contracts;
            }
            ContractKind::PositionContract => {
                self.currencies.position_shards = next_shards;
                self.currencies.position_swaps = next_contracts;
            }
        }
        if let Some(id) = request_id {
            self.applied_transactions.insert(id);
        }
        self.revision += 1;

        Ok(ContractExchangeResult {
            contract,
            shard_kind,
            shards_spent: cost,
            contracts_gained: 1,
        })
    }

    /// Attempts to permanently evolve `target_piece_id` into `target_kind` by consuming 1..=3
    /// undeployed inventory pieces. Success chance is `min(100, sum(material piece scores * 2))%`.
    /// On failure, materials are consumed and the target piece remains unchanged.
    /// On success, the target evolves to `target_kind` and gains one random ability.
    pub fn enhance_piece(
        &mut self,
        target_piece_id: OwnedPieceId,
        target_kind: PieceType,
        material_piece_ids: &[OwnedPieceId],
        seed: u32,
        request_id: Option<&str>,
    ) -> Result<EnhancePieceResult, ProfileError> {
        let request_id = self.check_request_id(request_id)?.map(str::to_string);
        let target_piece = self
            .inventory
            .get(target_piece_id)
            .ok_or(ProfileError::PieceNotOwned(target_piece_id))?
            .clone();
        ensure_registered_piece(target_piece.kind)?;
        ensure_registered_piece(target_kind)?;

        let edge = crate::content::upgrades::upgrade_tree()
            .permanent_from(target_piece.kind)
            .find(|edge| edge.to == target_kind)
            .ok_or(ProfileError::InvalidUpgradeTarget {
                from: target_piece.kind,
                to: target_kind,
            })?;

        let requirements_met = edge.required_owned.iter().all(|&required_kind| {
            self.inventory
                .pieces()
                .any(|owned| owned.kind == required_kind)
        });
        if !requirements_met {
            return Err(ProfileError::UpgradeRequirementNotMet(target_kind));
        }

        if material_piece_ids.is_empty() || material_piece_ids.len() > 3 {
            return Err(ProfileError::InvalidEnhancementMaterials(
                "강화 재료는 1기 이상 3기 이하만 투입할 수 있습니다.".into(),
            ));
        }

        let mut seen_materials = BTreeSet::new();
        let mut raw_chance: u32 = 0;
        for &material_id in material_piece_ids {
            if material_id == target_piece_id {
                return Err(ProfileError::InvalidEnhancementMaterials(
                    "강화 대상 기물은 재료로 사용할 수 없습니다.".into(),
                ));
            }
            if !seen_materials.insert(material_id) {
                return Err(ProfileError::InvalidEnhancementMaterials(format!(
                    "중복된 강화 재료 기물입니다: {material_id}"
                )));
            }
            let material = self
                .inventory
                .get(material_id)
                .ok_or(ProfileError::PieceNotOwned(material_id))?;
            ensure_registered_piece(material.kind)?;
            if self.starting_position.contains_owned(material_id) {
                return Err(ProfileError::PieceAlreadyDeployed(material_id));
            }
            let (_, score) = crate::battle::combat_state::classification(material.kind);
            let bonus = u32::try_from(score.max(0))
                .unwrap_or(0)
                .saturating_mul(2);
            raw_chance = raw_chance.saturating_add(bonus);
        }
        let chance_percent = raw_chance.min(100);

        let mut rng = crate::content::Rng::new(seed);
        let succeeded = chance_percent >= 100
            || (chance_percent > 0 && rng.index(100) < usize::try_from(chance_percent).unwrap_or(100));

        let consumed_piece_ids = material_piece_ids.to_vec();
        for &material_id in &consumed_piece_ids {
            self.inventory
                .remove(material_id)
                .ok_or(ProfileError::PieceNotOwned(material_id))?;
        }

        let granted_ability = if succeeded {
            let chosen = if target_piece.random_abilities.len() < MAX_RANDOM_ABILITIES_PER_PIECE
                && !random_abilities::ALL.is_empty()
            {
                let used_categories: Vec<_> = target_piece
                    .random_abilities
                    .iter()
                    .map(|id| id.definition().category)
                    .collect();
                let category_candidates: Vec<RandomAbilityId> = random_abilities::ALL
                    .iter()
                    .filter(|def| !used_categories.contains(&def.category))
                    .map(|def| def.id)
                    .collect();
                let id_candidates: Vec<RandomAbilityId> = random_abilities::ALL
                    .iter()
                    .map(|def| def.id)
                    .filter(|id| !target_piece.random_abilities.contains(id))
                    .collect();
                let selected = if !category_candidates.is_empty() {
                    category_candidates[rng.index(category_candidates.len())]
                } else if !id_candidates.is_empty() {
                    id_candidates[rng.index(id_candidates.len())]
                } else {
                    random_abilities::ALL[rng.index(random_abilities::ALL.len())].id
                };
                Some(selected)
            } else {
                None
            };

            let target_mut = self
                .inventory
                .pieces
                .get_mut(&target_piece_id)
                .ok_or(ProfileError::PieceNotOwned(target_piece_id))?;
            target_mut.kind = target_kind;
            if let Some(ability) = chosen {
                target_mut.random_abilities.push(ability);
            }

            for slot in &mut self.starting_position.slots {
                if slot.owned_piece_id == Some(target_piece_id) {
                    slot.kind = target_kind;
                }
            }
            chosen.map(RandomAbilityId::view)
        } else {
            None
        };

        if let Some(id) = request_id {
            self.applied_transactions.insert(id);
        }
        self.revision += 1;

        let registry = pieces::registry();
        let before_def = registry.definition(target_piece.kind);
        let target_def = registry.definition(target_kind);

        Ok(EnhancePieceResult {
            target_piece_id,
            before_kind: target_piece.kind,
            before_key: before_def.map_or("unknown", |d| d.key),
            before_name: before_def.map_or("알 수 없는 기물", |d| d.name),
            target_kind,
            target_key: target_def.map_or("unknown", |d| d.key),
            target_name: target_def.map_or("알 수 없는 기물", |d| d.name),
            succeeded,
            chance_percent,
            consumed_piece_ids,
            granted_ability,
        })
    }

    pub fn snapshot(&self) -> ProfileSnapshot {
        let registry = pieces::registry();
        let inventory = self
            .inventory
            .pieces()
            .map(|piece| {
                let def = registry.definition(piece.kind);
                let (_, score) = crate::battle::combat_state::classification(piece.kind);
                OwnedPieceView {
                    id: piece.id,
                    kind: piece.kind,
                    key: def.map_or("unknown", |d| d.key),
                    name: def.map_or("알 수 없는 기물", |d| d.name),
                    score,
                    combat_preview: PieceCombatPreview::new(def, &piece.random_abilities),
                    random_abilities: piece
                        .random_abilities
                        .iter()
                        .copied()
                        .map(RandomAbilityId::view)
                        .collect(),
                    deployed: self.starting_position.contains_owned(piece.id),
                    source: piece.source.clone(),
                }
            })
            .collect();
        let starting_position = self
            .starting_position
            .slots()
            .iter()
            .map(|slot| {
                let def = registry.definition(slot.kind);
                let abilities = slot
                    .owned_piece_id
                    .and_then(|id| self.inventory.get(id))
                    .map_or(&[][..], |owned| owned.random_abilities.as_slice());
                StartingSlotView {
                    cell: battle_cell(slot.position),
                    file: slot.position.file,
                    rank: slot.position.rank,
                    kind: slot.kind,
                    key: def.map_or("unknown", |d| d.key),
                    name: def.map_or("알 수 없는 기물", |d| d.name),
                    owned_piece_id: slot.owned_piece_id,
                    royal: slot.royal,
                    combat_preview: PieceCombatPreview::new(def, abilities),
                    random_abilities: abilities.iter().copied().map(RandomAbilityId::view).collect(),
                }
            })
            .collect();
        let pending_clear_reward = self.pending_clear_reward.as_ref().map(|pending| {
            PendingClearRewardView {
                ascension_unlocked: pending.ascension_unlocked,
                expedition_id: pending.expedition_id.clone(),
                dungeon_id: pending.dungeon_id.clone(),
                candidates: pending
                    .candidates
                    .iter()
                    .map(|candidate| {
                        let def = registry.definition(candidate.kind);
                        let (_, score) =
                            crate::battle::combat_state::classification(candidate.kind);
                        ClearRewardCandidateView {
                            source_piece_id: candidate.source_piece_id,
                            kind: candidate.kind,
                            key: def.map_or("unknown", |d| d.key),
                            name: def.map_or("알 수 없는 기물", |d| d.name),
                            score,
                            combat_preview: PieceCombatPreview::new(
                                def,
                                &candidate.random_abilities,
                            ),
                            random_abilities: candidate
                                .random_abilities
                                .iter()
                                .copied()
                                .map(RandomAbilityId::view)
                                .collect(),
                        }
                    })
                    .collect(),
                claimed: pending.claimed,
            }
        });
        let upgrade_paths = crate::content::upgrades::TECH_TREE
            .iter()
            .map(|edge| {
                let from = registry.definition(edge.from).unwrap();
                let to = registry.definition(edge.to).unwrap();
                let required_pieces: Vec<_> = edge
                    .required_owned
                    .iter()
                    .map(|&kind| crate::game::RequiredPieceView {
                        kind,
                        name: registry.piece_name(kind),
                        owned: self.inventory.pieces().any(|piece| piece.kind == kind),
                    })
                    .collect();
                crate::game::UpgradeView {
                    key: edge.key,
                    from: from.kind,
                    from_key: from.key,
                    from_name: from.name,
                    to: to.kind,
                    to_key: to.key,
                    to_name: to.name,
                    effect: edge.effect,
                    requirement: edge.requirement,
                    unlocked: required_pieces.iter().all(|piece| piece.owned),
                    required_pieces,
                }
            })
            .collect();
        ProfileSnapshot {
            max_ascension_unlocked: self.max_ascension_unlocked,
            ascension_entries: (0..=crate::ascension::MAX_ASCENSION)
                .map(|level| AscensionEntryView {
                    rules: crate::ascension::AscensionRules::for_level(level),
                    formation_error: crate::ascension::validate_starting_position_for_ascension(
                        &self.starting_position, level,
                    ).err().map(|error| error.to_string()),
                })
                .collect(),
            revision: self.revision,
            currencies: self.currencies,
            exchange_rates: ContractExchangeRates::default(),
            enhancement_enabled: PermanentEnhancementPolicy::default().enabled,
            inventory,
            starting_position,
            pending_clear_reward,
            upgrade_paths,
        }
    }

    fn check_request_id<'a>(&self, request_id: Option<&'a str>) -> Result<Option<&'a str>, ProfileError> {
        if let Some(id) = request_id {
            let trimmed = id.trim();
            if trimmed.is_empty() {
                return Err(ProfileError::EmptyTransactionId);
            }
            if self.applied_transactions.contains(trimmed) {
                return Err(ProfileError::DuplicateTransaction(trimmed.to_string()));
            }
            return Ok(Some(trimmed));
        }
        Ok(None)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PieceCombatPreview {
    pub stats: crate::game::PieceStatsView,
    pub move_mana_cost: u32,
}

impl PieceCombatPreview {
    fn new(
        definition: Option<&pieces::PieceDefinition>,
        abilities: &[RandomAbilityId],
    ) -> Option<Self> {
        let definition = definition.filter(|_| !abilities.is_empty())?;
        Some(Self {
            stats: crate::game::PieceStatsView::new(crate::CombatStats::preview(
                definition, abilities,
            )),
            move_mana_cost: crate::battle::movement_costs::cost(definition.kind)
                .saturating_add_signed(crate::content::random_abilities::move_mana_delta(abilities)),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OwnedPieceView {
    pub id: OwnedPieceId,
    pub kind: PieceType,
    pub key: &'static str,
    pub name: &'static str,
    pub score: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub combat_preview: Option<PieceCombatPreview>,
    pub random_abilities: Vec<RandomAbilityView>,
    pub deployed: bool,
    pub source: Option<AcquisitionSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClearRewardCandidateView {
    pub source_piece_id: PieceId,
    pub kind: PieceType,
    pub key: &'static str,
    pub name: &'static str,
    pub score: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub combat_preview: Option<PieceCombatPreview>,
    pub random_abilities: Vec<RandomAbilityView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PendingClearRewardView {
    pub ascension_unlocked: Option<u8>,
    pub expedition_id: String,
    pub dungeon_id: String,
    pub candidates: Vec<ClearRewardCandidateView>,
    pub claimed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StartingSlotView {
    pub cell: usize,
    pub file: i32,
    pub rank: i32,
    pub kind: PieceType,
    pub key: &'static str,
    pub name: &'static str,
    pub owned_piece_id: Option<OwnedPieceId>,
    pub royal: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub combat_preview: Option<PieceCombatPreview>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub random_abilities: Vec<RandomAbilityView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProfileSnapshot {
    pub max_ascension_unlocked: u8,
    pub ascension_entries: Vec<AscensionEntryView>,
    pub revision: u64,
    pub currencies: ProfileCurrencies,
    pub exchange_rates: ContractExchangeRates,
    pub enhancement_enabled: bool,
    pub inventory: Vec<OwnedPieceView>,
    pub starting_position: Vec<StartingSlotView>,
    pub pending_clear_reward: Option<PendingClearRewardView>,
    pub upgrade_paths: Vec<crate::game::UpgradeView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AscensionEntryView {
    #[serde(flatten)]
    pub rules: crate::ascension::AscensionRules,
    pub formation_error: Option<String>,
}

/// Deterministically resolves the shard kind granted by sacrificing `owned_piece_id` with a 50/50 split.
pub fn determine_sacrifice_shard_kind(owned_piece_id: OwnedPieceId, kind: PieceType) -> ShardKind {
    let mut x = owned_piece_id
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (u64::from(kind).wrapping_mul(0xbf58_476d_1ce4_e5b9));
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    if (x & 1) == 0 {
        ShardKind::JoinShard
    } else {
        ShardKind::PositionShard
    }
}

fn ensure_registered_piece(kind: PieceType) -> Result<(), ProfileError> {
    if kind == pieces::CORPSE || pieces::registry().definition(kind).is_none() {
        return Err(ProfileError::UnknownPiece(kind));
    }
    Ok(())
}

fn clear_reward_tx_id(expedition_id: &str) -> String {
    format!("clear_reward:{expedition_id}")
}

fn validate_acquisition_source(source: Option<&AcquisitionSource>) -> Result<(), ProfileError> {
    match source {
        Some(AcquisitionSource::ExpeditionRecruit { expedition_id, .. }) => {
            if expedition_id.trim().is_empty() {
                return Err(ProfileError::InvalidSource(
                    "원정 식별자가 비어 있습니다.".into(),
                ));
            }
        }
        Some(AcquisitionSource::DungeonClear {
            expedition_id,
            dungeon_id,
        }) => {
            if expedition_id.trim().is_empty() || dungeon_id.trim().is_empty() {
                return Err(ProfileError::InvalidSource(
                    "던전 클리어 출처의 원정 또는 던전 식별자가 비어 있습니다.".into(),
                ));
            }
        }
        Some(AcquisitionSource::Grant { .. }) | None => {}
    }
    Ok(())
}

fn validate_slots(slots: &[StartingSlot]) -> Result<(), ProfileError> {
    if slots.is_empty() {
        return Err(ProfileError::InvalidFormation(
            "시작 포지션이 비어 있습니다.".into(),
        ));
    }
    let mut occupied = BTreeSet::new();
    let mut owned_ids = BTreeSet::new();
    let mut royal_count = 0usize;
    for slot in slots {
        if !base_cell(slot.position) {
            return Err(ProfileError::InvalidPosition(slot.position));
        }
        if !occupied.insert((slot.position.file, slot.position.rank)) {
            return Err(ProfileError::CellOccupied(slot.position));
        }
        ensure_registered_piece(slot.kind)?;
        if let Some(owned_id) = slot.owned_piece_id {
            if !owned_ids.insert(owned_id) {
                return Err(ProfileError::InvalidFormation(format!(
                    "중복된 영구 기물 ID가 배치되었습니다: {owned_id}"
                )));
            }
        }
        if slot.royal {
            royal_count += 1;
        }
    }
    if royal_count != 1 {
        return Err(ProfileError::InvalidFormation(format!(
            "시작 포지션에는 정확히 1개의 로얄 기물이 있어야 합니다 (현재 {royal_count}개)."
        )));
    }
    Ok(())
}
