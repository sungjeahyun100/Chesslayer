use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveHeader {
    pub schema_version: u32,
    pub game_version: String,
    pub ruleset_id: String,
    pub game_mode: String,
}
pub use crate::ai::intent::state::{IntentSave, IntentSlotSave};
pub use crate::ai::state::{BattleSearchRequest, BattleSearchResponse, SearchTicket};
pub use crate::battle::capture::state::CaptureSave;
pub use crate::battle::cell_effects::state::{CellEffectSave, CellSourceSave};
pub use crate::battle::combat_state::state::StatsSave;
pub use crate::battle::mechanics::choices::state::{
    AbilityRef, ChoiceEffectSave, ChoiceTarget, PendingChoiceSave, StatusChangeSave,
};
pub use crate::battle::mechanics::state::{
    AbilityUseSave, MechanicsSave, PieceStatusSave, ShootingSave,
};
pub use crate::battle::specials::boss::state::BossSave;
pub use crate::battle::state::{
    BattleRulesSave, BattleSave, BattleStateSave, BoardSave, LimiterSave, ManaProfile,
    ObjectivesSave, PassiveSave, PieceCombatSave, PieceSave, PlayerPieceSave, RulesProfile,
    TurnSave,
};
pub use crate::battle::timed_effects::state::{SubspaceSave, TimeStopSave, TimedEffectsSave};
pub use crate::cards::state::{CardCombatSave, CardSave};
pub use crate::content::endless::state::{ModifierKey, ScalingSave, SpecialKey};
pub use crate::game::debugger::state::{DebugEventSave, DebugSave, DebugStatusSave};
pub use crate::game::enemy_turn::state::{EnemyPolicySave, EnemyTurnSave, IntentPolicyRef, Tier};
pub use crate::game::inventory::state::InventorySave;
pub use crate::game::nodes::event::state::{
    EventChoiceSave, EventEffectSave, EventOfferSave, EventPieceSave, EventResultSave,
    EventStateSave, OfferKindSave, UpgradeCandidateSave, VisitSave, VisitStage,
};
pub use crate::game::nodes::spec::state::{
    BattleSpecSave, CustomMapSave, CustomNodeSave, NodeSpecSave,
};
pub use crate::game::nodes::state::{DuelSave, NodeStatesSave};
pub use crate::game::progression::state::TraversalSave;
pub use crate::game::rewards::state::{
    ItemStack, RewardOfferSave, RewardSave,
};
pub use crate::game::shop::state::{ProductSave, ShopOfferSave, ShopSave};
pub use crate::game::state::{
    CardRunSave, GameSave, GameStateSave, ProgressSave, ResourcesSave,
    RouteSave, RunHistorySave, SessionSave, UpgradeRecord, UpgradeSource,
};
pub use crate::map::state::{ActMapSave, MapNodeSave};
pub use crate::modes::avenger::events::state::{AmbushBattleSave, AvengerEventSave, BurnSave, EntryDrawSave};
pub use crate::modes::hero::events::state::{HeroEventSave, HeroServiceSave};
pub use crate::modes::hero::rest::state::HeroRestSave;
pub use crate::modes::hero::rewards::HeroRewardSave;
pub use crate::modes::state::{CustomState, DuelFinish, ModeRestSave, ModeSave, RewardValue, VisitBody};

pub use crate::{
    battle::{CaptureCause, Phase},
    cards::CardTurnRule,
    content::{cards::Rarity, RngSave},
    game::{CustomBossPolicy, HiddenSubtype, RouletteOutcome, RunMode, RunPhase},
    map::NodeKind,
    GameResult as BattleResult, ResultReason,
};
pub(crate) type Map<K, V> = std::collections::BTreeMap<K, V>;
pub(crate) type Set<T> = std::collections::BTreeSet<T>;
pub(crate) type NodeId = u32;
pub(crate) type CardId = u32;
pub(crate) type Cell = u8;
pub(crate) use crate::{content::pieces::LayerId, PieceId, PlayerId};
pub(crate) use serde_json::Value;

use crate::{
    content::{encounters::EncounterDefinition, pieces::PieceDefinition, Relic},
    modes::{self, ModeDefinition},
    ActiveAbilityId, PieceType, StatusId,
};
use std::fmt;

