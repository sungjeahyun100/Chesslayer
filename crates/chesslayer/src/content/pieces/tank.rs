use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::battle::{
    ActiveAbilityDefinition, BlastShape, ShotImpact, ShotObstacles, ShotPath, ShotProfile,
};
use crate::PieceType;

pub const TANK: PieceType = 73;
pub const HE_TANK: PieceType = 87;
pub const AP_TANK: PieceType = 88;
pub const DOUBLE_BARREL: PieceType = 89;
pub const FRAGMENT_TANK: PieceType = 90;

const TANK_PROFILE: ShotProfile = ShotProfile::new(90, 0, 7, ShotPath::Orthogonal);
const HE_PROFILE: ShotProfile = ShotProfile {
    impact: ShotImpact::Blast(BlastShape::Cross),
    ..TANK_PROFILE
};

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("킹 행마와 직교 직선 두 칸 이동·포획을 사용합니다."),
        quick_movement: Some("킹 + 직선 2칸"),
        quick_special: Some("직선 사격"),
        ..PiecePresentation::new("킹 + 직교 2칸")
    },
    active_abilities: &[ActiveAbilityDefinition::named_shot(
        TANK_PROFILE,
        "전차 주포",
        "직교 방향으로 7칸 이내를 사격합니다. 명중률은 90%입니다.",
    )
    .with_cooldown(2)],
    value: 80,
    description: "킹 행마와 직교 두 칸 이동·포획. 직교 7칸 이내 직선 사격을 사용합니다.",
    ..PieceDefinition::new(TANK, "tank", "전차", movement)
};
pub const HE_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("킹 행마와 직교 직선 두 칸 이동·포획을 사용합니다."),
        quick_movement: Some("킹 + 직선 2칸"),
        quick_special: Some("고폭탄 사격 · 탄착 칸과 직교 인접 칸 폭발"),
        ..PiecePresentation::new("킹 + 직교 2칸")
    },
    active_abilities: &[ActiveAbilityDefinition::named_shot(
        HE_PROFILE,
        "고폭탄 사격",
        "직교 방향으로 7칸 이내를 명중률 90%로 사격합니다. 표적을 제거하면 탄착 칸과 직교 인접 4칸이 폭발해 범위 내 모든 기물을 제거합니다.",
    )
    .with_cooldown(2)],
    value: 95,
    description: "전차와 같은 행마를 사용하며 폭발하는 고폭탄을 발사합니다.",
    ..PieceDefinition::new(HE_TANK, "he_tank", "고폭탄 전차", movement)
};
pub const AP_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("킹 행마와 직교 직선 두 칸 이동·포획을 사용합니다."),
        quick_movement: Some("킹 + 직선 2칸"),
        quick_special: Some("직진 관통 사격"),
        ..PiecePresentation::new("킹 + 직교 2칸")
    },
    active_abilities: &[ActiveAbilityDefinition::named_shot(
        ShotProfile {
            impact: ShotImpact::Penetration {
                initial: 80,
                decay: 20,
                offsets: &[0],
            },
            ..TANK_PROFILE
        },
        "고속 철갑 관통",
        "직교 방향으로 7칸 이내를 명중률 90%로 사격합니다. 첫 표적을 제거하면 같은 방향으로 진행하며, 이후 만나는 기물에 80%, 60%, 40%, 20% 순으로 관통을 시도합니다. 빗나가면 멈춥니다.",
    )
    .with_cooldown(2)],
    value: 95,
    description: "전차와 같은 행마를 사용하며 표적 뒤의 기물까지 관통할 수 있습니다.",
    ..PieceDefinition::new(
        AP_TANK,
        "ap_tank",
        "열화우라늄날개안정분리철갑탄 전차",
        movement,
    )
};
pub const DOUBLE_BARREL_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("킹 행마와 직교 직선 두 칸 이동·포획을 사용합니다."),
        quick_movement: Some("기존 전차 행마"),
        quick_special: Some("템페스트 룩의 행마 범위에 폭발 포격"),
        ..PiecePresentation::new("킹 + 직교 2칸")
    },
    active_abilities: &[ActiveAbilityDefinition::named_shot(
        ShotProfile {
            path: ShotPath::Movement(super::TEMPEST_ROOK),
            obstacles: ShotObstacles::Ignore,
            ..HE_PROFILE
        },
        "쌍열 곡사 포격",
        "템페스트 룩의 행마로 닿을 수 있는 대상을 명중률 90%로 포격합니다. 표적을 제거하면 탄착 칸과 직교 인접 4칸이 폭발해 범위 내 모든 기물을 제거합니다.",
    )
    .with_cooldown(2)],
    value: 110,
    description: "전차와 같은 행마를 사용하며 템페스트 룩의 행마 범위에 폭발탄을 발사합니다.",
    ..PieceDefinition::new(DOUBLE_BARREL, "double_barrel", "쌍열포", movement)
};
pub const FRAGMENT_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("킹 행마와 직교 직선 두 칸 이동·포획을 사용합니다."),
        quick_movement: Some("킹 + 직선 2칸"),
        quick_special: Some("다방향 파편 관통 사격"),
        ..PiecePresentation::new("킹 + 직교 2칸")
    },
    active_abilities: &[ActiveAbilityDefinition::named_shot(
        ShotProfile {
            impact: ShotImpact::Penetration {
                initial: 75,
                decay: 25,
                offsets: &[0, -1, 1],
            },
            ..TANK_PROFILE
        },
        "다방향 파편 관통",
        "직교 방향으로 7칸 이내를 명중률 90%로 사격합니다. 첫 표적을 제거하면 직진과 좌우 45도 방향으로 파편이 퍼집니다. 각 갈래에서 만나는 기물에 75%, 50%, 25% 순으로 관통을 시도하며, 빗나간 갈래는 멈춥니다.",
    )
    .with_cooldown(2)],
    value: 110,
    description: "전차와 같은 행마를 사용하며 여러 방향으로 관통하는 파편탄을 발사합니다.",
    ..PieceDefinition::new(FRAGMENT_TANK, "fragment_tank", "파편 첨가물", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
pub(super) fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1);\ntake-move(1,0) take-move(1,0);\ntake-move(-1,0) take-move(-1,0);\ntake-move(0,-1) take-move(0,-1);\ntake-move(0,1) take-move(0,1)".into()
}
