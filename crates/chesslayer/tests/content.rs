use chesslayer::{
    content::{self, pieces},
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
        for &target in definition.promotions {
            assert!(pieces::definition(target).is_some());
            assert_ne!(target, definition.kind);
        }
        assert!(keys.insert(definition.key), "duplicate Chesssembly name");
        let mut enemies = vec![EnemyPiece {
            id: 100,
            kind: definition.kind,
            position: Position::new(4, 0),
            stats_override: None,
        }];
        // A corpse is neutral and cannot itself satisfy a living royal objective.
        let royal_id = if definition.kind == pieces::CORPSE {
            enemies.push(EnemyPiece {
                id: 101,
                kind: KING,
                position: Position::new(0, 0),
                stats_override: None,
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
fn compendium_reads_the_registered_piece_catalog_and_upgrades() {
    let entries = content::compendium::catalog();
    let catalog = pieces::registry();
    let tree = content::upgrades::upgrade_tree();
    let defined: HashSet<_> = catalog.battle_definitions().map(|piece| piece.kind).collect();
    let listed: HashSet<_> = entries.iter().map(|piece| piece.kind).collect();
    assert_eq!(defined, listed);
    assert_eq!(entries.iter().filter(|piece| piece.starting).count(), 2);
    for piece in catalog.battle_definitions() {
        let shown = entries.iter().find(|entry| entry.kind == piece.kind).unwrap();
        let upgrades: HashSet<_> = shown.upgrades.iter().map(|upgrade| upgrade.to).collect();
        assert_eq!(upgrades, tree.edges_from(piece.kind).map(|edge| edge.to).collect());
        assert_eq!(shown.sandbox_available, !catalog.is_monopiece(piece.kind));
        assert_eq!(shown.monster_only, catalog.is_monster_only(piece.kind)
            && !shown.starting && !tree.has_permanent_path(piece.kind));
        assert_eq!(shown.starting_stats, piece.starting_stats);
        assert!(shown.move_mana_cost.is_some(), "{}", piece.key);
        if piece.kind == QUEEN || catalog.is_monopiece(piece.kind) {
            assert_eq!(shown.move_mana_cost, Some(3), "{}", piece.key);
        }
        assert_eq!(shown.abilities.len(), piece.active_abilities.len());
        assert_eq!(shown.presentation, piece.presentation_view(piece.initial_layer));
        let mut passive_ids = HashSet::new();
        for ability in shown.presentation.passive_abilities.iter() {
            assert!(passive_ids.insert(ability.id), "{} duplicate passive", piece.key);
        }
    }
    let phoenix = pieces::definition(pieces::NOVA_PHOENIX).unwrap();
    for key in ["prime_minister", "divine_egg", "typhoon", "centaur"] {
        assert!(catalog.definition_for_key(key).is_none(), "{key}");
    }
    assert_eq!(phoenix.image_key(pieces::NOVA_PHOENIX_EGG_LAYER), "divine_egg");
}

#[test]
fn compendium_shows_shooting_separately_from_movement() {
    let pieces = content::compendium::catalog();
    let rifleman = pieces.iter().find(|piece| piece.key == "rifleman").unwrap();
    assert!(!rifleman.shots.is_empty());
    assert!(rifleman
        .moves
        .iter()
        .any(|cell| !rifleman.shots.iter().any(|shot| shot.cell == *cell)));
    let pawn = pieces.iter().find(|piece| piece.key == "pawn").unwrap();
    assert!(pawn.shots.is_empty());
}
