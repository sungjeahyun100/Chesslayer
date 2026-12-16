//! Persistent player profile, permanent piece inventory, starting formation, and meta-currencies.
use crate::battle::timed_effects::{base_cell, battle_cell};
use crate::content::pieces;
use crate::{PieceId, PieceType, PlayerPiece, Position};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub mod state;

pub type OwnedPieceId = u64;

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
    Grant {
        label: String,
    },
}

/// Individual piece instance owned in the player's permanent inventory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedPiece {
    pub id: OwnedPieceId,
    pub kind: PieceType,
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

    fn insert(&mut self, kind: PieceType, source: Option<AcquisitionSource>) -> OwnedPieceId {
        let id = self.next_piece_id;
        self.next_piece_id += 1;
        self.pieces.insert(id, OwnedPiece { id, kind, source });
        id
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
        validate_slots(&self.slots)?;
        // IDs start at 4 (Queen=4, King=5 on default formation) and stay below enemy ID 100.
        const FIRST_STARTING_PIECE_ID: PieceId = 4;
        self.slots
            .iter()
            .enumerate()
            .map(|(index, slot)| {
                let id = FIRST_STARTING_PIECE_ID + index as PieceId;
                Ok(PlayerPiece {
                    id,
                    kind: slot.kind,
                    origin: slot.position,
                    position: Some(slot.position),
                    moved: false,
                    upgrades: vec![],
                    persistent: BTreeMap::from([("royal".into(), i32::from(slot.royal))]),
                })
            })
            .collect()
    }
}

/// Optional policy constraints for formation edits; left permissive for undecided game rules.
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
            allowed_ranks: None,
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
    pub join_contracts: u32,
    pub position_swaps: u32,
}

/// Piece reward entry included in a `PermanentRewardGrant`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceGrant {
    pub kind: PieceType,
    pub source: Option<AcquisitionSource>,
}

/// Idempotent permanent reward bundle applied to a `Profile` under a unique `grant_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermanentRewardGrant {
    pub grant_id: String,
    pub pieces: Vec<PieceGrant>,
    pub join_contracts: u32,
    pub position_swaps: u32,
}

/// Receipt describing what a committed `PermanentRewardGrant` registered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettlementReceipt {
    pub grant_id: String,
    pub registered_piece_ids: Vec<OwnedPieceId>,
    pub join_contracts_added: u32,
    pub position_swaps_added: u32,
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
        }
    }
}

impl std::error::Error for ProfileError {}

/// Account-wide persistent profile, independent of active or past `Game` runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    revision: u64,
    currencies: ProfileCurrencies,
    inventory: PermanentInventory,
    starting_position: StartingPosition,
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
            currencies: ProfileCurrencies::default(),
            inventory: PermanentInventory::default(),
            starting_position: StartingPosition::default_formation(),
            applied_transactions: BTreeSet::new(),
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn currencies(&self) -> ProfileCurrencies {
        self.currencies
    }

    pub fn inventory(&self) -> &PermanentInventory {
        &self.inventory
    }

    pub fn starting_position(&self) -> &StartingPosition {
        &self.starting_position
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
        ensure_registered_piece(kind)?;
        validate_acquisition_source(source.as_ref())?;
        let id = self.inventory.insert(kind, source);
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
            registered_piece_ids.push(self.inventory.insert(piece.kind, piece.source));
        }
        self.currencies.join_contracts = next_contracts;
        self.currencies.position_swaps = next_swaps;
        self.applied_transactions.insert(grant_id.to_string());
        self.revision += 1;

        Ok(SettlementReceipt {
            grant_id: grant_id.to_string(),
            registered_piece_ids,
            join_contracts_added: grant.join_contracts,
            position_swaps_added: grant.position_swaps,
        })
    }

    /// Consumes 1 join contract to deploy an owned piece from the permanent inventory onto `target`.
    pub fn use_join_contract(
        &mut self,
        owned_piece_id: OwnedPieceId,
        target: Position,
        policy: &FormationPolicy,
        request_id: Option<&str>,
    ) -> Result<(), ProfileError> {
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
        if self.currencies.join_contracts == 0 {
            return Err(ProfileError::InsufficientCurrency);
        }
        policy.check_position(target)?;
        if self.starting_position.slot_at(target).is_some() {
            return Err(ProfileError::CellOccupied(target));
        }
        if let Some(max) = policy.max_pieces {
            if self.starting_position.slots.len() >= max {
                return Err(ProfileError::MaxPiecesReached(max));
            }
        }
        if !policy.allow_duplicate_kinds
            && self
                .starting_position
                .slots
                .iter()
                .any(|slot| slot.kind == piece.kind)
        {
            return Err(ProfileError::DuplicateKindNotAllowed(piece.kind));
        }

        self.currencies.join_contracts -= 1;
        self.starting_position.slots.push(StartingSlot {
            position: target,
            kind: piece.kind,
            owned_piece_id: Some(owned_piece_id),
            royal: false,
        });
        if let Some(id) = request_id {
            self.applied_transactions.insert(id);
        }
        self.revision += 1;
        Ok(())
    }

    /// Consumes 1 position swap to move a deployed piece to an empty cell or swap two deployed pieces.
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
        if self.currencies.position_swaps == 0 {
            return Err(ProfileError::InsufficientCurrency);
        }
        let to_index = self
            .starting_position
            .slots
            .iter()
            .position(|slot| slot.position == to);

        self.currencies.position_swaps -= 1;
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

    pub fn snapshot(&self) -> ProfileSnapshot {
        let registry = pieces::registry();
        let inventory = self
            .inventory
            .pieces()
            .map(|piece| {
                let def = registry.definition(piece.kind);
                OwnedPieceView {
                    id: piece.id,
                    kind: piece.kind,
                    key: def.map_or("unknown", |d| d.key),
                    name: def.map_or("알 수 없는 기물", |d| d.name),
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
                StartingSlotView {
                    cell: battle_cell(slot.position),
                    file: slot.position.file,
                    rank: slot.position.rank,
                    kind: slot.kind,
                    key: def.map_or("unknown", |d| d.key),
                    name: def.map_or("알 수 없는 기물", |d| d.name),
                    owned_piece_id: slot.owned_piece_id,
                    royal: slot.royal,
                }
            })
            .collect();
        ProfileSnapshot {
            revision: self.revision,
            currencies: self.currencies,
            inventory,
            starting_position,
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
pub struct OwnedPieceView {
    pub id: OwnedPieceId,
    pub kind: PieceType,
    pub key: &'static str,
    pub name: &'static str,
    pub deployed: bool,
    pub source: Option<AcquisitionSource>,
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProfileSnapshot {
    pub revision: u64,
    pub currencies: ProfileCurrencies,
    pub inventory: Vec<OwnedPieceView>,
    pub starting_position: Vec<StartingSlotView>,
}

fn ensure_registered_piece(kind: PieceType) -> Result<(), ProfileError> {
    if kind == pieces::CORPSE || pieces::registry().definition(kind).is_none() {
        return Err(ProfileError::UnknownPiece(kind));
    }
    Ok(())
}

fn validate_acquisition_source(source: Option<&AcquisitionSource>) -> Result<(), ProfileError> {
    if let Some(AcquisitionSource::ExpeditionRecruit { expedition_id, .. }) = source {
        if expedition_id.trim().is_empty() {
            return Err(ProfileError::InvalidSource(
                "원정 식별자가 비어 있습니다.".into(),
            ));
        }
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
