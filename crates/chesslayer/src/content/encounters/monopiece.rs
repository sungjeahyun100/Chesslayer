//! Monopiece lineups for the third campaign floor.
use super::{EncounterDefinition, EncounterTier, Placement, RoyalSelection, StartRule};
use super::super::pieces;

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

pub(super) const CAMPAIGN_BOSS: usize = 62;
pub(crate) const CAMPAIGN: [EncounterDefinition; 17] = [
    monster(
        53,
        "mono-3F-E05",
        "순간이동자",
        "보드 위의 다른 기물과 서로 자리를 바꿉니다.",
        Elite,
        &[Placement::new(pieces::TELEPORTER, 4, 0)],
    ),
    monster(
        54,
        "mono-3F-E06",
        "킬러 퀸",
        "인접한 기물에 폭발물을 붙입니다. 점화하면 표식이 붙은 칸과 그 상하좌우에 피해를 줍니다.",
        Elite,
        &[Placement::new(pieces::KILLER_QUEEN, 3, 0)],
    ),
    monster(
        55,
        "mono-3F-E07",
        "유령 임산부",
        "움직이며 시체를 남깁니다. 시체를 모두 소모해 상대 비로얄 기물에 피해를 줍니다.",
        Elite,
        &[Placement::new(pieces::PREGNANT_GHOST, 4, 0)],
    ),
    monster(
        56,
        "mono-3F-E08",
        "혈귀",
        "킹과 나이트의 행마 범위에 있는 기물의 체력을 흡수합니다.",
        Elite,
        &[Placement::new(pieces::VAMPIRE, 4, 0)],
    ),
    monster(
        57,
        "mono-3F-E09",
        "은신비숍",
        "킹과 비숍의 행마를 사용합니다. 아군 기물의 행마 시야에 들어오면 드러나고 시야를 벗어나면 다시 숨습니다.",
        Elite,
        &[Placement::new(pieces::STEALTH_BISHOP, 4, 0)],
    ),
    // Index 58 belonged to the retired Typhoon encounter.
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
        "시간을 멈춥니다. 시간이 멈춘 진영은 턴 종료만 할 수 있습니다.",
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
    monster(
        63,
        "mono-3F-N06",
        "구행",
        "직선으로 이동하다가 빈 칸에서 한 번 직각으로 꺾을 수 있습니다.",
        Normal,
        &[Placement::new(pieces::HOOK, 4, 0)],
    ),
    monster(
        64,
        "mono-3F-N07",
        "마하라자",
        "아마존 한 기가 퀸과 나이트의 행마를 사용합니다.",
        Normal,
        &[Placement::new(pieces::AMAZON, 4, 0)],
    ),
    monster(
        65,
        "mono-3F-N08",
        "텐쿠",
        "대각선으로 이동하다가 빈 칸에서 다른 대각 방향으로 꺾을 수 있습니다.",
        Normal,
        &[Placement::new(pieces::TENGU, 4, 0)],
    ),
    monster(
        66,
        "mono-3F-N09",
        "명사수",
        "킹처럼 이동하며 여덟 방향으로 최대 7칸까지 사격합니다.",
        Normal,
        &[Placement::new(pieces::MARKSMAN, 4, 0)],
    ),
    monster(
        67,
        "mono-3F-N10",
        "더블 킹",
        "한 행동에 킹처럼 최대 두 칸 이동하며 포획하면 멈춥니다.",
        Normal,
        &[Placement::new(pieces::DOUBLE_KING, 4, 0).with_stats(1, 1)],
    ),
    monster(
        68,
        "mono-3F-N11",
        "가드맨",
        "킹처럼 이동하거나 턴을 써서 인접한 빈 칸에 파괴할 수 없는 방벽을 세웁니다.",
        Normal,
        &[Placement::new(pieces::GUARDSMAN, 4, 0)],
    ),
    monster(
        69,
        "mono-3F-N12",
        "슬라임",
        "킹과 나이트처럼 이동합니다. 피해를 받고 살아남으면 다음 자기 턴에 남은 체력이 같은 슬라임을 하나 더 만듭니다.",
        Normal,
        &[Placement::new(pieces::SLIME, 4, 0)],
    ),
    monster(
        70,
        "mono-3F-N13",
        "괴물",
        "킹과 나이트처럼 이동합니다. 포획 후 인접한 모든 기물에 피해를 1 줍니다.",
        Normal,
        &[Placement::new(pieces::MONSTER, 4, 0)],
    ),
];
