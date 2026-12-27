use super::*;
use crate::{
    battle::cell_effects::CellEffectSource,
    content::cell_effects::{FALLOUT, PLAGUE},
    Encounter, EnemyPiece, Position,
};

fn round_trip(battle: &Battle) -> Battle {
    let state = battle.export_state();
    let json = serde_json::to_string(&state).unwrap();
    let restored = Battle::restore_state(BattleSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(restored.export_state(), state);
    restored
}

#[test]
fn time_stop_defers_choices_and_keeps_outer_cells_and_effect_sequences() {
    let mut battle = Battle::new(BattleStart {
        players: vec![PlayerPiece {
            id: 1,
            kind: pieces::KING,
            origin: Position::new(7, 7),
            position: Some(Position::new(7, 7)),
            moved: false,
            upgrades: vec![],
            persistent: [("royal".into(), 1)].into(),
            random_abilities: vec![],
        }],
        encounter: Encounter {
            enemies: vec![EnemyPiece {
                id: 100,
                kind: pieces::KING,
                position: Position::new(7, 0),
                stats_override: None,
            }],
            royal_id: 100,
            additional_royal_ids: vec![],
        },
    })
    .unwrap();
    let (from, enemy) = battle.piece_position(100).unwrap();
    battle.open_subspace(enemy).unwrap();
    battle
        .relocate_pieces_with_cell_effects(&[(from, Position::new(8, 0))])
        .unwrap();
    let at = Position::new(0, 0);
    battle
        .apply_cell_effect(at, PLAGUE, CellEffectSource::from(enemy))
        .unwrap();
    battle
        .apply_cell_effect(at, FALLOUT, CellEffectSource::from(enemy))
        .unwrap();
    battle
        .apply_cell_effect(at, PLAGUE, CellEffectSource::from(enemy))
        .unwrap();
    battle.stop_time(enemy).unwrap();
    use super::super::mechanics::{ChoiceEffect, ChoicePrompt, StatusChange};
    battle.enqueue(
        ChoicePrompt::Hunger,
        vec![100],
        ChoiceEffect::Status(StatusChange::Grant(crate::StatusId::Hunger, 1)),
        false,
    );

    let state = battle.export_state();
    assert!(state.state.mechanics.choices.is_empty());
    assert_eq!(state.state.mechanics.time_stop_choices.len(), 1);
    let sequence: Vec<_> = state.state.mechanics.cell_effects[&0]
        .iter()
        .map(|effect| effect.sequence)
        .collect();
    assert_eq!(sequence, [2, 1]);
    assert!(state.state.board.cells[64..].iter().any(Option::is_some));

    let mut restored = round_trip(&battle);
    for _ in 0..6 {
        battle.end_turn().unwrap();
        restored.end_turn().unwrap();
        assert_eq!(battle.export_state(), restored.export_state());
    }
    assert!(battle.time_stop().is_none());
    assert!(battle.pending_choice().is_some());
    assert!(battle.pending_choice().unwrap().can_finish);
    let mut restored = round_trip(&battle);
    battle.resolve_choice(100).unwrap();
    restored.resolve_choice(100).unwrap();
    assert_eq!(battle.export_state(), restored.export_state());
    assert!(battle.pending_choice().is_none());
}

#[test]
fn rng_save_uses_the_current_nonzero_bits() {
    let mut rng = Rng::new(0);
    assert_eq!(
        serde_json::to_value(rng.export_state()).unwrap(),
        serde_json::json!({ "type": "xorshift64_v1", "data": "9e3779b97f4a7c15" })
    );
    assert_eq!(rng.index(10), 9);
    let saved = rng.export_state();
    let mut restored = Rng::restore_state(saved);
    assert_eq!(rng.index(10), 4);
    assert_eq!(restored.index(10), 4);
    assert_eq!(restored.export_state(), rng.export_state());
    for value in [
        serde_json::json!({ "type": "xorshift64_v1", "data": "0000000000000000" }),
        serde_json::json!({ "type": "xorshift64_v1", "data": "9E3779B97F4A7C15" }),
        serde_json::json!({ "type": "xorshift64_v2", "data": "9e3779b97f4a7c15" }),
    ] {
        assert!(serde_json::from_value::<RngSave>(value).is_err());
    }
}
