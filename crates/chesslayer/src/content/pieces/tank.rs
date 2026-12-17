use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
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
        quick_special: Some("직선 사격 · 쿨타임 2턴"),
        passive_abilities: &[
            PassivePresentation::new(
                "tank_profile",
                "⌖",
                "전차 주포",
                "직선 7칸 이내 명중 90% 사격(쿨타임 2턴). 포병 승패는 창고로 결정됩니다.",
                Some("사격 시"),
            ),
        ],
        ..PiecePresentation::new("킹 + 직교 2칸")
    },
    active_abilities: &[ActiveAbilityDefinition::shot(TANK_PROFILE).with_cooldown(2)],
    value: 80,
    description: "킹 행마와 직선 두 칸 이동·포획. 직선으로 일곱 칸 이내 명중률 90% 사격(쿨타임 2턴). 포병 승패는 전차가 아닌 창고로 결정합니다.",
    ..PieceDefinition::new(TANK, "tank", "전차", movement)
};
pub const HE_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("킹 행마와 직교 직선 두 칸 이동·포획을 사용합니다."),
        quick_movement: Some("킹 + 직선 2칸"),
        quick_special: Some("명중 시 주변 직교 칸 폭발 · 쿨타임 2턴"),
        passive_abilities: &[
            PassivePresentation::new(
                "he_tank_profile",
                "✸",
                "고폭탄 폭발",
                "명중 시 탄착 칸과 직교 인접 4칸의 모든 기물을 제거합니다(쿨타임 2턴).",
                Some("명중 시"),
            ),
        ],
        ..PiecePresentation::new("킹 + 직교 2칸")
    },
    active_abilities: &[ActiveAbilityDefinition::shot(HE_PROFILE).with_cooldown(2)],
    value: 95,
    description: "기존 전차 행마·사격(쿨타임 2턴). 명중 시 탄착 칸과 직교 인접 4칸의 모든 기물을 제거합니다.",
    ..PieceDefinition::new(HE_TANK, "he_tank", "고폭탄 전차", movement)
};
pub const AP_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("킹 행마와 직교 직선 두 칸 이동·포획을 사용합니다."),
        quick_movement: Some("킹 + 직선 2칸"),
        quick_special: Some("관통 사격 · 쿨타임 2턴"),
        passive_abilities: &[
            PassivePresentation::new(
                "ap_tank_profile",
                "⇥",
                "고속 철갑 관통",
                "최초 명중 후 직진 관통경로에 80·60·40·20% 확률로 추가 관통합니다(쿨타임 2턴).",
                Some("명중 시"),
            ),
        ],
        ..PiecePresentation::new("킹 + 직교 2칸")
    },
    active_abilities: &[ActiveAbilityDefinition::shot(ShotProfile {
        impact: ShotImpact::Penetration {
            initial: 80,
            decay: 20,
            offsets: &[0],
        },
        ..TANK_PROFILE
    })
    .with_cooldown(2)],
    value: 95,
    description:
        "기존 전차 행마·사격(쿨타임 2턴). 최초 명중 후 직진 관통경로에 80·60·40·20% 순으로 추가 관통합니다.",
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
        quick_special: Some("템페스트 룩의 행마 범위로 사격하고 명중 시 탄착 칸과 직교 인접 4칸을 폭발시킵니다(쿨타임 2턴)."),
        passive_abilities: &[
            PassivePresentation::new(
                "double_barrel_profile",
                "✸",
                "쌍열 곡사 포격",
                "템페스트 룩의 행마 범위로 장애물을 무시하고 사격해 탄착 칸과 직교 인접 4칸을 폭발시킵니다(쿨타임 2턴).",
                Some("사격 시"),
            ),
        ],
        ..PiecePresentation::new("킹 + 직교 2칸")
    },
    active_abilities: &[ActiveAbilityDefinition::shot(ShotProfile {
        path: ShotPath::Movement(super::TEMPEST_ROOK),
        obstacles: ShotObstacles::Ignore,
        ..HE_PROFILE
    })
    .with_cooldown(2)],
    value: 110,
    description: "기존 전차 행마. 템페스트 룩의 행마 범위로 사격하고 명중 시 탄착 칸과 직교 인접 4칸을 폭발시킵니다(쿨타임 2턴).",
    ..PieceDefinition::new(DOUBLE_BARREL, "double_barrel", "쌍열포", movement)
};
pub const FRAGMENT_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("킹 행마와 직교 직선 두 칸 이동·포획을 사용합니다."),
        quick_movement: Some("킹 + 직선 2칸"),
        quick_special: Some("명중 시 주변 직교 칸 폭발 · 쿨타임 2턴"),
        passive_abilities: &[
            PassivePresentation::new(
                "fragment_tank_profile",
                "⇥",
                "다방향 파편 관통",
                "최초 명중 지점에서 직진·좌우 45도 세 갈래 관통경로가 각각 75·50·25%로 진행합니다(쿨타임 2턴).",
                Some("명중 시"),
            ),
        ],
        ..PiecePresentation::new("킹 + 직교 2칸")
    },
    active_abilities: &[ActiveAbilityDefinition::shot(ShotProfile {
        impact: ShotImpact::Penetration {
            initial: 75,
            decay: 25,
            offsets: &[0, -1, 1],
        },
        ..TANK_PROFILE
    })
    .with_cooldown(2)],
    value: 110,
    description: "기존 전차 행마·사격. 최초 명중 지점에서 직진·좌우 45도 세 갈래 관통경로가 각각 75·50·25%로 진행합니다.",
    ..PieceDefinition::new(FRAGMENT_TANK, "fragment_tank", "파편 첨가물", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
pub(super) fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1);\ntake-move(1,0) take-move(1,0);\ntake-move(-1,0) take-move(-1,0);\ntake-move(0,-1) take-move(0,-1);\ntake-move(0,1) take-move(0,1)".into()
}
