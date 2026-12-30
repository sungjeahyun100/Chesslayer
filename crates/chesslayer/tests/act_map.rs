use chesslayer::content::relics::EXPEDITION_RELICS;
use chesslayer::map::{ActMap, NodeKind, EXPEDITION_FLOORS, MAP_LANES, MAP_ROWS};
use std::collections::HashSet;

#[test]
fn each_floor_has_a_seeded_grid_ending_at_one_boss() {
    assert_eq!(ActMap::generate(17), ActMap::generate_for_floor(17, 1));
    for (seed, floor) in
        (0..32).flat_map(|seed| (1..=EXPEDITION_FLOORS).map(move |floor| (seed, floor)))
    {
        let map = ActMap::generate_for_floor(seed, floor);
        assert_eq!(map, ActMap::generate_for_floor(seed, floor));
        assert_eq!(map.rows, MAP_ROWS + 1);
        assert!((2..=6).contains(&map.starts().len()));
        let bosses: Vec<_> = map
            .nodes
            .iter()
            .filter(|node| node.kind == NodeKind::Boss)
            .collect();
        assert_eq!(bosses.len(), 1);
        let boss = bosses[0];
        assert_eq!((boss.row, boss.lane), (MAP_ROWS, MAP_LANES / 2));
        assert!(boss.next.is_empty());
        let mut incoming = HashSet::new();
        for (index, node) in map.nodes.iter().enumerate() {
            assert_eq!(node.id, index);
            assert!(node.lane < MAP_LANES);
            assert!(node.encounter.is_none(), "expedition battles use the seed");
            match node.row {
                0 => assert_eq!(node.kind, NodeKind::Combat),
                8 => assert_eq!(node.kind, NodeKind::Treasure),
                14 => {
                    assert_eq!(node.kind, NodeKind::Rest);
                    assert_eq!(node.next, [boss.id]);
                }
                MAP_ROWS => assert_eq!(node.id, boss.id),
                _ => assert_ne!(node.kind, NodeKind::Treasure),
            }
            assert_eq!(node.next.is_empty(), node.row + 1 == map.rows);
            for &id in &node.next {
                let next = &map.nodes[id];
                assert_eq!(next.row, node.row + 1);
                if next.kind != NodeKind::Boss {
                    assert!(node.lane.abs_diff(next.lane) <= 1);
                }
                incoming.insert(id);
            }
            match node.kind {
                NodeKind::Elite | NodeKind::Treasure => {
                    assert!(EXPEDITION_RELICS.contains(&node.relic.expect("rolled relic")));
                }
                _ => assert!(node.relic.is_none()),
            }
        }
        assert!(map
            .nodes
            .iter()
            .filter(|node| node.row > 0)
            .all(|node| incoming.contains(&node.id)));
    }
    assert_ne!(ActMap::generate(17), ActMap::generate(18));
}
