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
    for mode in modes::MODES {
        let character = mode.character;
        assert_eq!(content::cards::reward_pool(character.id), mode.card_reward_pool());
        assert_eq!(content::relics::reward_pool(character.id), mode.relic_reward_pool());
        assert_eq!(
            content::cards::starting_deck(character.id)
                .iter()
                .map(|card| card.kind)
                .collect::<Vec<_>>(),
            mode.starting_deck()
        );
    }
    assert_eq!(
        content::characters()
            .iter()
            .map(|c| c.id)
            .collect::<Vec<_>>(),
        modes::MODES.iter().map(|mode| mode.character.id).collect::<Vec<_>>()
    );
    for character in content::characters() {
        assert!(!character.id.is_empty());
        assert!(ids.insert(character.id), "duplicate character ID");
        let game = Game::new(character.id, 2026).unwrap();
        assert_eq!(game.snapshot().character, character.name);
        assert_eq!(game.relics, character.relic.into_iter().collect::<Vec<_>>());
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
    assert_eq!(entries.len(), modes::MODES.len());
    for (entry, mode) in entries.iter().zip(modes::MODES) {
        let character = mode.character;
        let cards: HashSet<_> = mode
            .starting_deck()
            .iter()
            .chain(mode.card_reward_pool())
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
        let relics: HashSet<_> = mode
            .relic_reward_pool()
            .iter()
            .copied()
            .chain(character.relic)
            .collect();
        assert_eq!(
            entry.relics.iter().map(|r| r.id).collect::<HashSet<_>>(),
            relics
        );
        assert_eq!(entry.id, character.id);
        assert_eq!(
            entry.relics.iter().find(|relic| relic.starting).map(|relic| relic.id),
            character.relic
        );
        assert!(entry.pieces.iter().any(|piece| piece.starting));
        let catalog = mode.piece_catalog();
        let defined: HashSet<_> = catalog.battle_definitions().map(|piece| piece.kind).collect();
        let listed: HashSet<_> = entry.pieces.iter().map(|piece| piece.kind).collect();
        assert_eq!(defined, listed);
        for piece in catalog.battle_definitions() {
            let shown = entry
                .pieces
                .iter()
                .find(|shown| shown.kind == piece.kind)
                .unwrap();
            let upgrades: HashSet<_> = shown.upgrades.iter().map(|upgrade| upgrade.to).collect();
            assert_eq!(
                upgrades,
                mode.upgrades().edges_from(piece.kind).map(|edge| edge.to).collect()
            );
            assert_eq!(shown.sandbox_available, !catalog.is_monopiece(piece.kind));
            assert_eq!(shown.monster_only, catalog.is_monster_only(piece.kind)
                && !shown.starting && !mode.upgrades().has_permanent_path(piece.kind));
            assert_eq!(shown.starting_stats, piece.starting_stats);
            if entry.id == "hero" {
                assert!(
                    shown.move_mana_cost.is_some(),
                    "{} missing a movement cost",
                    piece.key
                );
                if piece.kind == pieces::QUEEN || catalog.is_monopiece(piece.kind) {
                    assert_eq!(shown.move_mana_cost, Some(3), "{}", piece.key);
                }
            } else {
                assert_eq!(shown.move_mana_cost, None);
            }
            assert_eq!(shown.abilities.len(), piece.active_abilities.len());
            let presentation = piece.presentation_view(piece.initial_layer);
            assert_eq!(
                shown.presentation, presentation,
                "{} initial layer",
                piece.key
            );
            let mut passive_ids = HashSet::new();
            for ability in presentation.passive_abilities {
                assert!(
                    passive_ids.insert(ability.id),
                    "{} duplicate passive",
                    piece.key
                );
            }
        }
    }
    let phoenix = pieces::definition(pieces::NOVA_PHOENIX).unwrap();
    let standalone_egg = pieces::definition(pieces::DIVINE_EGG).unwrap();
    assert_eq!(
        phoenix.presentation_view(pieces::NOVA_PHOENIX_EGG_LAYER),
        standalone_egg.presentation_view(standalone_egg.initial_layer)
    );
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
