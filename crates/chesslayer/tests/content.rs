use chesslayer::{
    content::{self, pieces},
    game::Game,
    *,
};
use std::collections::HashSet;

/// Registration mistakes can otherwise hide behind battles that never spawn the new content.
#[test]
fn catalog_entries_are_unique_and_connected() {
    let mut kinds = HashSet::new();
    let mut keys = HashSet::new();
    for definition in pieces::ALL {
        assert_ne!(definition.kind, 0, "zero is reserved for the board catalog");
        assert!(kinds.insert(definition.kind), "duplicate piece ID");
        assert!(!definition.key.is_empty());
        assert!(!definition.description.is_empty());
        for upgrade in definition.upgrades {
            assert!(pieces::definition(upgrade.target).is_some());
            assert!(upgrade.target != definition.kind || definition.kind == pieces::WAREHOUSE);
        }
        for &target in definition.promotions {
            assert!(pieces::definition(target).is_some());
            assert_ne!(target, definition.kind);
        }
        assert!(keys.insert(definition.key), "duplicate Chesssembly name");
        let mut enemies = vec![EnemyPiece {
            id: 100,
            kind: definition.kind,
            position: Position::new(4, 0),
        }];
        // A corpse is neutral and cannot itself satisfy a living royal objective.
        let royal_id = if definition.kind == pieces::CORPSE {
            enemies.push(EnemyPiece {
                id: 101,
                kind: KING,
                position: Position::new(0, 0),
            });
            101
        } else {
            100
        };
        let mut battle = Battle::new(BattleStart {
            players: Battle::standard_roster(),
            encounter: Encounter {
                enemies,
                royal_id,
                additional_royal_ids: vec![],
            },
        })
        .unwrap();
        let piece = battle.board.piece_at(Position::new(4, 0)).unwrap().unwrap();
        assert_eq!(battle.board.piece_name(piece).unwrap(), definition.key);
        assert_eq!(piece_name(definition.kind), definition.name);
        battle.turn = ENEMY;
        if definition.kind == pieces::CORPSE {
            assert!(battle
                .preview_actions(Position::new(4, 0))
                .unwrap()
                .is_empty());
        } else {
            battle.legal_actions(Position::new(4, 0)).unwrap();
        }
    }

    let mut cards = HashSet::new();
    for &kind in content::cards::avenger::ALL {
        assert!(cards.insert(kind), "duplicate card: {kind:?}");
        assert_eq!(kind.definition().kind, kind, "miswired card registration");
    }
    let mut ids = HashSet::new();
    assert_eq!(
        content::characters::ALL.len(),
        content::characters::SQUADS.len()
    );
    for (character, squad) in content::characters::ALL
        .iter()
        .zip(content::characters::SQUADS)
    {
        assert_eq!(character.id, squad.character.id);
        assert_eq!(content::cards::reward_pool(character.id), squad.card_pool);
        assert_eq!(content::relics::reward_pool(character.id), squad.relic_pool);
        assert_eq!(
            content::cards::starting_deck(character.id)
                .iter()
                .map(|card| card.kind)
                .collect::<Vec<_>>(),
            squad.starting_deck
        );
    }
    assert_eq!(
        content::characters::ALL
            .iter()
            .map(|c| c.id)
            .collect::<Vec<_>>(),
        ["avenger"]
    );
    for character in content::characters::ALL {
        assert!(!character.id.is_empty());
        assert!(ids.insert(character.id), "duplicate character ID");
        let game = Game::new(character.id, 2026).unwrap();
        assert_eq!(game.snapshot().character, character.name);
        assert_eq!(game.relics, vec![character.relic]);
        assert!(game
            .map
            .nodes
            .iter()
            .filter_map(|node| node.relic)
            .all(|relic| content::relics::reward_pool(character.id).contains(&relic)));
    }
}

#[test]
fn registered_dsl_movements_parse() {
    for definition in pieces::ALL {
        let source = (definition.movement)();
        if definition.native_movement.is_none() {
            assert!(!source.is_empty(), "{} has no DSL", definition.key);
            chessembly::Program::parse(&source).unwrap();
        }
    }
}

