//! Mode-owned save codecs and the tagged payloads used by schema version 2.
use crate::game::{CustomReward, EventView, Game};
use crate::save::{
    AvengerEventSave, CardKey, HeroEventSave, HeroRestSave, HeroRewardSave, ItemStack, RelicKey,
    RestoreContext, SaveError,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeSave {
    #[serde(rename = "type", deserialize_with = "deserialize_mode_tag")]
    kind: String,
    data: CustomState,
}

fn deserialize_mode_tag<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<String, D::Error> {
    let kind = String::deserialize(deserializer)?;
    if super::definition(&kind).is_none_or(|mode| mode.state_codec.is_none()) {
        return Err(serde::de::Error::custom(format_args!(
            "unknown mode state tag {kind:?}"
        )));
    }
    Ok(kind)
}

impl ModeSave {
    pub(super) fn new(kind: &str, state: Option<Value>) -> Self {
        Self {
            kind: kind.into(),
            data: state.into(),
        }
    }

    pub(super) fn restore(
        self,
        kind: &str,
        ctx: &RestoreContext,
    ) -> Result<Option<Value>, SaveError> {
        if self.kind != kind {
            return Err(ctx.invalid("mode state disagrees with the header's mode"));
        }
        Ok(self.data.into())
    }
}

pub(crate) struct ModeStateCodec {
    pub export: fn(Option<Value>) -> ModeSave,
    pub restore: fn(ModeSave, &RestoreContext) -> Result<Option<Value>, SaveError>,
}

pub(crate) struct EventCodec {
    pub export: fn(&EventView) -> VisitBody,
    pub restore: fn(&mut EventView, VisitBody, &RestoreContext) -> Result<(), SaveError>,
}

pub(crate) struct EventDuelRules {
    pub export: fn(u32) -> DuelFinish,
    pub restore: fn(DuelFinish, Option<&EventView>, &RestoreContext) -> Result<u32, SaveError>,
    pub finish: fn(&mut Game, bool) -> Result<(), String>,
}

pub(crate) struct CustomRewardCodec {
    pub export: fn(&CustomReward) -> Option<RewardValue>,
    pub restore: fn(RewardValue, &RestoreContext) -> Result<CustomReward, SaveError>,
}

// These tags are part of the existing save format.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum CustomState {
    Absent,
    Present(Value),
}

impl From<Option<Value>> for CustomState {
    fn from(state: Option<Value>) -> Self {
        state.map_or(Self::Absent, Self::Present)
    }
}

impl From<CustomState> for Option<Value> {
    fn from(state: CustomState) -> Self {
        match state {
            CustomState::Absent => None,
            CustomState::Present(value) => Some(value),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ModeRestSave(pub(crate) HeroRestSave);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum DuelFinish {
    HeroAmbush { instance_id: u32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum VisitBody {
    Avenger(AvengerEventSave),
    Hero(HeroEventSave),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum RewardValue {
    Card(CardKey),
    Relic(RelicKey),
    Hero(HeroRewardSave),
    DebugItem(ItemStack),
}
