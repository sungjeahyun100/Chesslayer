use super::{tests::CARDLESS, *};
use crate::content::pieces::{king, pawn, rook, PieceDefinition};
use crate::content::Rng;
use crate::game::{Command, SimulatorConfig};
use crate::{
    class_mana_cost, ActiveAbilityDefinition, ActiveAbilityId, BattleAction, BattleStart,
    EnemyPiece, ManaPolicy, ManaRecovery, PlayerMovement, ShotPath, ShotProfile, ENEMY, PLAYER,
};
use std::sync::LazyLock;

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
    campaign_encounter_visible: None,
    setup_encounter: None,
    archived_simulator_encounters: &[],
    deploy: None,
    tech_tree: &[],
    rest_upgrades: true,
    combat_only_upgrades: &[],
    battle_rules: BattleRules {
        player_movement: PlayerMovement::Mana(class_mana_cost),
        mana: Some(MANA_POLICY),
        ability_mana_cost: Some(|_, _, ability| match ability {
            ActiveAbilityId::Shoot => 2,
            _ => 3,
        }),
    },
    configure_battle: None,
    on_battle_finished: None,
    starting_mode_state: None,
    state_codec: None,
    saves_all_relics: false,
    snapshot_view: None,
    cards: None,
    nodes: crate::game::NodeDefinitions::WITHOUT_EVENTS,
    shop: ShopRules::NONE,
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
    assert!(snapshot.capabilities.can_end_turn);
    assert!(snapshot.capabilities.uses_mana_movement);
    assert!(!snapshot.capabilities.has_cards);
    assert!(!snapshot.capabilities.uses_move_rights);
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
            MANA.upgrades(),
            BattleRules {
                player_movement,
                ..MANA.battle_rules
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

#[test]
fn cardless_mana_abilities_pay_their_cost_and_leave_turn_end_to_the_player() {
    static PIECES: &[PieceDefinition] = &[
        king::DEFINITION,
        pawn::DEFINITION,
        PieceDefinition {
            active_abilities: &[
                ActiveAbilityDefinition::shot(ShotProfile::new(100, 0, 7, ShotPath::Orthogonal)),
                ActiveAbilityDefinition::reposition(false),
            ],
            ..rook::DEFINITION
        },
    ];
    static CATALOG: LazyLock<PieceCatalog> = LazyLock::new(|| PieceCatalog::new(PIECES, &[]));

    let mut game = Game::new(MANA.character.id, 7).unwrap();
    game.dispatch(Command::SelectNode { id: 0 }).unwrap();
    game.battle = Battle::with_mode(
        BattleStart {
            players: Battle::standard_roster()
                .into_iter()
                .filter(|piece| piece.id == 1 || piece.kind == king::KING)
                .collect(),
            encounter: Encounter {
                enemies: vec![
                    EnemyPiece {
                        id: 100,
                        kind: king::KING,
                        position: Position::new(0, 0),
                    },
                    EnemyPiece {
                        id: 101,
                        kind: pawn::PAWN,
                        position: Position::new(0, 3),
                    },
                    EnemyPiece {
                        id: 102,
                        kind: pawn::PAWN,
                        position: Position::new(0, 5),
                    },
                ],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        },
        BattleOptions::default(),
        &mut Rng::new(7),
        &CATALOG,
        MANA.upgrades(),
        MANA.battle_rules,
    )
    .unwrap();
    game.battle.set_ammunition(0);

    let from = Position::new(0, 7);
    let shot_target = Position::new(0, 5);
    let use_ability = |ability, targets| Command::UseAbility {
        copied_kind: None,
        from: crate::battle_cell(from),
        ability,
        targets,
    };
    assert_eq!(game.snapshot().abilities.len(), 2);
    let action_budget = game.battle.actions_left;
    let projected = game
        .battle
        .generated_battle_actions(from)
        .unwrap()
        .into_iter()
        .find(|action| {
            matches!(action.action(), BattleAction::Ability(ability)
            if ability.id == ActiveAbilityId::Shoot && ability.targets == [shot_target])
        })
        .unwrap()
        .project(None, None, 0)
        .unwrap();
    game.dispatch(use_ability(
        ActiveAbilityId::Shoot,
        vec![crate::battle_cell(shot_target)],
    ))
    .unwrap();
    assert_eq!(game.battle.mana(), Some(4));
    assert_eq!(game.battle.search_hash(), projected.search_hash());
    assert!(game.battle.board.piece_at(shot_target).unwrap().is_none());
    assert_eq!(game.battle.turn, PLAYER);
    assert_eq!(game.battle.actions_left, action_budget);

    let reposition = || use_ability(ActiveAbilityId::KingReposition, vec![0, 24]);
    game.dispatch(reposition()).unwrap();
    assert_eq!(game.battle.mana(), Some(1));
    assert_eq!(game.battle.turn, PLAYER);
    assert_eq!(game.battle.actions_left, action_budget);
    assert!(game.snapshot().abilities.is_empty());

    let before = game.battle.search_hash();
    assert!(game
        .dispatch(use_ability(ActiveAbilityId::Shoot, vec![24]))
        .is_err());
    assert!(game.dispatch(reposition()).is_err());
    assert_eq!(game.battle.search_hash(), before);
    game.dispatch(Command::EndTurn).unwrap();
    assert_eq!(game.battle.turn, ENEMY);
}
