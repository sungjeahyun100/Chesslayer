use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::battle::{ActiveAbilityDefinition, ShotPath, ShotProfile};
use crate::PieceType;

pub const ELITE_COMMANDO: PieceType = 75;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("킹의 기본 행마와 전방 두 칸 도약 이동·포획을 사용합니다."),
        quick_special: Some("돌격 사격 · 기본 명중률 100%"),
        passive_abilities: &[
            PassivePresentation::new(
                "elite_commando_profile",
                "⌖",
                "정예 돌격 사격",
                "전방 세 방향 4칸 이내 사격(기본 명중 100%, 거리마다 5%p 감소).",
                Some("사격 시"),
            ),
        ],
        ..PiecePresentation::new("킹 + 전방 2칸 도약")
    },
    active_abilities: &[ActiveAbilityDefinition::shot(ShotProfile::new(
        100,
        5,
        4,
        ShotPath::Forward,
    ))],
    value: 70,
    description: "킹·나이트 행마. 돌격 특전대원 사격을 유지하며 기본 명중률이 100%로 증가합니다.",
    ..PieceDefinition::new(ELITE_COMMANDO, "elite_commando", "정예 특전대원", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1);\ntake-move(1,2);\ntake-move(2,1);\ntake-move(2,-1);\ntake-move(1,-2);\ntake-move(-1,-2);\ntake-move(-2,-1);\ntake-move(-2,1);\ntake-move(-1,2)".into()
}
