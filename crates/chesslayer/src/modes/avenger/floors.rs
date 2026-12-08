//! Avenger encounter pools for each expedition format and historical route.
use super::content::encounters::{self, ENCOUNTERS};
use crate::content::encounters::{EncounterDefinition, FloorPool, StartRule};
use crate::content::{Rng, RELIC_REWARD_POOL};
use crate::game::CampaignRoute;
use crate::map::{ActMap, NodeKind};

const CAMPAIGN_DRAW_SEED: u32 = 0x3fac_2701;

pub(super) fn last_floor(route: CampaignRoute) -> u8 {
    match route {
        CampaignRoute::Legacy => 4,
        CampaignRoute::ThreeFloors | CampaignRoute::Automatic { .. } => 3,
    }
}

pub(super) fn campaign(
    encounters: &[EncounterDefinition],
    route: CampaignRoute,
    seed: u32,
    floor: u8,
) -> Result<ActMap, String> {
    match route {
        CampaignRoute::Legacy => Ok(legacy(seed, floor)),
        CampaignRoute::ThreeFloors => Ok(replay_three_floors(seed, floor)),
        CampaignRoute::Automatic { .. } => automatic(encounters, seed, floor),
    }
}

fn replay_three_floors(seed: u32, floor: u8) -> ActMap {
    let mut map = legacy(seed, floor);
    if let Some(pool) = encounters::revised_floor(u32::from(floor)) {
        let mut rng = Rng::new(seed ^ CAMPAIGN_DRAW_SEED ^ u32::from(floor));
        for node in &mut map.nodes {
            node.encounter = match node.kind {
                NodeKind::Combat => Some(pool.normals[rng.index(pool.normals.len())]),
                NodeKind::Elite => Some(pool.elites[rng.index(pool.elites.len())]),
                NodeKind::Boss => Some(pool.boss),
                _ => None,
            };
        }
    }
    map
}

fn automatic(encounters: &[EncounterDefinition], seed: u32, floor: u8) -> Result<ActMap, String> {
    let available = encounters.iter().filter(|definition| encounters::is_campaign_encounter(definition));
    let pool = FloorPool::for_floor(available, floor);
    pool.validate(floor)?;
    let mut rng = Rng::new(seed ^ CAMPAIGN_DRAW_SEED ^ u32::from(floor));
    if floor != 1 {
        let mut map = seeded_layout(seed, floor, pool.bosses[0]);
        assign_encounters(&mut map, &pool, &mut rng);
        return Ok(map);
    }

    let (mut opening, mut later, mut elites) = (vec![], vec![], vec![]);
    for definition in encounters {
        let index = definition.index;
        if pool.normals.contains(&index) {
            let opening_only = definition.has_start_rule(StartRule::OpeningOnly);
            if opening_only || definition.has_start_rule(StartRule::OpeningEligible) {
                opening.push(index);
            }
            if !opening_only {
                later.push(index);
            }
        }
        if pool.elites.contains(&index) {
            elites.push(index);
            if definition.has_start_rule(StartRule::DoubleEncounterWeight) {
                elites.push(index);
            }
        }
    }
    if opening.is_empty() || later.is_empty() {
        return Err("복수귀 1층에 시작용 일반 조우와 이후 일반 조우가 필요합니다.".into());
    }
    let boss = pool.bosses[rng.index(pool.bosses.len())];
    Ok(ActMap::generate_floor(
        seed,
        floor,
        |kind, row, rng, elite_rng| match kind {
            NodeKind::Combat => {
                let pool = if row == 0 { &opening } else { &later };
                Some(pool[rng.index(pool.len())])
            }
            NodeKind::Elite => Some(elites[elite_rng.index(elites.len())]),
            _ => None,
        },
        boss,
        RELIC_REWARD_POOL,
    ))
}

pub(crate) fn ambush_encounter(route: CampaignRoute, floor: u32, rng: &mut Rng) -> usize {
    if !(2..=3).contains(&floor) {
        return encounters::VANGUARD_BOSS;
    }
    match route {
        CampaignRoute::Automatic { encounter_count } => {
            let pool = FloorPool::for_floor(
                ENCOUNTERS[..encounter_count].iter().filter(|definition| encounters::is_campaign_encounter(definition)),
                floor as u8,
            );
            pool.elites[rng.index(pool.elites.len())]
        }
        CampaignRoute::ThreeFloors => {
            let pool = encounters::revised_floor(floor).expect("floors 2 and 3 have archived pools");
            pool.elites[rng.index(pool.elites.len())]
        }
        CampaignRoute::Legacy => encounters::VANGUARD_BOSS,
    }
}

