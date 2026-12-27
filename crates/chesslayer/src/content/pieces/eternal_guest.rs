use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::PieceType;

pub const ETERNAL_GUEST: PieceType = 68;

// One banquet serves its side, regardless of the number of guests on the board.
pub(crate) const REWARDED_MEALS: u8 = 3;

pub(crate) fn rewards_meal(meals: u32) -> bool {
    meals <= u32::from(REWARDED_MEALS)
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
                "같은 진영의 첫 세 시체 포획마다 플레이어는 즉시 마나 1을 얻고, 적이면 다음 적 턴의 행마 예고가 1개 늘어납니다. 3수·6수에는 만찬의 종소리를 울려 표적의 허기를 악화합니다.",
                Some("전투 중 지속"),
            ),
        ],
        ..PiecePresentation::new("킹")
    },
    combat_profile: Some((crate::PieceClass::Other, 0)),
    passive_abilities: &[super::PassiveAbility::IngredientAura, super::PassiveAbility::BlessAlliesAtStart, super::PassiveAbility::EternalBanquet],
    follower_jump: Some(super::toast_lord::FOLLOWER_JUMP),
    value: 110,
    description: "로얄. 양 진영에 식재료, 아군에 황충의 축복을 부여합니다. 같은 진영의 첫 세 시체 포획마다 플레이어는 즉시 마나 1을 얻고, 적이면 다음 적 턴의 행마 예고가 1개 늘어납니다. 3수·6수에는 표적의 허기를 악화합니다.",
    ..PieceDefinition::new(ETERNAL_GUEST, "eternal_guest", "영원한 주빈", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1)".into()
}
