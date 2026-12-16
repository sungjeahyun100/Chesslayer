use chesslayer::{content::*, map::*};
use std::collections::HashSet;

#[test]
fn six_seeded_paths_make_a_connected_seven_by_fifteen_grid() {
    let mut distinct = HashSet::new();
    for seed in 0..32 {
        let map = ActMap::generate(seed);
        assert_eq!(map, ActMap::generate(seed));
        assert_eq!(map.rows, MAP_ROWS + 1); // Separate boss after the grid.
        distinct.insert(serde_json::to_string(&map).unwrap());
        let starts = map.starts();
        assert!((2..=6).contains(&starts.len()));
        let boss = map.nodes.last().unwrap();
        assert_eq!(boss.kind, NodeKind::Boss);
        assert_eq!(boss.row, MAP_ROWS);
        assert_eq!(boss.lane, MAP_LANES / 2);
        assert_eq!(boss.encounter, Some(encounters::VANGUARD_BOSS));
        assert!(boss.next.is_empty());
        let mut incoming = vec![0; map.nodes.len()];
        for node in &map.nodes {
            assert_eq!(node.id, map.nodes[node.id].id);
            assert!(node.lane < MAP_LANES);
            if node.row < MAP_ROWS {
                assert!(node.next.len() <= 3 || node.row == MAP_ROWS - 1);
                assert!(!node.next.is_empty());
            }
            for &next in &node.next {
                let target = &map.nodes[next];
                assert_eq!(target.row, node.row + 1);
                if target.row < MAP_ROWS {
                    assert!(node.lane.abs_diff(target.lane) <= 1);
                } else {
                    assert_eq!(next, boss.id);
                }
                incoming[next] += 1;
            }
            let unique = node.next.iter().collect::<HashSet<_>>();
            assert_eq!(unique.len(), node.next.len());
        }
        assert!(map
            .nodes
            .iter()
            .filter(|n| n.row > 0)
            .all(|n| incoming[n.id] > 0));
        assert!((0..MAP_ROWS).all(|row| {
            let count = map.nodes.iter().filter(|n| n.row == row).count();
            (1..=6).contains(&count)
        }));
        let mut reachable = starts.iter().copied().collect::<HashSet<_>>();
        for node in &map.nodes {
            if reachable.contains(&node.id) {
                reachable.extend(node.next.iter().copied());
            }
        }
        assert_eq!(reachable.len(), map.nodes.len());
        let mut reaches_boss = HashSet::from([boss.id]);
        for node in map.nodes.iter().rev() {
            if node.next.iter().any(|id| reaches_boss.contains(id)) {
                reaches_boss.insert(node.id);
            }
        }
        assert_eq!(reaches_boss.len(), map.nodes.len());
    }
    assert!(distinct.len() > 1);
}

#[test]
fn fixed_rows_and_ordinary_nodes_use_their_assigned_kinds() {
    for seed in 0..32 {
        let map = ActMap::generate(seed);
        for node in &map.nodes {
            match node.row {
                0 => assert_eq!(node.kind, NodeKind::Combat),
                8 => {
                    assert_eq!(node.kind, NodeKind::Treasure);
                    assert!(node.relic.is_none());
                }
                14 => assert_eq!(node.kind, NodeKind::Rest),
                MAP_ROWS => assert_eq!(node.kind, NodeKind::Boss),
                _ => assert!(!matches!(node.kind, NodeKind::Treasure | NodeKind::Boss)),
            }
        }
    }
}

#[test]
fn floor_encounters_use_their_registered_pools() {
    for floor in 1..=3 {
        let mut saw_combat = false;
        let mut saw_elite = false;
        for seed in 0..32 {
            let map = ActMap::generate_for_floor(seed, floor);
            for node in &map.nodes {
                match node.kind {
                    NodeKind::Combat => {
                        let id = node.encounter.unwrap();
                        assert!(encounters::FloorPool::campaign_for_floor(floor).normals.contains(&id));
                        saw_combat = true;
                    }
                    NodeKind::Elite => {
                        let id = node.encounter.unwrap();
                        assert!(encounters::FloorPool::campaign_for_floor(floor).elites.contains(&id));
                        assert!(node.relic.is_none());
                        saw_elite = true;
                    }
                    NodeKind::Boss => {
                        let boss = &encounters::ENCOUNTERS[node.encounter.unwrap()];
                        assert_eq!(boss.tier, encounters::EncounterTier::Boss);
                        assert_eq!(boss.floor, floor);
                    }
                    _ => assert!(node.encounter.is_none()),
                }
            }
        }
        assert!(saw_combat && saw_elite);
    }
}

#[test]
fn campaign_maps_draw_from_the_authored_pools() {
    use chesslayer::game::Game;

    for (floor, prefix, pool_sizes) in [(2, "plain-2F-", [5, 10, 1]), (3, "mono-3F-", [5, 4, 1])] {
        let mut seen: [HashSet<usize>; 3] = Default::default();
        for seed in 0..32 {
            let game = Game::new_run(seed, floor).unwrap();
            for node in &game.map.nodes {
                let tier = match node.kind {
                    NodeKind::Combat => encounters::EncounterTier::Normal,
                    NodeKind::Elite => encounters::EncounterTier::Elite,
                    NodeKind::Boss => encounters::EncounterTier::Boss,
                    _ => {
                        assert!(node.encounter.is_none());
                        continue;
                    }
                };
                let index = node.encounter.unwrap();
                let definition = encounters::ENCOUNTERS[index];
                assert_eq!((definition.floor, definition.tier), (floor, tier));
                assert!(definition.id.starts_with(prefix));
                seen[tier as usize].insert(index);
            }
        }
        assert_eq!(seen.map(|indices| indices.len()), pool_sizes);
    }
}