pub const SCHEMA_VERSION: u32 = 3;
pub const RULESET_ID: &str = "chesslayer-r7";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    Decode {
        path: String,
        reason: String,
    },
    UnsupportedSchema {
        found: u32,
        expected: u32,
    },
    RulesetMismatch {
        found: String,
        expected: String,
    },
    MissingDefinition {
        path: String,
        registry: String,
        id: String,
    },
    DuplicateId {
        path: String,
        id: String,
    },
    InvalidReference {
        path: String,
        id: String,
    },
    InvalidState {
        path: String,
        reason: String,
    },
    InvalidRng {
        path: String,
    },
    InvalidProgram {
        path: String,
        piece: Option<PieceKey>,
        layer: Option<LayerId>,
    },
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Decode { path, reason } => write!(f, "{path}: {reason}"),
            Self::UnsupportedSchema { found, expected } => {
                write!(f, "unsupported save schema {found}, expected {expected}")
            }
            Self::RulesetMismatch { found, expected } => {
                write!(f, "save ruleset {found} does not match {expected}")
            }
            Self::MissingDefinition { path, registry, id } => {
                write!(f, "{path}: missing {registry} definition {id}")
            }
            Self::DuplicateId { path, id } => write!(f, "{path}: duplicate ID {id}"),
            Self::InvalidReference { path, id } => write!(f, "{path}: invalid reference {id}"),
            Self::InvalidState { path, reason } => write!(f, "{path}: {reason}"),
            Self::InvalidRng { path } => write!(f, "{path}: invalid RNG state"),
            Self::InvalidProgram { path, piece, layer } => {
                write!(
                    f,
                    "{path}: invalid movement program for {piece:?}, layer {layer:?}"
                )
            }
        }
    }
}

impl std::error::Error for SaveError {}

impl SaveHeader {
    pub(crate) fn new(game_mode: &str) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            ruleset_id: RULESET_ID.into(),
            game_version: env!("CARGO_PKG_VERSION").into(),
            game_mode: game_mode.into(),
        }
    }

    pub fn validate(&self) -> Result<(), SaveError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(SaveError::UnsupportedSchema {
                found: self.schema_version,
                expected: SCHEMA_VERSION,
            });
        }
        if self.ruleset_id != RULESET_ID {
            return Err(SaveError::RulesetMismatch {
                found: self.ruleset_id.clone(),
                expected: RULESET_ID.into(),
            });
        }
        Ok(())
    }

    pub(crate) fn context(&self, path: &str, simulator: bool) -> Result<RestoreContext, SaveError> {
        self.validate()?;
        let mode =
            modes::definition(&self.game_mode).ok_or_else(|| SaveError::MissingDefinition {
                path: format!("{path}.header.game_mode"),
                registry: "modes".into(),
                id: self.game_mode.clone(),
            })?;
        Ok(RestoreContext {
            mode,
            path: path.into(),
            simulator,
        })
    }
}

pub(crate) fn decode_json<T: serde::de::DeserializeOwned>(json: &str) -> Result<T, SaveError> {
    #[derive(Deserialize)]
    struct Envelope {
        header: SaveHeader,
    }
    let envelope: Envelope = serde_json::from_str(json).map_err(|err| SaveError::Decode {
        path: "header".into(),
        reason: err.to_string(),
    })?;
    envelope.header.context("save", false)?;
    serde_json::from_str(json).map_err(|err| {
        if err.to_string().starts_with("invalid saved RNG") {
            SaveError::InvalidRng {
                path: format!("save at line {}, column {}", err.line(), err.column()),
            }
        } else {
            SaveError::Decode {
                path: "save".into(),
                reason: err.to_string(),
            }
        }
    })
}

macro_rules! keys {
    ($($name:ident),+ $(,)?) => {$(
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl From<&str> for $name {
            fn from(key: &str) -> Self { Self(key.into()) }
        }
    )+};
}
keys!(
    PieceKey,
    EncounterKey,
    CardKey,
    RelicKey,
    ItemKey,
    StatusKey,
    EventKey,
    AbilityKey,
    ActiveKey,
    CellEffectKey,
    UpgradeKey
);

pub(crate) fn enum_key(value: impl Serialize) -> String {
    serde_json::to_value(value)
        .expect("registered enum key serializes")
        .as_str()
        .expect("registered enum key is a string")
        .into()
}

pub(crate) fn piece_key(kind: PieceType) -> PieceKey {
    crate::content::pieces::registry()
        .definition(kind)
        .expect("product piece has a registered key")
        .key
        .into()
}

#[derive(Clone)]
pub(crate) struct RestoreContext {
    pub(crate) mode: &'static ModeDefinition,
    pub(crate) simulator: bool,
    pub(crate) path: String,
}

impl RestoreContext {
    pub(crate) fn field(&self, field: impl fmt::Display) -> Self {
        Self {
            path: format!("{}.{field}", self.path),
            ..self.clone()
        }
    }

