//! Monopiece lineups for the third campaign floor.
use super::{EncounterDefinition, EncounterTier, Placement, RoyalSelection, StartRule};
use crate::content::pieces;

const fn monster(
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
        floor: 3,
        tier,
        placements,
        royal_id: 100,
        additional_royal_ids: &[],
        royal_selection: RoyalSelection::Fixed,
        start_rules: &[StartRule::AuthoredFormation],
    }
}

use EncounterTier::{Boss, Elite, Normal};

pub(super) const CAMPAIGN_NORMALS: &[usize] = &[53, 54, 55, 56, 57];
pub(super) const CAMPAIGN_ELITES: &[usize] = &[58, 59, 60, 61];
pub(super) const CAMPAIGN_BOSS: usize = 62;
pub(super) const CAMPAIGN: [EncounterDefinition; 10] = [
    monster(
        53,
        "mono-3F-N01",
        "순간이동자",
        "보드 위의 다른 기물과 서로 자리를 바꿉니다.",
        Normal,
        &[Placement::new(pieces::TELEPORTER, 4, 0)],
    ),
    monster(
        54,
        "mono-3F-N02",
        "킬러 퀸",
        "인접한 기물에 폭발물을 붙입니다. 점화하면 표식이 붙은 칸과 그 상하좌우에 피해를 줍니다.",
        Normal,
        &[Placement::new(pieces::KILLER_QUEEN, 3, 0)],
    ),
    monster(
        55,
        "mono-3F-N03",
        "유령 임산부",
        "움직이며 시체를 남깁니다. 시체를 모두 소모해 상대 비로얄 기물에 피해를 줍니다.",
        Normal,
        &[Placement::new(pieces::PREGNANT_GHOST, 4, 0)],
    ),
    monster(
        56,
        "mono-3F-N04",
        "혈귀",
        "킹과 나이트의 행마 범위에 있는 기물의 체력을 흡수합니다.",
        Normal,
        &[Placement::new(pieces::VAMPIRE, 4, 0)],
    ),
    monster(
        57,
        "mono-3F-N05",
        "은신비숍",
        "킹과 비숍의 행마를 사용합니다. 아군 기물의 행마 시야에 들어오면 드러나고 시야를 벗어나면 다시 숨습니다.",
        Normal,
        &[Placement::new(pieces::STEALTH_BISHOP, 4, 0)],
    ),
    monster(
        58,
        "mono-3F-E01",
        "태풍",
        "기물의 위치를 뒤섞거나 상대 비로얄 기물을 곁으로 끌어옵니다.",
        Elite,
        &[Placement::new(pieces::TYPHOON, 4, 0)],
    ),
    monster(
        59,
        "mono-3F-E02",
        "4차원 게릴라",
        "보드 외곽에 자신만 진입할 수 있는 아공간을 엽니다. 아공간에 있으면 플레이어의 공격과 효과의 대상이 되지 않습니다.",
        Elite,
        &[Placement::new(pieces::DIMENSIONAL_GUERRILLA, 4, 0)],
    ),
    monster(
        60,
        "mono-3F-E03",
        "더 월드",
        "시간을 멈춥니다. 플레이어는 턴 종료만 할 수 있으며 카드 드로우와 턴 종료 손패 처리가 멈춥니다.",
        Elite,
        &[Placement::new(pieces::THE_WORLD, 4, 0)],
    ),
    monster(
        61,
        "mono-3F-E04",
        "더 핸드",
        "기물을 곁으로 끌어오거나 주변 기물을 체력과 무관하게 제거합니다.",
        Elite,
        &[Placement::new(pieces::THE_HAND, 4, 0)],
    ),
    monster(
        CAMPAIGN_BOSS,
        "mono-3F-B01",
        "신성 불사조",
        "쓰러진 불사조는 신성의 알로 변합니다. 적 턴이 두 번 끝나면 부화하므로 그 전에 알을 파괴하세요.",
        Boss,
        &[Placement::new(pieces::NOVA_PHOENIX, 3, 0)],
    ),
];
