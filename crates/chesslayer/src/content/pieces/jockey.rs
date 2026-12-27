use super::{movement, PieceDefinition};
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::PieceType;

pub const JOCKEY: PieceType = 93;
pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("킹의 기본 행마에 더해 매 전투·턴 시작에 굴린 주사위 눈(1~6) 행마를 함께 사용합니다."),
        quick_special: Some("매 자신의 턴 주사위를 굴림 · 끝 랭크 도달 승리"),
        passive_abilities: &[
            PassivePresentation::new(
                "jockey_dice",
                "🎲",
                "운명의 주사위",
                "매 전투 시작과 자신의 턴 시작에 주사위를 굴려 1 폰·2 나이트·3 비숍·4 룩·5 퀸·6 킹 행마를 킹 행마에 더합니다.",
                Some("전투·턴 시작 시"),
            ),
            PassivePresentation::new(
                "jockey_goal",
                "⚑",
                "레이싱 승리",
                "상대 진영의 끝 랭크에 도달하면 전투에서 즉시 승리합니다.",
                Some("목표 달성"),
            ),
        ],
        ..PiecePresentation::new("킹 + 주사위 행마")
    },
    combat_profile: Some((crate::PieceClass::Other, 0)),
    rolled_movement: Some(super::RolledMovement {
        additional: Some(super::KING),
        ..super::gambler::MOVEMENT_DIE
    }),
    movement_goal: Some(super::racing_king::finish_line),
    value: 10,
    description: "킹의 기본 행마와 도박꾼의 주사위 행마를 함께 사용합니다. 매 전투 시작과 자신의 턴 시작에 1 폰, 2 나이트, 3 비숍, 4 룩, 5 퀸, 6 킹 행마를 굴립니다. 상대 진영 끝 랭크에 도달하면 승리합니다.",
    ..PieceDefinition::new(JOCKEY, "jockey", "기수가 된 경마사", movement)
};

fn movement() -> String {
    movement::steps(&movement::all_directions())
}
