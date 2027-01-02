use chesslayer::content::pieces;
use chesslayer::game::{Game, RunPhase, PLAYTEST_PRESETS};
use chesslayer::save::GameSave;
use std::collections::HashSet;

#[test]
fn every_registered_piece_has_playtest_preset() {
    assert_eq!(PLAYTEST_PRESETS.len(), 34);
    let mut ids = HashSet::new();
    for preset in PLAYTEST_PRESETS {
        assert!(ids.insert(preset.id));
        assert!((2..=4).contains(&preset.checklist.len()));
    }
    let missing: Vec<_> = pieces::registry()
        .battle_definitions()
        .filter(|p| {
            !PLAYTEST_PRESETS
                .iter()
                .any(|e| e.covered_pieces.contains(&p.kind))
        })
        .map(|p| p.key)
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
    assert_eq!(pieces::registry().battle_definitions().count(), 113);
}

#[test]
fn all_playtest_presets_boot_into_valid_combat_and_round_trip() {
    for entry in PLAYTEST_PRESETS {
        let mut original = Vec::new();
        for enemy in [false, true]
            .into_iter()
            .take(if entry.supports_mirror { 2 } else { 1 })
        {
            let label = format!("{} enemy={enemy}", entry.id);
            let game = Game::start_playtest_preset(entry.id, enemy)
                .unwrap_or_else(|e| panic!("{label}: {e}"));
            assert_eq!(game.phase, RunPhase::Combat, "{label}");
            let cells = game.battle.board.cells();
            if enemy {
                let rotated: Vec<_> = cells
                    .iter()
                    .rev()
                    .map(|p| {
                        p.map(|p| {
                            (
                                p.kind,
                                match p.owner {
                                    0 => 1,
                                    1 => 0,
                                    owner => owner,
                                },
                            )
                        })
                    })
                    .collect();
                assert_eq!(original, rotated, "{label}");
            } else {
                original = cells.iter().map(|p| p.map(|p| (p.kind, p.owner))).collect();
            }
            for &kind in entry.covered_pieces {
                let owner = if matches!(kind, pieces::CORPSE | pieces::BARRIER) {
                    2
                } else {
                    u16::from(enemy)
                };
                assert!(
                    game.battle
                        .board
                        .cells()
                        .iter()
                        .flatten()
                        .any(|p| p.kind == kind && p.owner == owner),
                    "{label} {kind}"
                );
            }
            let state = game.export_state();
            let saved = GameSave::from_json(&serde_json::to_string(&state).unwrap()).unwrap();
            let restored = Game::restore_state(saved).unwrap_or_else(|e| panic!("{label}: {e:?}"));
            assert!(state == restored.export_state(), "{label}");
        }
    }
}

#[test]
fn slaughter_cart_can_throw_at_all_five_opening_targets() {
    let game = Game::start_playtest_preset("pt-slaughter-plague", false).unwrap();
    let snapshot = game.snapshot();
    let throw = snapshot
        .abilities
        .iter()
        .find(|a| a.id == chesslayer::ActiveAbilityId::CorpseThrow)
        .unwrap();
    assert_eq!(game.battle.status(throw.piece_id).corpse_bags, 2);
    for (cell, expected) in [
        (43, None),
        (25, Some(pieces::PAWN)),
        (29, Some(pieces::CORPSE)),
        (51, Some(pieces::ROOK)),
        (30, Some(pieces::PAWN)),
    ] {
        assert!(throw.targets.iter().any(|t| t.cell == 63 - cell));
        let piece = game.battle.board.cells()[63 - cell];
        assert_eq!(piece.map(|p| p.kind), expected);
        if let Some(p) = piece {
            assert_eq!(game.battle.has_ward(p.id), cell == 30);
        }
    }
}

#[test]
fn a_single_rook_hit_changes_the_mirrored_phoenix_into_an_egg() {
    let mut game = Game::start_playtest_preset("pt-nova-phoenix", true).unwrap();
    game.dispatch(chesslayer::game::Command::Move {
        from: 43,
        to: 27,
        promotion: None,
    })
    .unwrap();
    let egg = game.battle.board.cells()[27].unwrap();
    assert!(game.battle.hatch_turns_remaining(egg).is_some());
}
