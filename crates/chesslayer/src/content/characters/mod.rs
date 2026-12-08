//! Playable troop views backed by the mode registry.
use crate::modes;

pub use crate::modes::{definition, ModeInfo as Character};

pub fn characters() -> Vec<Character> {
    modes::MODES.iter().map(|mode| mode.character).collect()
}

pub fn roster(character: &str) -> Vec<crate::PlayerPiece> {
    definition(character).map_or_else(crate::Battle::standard_roster, |mode| {
        mode.starting_roster()
    })
}
