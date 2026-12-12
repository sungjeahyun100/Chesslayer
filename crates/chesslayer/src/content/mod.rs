//! Replaceable prototype content and provisional rules, not final game design.
pub mod cards;
pub(crate) mod cell_effects;
pub mod characters;
pub mod compendium;
pub mod encounters;
pub mod endless;
pub mod pieces;
pub mod relics;
pub(crate) mod statuses;
pub use characters::{characters, Character};
pub use encounters::{encounter, ENCOUNTERS};
pub use relics::{Relic, INITIATIVE_TURNS, RELIC_REWARD_POOL};

pub const BASE_MANA: u32 = 3;
pub const DRAW_PER_TURN: usize = 1;
pub const HAND_LIMIT: usize = 10;
pub const HASTE_ACTIONS: u8 = 2;
/// Small deterministic generator: the same seed and commands yield the same run, including WASM.
#[derive(Clone, Hash)]
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(u64::from(seed) + 0x9e3779b97f4a7c15)
    }
    pub fn index(&mut self, len: usize) -> usize {
        let len = len.max(1) as u64;
        // Xorshift visits 1..=u64::MAX. Reject the tail for equally sized buckets.
        let limit = u64::MAX - u64::MAX % len;
        loop {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            if self.0 <= limit {
                return (self.0 % len) as usize;
            }
        }
    }
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.index(i + 1);
            items.swap(i, j);
        }
    }
}

use serde::{Deserialize, Serialize};
use std::num::NonZeroU64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", content = "data")]
pub enum RngSave {
    #[serde(rename = "xorshift64_v1")]
    Xorshift64V1(#[serde(serialize_with = "serialize_rng_bits")] NonZeroU64),
}

fn serialize_rng_bits<S: serde::Serializer>(state: &NonZeroU64, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(&format_args!("{:016x}", state.get()))
}

impl<'de> Deserialize<'de> for RngSave {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            r#type: String,
            data: String,
        }
        let wire = Wire::deserialize(deserializer).map_err(|_| serde::de::Error::custom("invalid saved RNG"))?;
        let bits = (wire.r#type == "xorshift64_v1" && wire.data.len() == 16
            && wire.data.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
            .then(|| u64::from_str_radix(&wire.data, 16).ok())
            .flatten()
            .and_then(NonZeroU64::new)
            .ok_or_else(|| serde::de::Error::custom("invalid saved RNG"))?;
        Ok(Self::Xorshift64V1(bits))
    }
}

impl Rng {
    pub(crate) fn export_state(&self) -> RngSave {
        RngSave::Xorshift64V1(NonZeroU64::new(self.0).expect("xorshift never reaches zero"))
    }

    pub(crate) fn restore_state(state: RngSave) -> Self {
        let RngSave::Xorshift64V1(bits) = state;
        Self(bits.get())
    }
}