#[test]
fn compendium_reads_registered_squad_content() {
    let entries = content::compendium::catalog();
    assert_eq!(entries.len(), content::characters::ALL.len());
    for (entry, character) in entries.iter().zip(content::characters::ALL) {
        let squad = content::characters::definition(character.id).unwrap();
        let cards: HashSet<_> = squad
            .starting_deck
            .iter()
            .chain(squad.card_pool)
            .copied()
            .collect();
        assert_eq!(
            entry
                .cards
                .iter()
                .map(|c| c.definition.kind)
                .collect::<HashSet<_>>(),
            cards
        );
        assert!(cards
            .iter()
            .all(|kind| content::cards::avenger::ALL.contains(kind)));
        let relics: HashSet<_> = squad
            .relic_pool
            .iter()
            .copied()
            .chain([character.relic])
            .collect();
        assert_eq!(
            entry.relics.iter().map(|r| r.id).collect::<HashSet<_>>(),
            relics
        );
        assert_eq!(entry.id, character.id);
        assert!(entry
            .relics
            .iter()
            .any(|relic| relic.id == character.relic && relic.starting));
        assert!(entry.pieces.iter().any(|piece| piece.starting));
        let defined: HashSet<_> = pieces::ALL
            .iter()
            .chain(pieces::MONOPIECE)
            .map(|piece| piece.kind)
            .collect();
        let listed: HashSet<_> = entry.pieces.iter().map(|piece| piece.kind).collect();
        assert_eq!(defined, listed);
        for piece in pieces::ALL.iter().chain(pieces::MONOPIECE) {
            let shown = entry
                .pieces
                .iter()
                .find(|shown| shown.kind == piece.kind)
                .unwrap();
            let upgrades: HashSet<_> = shown.upgrades.iter().map(|upgrade| upgrade.to).collect();
            assert_eq!(
                upgrades,
                piece
                    .upgrades
                    .iter()
                    .map(|upgrade| upgrade.target)
                    .collect()
            );
            assert_eq!(shown.sandbox_available, !pieces::is_monopiece(piece.kind));
            assert_eq!(shown.monster_only, pieces::is_monster_only(piece.kind));
            assert_eq!(shown.starting_stats, piece.starting_stats);
            assert_eq!(shown.abilities.len(), piece.active_abilities.len());
        }
    }
}

#[test]
fn compendium_shows_shooting_separately_from_movement() {
    let entries = content::compendium::catalog();
    let pieces: Vec<_> = entries.iter().flat_map(|entry| &entry.pieces).collect();
    let rifleman = pieces.iter().find(|piece| piece.key == "rifleman").unwrap();
    assert!(!rifleman.shots.is_empty());
    assert!(rifleman
        .moves
        .iter()
        .any(|cell| !rifleman.shots.iter().any(|shot| shot.cell == *cell)));
    let pawn = pieces.iter().find(|piece| piece.key == "pawn").unwrap();
    assert!(pawn.shots.is_empty());
}

#[test]
fn complete_upgrade_graph_has_no_cycle() {
    let mut indegree = std::collections::HashMap::new();
    for definition in pieces::ALL {
        indegree.entry(definition.kind).or_insert(0usize);
        for upgrade in definition.upgrades {
            // Warehouse reinforcement changes ammunition, not the piece's kind.
            if definition.kind == pieces::WAREHOUSE && upgrade.target == pieces::WAREHOUSE {
                continue;
            }
            *indegree.entry(upgrade.target).or_insert(0) += 1;
        }
    }
    let mut queue: Vec<_> = indegree
        .iter()
        .filter_map(|(&kind, &count)| (count == 0).then_some(kind))
        .collect();
    let mut i = 0;
    while i < queue.len() {
        for upgrade in pieces::definition(queue[i]).unwrap().upgrades {
            if queue[i] == pieces::WAREHOUSE && upgrade.target == pieces::WAREHOUSE {
                continue;
            }
            let count = indegree.get_mut(&upgrade.target).unwrap();
            *count -= 1;
            if *count == 0 {
                queue.push(upgrade.target);
            }
        }
        i += 1;
    }
    assert_eq!(queue.len(), pieces::ALL.len());
}

#[test]
fn player_upgrade_paths_reach_only_and_all_playable_pieces() {
    let mut pending: Vec<_> = content::characters::roster("avenger")
        .iter()
        .map(|piece| piece.kind)
        .collect();
    let mut reachable = HashSet::new();
    while let Some(kind) = pending.pop() {
        if reachable.insert(kind) {
            pending.extend(
                pieces::definition(kind)
                    .unwrap()
                    .upgrades
                    .iter()
                    .map(|edge| edge.target),
            );
        }
    }
    for piece in pieces::ALL {
        assert_eq!(
            reachable.contains(&piece.kind),
            !pieces::is_monster_only(piece.kind),
            "{}",
            piece.key
        );
    }
}
