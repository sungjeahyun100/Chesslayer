use crate::content::{pieces, upgrades::upgrade_tree};
use crate::profile::StartingPosition;
use serde::Serialize;
use std::fmt;

pub const MAX_ASCENSION: u8 = 3;
const BATTLE_TIME_LIMIT_MS: u32 = 180_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AscensionRules {
    pub level: u8,
    pub battle_time_limit_ms: Option<u32>,
    pub max_starting_pieces: Option<usize>,
    pub require_unenhanced_starting_pieces: bool,
}

impl AscensionRules {
    pub fn for_level(level: u8) -> Self {
        Self {
            level,
            battle_time_limit_ms: (level >= 1).then_some(BATTLE_TIME_LIMIT_MS),
            max_starting_pieces: (level >= 2).then_some(6),
            require_unenhanced_starting_pieces: level >= 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AscensionValidationError {
    InvalidLevel(u8),
    TooManyStartingPieces { count: usize, max: usize },
    EnhancedStartingPieces(Vec<&'static str>),
}

impl fmt::Display for AscensionValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLevel(level) => write!(f, "승천 {level}단계는 선택할 수 없습니다."),
            Self::TooManyStartingPieces { count, max } => {
                write!(
                    f,
                    "시작 기물은 로얄 포함 최대 {max}기입니다. 현재 {count}기입니다."
                )
            }
            Self::EnhancedStartingPieces(names) => {
                write!(
                    f,
                    "강화된 시작 기물을 편성에서 빼세요. {}",
                    names.join(", ")
                )
            }
        }
    }
}

impl std::error::Error for AscensionValidationError {}

fn starting_piece_count(starting: &StartingPosition) -> usize {
    starting.slots().len()
}

pub fn validate_starting_position_for_ascension(
    starting: &StartingPosition,
    level: u8,
) -> Result<(), AscensionValidationError> {
    if level > MAX_ASCENSION {
        return Err(AscensionValidationError::InvalidLevel(level));
    }
    let rules = AscensionRules::for_level(level);
    if let Some(max) = rules.max_starting_pieces {
        let count = starting_piece_count(starting);
        if count > max {
            return Err(AscensionValidationError::TooManyStartingPieces { count, max });
        }
    }
    if rules.require_unenhanced_starting_pieces {
        let tree = upgrade_tree();
        let registry = pieces::registry();
        let enhanced: Vec<_> = starting
            .slots()
            .iter()
            .filter(|slot| tree.edges().any(|edge| edge.to == slot.kind))
            .filter_map(|slot| registry.definition(slot.kind).map(|piece| piece.name))
            .collect();
        if !enhanced.is_empty() {
            return Err(AscensionValidationError::EnhancedStartingPieces(enhanced));
        }
    }
    Ok(())
}
