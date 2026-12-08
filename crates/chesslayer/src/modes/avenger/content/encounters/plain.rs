//! Campaign floor two. Elites and the boss replace kinds in an authored formation.
use super::{EncounterDefinition, EncounterTier, Placement, RoyalSelection, StartRule};
use crate::{content::pieces::*, PieceType};

// Formations list the royal first so reusing a formation preserves its royal ID.
const STOCKFISH: [Placement; 16] = [
    Placement::new(KING, 4, 0),
    Placement::new(QUEEN, 3, 0),
    Placement::new(ROOK, 0, 0),
    Placement::new(ROOK, 7, 0),
    Placement::new(BISHOP, 2, 0),
    Placement::new(BISHOP, 5, 0),
    Placement::new(KNIGHT, 1, 0),
    Placement::new(KNIGHT, 6, 0),
    Placement::new(PAWN, 0, 1),
    Placement::new(PAWN, 1, 1),
    Placement::new(PAWN, 2, 1),
    Placement::new(PAWN, 3, 1),
    Placement::new(PAWN, 4, 1),
    Placement::new(PAWN, 5, 1),
    Placement::new(PAWN, 6, 1),
    Placement::new(PAWN, 7, 1),
];

const LONDON: [Placement; 16] = [
    Placement::new(KING, 4, 0),
    Placement::new(QUEEN, 3, 0),
    Placement::new(ROOK, 0, 0),
    Placement::new(ROOK, 7, 0),
    Placement::new(BISHOP, 3, 2),
    Placement::new(BISHOP, 5, 3),
    Placement::new(KNIGHT, 3, 1),
    Placement::new(KNIGHT, 5, 2),
    Placement::new(PAWN, 0, 1),
    Placement::new(PAWN, 1, 1),
    Placement::new(PAWN, 2, 2),
    Placement::new(PAWN, 3, 3),
    Placement::new(PAWN, 4, 2),
    Placement::new(PAWN, 5, 1),
    Placement::new(PAWN, 6, 1),
    Placement::new(PAWN, 7, 1),
];

const HEDGEHOG: [Placement; 15] = [
    Placement::new(KING, 6, 0),
    Placement::new(QUEEN, 2, 1),
    Placement::new(ROOK, 2, 0),
    Placement::new(ROOK, 4, 0),
    Placement::new(BISHOP, 1, 1),
    Placement::new(BISHOP, 4, 1),
    Placement::new(KNIGHT, 3, 1),
    Placement::new(KNIGHT, 5, 2),
    Placement::new(PAWN, 0, 2),
    Placement::new(PAWN, 1, 2),
    Placement::new(PAWN, 3, 2),
    Placement::new(PAWN, 4, 2),
    Placement::new(PAWN, 5, 1),
    Placement::new(PAWN, 6, 1),
    Placement::new(PAWN, 7, 1),
];

const CRANE_WING: [Placement; 16] = [
    Placement::new(KING, 6, 0),
    Placement::new(QUEEN, 3, 0),
    Placement::new(ROOK, 0, 0),
    Placement::new(ROOK, 5, 0),
    Placement::new(BISHOP, 1, 1),
    Placement::new(BISHOP, 6, 1),
    Placement::new(KNIGHT, 2, 2),
    Placement::new(KNIGHT, 5, 2),
    Placement::new(PAWN, 0, 2),
    Placement::new(PAWN, 1, 3),
    Placement::new(PAWN, 2, 1),
    Placement::new(PAWN, 3, 1),
    Placement::new(PAWN, 4, 1),
    Placement::new(PAWN, 5, 1),
    Placement::new(PAWN, 6, 3),
    Placement::new(PAWN, 7, 2),
];

const HIPPOPOTAMUS: [Placement; 16] = [
    Placement::new(KING, 4, 0),
    Placement::new(QUEEN, 3, 0),
    Placement::new(ROOK, 0, 0),
    Placement::new(ROOK, 7, 0),
    Placement::new(BISHOP, 1, 1),
    Placement::new(BISHOP, 6, 1),
    Placement::new(KNIGHT, 3, 1),
    Placement::new(KNIGHT, 4, 1),
    Placement::new(PAWN, 0, 2),
    Placement::new(PAWN, 1, 2),
    Placement::new(PAWN, 2, 1),
    Placement::new(PAWN, 3, 2),
    Placement::new(PAWN, 4, 2),
    Placement::new(PAWN, 5, 1),
    Placement::new(PAWN, 6, 2),
    Placement::new(PAWN, 7, 2),
];

const TEMPEST: [PieceType; 6] = [
    TEMPEST_PAWN,
    TEMPEST_KNIGHT,
    TEMPEST_BISHOP,
    TEMPEST_ROOK,
    TEMPEST_QUEEN,
    TEMPEST_KING,
];
const BOUNCING: [PieceType; 6] = [
    BOUNCING_PAWN,
    BOUNCING_KNIGHTRIDER,
    BOUNCING_BISHOP,
    BOUNCING_ROOK,
    BOUNCING_QUEEN,
    KING,
];
const EVOLVED: [PieceType; 6] = [
    PISTOL_INFANTRY,
    TACTICAL_NUKE_DRONE,
    TENGU,
    HOOK,
    MOVEMENT_GOD,
    TYPHOON_KING,
];