    pub(crate) fn index(&self, index: impl fmt::Display) -> Self {
        Self {
            path: format!("{}[{index}]", self.path),
            ..self.clone()
        }
    }

    pub(crate) fn invalid(&self, reason: impl Into<String>) -> SaveError {
        SaveError::InvalidState {
            path: self.path.clone(),
            reason: reason.into(),
        }
    }

    pub(crate) fn missing(&self, registry: impl Into<String>, id: impl Into<String>) -> SaveError {
        SaveError::MissingDefinition {
            path: self.path.clone(),
            registry: registry.into(),
            id: id.into(),
        }
    }

    pub(crate) fn duplicate(&self, id: impl fmt::Display) -> SaveError {
        SaveError::DuplicateId {
            path: self.path.clone(),
            id: id.to_string(),
        }
    }

    pub(crate) fn reference(&self, id: impl fmt::Display) -> SaveError {
        SaveError::InvalidReference {
            path: self.path.clone(),
            id: id.to_string(),
        }
    }

    pub(crate) fn unique<'a, T>(
        &self,
        entries: impl Iterator<Item = &'a T>,
        key: &str,
        registry: &str,
    ) -> Result<&'a T, SaveError> {
        let mut entries = entries;
        let entry = entries.next().ok_or_else(|| self.missing(registry, key))?;
        if entries.next().is_some() {
            return Err(self.duplicate(key));
        }
        Ok(entry)
    }

    pub(crate) fn definition(&self, key: &PieceKey) -> Result<&'static PieceDefinition, SaveError> {
        self.mode
            .piece_catalog()
            .definition_for_key(&key.0)
            .ok_or_else(|| self.missing("pieces", &key.0))
    }

    pub(crate) fn piece(&self, key: &PieceKey) -> Result<PieceType, SaveError> {
        Ok(self.definition(key)?.kind)
    }

    pub(crate) fn encounter(
        &self,
        key: &EncounterKey,
    ) -> Result<&'static EncounterDefinition, SaveError> {
        self.mode.encounter_for_key(&key.0, self.simulator, self)
    }

    pub(crate) fn enum_definition<T: serde::de::DeserializeOwned>(
        &self,
        key: &str,
        registry: &str,
    ) -> Result<T, SaveError> {
        serde_json::from_value(serde_json::Value::String(key.into()))
            .map_err(|_| self.missing(registry, key))
    }

    pub(crate) fn card(&self, key: &CardKey) -> Result<crate::cards::CardKind, SaveError> {
        let kind = self.enum_definition(&key.0, "cards")?;
        if self.mode.cards.is_none() {
            return Err(self.missing(format!("{}.cards", self.mode.character.id), &key.0));
        }
        Ok(kind)
    }

    pub(crate) fn relic(&self, key: &RelicKey) -> Result<Relic, SaveError> {
        let relic = self.enum_definition(&key.0, "relics")?;
        if !self.mode.supports_saved_relic(relic) {
            return Err(self.missing(format!("{}.relics", self.mode.character.id), &key.0));
        }
        Ok(relic)
    }

    pub(crate) fn status(&self, key: &StatusKey) -> Result<StatusId, SaveError> {
        self.enum_definition(&key.0, "statuses")
    }

    pub(crate) fn active(&self, key: &ActiveKey) -> Result<ActiveAbilityId, SaveError> {
        let id: ActiveAbilityId = self.enum_definition(&key.0, "active_abilities")?;
        if id.is_custom()
            && !self.mode.piece_catalog().battle_definitions().any(|piece| {
                piece
                    .active_abilities
                    .iter()
                    .chain(
                        piece
                            .layers
                            .iter()
                            .flat_map(|layer| layer.active_abilities.unwrap_or_default()),
                    )
                    .any(|ability| ability.id() == id)
            })
        {
            return Err(self.missing("active_abilities", &key.0));
        }
        Ok(id)
    }

    pub(crate) fn item(
        &self,
        key: &ItemKey,
    ) -> Result<&'static crate::game::ItemDefinition, SaveError> {
        self.unique(
            self.mode.items().iter().filter(|item| item.id == key.0),
            &key.0,
            "items",
        )
    }

    pub(crate) fn event(&self, key: &EventKey) -> Result<crate::game::EventKind, SaveError> {
        let kind = self.enum_definition(&key.0, "events")?;
        if !self
            .mode
            .route
            .event
            .as_ref()
            .is_some_and(|events| (events.kinds)().contains(&kind))
        {
            return Err(self.missing(format!("{}.events", self.mode.character.id), &key.0));
        }
        Ok(kind)
    }

    pub(crate) fn check_side(&self, side: PlayerId) -> Result<(), SaveError> {
        if side > crate::ENEMY {
            return Err(self.invalid("invalid side"));
        }
        Ok(())
    }

    pub(crate) fn position(&self, cell: u8, cells: usize) -> Result<crate::Position, SaveError> {
        crate::battle_position(usize::from(cell))
            .filter(|_| usize::from(cell) < cells)
            .ok_or_else(|| self.reference(cell))
    }
}