pub(crate) fn endless(seed: u32, floor: u32) -> ActMap {
    let seed = seed ^ floor.wrapping_mul(0x9e37_79b9);
    // Endless draws across floors from the original roster of encounters.
    let pool = FloorPool::from_definitions(&ENCOUNTERS[..encounters::LEGACY_ENCOUNTER_COUNT]);
    let mut map = seeded_layout(seed, 1, pool.bosses[0]);
    let mut rng = Rng::new(seed ^ 0xe0d1_e55a);
    assign_encounters(&mut map, &pool, &mut rng);
    map
}

fn assign_encounters(map: &mut ActMap, pool: &FloorPool, rng: &mut Rng) {
    for node in &mut map.nodes {
        let choices = match node.kind {
            NodeKind::Combat => &pool.normals,
            NodeKind::Elite => &pool.elites,
            NodeKind::Boss => &pool.bosses,
            _ => continue,
        };
        node.encounter = Some(choices[rng.index(choices.len())]);
    }
}

fn seeded_layout(seed: u32, floor: u8, boss: usize) -> ActMap {
    ActMap::generate_floor(
        seed,
        floor,
        |kind, row, rng, elite_rng| {
            // Preserve the original topology and relic slots before assigning opponents.
            match kind {
                NodeKind::Combat if floor == 1 && row == 0 => rng.index(2),
                NodeKind::Combat if floor == 1 => rng.index(3),
                NodeKind::Combat => rng.index(4),
                NodeKind::Elite if floor == 1 => elite_rng.index(4),
                NodeKind::Elite => elite_rng.index(3),
                _ => return None,
            };
            None
        },
        boss,
        RELIC_REWARD_POOL,
    )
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::encounters::EncounterTier;

    const ORIGINAL_CAMPAIGN: &[EncounterDefinition] = ENCOUNTERS.split_at(63).0;

    #[test]
    fn metadata_campaign_preserves_original_maps_and_ambush_draws() {
        for floor in 1..=3 {
            for seed in 0..256 {
                assert_eq!(
                    automatic(ORIGINAL_CAMPAIGN, seed, floor).unwrap(),
                    replay_three_floors(seed, floor),
                    "floor {floor}, seed {seed}"
                );
                let mut current_rng = Rng::new(seed);
                let mut old_rng = current_rng.clone();
                assert_eq!(
                    ambush_encounter(CampaignRoute::Automatic { encounter_count: ORIGINAL_CAMPAIGN.len() }, floor.into(), &mut current_rng),
                    ambush_encounter(CampaignRoute::ThreeFloors, floor.into(), &mut old_rng),
                );
                assert_eq!(current_rng.index(1_000), old_rng.index(1_000));
            }
        }
    }

    #[test]
    fn registering_an_encounter_extends_only_new_campaign_pools() {
        let extra = EncounterDefinition {
            index: 2_000,
            id: "test-boss",
            ..ORIGINAL_CAMPAIGN[52]
        };
        assert_eq!((extra.floor, extra.tier), (2, EncounterTier::Boss));
        let mut expanded = ORIGINAL_CAMPAIGN.to_vec();
        expanded.push(extra);
        let final_encounter = |source, seed| automatic(source, seed, 2).unwrap().nodes.last().unwrap().encounter;
        assert!((0..64).all(|seed| final_encounter(ORIGINAL_CAMPAIGN, seed) == Some(52)));
        assert!((0..64).any(|seed| final_encounter(&expanded, seed) == Some(extra.index)));
    }

    #[test]
    fn endless_metadata_matches_archived_tiers_in_draw_order() {
        let encounters = &ENCOUNTERS[..encounters::LEGACY_ENCOUNTER_COUNT];
        let pool = FloorPool::from_definitions(encounters);
        for (marker, ids) in [("-N", pool.normals), ("-E", pool.elites), ("-B", pool.bosses)] {
            let archived: Vec<_> = encounters.iter().enumerate().filter_map(|(index, encounter)| {
                encounter.id.contains(marker).then_some(index)
            }).collect();
            assert_eq!(ids, archived);
        }
    }
}
