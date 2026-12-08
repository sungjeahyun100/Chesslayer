use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::battle::{ActiveAbilityDefinition, ShotPath, ShotProfile};
use crate::PieceType;

pub const COMMANDO: PieceType = 74;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("킹의 기본 행마와 전방 두 칸 도약 이동·포획을 사용합니다."),
        quick_special: Some("전방 3방향 4칸 사격"),
        passive_abilities: &[
            PassivePresentation::new(
                "commando_profile",
                "⌖",
                "돌격 사격",
                "전방 세 방향 4칸 이내 사격(기본 명중 90%, 거리마다 5%p 감소).",
                Some("사격 시"),
            ),
        ],
        ..PiecePresentation::new("킹 + 전방 2칸 도약")
    },
    active_abilities: &[ActiveAbilityDefinition::shot(ShotProfile::new(
        90,
        5,
        4,
        ShotPath::Forward,
    ))],
    value: 50,
    description:
        "킹 행마와 전방 두 칸 도약. 전방 세 방향 네 칸 이내 사격, 기본 명중 90%, 거리마다 5%p 감소.",
    ..PieceDefinition::new(COMMANDO, "commando", "돌격 특전대원", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1);\ntake-move(0,2)".into()
}