pub(crate) fn required<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    T::deserialize(deserializer)
}

pub(crate) mod map {
    use super::*;

    pub fn serialize<K: Serialize, V: Serialize, S: serde::Serializer>(
        map: &Map<K, V>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(map)
    }

    pub fn deserialize<
        'de,
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
        D: serde::Deserializer<'de>,
    >(
        deserializer: D,
    ) -> Result<Map<K, V>, D::Error> {
        let mut map = Map::new();
        for (key, value) in Vec::<(K, V)>::deserialize(deserializer)? {
            if map.insert(key, value).is_some() {
                return Err(serde::de::Error::custom("duplicate map key"));
            }
        }
        Ok(map)
    }
}

pub(crate) mod set {
    use super::*;

    pub fn serialize<T: Serialize, S: serde::Serializer>(
        set: &Set<T>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(set)
    }

    pub fn deserialize<'de, T: Deserialize<'de> + Ord, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Set<T>, D::Error> {
        let mut set = Set::new();
        for value in Vec::<T>::deserialize(deserializer)? {
            if !set.insert(value) {
                return Err(serde::de::Error::custom("duplicate set member"));
            }
        }
        Ok(set)
    }
}

macro_rules! decimal {
    ($module:ident, $int:ty) => {
        pub(crate) mod $module {
            use super::*;

            pub fn serialize<S: serde::Serializer>(
                value: &$int,
                serializer: S,
            ) -> Result<S::Ok, S::Error> {
                serializer.collect_str(value)
            }

            pub fn deserialize<'de, D: serde::Deserializer<'de>>(
                deserializer: D,
            ) -> Result<$int, D::Error> {
                let text = String::deserialize(deserializer)?;
                let value: $int = text.parse().map_err(serde::de::Error::custom)?;
                if value.to_string() != text {
                    return Err(serde::de::Error::custom("invalid decimal string"));
                }
                Ok(value)
            }
        }
    };
}
decimal!(u64_string, u64);
decimal!(i64_string, i64);

/// Wrap payload-free enums whose existing presentation format is a string.
pub(crate) mod tagged {
    use super::*;

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Unit<T> {
        r#type: T,
    }

    pub fn serialize<T: Serialize, S: serde::Serializer>(
        value: &T,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        Unit { r#type: value }.serialize(serializer)
    }

    pub fn deserialize<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<T, D::Error> {
        Ok(Unit::deserialize(deserializer)?.r#type)
    }

    pub(crate) mod optional {
        use super::*;

        pub fn serialize<T: Serialize, S: serde::Serializer>(
            value: &Option<T>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            value
                .as_ref()
                .map(|value| Unit { r#type: value })
                .serialize(serializer)
        }

        pub fn deserialize<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<T>, D::Error> {
            Ok(Option::<Unit<T>>::deserialize(deserializer)?.map(|value| value.r#type))
        }
    }

    pub(crate) mod list {
        use super::*;

        pub fn serialize<T: Serialize, S: serde::Serializer>(
            values: &[T],
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            serializer.collect_seq(values.iter().map(|value| Unit { r#type: value }))
        }

        pub fn deserialize<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Vec<T>, D::Error> {
            Ok(Vec::<Unit<T>>::deserialize(deserializer)?
                .into_iter()
                .map(|value| value.r#type)
                .collect())
        }
    }
}

pub(crate) mod map_of_sets {
    use super::*;

    #[derive(Deserialize)]
    #[serde(transparent, bound(deserialize = "T: Deserialize<'de> + Ord"))]
    struct Members<T>(#[serde(with = "set")] Set<T>);

    pub fn serialize<K: Serialize, T: Serialize, S: serde::Serializer>(
        values: &Map<K, Set<T>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        map::serialize(values, serializer)
    }

    pub fn deserialize<
        'de,
        K: Deserialize<'de> + Ord,
        T: Deserialize<'de> + Ord,
        D: serde::Deserializer<'de>,
    >(
        deserializer: D,
    ) -> Result<Map<K, Set<T>>, D::Error> {
        let values: Map<K, Members<T>> = map::deserialize(deserializer)?;
        Ok(values
            .into_iter()
            .map(|(key, members)| (key, members.0))
            .collect())
    }
}
