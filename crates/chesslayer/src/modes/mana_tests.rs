use super::{tests::CARDLESS, *};
use crate::content::Rng;
use crate::game::{Command, SimulatorConfig};
use crate::{
    class_mana_cost, BattleAction, BattleStart, ManaPolicy, ManaRecovery, PlayerMovement, ENEMY,
    PLAYER,
};

const MANA_POLICY: ManaPolicy = ManaPolicy {
    initial: 6,
    turn_start: ManaRecovery::Add(4),
};

pub(super) static MANA: ModeDefinition = ModeDefinition {
    character: ModeInfo {
        id: "mana_test",
        ..CARDLESS.character
    },
    starting_roster: CARDLESS.starting_roster,
    encounters: CARDLESS.encounters,
    legacy_setup_encounter: None,
    simulator_encounter: CARDLESS.simulator_encounter,
    deploy: None,
    pieces: CARDLESS.pieces,
    battle_rules: BattleRules {
        player_movement: PlayerMovement::Mana(class_mana_cost),
        mana: Some(MANA_POLICY),
    },
    configure_battle: None,
    on_battle_finished: None,
    cards: None,
    items: &[],
    ammo_capacity: None,
    rewards: RewardRules::NONE,
    route: RouteRules {
        campaign: CARDLESS.route.campaign,
        last_floor: CARDLESS.route.last_floor,
        endless: None,
        endless_scaling: None,
        finale: None,
        event: None,
    },
    dispatch: None,
};

fn movement(from: usize, to: usize) -> Command {
    Command::Move {
        from,
        to,
        promotion: None,
    }
}

#[test]
fn cardless_mana_moves_share_live_projection_and_snapshot_rules() {
    let mut game = Game::new(MANA.character.id, 7).unwrap();
    game.dispatch(Command::SelectNode { id: 0 }).unwrap();
    assert!(game.card_state().is_none());
    let snapshot = game.snapshot();
    let mana = snapshot.resources.mana.unwrap();
    assert_eq!(
        (mana.amount, mana.policy, mana.pays_for_movement),
        (6, MANA_POLICY, true)
    );
    assert!(snapshot
        .moves
        .iter()
        .any(|m| (m.from, m.to, m.mana_cost) == (60, 61, Some(3))));

    let projected = game
        .battle
        .generated_battle_actions(Position::new(4, 7))
        .unwrap()
        .into_iter()
        .find(|action| {
            matches!(action.action(), BattleAction::Move(_))
                && action.action().destination() == Position::new(5, 7)
        })
        .unwrap()
        .project(None, None, 0)
        .unwrap();
    game.dispatch(movement(60, 61)).unwrap();
    assert_eq!(game.battle.mana(), projected.mana());
    assert_eq!(game.battle.mana(), Some(3));
    assert_eq!(game.battle.turn, PLAYER);

    assert!(game.dispatch(movement(61, 63)).is_err());
    assert_eq!(game.battle.mana(), Some(3));
    game.dispatch(movement(61, 62)).unwrap();
    assert_eq!(game.battle.mana(), Some(0));
    assert!(game.snapshot().moves.is_empty());
    assert!(game.dispatch(movement(62, 63)).is_err());
    assert_eq!(game.battle.mana(), Some(0));
    assert_eq!(game.battle.turn, PLAYER);

    game.dispatch(Command::EndTurn).unwrap();
    assert_eq!(game.battle.turn, ENEMY);
    game.dispatch(Command::EnemyStep).unwrap();
    assert_eq!(game.battle.turn, PLAYER);
    assert_eq!(game.battle.mana(), Some(4));

    let mut simulator = Game::new_simulator(&SimulatorConfig {
        squad: MANA.character.id.into(),
        encounter: 1,
        seed: 7,
        deck: vec![],
        relics: vec![],
        upgrades: vec![],
    })
    .unwrap();
    let opening = simulator.snapshot();
    assert_eq!(opening.resources.mana.unwrap().amount, 6);
    assert!(opening
        .moves
        .iter()
        .any(|m| (m.from, m.to, m.mana_cost) == (60, 61, Some(3))));
    simulator.dispatch(movement(60, 61)).unwrap();
    assert_eq!(simulator.snapshot().resources.mana.unwrap().amount, 3);
}

#[test]
fn mana_recovery_runs_with_an_action_budget_and_mana_moves_honor_forced_turn_end() {
    let build = |player_movement, arbiter| {
        Battle::with_mode(
            BattleStart {
                players: (MANA.starting_roster)(),
                encounter: MANA.encounters[1].encounter(),
            },
            BattleOptions {
                arbiter,
                ..BattleOptions::default()
            },
            &mut Rng::new(7),
            MANA.piece_catalog(),
            BattleRules {
                player_movement,
                mana: Some(MANA_POLICY),
            },
        )
        .unwrap()
    };
    for (policy, arbiter, paid) in [
        (PlayerMovement::ActionBudget, false, 0),
        (PlayerMovement::Mana(class_mana_cost), true, 3),
    ] {
        let mut battle = build(policy, arbiter);
        let action = battle
            .battle_actions(Position::new(4, 7))
            .unwrap()
            .into_iter()
            .find(|action| action.destination() == Position::new(5, 7))
            .unwrap();
        battle.apply_battle_action(&action).unwrap();
        assert_eq!(battle.turn, ENEMY);
        assert_eq!(battle.mana(), Some(MANA_POLICY.initial - paid));
        battle.end_turn().unwrap();
        assert_eq!(battle.mana(), Some(MANA_POLICY.initial - paid + 4));
    }
}

#[test]
fn a_resolved_capture_attempt_pays_mana_even_when_a_ward_blocks_landing() {
    let mut game = Game::new(MANA.character.id, 7).unwrap();
    game.dispatch(Command::SelectNode { id: 0 }).unwrap();
    game.battle.grant_ward(100).unwrap();
    game.dispatch(movement(60, 52)).unwrap();
    assert!(!game.battle.has_ward(100));
    assert_eq!(
        game.battle
            .board
            .piece_at(Position::new(4, 7))
            .unwrap()
            .unwrap()
            .owner,
        PLAYER
    );
    assert_eq!(game.battle.mana(), Some(3));
}
