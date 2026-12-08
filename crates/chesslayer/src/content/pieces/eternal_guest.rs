use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::{AbilityEffect, PieceType, StatusId};

pub const ETERNAL_GUEST: PieceType = 68;

// One banquet serves its side, regardless of the number of guests on the board.
pub(crate) fn meal_reward(meals: u32) -> &'static [AbilityEffect] {
    if meals <= 3 {
        &[AbilityEffect::GrantStatus(StatusId::Agility, 1)]
    } else {
        &[]
    }
}

pub(crate) const MARK_ROUNDS: [u32; 2] = [2, 5];
pub(crate) const BELL_ROUNDS: [u32; 2] = [3, 6];

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::INGREDIENT_AURA,
            PassivePresentation::new(
                "bless_allies_at_start",
                "✹",
                "아군 축복",
                "전투 시작 시 아군 기물에 황충의 축복을 부여합니다.",
                Some("전투 시작 시"),
            ),
            PassivePresentation::new(
                "eternal_banquet",
                "♬",
                "영원한 만찬",
                "아군의 첫 세 시체 포획에 민첩 1을 추가하고 3수·6수에 만찬의 종소리를 울려 표적의 허기를 악화합니다.",
                Some("전투 중 지속"),
            ),
        ],
        ..PiecePresentation::new("킹")
    },
    royal: true,
    passive_abilities: &[super::PassiveAbility::IngredientAura, super::PassiveAbility::BlessAlliesAtStart, super::PassiveAbility::EternalBanquet],
    follower_jump: Some(super::toast_lord::FOLLOWER_JUMP),
    value: 110,
    description: "로얄. 양 진영에 식재료, 아군에 황충의 축복을 부여합니다. 아군의 첫 세 시체 포획에 민첩 1을 추가하고 3수·6수에 표적의 허기를 악화합니다.",
    ..PieceDefinition::new(ETERNAL_GUEST, "eternal_guest", "영원한 주빈", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1)".into()
}
