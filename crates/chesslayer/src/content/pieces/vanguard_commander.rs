use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const VANGUARD_COMMANDER: PieceType = 42;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("모든 방향 한 칸 이동 후 같은 방향 또는 인접 방향으로 한 칸 더 이동·포획할 수 있습니다."),
        quick_movement: Some("킹 + 연속 1칸"),
        passive_abilities: &[
            super::presentation::SECOND_SIDE_ACTION,
        ],
        ..PiecePresentation::new("연속 킹 (최대 2단계)")
    },
    combat_profile: Some((crate::PieceClass::Other, 0)),
    passive_abilities: &[super::PassiveAbility::SecondSideAction],
    value: 80,
    description: "로얄. 모든 방향 한 칸 이동한 뒤 같은 방향 또는 인접한 방향으로 한 칸 더 이동·포획할 수 있습니다.",
    ..PieceDefinition::new(VANGUARD_COMMANDER, "vanguard_commander", "선봉대장", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0) {take-move(1,0)} {take-move(1,1)} {take-move(1,-1)};\ntake-move(-1,0) {take-move(-1,0)} {take-move(-1,1)} {take-move(-1,-1)};\ntake-move(0,-1) {take-move(0,-1)} {take-move(1,-1)} {take-move(-1,-1)};\ntake-move(0,1) {take-move(0,1)} {take-move(1,1)} {take-move(-1,1)};\ntake-move(1,1) {take-move(1,1)} {take-move(1,0)} {take-move(0,1)};\ntake-move(1,-1) {take-move(1,-1)} {take-move(1,0)} {take-move(0,-1)};\ntake-move(-1,1) {take-move(-1,1)} {take-move(-1,0)} {take-move(0,1)};\ntake-move(-1,-1) {take-move(-1,-1)} {take-move(-1,0)} {take-move(0,-1)}".into()
}
