use super::*;
use crate::content::pieces::{BARRIER, CORPSE, WAREHOUSE};
use std::collections::HashSet;

#[test]
fn ascension_budget_applies_after_normal_and_elite_scaling() {
    let bonus = crate::ascension::AscensionRules::for_level(2).enemy_budget_bonus_percent;
    for kind in [NodeKind::Combat, NodeKind::Elite] {
        let mut exceeds_base = false;
        for seed in 0..16 {
            let base = Parameters::sample(4, kind, &mut Rng::new(seed)).unwrap().budget;
            let encounter = generate_scaled_encounter(4, kind, seed, bonus).unwrap();
            let spent: u16 = encounter.enemies.iter().map(|enemy| cost(enemy.kind)).sum();
            assert!(spent <= base * 115 / 100);
            exceeds_base |= spent > base;
        }
        assert!(exceeds_base, "{kind:?}");
    }
}

#[test]
fn seeded_combat_elites_and_bosses_respect_formation_constraints() {
    for floor in 1..=10 {
        for kind in [NodeKind::Combat, NodeKind::Elite] {
            for seed in (0..40).map(|seed| seed * 97).chain([u32::MAX]) {
                let p = Parameters::sample(floor, kind, &mut Rng::new(seed)).unwrap();
                let encounter = generate_encounter(floor, kind, seed).unwrap_or_else(|| {
                    panic!("no encounter at floor {floor}, {kind:?}, seed {seed}")
                });
                assert_eq!(encounter.enemies.len(), p.target);
                assert!(encounter.additional_royal_ids.is_empty());
                let positions: HashSet<_> = encounter
                    .enemies
                    .iter()
                    .map(|enemy| enemy.position)
                    .collect();
                assert_eq!(positions.len(), p.target);
                let mut spent = 0;
                for (slot, enemy) in encounter.enemies.iter().enumerate() {
                    let at = enemy.position;
                    assert_eq!(enemy.id, FIRST_ENCOUNTER_PIECE_ID + slot as u32);
                    assert!(
                        (0..8).contains(&at.file) && (BACK_RANK..=FRONT_RANK).contains(&at.rank)
                    );
                    assert!(!matches!(enemy.kind, BARRIER | CORPSE | WAREHOUSE));
                    assert!(
                        !is_expedition_boss(enemy.kind),
                        "expedition boss {} leaked into {kind:?} floor {floor} seed {seed}",
                        enemy.kind
                    );
                    let metadata = spawn::metadata(enemy.kind).unwrap();
                    assert!(allows_rank(at, metadata));
                    assert!(metadata.spawn_cost <= p.piece_cap);
                    if let Some(limit) = metadata.max_duplicates {
                        let copies = encounter
                            .enemies
                            .iter()
                            .filter(|piece| piece.kind == enemy.kind)
                            .count();
                        assert!(copies <= usize::from(limit));
                    }
                    spent += metadata.spawn_cost;
                    if !BASIC.contains(&enemy.kind) {
                        assert!(can_screen(at));
                        assert!(
                            neighbors(at)
                                .filter(|point| positions.contains(point))
                                .count()
                                >= SCREEN
                        );
                    }
                }
                assert!(spent <= p.budget, "spent {spent}, budget {}", p.budget);
                let royal = encounter
                    .enemies
                    .iter()
                    .find(|enemy| enemy.id == encounter.royal_id)
                    .unwrap();
                assert!(can_screen(royal.position));
                assert!(
                    neighbors(royal.position)
                        .filter(|at| positions.contains(at))
                        .count()
                        >= SCREEN
                );
            }
        }
    }
}

#[test]
fn boss_lineup_is_deterministic_partitioned_and_excludes_bosses_from_escorts() {
    for seed in [0u32, 1, 17, 42, 999, u32::MAX] {
        let lineup = generate_boss_lineup(seed);
        assert_eq!(lineup, generate_boss_lineup(seed));
        assert!(is_valid_boss_lineup(&lineup));
        assert_eq!(lineup[4], MID_BOSS);
        assert_eq!(lineup[9], FINAL_BOSS);
        let unique: HashSet<_> = lineup.iter().copied().collect();
        assert_eq!(unique.len(), 10);

        for floor in 1..=9 {
            let boss_kind = lineup[usize::from(floor - 1)];
            let encounter = generate_boss_encounter(floor, boss_kind, seed).unwrap_or_else(|| {
                panic!("no boss encounter at floor {floor}, boss {boss_kind}, seed {seed}")
            });
            assert!((3..=5).contains(&encounter.enemies.len()));
            let royal = encounter
                .enemies
                .iter()
                .find(|enemy| enemy.id == encounter.royal_id)
                .unwrap();
            assert_eq!(royal.kind, boss_kind);
            let boss_meta = spawn::metadata(boss_kind).unwrap();
            assert!(allows_rank(royal.position, boss_meta));
            for enemy in &encounter.enemies {
                if enemy.id != encounter.royal_id {
                    assert!(!is_expedition_boss(enemy.kind));
                }
            }
        }
    }
    assert!(generate_boss_encounter(10, FINAL_BOSS, 1).is_none());
}

#[test]
fn generation_replays_the_seed_and_varies_between_seeds() {
    for floor in 1..=10 {
        let fingerprint = |seed| {
            let encounter = generate_encounter(floor, NodeKind::Combat, seed).unwrap();
            (
                encounter.royal_id,
                encounter
                    .enemies
                    .into_iter()
                    .map(|enemy| (enemy.id, enemy.kind, enemy.position))
                    .collect::<Vec<_>>(),
            )
        };
        let first = fingerprint(17);
        assert_eq!(first, fingerprint(17));
        assert!((18..24).any(|seed| first != fingerprint(seed)));
    }
}

#[test]
fn repair_moves_at_most_two_distant_basics_and_keeps_their_kinds() {
    let mut formation =
        [(PAWN, 2, 0), (KNIGHT, 1, 3), (BISHOP, 6, 3), (PAWN, 7, 3)].map(|(kind, file, rank)| {
            Deployed {
                kind,
                position: Position::new(file, rank),
                cost: cost(kind),
            }
        });
    let original = formation;
    assert!(shielded_cells(&formation, Layout::Sampled, SCREEN).next().is_none());
    repair_screen(&mut formation, SCREEN).unwrap();
    assert!(shielded_cells(&formation, Layout::Sampled, SCREEN).next().is_some());
    assert_eq!(
        formation.map(|entry| entry.kind),
        original.map(|entry| entry.kind)
    );
    assert_eq!(
        formation
            .iter()
            .zip(original)
            .filter(|(new, old)| new.position != old.position)
            .count(),
        2
    );
}

#[test]
fn rejects_invalid_floors_and_node_kinds() {
    for (floor, kind) in [
        (0, NodeKind::Combat),
        (11, NodeKind::Elite),
        (4, NodeKind::Boss),
        (1, NodeKind::Rest),
        (5, NodeKind::Shop),
    ] {
        assert!(generate_encounter(floor, kind, 0).is_none());
    }
}

#[test]
fn opening_probe_rejects_an_uncovered_capture_of_e1() {
    let royal_id = FIRST_ENCOUNTER_PIECE_ID;
    let encounter = Encounter {
        enemies: vec![EnemyPiece {
            id: royal_id,
            kind: ROOK,
            position: Position::new(4, FRONT_RANK),
            stats_override: None,
        }],
        royal_id,
        additional_royal_ids: Vec::new(),
    };
    assert!(!safety::opening_is_safe(&encounter, 17));
}