const fn substitute<const N: usize>(
    mut formation: [Placement; N],
    kinds: [PieceType; 6],
) -> [Placement; N] {
    let mut i = 0;
    while i < N {
        let slot = match formation[i].kind {
            PAWN => 0,
            KNIGHT => 1,
            BISHOP => 2,
            ROOK => 3,
            QUEEN => 4,
            KING => 5,
            _ => panic!("plain formation must use base chess pieces"),
        };
        formation[i].kind = kinds[slot];
        i += 1;
    }
    formation
}

const fn plain(
    index: usize,
    id: &'static str,
    name: &'static str,
    description: &'static str,
    tier: EncounterTier,
    placements: &'static [Placement],
) -> EncounterDefinition {
    EncounterDefinition {
        index,
        id,
        name,
        description,
        floor: 2,
        tier,
        placements,
        royal_id: 100,
        additional_royal_ids: &[],
        royal_selection: RoyalSelection::Fixed,
        start_rules: &[StartRule::AuthoredFormation, StartRule::Arbiter],
    }
}

pub(super) const NORMALS: &[usize] = &[37, 38, 39, 40, 41];
pub(super) const ELITES: &[usize] = &[42, 43, 44, 45, 46, 47, 48, 49, 50, 51];
pub(super) const BOSS: usize = 52;

use EncounterTier::{Boss, Elite, Normal};

pub(super) const ENCOUNTERS: [EncounterDefinition; 16] = [
    plain(
        37,
        "plain-2F-N01",
        "건어물",
        "표준 체스의 초기 진형입니다.",
        Normal,
        &STOCKFISH,
    ),
    plain(
        38,
        "plain-2F-N02",
        "런던",
        "런던 시스템의 흑 진형입니다.",
        Normal,
        &LONDON,
    ),
    plain(
        39,
        "plain-2F-N03",
        "고슴도치",
        "폰을 6·7랭크에 배치해 웅크린 헷지호그 진형입니다.",
        Normal,
        &HEDGEHOG,
    ),
    plain(
        40,
        "plain-2F-N04",
        "학익진",
        "양쪽 측면에 폰과 비숍을 펼친 진형입니다.",
        Normal,
        &CRANE_WING,
    ),
    plain(
        41,
        "plain-2F-N05",
        "하마",
        "두 비숍을 측면에 두고 폰을 6·7랭크에 배치한 히포포타무스 진형입니다.",
        Normal,
        &HIPPOPOTAMUS,
    ),
    plain(
        42,
        "plain-2F-E01",
        "템페스트 건어물",
        "건어물의 배치에서 모든 기물이 템페스트형으로 바뀝니다.",
        Elite,
        &substitute(STOCKFISH, TEMPEST),
    ),
    plain(
        43,
        "plain-2F-E02",
        "바운싱 건어물",
        "건어물의 배치에서 킹을 제외한 기물이 바운싱형으로 바뀝니다.",
        Elite,
        &substitute(STOCKFISH, BOUNCING),
    ),
    plain(
        44,
        "plain-2F-E03",
        "템페스트 런던",
        "런던의 배치에서 모든 기물이 템페스트형으로 바뀝니다.",
        Elite,
        &substitute(LONDON, TEMPEST),
    ),
    plain(
        45,
        "plain-2F-E04",
        "바운싱 런던",
        "런던의 배치에서 킹을 제외한 기물이 바운싱형으로 바뀝니다.",
        Elite,
        &substitute(LONDON, BOUNCING),
    ),
    plain(
        46,
        "plain-2F-E05",
        "템페스트 고슴도치",
        "고슴도치의 배치에서 모든 기물이 템페스트형으로 바뀝니다.",
        Elite,
        &substitute(HEDGEHOG, TEMPEST),
    ),
    plain(
        47,
        "plain-2F-E06",
        "바운싱 고슴도치",
        "고슴도치의 배치에서 킹을 제외한 기물이 바운싱형으로 바뀝니다.",
        Elite,
        &substitute(HEDGEHOG, BOUNCING),
    ),
    plain(
        48,
        "plain-2F-E07",
        "템페스트 학익진",
        "학익진의 배치에서 모든 기물이 템페스트형으로 바뀝니다.",
        Elite,
        &substitute(CRANE_WING, TEMPEST),
    ),
    plain(
        49,
        "plain-2F-E08",
        "바운싱 학익진",
        "학익진의 배치에서 킹을 제외한 기물이 바운싱형으로 바뀝니다.",
        Elite,
        &substitute(CRANE_WING, BOUNCING),
    ),
    plain(
        50,
        "plain-2F-E09",
        "템페스트 하마",
        "하마의 배치에서 모든 기물이 템페스트형으로 바뀝니다.",
        Elite,
        &substitute(HIPPOPOTAMUS, TEMPEST),
    ),
    plain(
        51,
        "plain-2F-E10",
        "바운싱 하마",
        "하마의 배치에서 킹을 제외한 기물이 바운싱형으로 바뀝니다.",
        Elite,
        &substitute(HIPPOPOTAMUS, BOUNCING),
    ),
    plain(
        BOSS,
        "plain-2F-B01",
        "최종진화체",
        "표준 체스 진형의 자리를 최종 강화 기물이 채웁니다. 태풍 킹이 로얄입니다.",
        Boss,
        &substitute(STOCKFISH, EVOLVED),
    ),
];
