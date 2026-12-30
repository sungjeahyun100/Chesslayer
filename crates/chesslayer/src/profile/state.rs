//! Serialization and validation for the account-wide profile.
use super::{
    craft_terms, ExpeditionSettlement, LobbyPiece, Profile, StartingPosition, StartingSlot,
    QUEEN_HOME,
};
use crate::content::{pieces, random_abilities::MAX_RANDOM_ABILITIES_PER_PIECE};
use crate::save::{piece_key, Cell, PieceKey, SaveError};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const PROFILE_SCHEMA_VERSION: u32 = 9;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileSaveHeader {
    pub schema_version: u32,
    pub game_version: String,
}

impl Default for ProfileSaveHeader {
    fn default() -> Self {
        Self {
            schema_version: PROFILE_SCHEMA_VERSION,
            game_version: env!("CARGO_PKG_VERSION").into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileSave {
    pub header: ProfileSaveHeader,
    pub max_ascension_unlocked: u8,
    #[serde(with = "crate::save::u64_string")]
    pub revision: u64,
    pub meta_currency: u32,
    pub discovery_counts: BTreeMap<PieceKey, u32>,
    pub lobby_inventory: Vec<LobbyPieceSave>,
    pub next_lobby_id: u32,
    pub starting_position: StartingPositionSave,
    pub draw_count: u32,
    #[serde(with = "crate::save::set")]
    pub applied_transactions: BTreeSet<String>,
    pub settlements: BTreeMap<String, ExpeditionSettlement>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LobbyPieceSave {
    pub id: u32,
    pub piece: PieceKey,
    #[serde(default)]
    pub royal: bool,
    #[serde(default)]
    pub bound: bool,
    pub random_abilities: Vec<crate::RandomAbilityId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartingPositionSave {
    pub slots: Vec<StartingSlotSave>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartingSlotSave {
    pub cell: Cell,
    pub piece: PieceKey,
    pub royal: bool,
    pub lobby_id: Option<u32>,
}

impl ProfileSave {
    pub fn from_json(json: &str) -> Result<Self, SaveError> {
        #[derive(Deserialize)]
        struct Envelope {
            header: ProfileSaveHeader,
        }
        let envelope: Envelope = decode(json)?;
        match envelope.header.schema_version {
            PROFILE_SCHEMA_VERSION => decode(json),
            8 => migrate_v8_to_v9(decode(json)?),
            7 => {
                let mut fields: serde_json::Map<_, _> = decode(json)?;
                fields.insert("starter_king".into(), "king".into());
                fields.insert("starter_queen".into(), "queen".into());
                migrate_v8_to_v9(fields)
            }
            6 => {
                let mut fields: serde_json::Map<_, _> = decode(json)?;
                fields.insert("lobby_inventory".into(), serde_json::json!([]));
                fields.insert("next_lobby_id".into(), 1.into());
                fields.insert("starter_king".into(), "king".into());
                fields.insert("starter_queen".into(), "queen".into());
                let mut next_lobby_id = fields
                    .get("next_lobby_id")
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| invalid("next_lobby_id", "missing next_lobby_id"))?
                    as u32;
                let mut added_inventory = Vec::new();
                if let Some(slots) = fields
                    .get_mut("starting_position")
                    .and_then(|sp| sp.get_mut("slots"))
                    .and_then(|s| s.as_array_mut())
                {
                    // In v6 the board itself was the only record of purchased pieces.
                    for slot in slots.iter_mut() {
                        let piece_str = slot
                            .get("piece")
                            .and_then(|v| v.as_str())
                            .ok_or_else(|| invalid("starting_position", "missing slot piece"))?
                            .to_owned();
                        let royal = slot.get("royal").and_then(|v| v.as_bool()).unwrap_or(false);
                        let cell = slot
                            .get("cell")
                            .and_then(|v| v.as_u64())
                            .ok_or_else(|| invalid("starting_position", "missing slot cell"))?;
                        let kind = resolve_piece(&PieceKey::from(piece_str.as_str()), "starting_position")?;
                        if royal
                            || (usize::try_from(cell).ok() == Some(crate::battle_cell(QUEEN_HOME))
                                && kind == pieces::QUEEN)
                        {
                            continue;
                        }
                        if craft_terms(kind).is_none() {
                            return Err(invalid("starting_position", "invalid v6 prepared piece"));
                        }
                        let id = next_lobby_id;
                        next_lobby_id = next_lobby_id
                            .checked_add(1)
                            .ok_or_else(|| invalid("next_lobby_id", "overflow during migration"))?;
                        slot.as_object_mut()
                            .ok_or_else(|| invalid("starting_position", "invalid slot object"))?
                            .insert("lobby_id".into(), id.into());
                        added_inventory.push(serde_json::json!({
                            "id": id,
                            "piece": piece_str,
                            "royal": false,
                            "bound": false,
                            "random_abilities": [],
                        }));
                    }
                }
                fields.insert("lobby_inventory".into(), serde_json::Value::Array(added_inventory));
                fields.insert("next_lobby_id".into(), next_lobby_id.into());
                migrate_v8_to_v9(fields)
            }
            3..=5 => LegacyProfile::migrate(json),
            found => Err(unsupported_schema(found)),
        }
    }
}

fn migrate_v8_to_v9(mut fields: serde_json::Map<String, serde_json::Value>) -> Result<ProfileSave, SaveError> {
    let starter_king = fields
        .remove("starter_king")
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| "king".into());
    let starter_queen = fields
        .remove("starter_queen")
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| "queen".into());
    let mut save: ProfileSave = serde_json::from_value(fields.into()).map_err(decode_error)?;
    let king_id = save.next_lobby_id;
    let queen_id = king_id
        .checked_add(1)
        .ok_or_else(|| invalid("next_lobby_id", "overflow during v8->v9 migration"))?;
    save.next_lobby_id = queen_id
        .checked_add(1)
        .ok_or_else(|| invalid("next_lobby_id", "overflow during v8->v9 migration"))?;

    save.lobby_inventory.push(LobbyPieceSave {
        id: king_id,
        piece: PieceKey(starter_king),
        royal: true,
        bound: true,
        random_abilities: vec![],
    });
    save.lobby_inventory.push(LobbyPieceSave {
        id: queen_id,
        piece: PieceKey(starter_queen),
        royal: false,
        bound: true,
        random_abilities: vec![],
    });
    for slot in &mut save.starting_position.slots {
        if slot.lobby_id.is_none() {
            slot.lobby_id = Some(if slot.royal { king_id } else { queen_id });
        }
    }
    save.header = ProfileSaveHeader::default();
    Ok(save)
}

#[derive(Deserialize)]
struct LegacyProfile {
    #[serde(default)]
    max_ascension_unlocked: u8,
    #[serde(default, with = "crate::save::u64_string")]
    revision: u64,
    inventory: LegacyInventory,
    #[serde(default, with = "crate::save::set")]
    applied_transactions: BTreeSet<String>,
}

#[derive(Deserialize)]
struct LegacyInventory {
    pieces: Vec<LegacyPiece>,
}

#[derive(Deserialize)]
struct LegacyPiece {
    #[serde(with = "crate::save::u64_string")]
    id: u64,
    piece: PieceKey,
}

impl LegacyProfile {
    fn migrate(json: &str) -> Result<ProfileSave, SaveError> {
        let legacy: Self = decode(json)?;
        // Each valid previously owned instance supplies one recorded discovery.
        let mut profile = Profile::new();
        profile.max_ascension_unlocked = legacy.max_ascension_unlocked;
        profile.revision = legacy.revision;
        profile.applied_transactions = legacy.applied_transactions;
        let mut instance_ids = BTreeSet::new();
        for entry in legacy.inventory.pieces {
            if !instance_ids.insert(entry.id) || entry.id == 0 {
                return Err(invalid(
                    "inventory.pieces",
                    "invalid or duplicate legacy piece ID",
                ));
            }
            let key = match entry.piece.0.as_str() {
                "prime_minister" => "double_king",
                "centaur" => "royal_knight",
                "divine_egg" | "typhoon" => continue,
                key => key,
            };
            let kind = resolve_piece(&PieceKey::from(key), "inventory.pieces")?;
            profile.add_discovery(piece_key(kind), 1);
        }
        Ok(profile.export_state())
    }
}

impl Profile {
    pub fn export_state(&self) -> ProfileSave {
        ProfileSave {
            header: ProfileSaveHeader::default(),
            max_ascension_unlocked: self.max_ascension_unlocked,
            revision: self.revision,
            meta_currency: self.meta_currency,
            discovery_counts: self.discovery_counts.clone(),
            lobby_inventory: self
                .lobby_inventory
                .iter()
                .map(|piece| LobbyPieceSave {
                    id: piece.id,
                    piece: piece_key(piece.kind),
                    royal: piece.royal,
                    bound: piece.bound,
                    random_abilities: piece.random_abilities.clone(),
                })
                .collect(),
            next_lobby_id: self.next_lobby_id,
            starting_position: StartingPositionSave {
                slots: self
                    .starting_position
                    .slots()
                    .iter()
                    .map(|slot| StartingSlotSave {
                        cell: crate::battle_cell(slot.position) as Cell,
                        piece: piece_key(slot.kind),
                        royal: slot.royal,
                        lobby_id: slot.lobby_id,
                    })
                    .collect(),
            },
            draw_count: self.draw_count,
            applied_transactions: self.applied_transactions.clone(),
            settlements: self.settlements.clone(),
        }
    }

    pub fn restore_state(save: ProfileSave) -> Result<Self, SaveError> {
        if save.header.schema_version != PROFILE_SCHEMA_VERSION {
            return Err(unsupported_schema(save.header.schema_version));
        }
        if save.max_ascension_unlocked > crate::ascension::MAX_ASCENSION {
            return Err(invalid("max_ascension_unlocked", "invalid ascension level"));
        }
        for (key, &count) in &save.discovery_counts {
            resolve_piece(key, "discovery_counts")?;
            if count == 0 {
                return Err(invalid(
                    "discovery_counts",
                    "discovery counts must be positive",
                ));
            }
        }
        if save
            .applied_transactions
            .iter()
            .any(|id| id.is_empty() || id.trim() != id)
        {
            return Err(invalid("applied_transactions", "invalid transaction ID"));
        }
        if save.next_lobby_id == 0 {
            return Err(invalid("next_lobby_id", "invalid next piece ID"));
        }
        let mut available = BTreeMap::new();
        let mut lobby_inventory = Vec::with_capacity(save.lobby_inventory.len());
        for item in save.lobby_inventory {
            let kind = resolve_piece(&item.piece, "lobby_inventory")?;
            if item.id == 0
                || item.id >= save.next_lobby_id
                || available.insert(item.id, (kind, item.royal)).is_some()
                || pieces::registry().is_monster_only(kind)
                || item.random_abilities.len() > MAX_RANDOM_ABILITIES_PER_PIECE
                || item.random_abilities.iter().collect::<BTreeSet<_>>().len()
                    != item.random_abilities.len()
            {
                return Err(invalid(
                    "lobby_inventory",
                    "invalid lobby piece or duplicate ID",
                ));
            }
            lobby_inventory.push(LobbyPiece {
                id: item.id,
                kind,
                royal: item.royal,
                bound: item.bound,
                random_abilities: item.random_abilities,
            });
        }
        if lobby_inventory.iter().filter(|piece| piece.royal).count() != 1 {
            return Err(invalid(
                "lobby_inventory",
                "profile must contain exactly one royal piece",
            ));
        }
        let slots: Vec<_> = save
            .starting_position
            .slots
            .into_iter()
            .map(|slot| {
                let position = crate::battle_position(usize::from(slot.cell))
                    .filter(|position| matches!(position.rank, 6 | 7))
                    .ok_or_else(|| invalid("starting_position", "position outside ranks 1–2"))?;
                let kind = resolve_piece(&slot.piece, "starting_position")?;
                let valid = slot
                    .lobby_id
                    .is_some_and(|id| available.remove(&id) == Some((kind, slot.royal)));
                if !valid {
                    return Err(invalid(
                        "starting_position",
                        "invalid prepared piece or royal",
                    ));
                }
                Ok(StartingSlot {
                    position,
                    kind,
                    royal: slot.royal,
                    lobby_id: slot.lobby_id,
                })
            })
            .collect::<Result<_, SaveError>>()?;
        let starting_position = StartingPosition::from_prepared_slots(slots)
            .map_err(|error| invalid("starting_position", error.to_string()))?;
        for (id, receipt) in &save.settlements {
            if !save.applied_transactions.contains(id)
                || id.strip_prefix("expedition:").is_none_or(str::is_empty)
                || !(1..=crate::map::EXPEDITION_FLOORS).contains(&receipt.reward.reached_floor)
                || receipt
                    .ascension_unlocked
                    .is_some_and(|level| level > save.max_ascension_unlocked)
            {
                return Err(invalid("settlements", "invalid expedition receipt"));
            }
            for progress in &receipt.discoveries {
                resolve_piece(&progress.key, "settlements.discoveries")?;
                let current = save
                    .discovery_counts
                    .get(&progress.key)
                    .copied()
                    .unwrap_or(0);
                if progress.gained == 0
                    || progress.count > current
                    || progress.gained > progress.count
                {
                    return Err(invalid(
                        "settlements.discoveries",
                        "invalid discovery progress",
                    ));
                }
            }
        }
        Ok(Self {
            max_ascension_unlocked: save.max_ascension_unlocked,
            revision: save.revision,
            meta_currency: save.meta_currency,
            discovery_counts: save.discovery_counts,
            lobby_inventory,
            next_lobby_id: save.next_lobby_id,
            starting_position,
            draw_count: save.draw_count,
            applied_transactions: save.applied_transactions,
            settlements: save.settlements,
        })
    }
}

fn resolve_piece(key: &PieceKey, field: &str) -> Result<crate::PieceType, SaveError> {
    pieces::registry()
        .definition_for_key(&key.0)
        .filter(|piece| piece.kind != pieces::CORPSE)
        .map(|piece| piece.kind)
        .ok_or_else(|| SaveError::MissingDefinition {
            path: format!("profile.{field}"),
            registry: "pieces".into(),
            id: key.0.clone(),
        })
}

fn decode<T: serde::de::DeserializeOwned>(json: &str) -> Result<T, SaveError> {
    serde_json::from_str(json).map_err(decode_error)
}

fn decode_error(error: serde_json::Error) -> SaveError {
    SaveError::Decode {
        path: "profile".into(),
        reason: error.to_string(),
    }
}

fn unsupported_schema(found: u32) -> SaveError {
    SaveError::UnsupportedSchema {
        found,
        expected: PROFILE_SCHEMA_VERSION,
    }
}

fn invalid(field: &str, reason: impl Into<String>) -> SaveError {
    SaveError::InvalidState {
        path: format!("profile.{field}"),
        reason: reason.into(),
    }
}
