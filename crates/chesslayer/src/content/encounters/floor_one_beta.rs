//! Isolated first-floor beta content and map encounters.
use super::{EncounterDefinition, EncounterTier, Placement, RoyalSelection};
use crate::{
    content::{pieces, Rng},
    map::{ActMap, MapNode, NodeKind, MAP_LANES},
};

// MapNode carries a numeric encounter handle. Reserve distinct, stable handles outside
// the campaign indices so a saved beta node can never refer to an existing encounter.
const KILLER_QUEEN: EncounterDefinition = EncounterDefinition {
    index: 1_000,
    id: "beta-1F-N02",
    name: "킬러 퀸",
    description: "인접한 기물에 폭발물을 붙이고 십자 범위로 점화합니다.",
    floor: 1,
    tier: EncounterTier::Normal,
    placements: &[Placement::new(pieces::KILLER_QUEEN, 3, 0)],
    royal_id: 100,
    additional_royal_ids: &[],
    royal_selection: RoyalSelection::Fixed,
    start_rules: &[],
};

const NOVA_PHOENIX: EncounterDefinition = EncounterDefinition {
    index: 1_001,
    id: "beta-1F-B01",
    name: "신성 불사조",
    description: "쓰러진 불사조가 남긴 신성의 알을 부화 전에 파괴하면 베타를 클리어합니다.",
    floor: 1,
    tier: EncounterTier::Boss,
    placements: &[Placement::new(pieces::NOVA_PHOENIX, 3, 0)],
    royal_id: 100,
    additional_royal_ids: &[],
    royal_selection: RoyalSelection::Fixed,
    start_rules: &[],
};

const TELEPORTER: EncounterDefinition = monster(
    1_002,
    "beta-1F-N01",
    "순간이동자",
    "보드 위의 다른 기물과 위치를 바꿉니다.",
    EncounterTier::Normal,
    &[Placement::new(pieces::TELEPORTER, 4, 0)],
);
const PREGNANT_GHOST: EncounterDefinition = monster(
    1_003,
    "beta-1F-N03",
    "유령 임산부",
    "움직이며 시체를 남기고, 시체를 모두 소모해 상대 비로얄 기물에 피해를 줍니다.",
    EncounterTier::Normal,
    &[Placement::new(pieces::PREGNANT_GHOST, 4, 0)],
);
const VAMPIRE: EncounterDefinition = monster(
    1_004,
    "beta-1F-N04",
    "혈귀",
    "킹과 나이트의 행마 범위에 있는 기물의 체력을 흡수합니다.",
    EncounterTier::Normal,
    &[Placement::new(pieces::VAMPIRE, 4, 0)],
);
const STEALTH_BISHOP: EncounterDefinition = monster(
    1_005,
    "beta-1F-N05",
    "은신비숍",
    "킹과 비숍의 행마를 사용하며 움직임이 보이지 않습니다.",
    EncounterTier::Normal,
    &[Placement::new(pieces::STEALTH_BISHOP, 4, 0)],
);
const TYPHOON: EncounterDefinition = monster(
    1_006,
    "beta-1F-E01",
    "태풍",
    "기물의 위치를 뒤섞거나 상대 비로얄 기물을 곁으로 끌어옵니다.",
    EncounterTier::Elite,
    &[Placement::new(pieces::TYPHOON, 4, 0)],
);
const DIMENSIONAL_GUERRILLA: EncounterDefinition = monster(
    1_007,
    "beta-1F-E02",
    "4차원 게릴라",
    "보드 바깥에 자신만 진입할 수 있는 아공간을 엽니다.",
    EncounterTier::Elite,
    &[Placement::new(pieces::DIMENSIONAL_GUERRILLA, 4, 0)],
);
const THE_WORLD: EncounterDefinition = monster(
    1_008,
    "beta-1F-E03",
    "더 월드",
    "시간을 멈춰 플레이어의 행동과 카드 드로우를 제한합니다.",
    EncounterTier::Elite,
    &[Placement::new(pieces::THE_WORLD, 4, 0)],
);
const THE_HAND: EncounterDefinition = monster(
    1_009,
    "beta-1F-E04",
    "더 핸드",
    "기물을 곁으로 끌어오거나 주변 기물을 체력과 무관하게 제거합니다.",
    EncounterTier::Elite,
    &[Placement::new(pieces::THE_HAND, 4, 0)],
);

