//! Isolated first-floor trial. Both the two-node route and the boss square are provisional.
use super::{EncounterDefinition, EncounterTier, Placement, RoyalSelection};
use crate::{
    content::pieces,
    map::{ActMap, MapNode, MAP_LANES},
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

const ROUTE: &[EncounterDefinition] = &[KILLER_QUEEN, NOVA_PHOENIX];

pub(crate) fn definition(index: usize) -> Option<&'static EncounterDefinition> {
    ROUTE.iter().find(|definition| definition.index == index)
}

pub(crate) fn map() -> ActMap {
    ActMap {
        rows: ROUTE.len(),
        nodes: ROUTE
            .iter()
            .enumerate()
            .map(|(row, encounter)| MapNode {
                id: row,
                row,
                lane: MAP_LANES / 2,
                kind: encounter.tier.into(),
                encounter: Some(encounter.index),
                relic: None,
                next: if row + 1 < ROUTE.len() {
                    vec![row + 1]
                } else {
                    vec![]
                },
            })
            .collect(),
    }
}
