//! Avenger encounter pools for each expedition format and historical route.
use super::content::encounters::{self, ENCOUNTERS};
use crate::content::{Rng, RELIC_REWARD_POOL};
use crate::game::CampaignRoute;
use crate::map::{ActMap, NodeKind};

pub(super) fn last_floor(route: CampaignRoute) -> u8 {
    match route {
        CampaignRoute::Legacy => 4,
        CampaignRoute::ThreeFloors => 3,
    }
}

pub(super) fn campaign(route: CampaignRoute, seed: u32, floor: u8) -> ActMap {
    let mut map = legacy(seed, floor);
    if route == CampaignRoute::ThreeFloors {
        if let Some(pool) = encounters::revised_floor(u32::from(floor)) {
            // Choose opponents separately to preserve the seeded graph and relic slots.
            let mut rng = Rng::new(seed ^ 0x3fac_2701 ^ u32::from(floor));
            for node in &mut map.nodes {
                node.encounter = match node.kind {
                    NodeKind::Combat => Some(pool.normals[rng.index(pool.normals.len())]),
                    NodeKind::Elite => Some(pool.elites[rng.index(pool.elites.len())]),
                    NodeKind::Boss => Some(pool.boss),
                    _ => None,
                };
            }
        }
    }
    map
}

pub(crate) fn endless(seed: u32, floor: u32) -> ActMap {
    let seed = seed ^ floor.wrapping_mul(0x9e37_79b9);
    let mut map = legacy(seed, 1);
    let mut rng = Rng::new(seed ^ 0xe0d1_e55a);
    let pools = ["-N", "-E", "-B"].map(|category| {
        ENCOUNTERS[..encounters::LEGACY_ENCOUNTER_COUNT]
            .iter()
            .enumerate()
            .filter_map(|(index, encounter)| encounter.id.contains(category).then_some(index))
            .collect::<Vec<_>>()
    });
    for node in &mut map.nodes {
        let pool = match node.kind {
            NodeKind::Combat => &pools[0],
            NodeKind::Elite => &pools[1],
            NodeKind::Boss => &pools[2],
            _ => continue,
        };
        node.encounter = Some(pool[rng.index(pool.len())]);
    }
    map
}

pub(crate) fn legacy(seed: u32, floor: u8) -> ActMap {
    let boss = match floor {
        1 => encounters::VANGUARD_BOSS,
        2 => encounters::HERETIC_BOSS,
        3 => encounters::ARTILLERY_BOSS,
        _ => encounters::SPECIAL_BOSS,
    };
    ActMap::generate_floor(
        seed,
        floor,
        |kind, row, rng, elite_rng| match kind {
            NodeKind::Elite if floor == 1 => Some(match elite_rng.index(4) {
                0 | 1 => encounters::ELITES[0],
                2 => encounters::ELITES[1],
                _ => encounters::ELITES[2],
            }),
            NodeKind::Elite => {
                let pool = encounters::floor_elites(floor);
                Some(pool[elite_rng.index(pool.len())])
            }
            NodeKind::Combat if floor == 1 && row == 0 => Some(rng.index(2)),
            NodeKind::Combat if floor == 1 => Some(1 + rng.index(3)),
            NodeKind::Combat => {
                let pool = encounters::floor_normals(floor);
                Some(pool[rng.index(pool.len())])
            }
            _ => None,
        },
        boss,
        RELIC_REWARD_POOL,
    )
}
