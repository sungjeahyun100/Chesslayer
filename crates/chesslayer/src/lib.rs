//! The authoritative Chesslayer game: battle, content and run progression.
mod ai;
mod battle;
pub mod ascension;
pub mod content;
pub mod game;
pub mod map;
pub mod profile;
pub mod sandbox;
pub mod save;
pub use battle::*;
pub use content::random_abilities::{
    RandomAbilityCategory, RandomAbilityDefinition, RandomAbilityEffect, RandomAbilityId,
    RandomAbilityPolicy, RandomAbilityView,
};
pub use chessembly::{
    apply_default_action, ActionError, ActionStep, Board, BoardError, BouncePoint, BounceSurface,
    DefaultAction, Effect, Piece, PieceId, PieceType, PlayerId, Position,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case", tag = "type", deny_unknown_fields)]
pub enum ResultReason {
    RoyalCaptured,
    Counterattack,
    SelfDefense,
    RacingGoal,
    HillGoal,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case", deny_unknown_fields)]
pub enum GameResult {
    Ongoing,
    Win {
        winner: PlayerId,
        reason: ResultReason,
    },
}