const NORMALS: [usize; 5] = [
    KILLER_QUEEN.index,
    TELEPORTER.index,
    PREGNANT_GHOST.index,
    VAMPIRE.index,
    STEALTH_BISHOP.index,
];
const ELITES: [usize; 4] = [
    TYPHOON.index,
    DIMENSIONAL_GUERRILLA.index,
    THE_WORLD.index,
    THE_HAND.index,
];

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
        floor: 1,
        tier,
        placements,
        royal_id: 100,
        additional_royal_ids: &[],
        royal_selection: RoyalSelection::Fixed,
        start_rules: &[],
    }
}

const BOSS_NODE: usize = 1;

// Saved SelectNode commands depend on these offsets. In particular, 0 → 1
// must still take the original route straight from Killer Queen to Nova Phoenix.
const NODES: &[(EncounterDefinition, usize)] = &[
    (KILLER_QUEEN, MAP_LANES / 2),
    (NOVA_PHOENIX, MAP_LANES / 2),
    (TELEPORTER, 1),
    (PREGNANT_GHOST, 2),
    (VAMPIRE, 4),
    (STEALTH_BISHOP, 5),
    (TYPHOON, 1),
    (DIMENSIONAL_GUERRILLA, 2),
    (THE_WORLD, 4),
    (THE_HAND, 5),
];

pub fn definitions() -> impl Iterator<Item = &'static EncounterDefinition> {
    NODES.iter().map(|(encounter, _)| encounter)
}

pub fn definition(index: usize) -> Option<&'static EncounterDefinition> {
    definitions().find(|definition| definition.index == index)
}

pub(crate) fn draw_elite(rng: &mut Rng) -> usize {
    ELITES[rng.index(ELITES.len())]
}

pub(crate) fn map(seed: u32) -> ActMap {
    let mut map = ActMap::generate(seed);
    // Draw the beta lineup separately so replacing encounters does not affect node
    // kinds, relic assignments, or any later combat and reward draws.
    let mut rng = Rng::new(seed ^ 0x1fbe_7a01);
    for node in &mut map.nodes {
        let encounter = match node.kind {
            NodeKind::Combat => NORMALS[rng.index(NORMALS.len())],
            NodeKind::Elite => draw_elite(&mut rng),
            NodeKind::Boss => NOVA_PHOENIX.index,
            _ => continue,
        };
        node.encounter = Some(encounter);
    }
    map
}

pub(crate) fn legacy_map() -> ActMap {
    let after_normal: Vec<_> =
        std::iter::once(BOSS_NODE)
            .chain(definitions().enumerate().filter_map(|(id, encounter)| {
                (encounter.tier == EncounterTier::Elite).then_some(id)
            }))
            .collect();
    ActMap {
        rows: 3,
        nodes: NODES
            .iter()
            .enumerate()
            .map(|(id, (encounter, lane))| {
                let (row, next) = match encounter.tier {
                    EncounterTier::Normal => (0, after_normal.clone()),
                    EncounterTier::Elite => (1, vec![BOSS_NODE]),
                    EncounterTier::Boss => (2, vec![]),
                };
                MapNode {
                    id,
                    row,
                    lane: *lane,
                    kind: encounter.tier.into(),
                    encounter: Some(encounter.index),
                    relic: None,
                    next,
                }
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn beta_map_keeps_floor_one_layout_and_relics_with_beta_encounters() {
        let mut seen = BTreeSet::new();
        for seed in [0, 1, 17, 19, u32::MAX] {
            let regular = ActMap::generate(seed);
            let mut beta = map(seed);
            assert_eq!(beta, map(seed));
            assert_eq!(beta.nodes.len(), regular.nodes.len());
            for (beta_node, regular_node) in beta.nodes.iter_mut().zip(&regular.nodes) {
                match beta_node.kind {
                    NodeKind::Combat | NodeKind::Elite | NodeKind::Boss => {
                        let index = beta_node.encounter.unwrap();
                        let encounter = definition(index).unwrap();
                        assert_eq!(NodeKind::from(encounter.tier), beta_node.kind);
                        if beta_node.kind == NodeKind::Boss {
                            assert_eq!(index, NOVA_PHOENIX.index);
                        }
                        seen.insert(index);
                    }
                    _ => assert_eq!(beta_node.encounter, None),
                }
                beta_node.encounter = regular_node.encounter;
            }
            assert_eq!(beta, regular);
        }
        assert_eq!(
            seen,
            definitions().map(|encounter| encounter.index).collect()
        );
    }
}
