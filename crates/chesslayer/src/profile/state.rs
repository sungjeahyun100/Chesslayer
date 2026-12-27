//! Serialization and validation for the account-wide persistent `Profile`.
use super::{
    AcquisitionSource, ClearRewardCandidate, OwnedPiece, OwnedPieceId, PendingClearReward,
    PermanentEnhancement, PermanentInventory, Profile, ProfileCurrencies, StartingPosition,
    StartingSlot,
};
use crate::battle::timed_effects::battle_cell;
use crate::content::pieces;
use crate::save::{piece_key, Cell, PieceKey, SaveError, Set};
use crate::{PieceId, RandomAbilityId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const PROFILE_SCHEMA_VERSION: u32 = 5;
const PROFILE_SCHEMA_WITHOUT_DEVELOPER_FORMATION: u32 = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileSaveHeader {
    pub schema_version: u32,
    pub game_version: String,
}

impl ProfileSaveHeader {
    pub fn new() -> Self {
        Self {
            schema_version: PROFILE_SCHEMA_VERSION,
            game_version: env!("CARGO_PKG_VERSION").into(),
        }
    }

    pub fn validate(&self) -> Result<(), SaveError> {
        if self.schema_version != PROFILE_SCHEMA_VERSION {
            return Err(SaveError::UnsupportedSchema {
                found: self.schema_version,
                expected: PROFILE_SCHEMA_VERSION,
            });
        }
        Ok(())
    }
}

impl Default for ProfileSaveHeader {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileSave {
    #[serde(default)]
    pub max_ascension_unlocked: u8,
    pub header: ProfileSaveHeader,
    #[serde(with = "crate::save::u64_string")]
    pub revision: u64,
    pub currencies: ProfileCurrencies,
    pub inventory: PermanentInventorySave,
    pub starting_position: StartingPositionSave,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_clear_reward: Option<PendingClearRewardSave>,
    #[serde(with = "crate::save::set")]
    pub applied_transactions: Set<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClearRewardCandidateSave {
    pub source_piece_id: PieceId,
    pub piece: PieceKey,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub random_abilities: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingClearRewardSave {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascension_unlocked: Option<u8>,
    pub expedition_id: String,
    pub dungeon_id: String,
    pub candidates: Vec<ClearRewardCandidateSave>,
    pub claimed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermanentInventorySave {
    #[serde(with = "crate::save::u64_string")]
    pub next_piece_id: OwnedPieceId,
    pub pieces: Vec<OwnedPieceSave>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnedPieceSave {
    #[serde(with = "crate::save::u64_string")]
    pub id: OwnedPieceId,
    pub piece: PieceKey,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub random_abilities: Vec<String>,
    #[serde(default)]
    pub permanent_enhancement: PermanentEnhancement,
    #[serde(deserialize_with = "crate::save::required")]
    pub source: Option<AcquisitionSource>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartingPositionSave {
    pub slots: Vec<StartingSlotSave>,
    #[serde(default)]
    pub developer_modified: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartingSlotSave {
    pub cell: Cell,
    pub piece: PieceKey,
    #[serde(with = "optional_u64_string")]
    pub owned_piece_id: Option<OwnedPieceId>,
    pub royal: bool,
}

mod optional_u64_string {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(serde::Serialize, serde::Deserialize)]
    #[serde(transparent)]
    struct Wrapped(#[serde(with = "crate::save::u64_string")] u64);

    pub fn serialize<S: Serializer>(value: &Option<u64>, serializer: S) -> Result<S::Ok, S::Error> {
        value.map(Wrapped).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<u64>, D::Error> {
        Ok(Option::<Wrapped>::deserialize(deserializer)?.map(|w| w.0))
    }
}

fn migrate_piece_key(piece: &mut PieceKey) -> bool {
    piece.0 = match piece.0.as_str() {
        "prime_minister" => "double_king".into(),
        "centaur" => "royal_knight".into(),
        "divine_egg" | "typhoon" => return false,
        _ => return true,
    };
    true
}

impl ProfileSave {
    fn migrate_legacy_pieces(&mut self) {
        self.inventory.pieces.retain_mut(|entry| migrate_piece_key(&mut entry.piece));
        self.starting_position.slots.retain_mut(|slot| {
            if migrate_piece_key(&mut slot.piece) {
                return true;
            }
            // A retired royal still needs an objective at the same starting cell.
            if slot.royal {
                slot.piece = piece_key(pieces::KING);
                slot.owned_piece_id = None;
                return true;
            }
            false
        });
        if let Some(pending) = &mut self.pending_clear_reward {
            pending.candidates.retain_mut(|candidate| migrate_piece_key(&mut candidate.piece));
        }
    }

    pub fn from_json(json: &str) -> Result<Self, SaveError> {
        #[derive(Deserialize)]
        struct Envelope {
            header: HeaderVersion,
        }
        #[derive(Deserialize)]
        struct HeaderVersion {
            schema_version: u32,
        }
        let envelope: Envelope = serde_json::from_str(json).map_err(|err| SaveError::Decode {
            path: "profile.header".into(),
            reason: err.to_string(),
        })?;
        let found = envelope.header.schema_version;
        if !(PROFILE_SCHEMA_WITHOUT_DEVELOPER_FORMATION..=PROFILE_SCHEMA_VERSION).contains(&found) {
            return Err(SaveError::UnsupportedSchema {
                found,
                expected: PROFILE_SCHEMA_VERSION,
            });
        }
        let mut save: ProfileSave = serde_json::from_str(json).map_err(|err| SaveError::Decode {
            path: "profile".into(),
            reason: err.to_string(),
        })?;
        if found == PROFILE_SCHEMA_WITHOUT_DEVELOPER_FORMATION {
            save.starting_position.developer_modified = false;
        }
        save.header.schema_version = PROFILE_SCHEMA_VERSION;
        Ok(save)
    }
}

impl Profile {
    pub fn export_state(&self) -> ProfileSave {
        ProfileSave {
            header: ProfileSaveHeader::new(),
            max_ascension_unlocked: self.max_ascension_unlocked,
            revision: self.revision,
            currencies: self.currencies,
            inventory: PermanentInventorySave {
                next_piece_id: self.inventory.next_piece_id,
                pieces: self
                    .inventory
                    .pieces
                    .values()
                    .map(|piece| OwnedPieceSave {
                        id: piece.id,
                        piece: piece_key(piece.kind),
                        random_abilities: piece
                            .random_abilities
                            .iter()
                            .map(|id| id.key().to_string())
                            .collect(),
                        permanent_enhancement: piece.permanent_enhancement.clone(),
                        source: piece.source.clone(),
                    })
                    .collect(),
            },
            starting_position: StartingPositionSave {
                developer_modified: super::validate_slots(&self.starting_position.slots).is_err(),
                slots: self
                    .starting_position
                    .slots
                    .iter()
                    .map(|slot| StartingSlotSave {
                        cell: battle_cell(slot.position) as u8,
                        piece: piece_key(slot.kind),
                        owned_piece_id: slot.owned_piece_id,
                        royal: slot.royal,
                    })
                    .collect(),
            },
            pending_clear_reward: self.pending_clear_reward.as_ref().map(|pending| {
                PendingClearRewardSave {
                    ascension_unlocked: pending.ascension_unlocked,
                    expedition_id: pending.expedition_id.clone(),
                    dungeon_id: pending.dungeon_id.clone(),
                    candidates: pending
                        .candidates
                        .iter()
                        .map(|candidate| ClearRewardCandidateSave {
                            source_piece_id: candidate.source_piece_id,
                            piece: piece_key(candidate.kind),
                            random_abilities: candidate
                                .random_abilities
                                .iter()
                                .map(|id| id.key().to_string())
                                .collect(),
                        })
                        .collect(),
                    claimed: pending.claimed,
                }
            }),
            applied_transactions: self.applied_transactions.clone(),
        }
    }

    pub fn restore_state(mut save: ProfileSave) -> Result<Self, SaveError> {
        save.header.validate()?;
        save.migrate_legacy_pieces();
        if save.max_ascension_unlocked > crate::ascension::MAX_ASCENSION {
            return Err(SaveError::InvalidState {
                path: "profile.max_ascension_unlocked".into(),
                reason: "invalid ascension level".into(),
            });
        }
        let registry = pieces::registry();

        if save.inventory.next_piece_id < 1 {
            return Err(SaveError::InvalidState {
                path: "profile.inventory.next_piece_id".into(),
                reason: "next_piece_id must be at least 1".into(),
            });
        }
        let mut pieces = BTreeMap::new();
        for (index, entry) in save.inventory.pieces.into_iter().enumerate() {
            let path = format!("profile.inventory.pieces[{index}]");
            if entry.id == 0 || entry.id >= save.inventory.next_piece_id {
                return Err(SaveError::InvalidState {
                    path: format!("{path}.id"),
                    reason: format!("piece id {} is out of range", entry.id),
                });
            }
            if pieces.contains_key(&entry.id) {
                return Err(SaveError::DuplicateId {
                    path: format!("{path}.id"),
                    id: entry.id.to_string(),
                });
            }
            let def = registry
                .definition_for_key(&entry.piece.0)
                .filter(|def| def.kind != pieces::CORPSE)
                .ok_or_else(|| SaveError::MissingDefinition {
                    path: format!("{path}.piece"),
                    registry: "pieces".into(),
                    id: entry.piece.0.clone(),
                })?;
            match &entry.source {
                Some(super::AcquisitionSource::ExpeditionRecruit { expedition_id, .. }) => {
                    if expedition_id.trim().is_empty() {
                        return Err(SaveError::InvalidState {
                            path: format!("{path}.source.expedition_id"),
                            reason: "expedition_id cannot be empty".into(),
                        });
                    }
                }
                Some(super::AcquisitionSource::DungeonClear {
                    expedition_id,
                    dungeon_id,
                }) => {
                    if expedition_id.trim().is_empty() {
                        return Err(SaveError::InvalidState {
                            path: format!("{path}.source.expedition_id"),
                            reason: "expedition_id cannot be empty".into(),
                        });
                    }
                    if dungeon_id.trim().is_empty() {
                        return Err(SaveError::InvalidState {
                            path: format!("{path}.source.dungeon_id"),
                            reason: "dungeon_id cannot be empty".into(),
                        });
                    }
                }
                Some(super::AcquisitionSource::Grant { .. }) | None => {}
            }
            let random_abilities = parse_random_abilities(
                entry.random_abilities,
                &format!("{path}.random_abilities"),
            )?;
            pieces.insert(
                entry.id,
                OwnedPiece {
                    id: entry.id,
                    kind: def.kind,
                    random_abilities,
                    permanent_enhancement: entry.permanent_enhancement,
                    source: entry.source,
                },
            );
        }

        let developer_modified = save.starting_position.developer_modified;
        if save.starting_position.slots.is_empty() && !developer_modified {
            return Err(SaveError::InvalidState {
                path: "profile.starting_position.slots".into(),
                reason: "starting position cannot be empty".into(),
            });
        }
        let mut occupied_cells = BTreeSet::new();
        let mut deployed_owned_ids = BTreeSet::new();
        let mut royal_count = 0usize;
        let mut slots = Vec::with_capacity(save.starting_position.slots.len());

        for (index, slot) in save.starting_position.slots.into_iter().enumerate() {
            let path = format!("profile.starting_position.slots[{index}]");
            let position = crate::battle_position(usize::from(slot.cell))
                .filter(|_| usize::from(slot.cell) < 64)
                .ok_or_else(|| SaveError::InvalidReference {
                    path: format!("{path}.cell"),
                    id: slot.cell.to_string(),
                })?;
            if !occupied_cells.insert(slot.cell) {
                return Err(SaveError::DuplicateId {
                    path: format!("{path}.cell"),
                    id: slot.cell.to_string(),
                });
            }
            let def = registry
                .definition_for_key(&slot.piece.0)
                .filter(|def| def.kind != pieces::CORPSE)
                .ok_or_else(|| SaveError::MissingDefinition {
                    path: format!("{path}.piece"),
                    registry: "pieces".into(),
                    id: slot.piece.0.clone(),
                })?;
            if let Some(owned_id) = slot.owned_piece_id {
                let owned = pieces.get(&owned_id).ok_or_else(|| SaveError::InvalidReference {
                    path: format!("{path}.owned_piece_id"),
                    id: owned_id.to_string(),
                })?;
                if owned.kind != def.kind {
                    return Err(SaveError::InvalidState {
                        path: format!("{path}.piece"),
                        reason: format!(
                            "slot piece {} does not match owned piece {} kind",
                            slot.piece.0, owned_id
                        ),
                    });
                }
                if !deployed_owned_ids.insert(owned_id) {
                    return Err(SaveError::DuplicateId {
                        path: format!("{path}.owned_piece_id"),
                        id: owned_id.to_string(),
                    });
                }
            }
            if slot.royal {
                royal_count += 1;
            }
            slots.push(StartingSlot {
                position,
                kind: def.kind,
                owned_piece_id: slot.owned_piece_id,
                royal: slot.royal,
            });
        }
        if royal_count != 1 && !developer_modified {
            return Err(SaveError::InvalidState {
                path: "profile.starting_position.slots".into(),
                reason: format!("expected exactly 1 royal slot, found {royal_count}"),
            });
        }
        if save.applied_transactions.iter().any(|id| id.trim().is_empty()) {
            return Err(SaveError::InvalidState {
                path: "profile.applied_transactions".into(),
                reason: "transaction id cannot be empty".into(),
            });
        }

        let pending_clear_reward = if let Some(pending) = save.pending_clear_reward {
            if pending.expedition_id.trim().is_empty() {
                return Err(SaveError::InvalidState {
                    path: "profile.pending_clear_reward.expedition_id".into(),
                    reason: "expedition_id cannot be empty".into(),
                });
            }
            if pending.dungeon_id.trim().is_empty() {
                return Err(SaveError::InvalidState {
                    path: "profile.pending_clear_reward.dungeon_id".into(),
                    reason: "dungeon_id cannot be empty".into(),
                });
            }
            let mut seen_candidate_ids = BTreeSet::new();
            let mut candidates = Vec::with_capacity(pending.candidates.len());
            for (index, candidate) in pending.candidates.into_iter().enumerate() {
                let path = format!("profile.pending_clear_reward.candidates[{index}]");
                if !seen_candidate_ids.insert(candidate.source_piece_id) {
                    return Err(SaveError::DuplicateId {
                        path: format!("{path}.source_piece_id"),
                        id: candidate.source_piece_id.to_string(),
                    });
                }
                let def = registry
                    .definition_for_key(&candidate.piece.0)
                    .filter(|def| def.kind != pieces::CORPSE)
                    .ok_or_else(|| SaveError::MissingDefinition {
                        path: format!("{path}.piece"),
                        registry: "pieces".into(),
                        id: candidate.piece.0.clone(),
                    })?;
                let random_abilities = parse_random_abilities(
                    candidate.random_abilities,
                    &format!("{path}.random_abilities"),
                )?;
                candidates.push(ClearRewardCandidate {
                    source_piece_id: candidate.source_piece_id,
                    kind: def.kind,
                    random_abilities,
                });
            }
            if pending.ascension_unlocked.is_some_and(|level| {
                !(1..=save.max_ascension_unlocked).contains(&level) || pending.dungeon_id != "chronicle"
            }) {
                return Err(SaveError::InvalidState {
                    path: "profile.pending_clear_reward.ascension_unlocked".into(),
                    reason: "invalid ascension unlock receipt".into(),
                });
            }
            Some(PendingClearReward {
                ascension_unlocked: pending.ascension_unlocked,
                expedition_id: pending.expedition_id,
                dungeon_id: pending.dungeon_id,
                candidates,
                claimed: pending.claimed,
            })
        } else {
            None
        };

        Ok(Self {
            revision: save.revision,
            max_ascension_unlocked: save.max_ascension_unlocked,
            currencies: save.currencies,
            inventory: PermanentInventory {
                next_piece_id: save.inventory.next_piece_id,
                pieces,
            },
            starting_position: StartingPosition { slots },
            pending_clear_reward,
            applied_transactions: save.applied_transactions,
        })
    }
}

fn parse_random_abilities(
    keys: Vec<String>,
    base_path: &str,
) -> Result<Vec<RandomAbilityId>, SaveError> {
    keys.into_iter()
        .enumerate()
        .map(|(index, key)| {
            let path = format!("{base_path}[{index}]");
            if key.trim().is_empty() {
                return Err(SaveError::InvalidState {
                    path,
                    reason: "random ability key cannot be empty".into(),
                });
            }
            RandomAbilityId::from_key(&key).ok_or_else(|| SaveError::MissingDefinition {
                path,
                registry: "random_abilities".into(),
                id: key,
            })
        })
        .collect()
}
