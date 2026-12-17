use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::battle::shooting_profile::{GRENADE_PROFILE, MACHINE_GUN_PROFILE};
use crate::{ActiveAbilityDefinition, BlastShape, PieceType};

pub const DRONE: PieceType = 72;
pub const C4_DRONE: PieceType = 83;
pub const MACHINE_GUN_DRONE: PieceType = 84;
pub const TACTICAL_NUKE_DRONE: PieceType = 85;
pub const GRENADE_LAUNCHER_DRONE: PieceType = 86;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("십자포화: 직교 인접 칸과 자신 제거"),
        ..PiecePresentation::new("나이트 + 직교 1칸")
    },
    active_abilities: &[
        ActiveAbilityDefinition::self_destruct(BlastShape::Cross, false, "십자포화 자폭"),
    ],
    value: 45,
    description: "나이트 도약과 상하좌우 한 칸 이동·포획. 십자포화 자폭으로 자신과 직교 인접 칸의 모든 기물을 제거합니다.",
    ..PieceDefinition::new(DRONE, "drone", "수류탄 드론", movement)
};
pub const C4_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("광역 자폭: 주변 8칸과 자신 제거"),
        ..PiecePresentation::new("나이트 + 직교 1칸")
    },
    active_abilities: &[ActiveAbilityDefinition::self_destruct(
        BlastShape::King,
        false,
        "광역 자폭",
    )],
    value: 55,
    description: "기존 드론 행마. 광역 자폭으로 자신과 주변 8칸의 모든 기물을 제거합니다.",
    ..PieceDefinition::new(C4_DRONE, "c4_drone", "C4 드론", movement)
};
pub const MACHINE_GUN_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("기관총 사격 또는 십자포화"),
        passive_abilities: &[
            PassivePresentation::new(
                "mg_drone_profile",
                "⌖",
                "기관총 사격 제원",
                "직교 4칸 이내 명중 90%에서 거리당 5%p 감소합니다(쿨타임 1턴).",
                Some("사격 시"),
            ),
        ],
        ..PiecePresentation::new("나이트 + 직교 1칸")
    },
    active_abilities: &[
        ActiveAbilityDefinition::self_destruct(BlastShape::Cross, false, "십자포화 자폭"),
        ActiveAbilityDefinition::named_shot(MACHINE_GUN_PROFILE, "기관총 사격", "직교 4칸 이내 적 한 기물을 사격합니다. 행동 1회를 소모하며 사용 후 1턴의 쿨타임이 적용됩니다.")
            .with_presentation("⌖", Some("쿨타임 1턴 · 행동 1회"))
            .with_cooldown(1),
    ],
    value: 60,
    description: "기존 드론 행마. 직교 4칸 이내 명중률 90%에서 거리당 5%p 감소하는 기관총 사격(쿨타임 1턴) 또는 십자포화 자폭을 선택합니다.",
    ..PieceDefinition::new(MACHINE_GUN_DRONE, "machine_gun_drone", "기관총 드론", movement)
};
pub const TACTICAL_NUKE_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("광역 자폭 후 방사성 낙진"),
        ..PiecePresentation::new("나이트 + 직교 1칸")
    },
    active_abilities: &[
        ActiveAbilityDefinition::self_destruct(BlastShape::Nuclear, true, "전술핵 자폭"),
    ],
    value: 90,
    description: "기존 드론 행마. 자신과 킹·나이트 범위의 모든 기물을 제거하고 해당 칸에 2라운드 방사성 낙진을 남깁니다.",
    ..PieceDefinition::new(TACTICAL_NUKE_DRONE, "tactical_nuke_drone", "전술핵 드론", movement)
};
pub const GRENADE_LAUNCHER_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("유탄 사격 또는 십자포화"),
        passive_abilities: &[
            PassivePresentation::new(
                "gl_drone_profile",
                "✸",
                "유탄 폭발 제원",
                "직교 4칸 이내 명중 90%(거리당 5%p 감소) 사격 후 탄착 칸과 직교 인접 칸을 폭발시킵니다.",
                Some("명중 시"),
            ),
        ],
        ..PiecePresentation::new("나이트 + 직교 1칸")
    },
    active_abilities: &[
        ActiveAbilityDefinition::self_destruct(BlastShape::Cross, false, "십자포화 자폭"),
        ActiveAbilityDefinition::named_shot(GRENADE_PROFILE, "유탄 발사", "직교 4칸 이내 적을 사격합니다. 명중하면 탄착 칸과 직교 인접 칸을 폭발시킵니다. 행동 1회를 소모하며 사용 후 1턴의 쿨타임이 적용됩니다.")
            .with_presentation("✸", Some("쿨타임 1턴 · 행동 1회 · 범위 폭발"))
            .with_cooldown(1),
    ],
    value: 75,
    description: "기존 드론 행마. 직교 4칸 이내 유탄 사격은 명중률 90%에서 거리당 5%p 감소하며 명중 지점과 직교 인접 칸을 폭발시킵니다. 십자포화 자폭도 사용할 수 있습니다.",
    ..PieceDefinition::new(GRENADE_LAUNCHER_DRONE, "grenade_launcher_drone", "유탄발사기 드론", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
pub(super) fn movement() -> String {
    "take-move(1,2);\ntake-move(2,1);\ntake-move(2,-1);\ntake-move(1,-2);\ntake-move(-1,-2);\ntake-move(-2,-1);\ntake-move(-2,1);\ntake-move(-1,2);\ntake-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1)".into()
}
