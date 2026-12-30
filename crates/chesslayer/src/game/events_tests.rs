use super::expedition_tests::{assert_rejected, command_from_json, enter_battle, evolve, hire, kill_roster_piece, rest_recruit, rng_for_roll, movement, piece, use_item};
use super::*;
use super::roster::REST_STARTER_POOL;
use crate::content::encounters::EncounterTier;
use crate::content::pieces::*;
use super::economy::{IMPERFECT_EVOLUTION, PERFECT_EVOLUTION, PHILOSOPHERS};
use serde_json::{json, Value};
fn debugger() -> Game {
    Game::new_expedition_debugger(
        &serde_json::from_value(json!({
            "seed": 42, "floor": 1, "gold": 500,
        }))
        .unwrap(),
    )
    .unwrap()
}

fn enter(game: &mut Game, kind: EventKind) -> Result<(), String> {
    game.debug_apply(ExpeditionDebugOp::EnterNode {
        kind: NodeKind::Event,
        spec: Some(NodeSpec::Event {
            kind,
        }),
    })
}

fn data(game: &Game) -> Value {
    serde_json::to_value(game.snapshot().event.unwrap()).unwrap()
}

fn action(game: &Game, action: Value) -> Command {
    let event = game.snapshot().event.unwrap();
    command_from_json(json!({"type":"event_action", "instance_id":event.instance_id,
        "revision":event.revision, "action":action}))
}

fn leave(game: &mut Game) {
    let event = game.snapshot().event.unwrap();
    let exit = Command::EventChoice {
        instance_id: event.instance_id,
        choice: event.choices[0].id.clone(),
    };
    game.dispatch(exit.clone()).unwrap();
    assert_eq!(game.phase, RunPhase::Map);
    assert_eq!(game.snapshot().event.unwrap().stage, EventStage::Completed);
    assert!(!game.available_nodes().is_empty());
    assert_rejected(game, exit);
}

#[test]
fn registry_filters_by_targets_and_previous_visit() {
    let mut game = debugger();
    let catalog = expedition_debug_catalog();
    let entries = catalog["events"].as_array().unwrap();
    assert_eq!(entries.len(), 8);
    let mut no_dead = game.clone();
    enter(&mut no_dead, EventKind::Prayer).unwrap();
    leave(&mut no_dead);
    for seed in 0..32 {
        let mut next = no_dead.clone();
        next.rng = Rng::new(seed);
        next.debug_enter_node(NodeKind::Event, None).unwrap();
        assert_ne!(
            next.snapshot().event.unwrap().kind,
            EventKind::Prayer
        );
    }
    assert!((0..64).any(|seed| {
        let mut run = game.clone();
        run.rng = Rng::new(seed);
        run.debug_enter_node(NodeKind::Event, None).unwrap();
        run.snapshot().event.unwrap().kind == EventKind::Prayer
    }));
    kill_roster_piece(&mut game, 4);
    assert!(enter(&mut game, EventKind::Ambush).is_err());
    assert!(enter(&mut game, EventKind::Minefield).is_err());
    for seed in 0..32 {
        let mut run = game.clone();
        run.rng = Rng::new(seed);
        enter(&mut run, EventKind::Rescue).unwrap();
        leave(&mut run);
        run.debug_enter_node(NodeKind::Event, None).unwrap();
        assert!(matches!(
            run.snapshot().event.unwrap().kind,
            EventKind::Prayer | EventKind::Blacksmith | EventKind::Shop | EventKind::Enhancement | EventKind::Sacrifice
        ));
    }
}

#[test]
fn rescue_is_atomic_and_once_for_empty_placement_or_replacement() {
    let mut game = debugger();
    let before = game.battle.outcome();
    enter(&mut game, EventKind::Rescue).unwrap();
    let visit = data(&game);
    let offers = visit["offers"].as_array().unwrap();
    assert_eq!(offers.len(), 3);
    let kinds: std::collections::BTreeSet<_> = offers
        .iter()
        .map(|offer| offer["kind"].as_u64().unwrap() as PieceType)
        .collect();
    assert_eq!(kinds.len(), offers.len());
    assert!(kinds.iter().all(|kind| REST_STARTER_POOL.contains(kind)));
    let recruit = |index: usize, cell: usize, replace_id: Option<u32>| {
        action(
            &game,
            json!({
                "type":"recruit", "offer_index":index, "cell":cell, "replace_id":replace_id
            }),
        )
    };
    let mut cancel = game.clone();
    for invalid in [
        recruit(3, 48, None),
        recruit(0, 60, Some(5)),
        recruit(1, 59, None),
        recruit(0, 48, Some(4)),
    ] {
        assert_rejected(&mut cancel, invalid);
    }
    assert_rejected(&mut cancel, rest_recruit(0, 48, None));
    assert_eq!(data(&cancel), visit);
    leave(&mut cancel);
    assert_eq!(cancel.battle.outcome(), before);
    enter(&mut cancel, EventKind::Rescue).unwrap();
    assert_rejected(&mut cancel, recruit(0, 48, None));

    for (cell, replace_id) in [(48, None), (59, Some(4))] {
        let mut confirm = game.clone();
        confirm.dispatch(recruit(0, cell, replace_id)).unwrap();
        assert_eq!(confirm.gold, game.gold);
        assert_eq!(
            confirm.battle.outcome().len(),
            if replace_id.is_some() { 2 } else { 3 }
        );
        assert_eq!(
            confirm
                .battle
                .board
                .piece_at(crate::battle_position(cell).unwrap())
                .unwrap()
                .unwrap()
                .kind as u64,
            offers[0]["kind"]
        );
        assert_rejected(&mut confirm, recruit(1, 49, None));
        leave(&mut confirm);
    }
}

#[test]
fn both_forges_share_costs_tree_and_stale_input_protection() {
    let mut game = debugger();
    game.grant_item(PERFECT_EVOLUTION, 1).unwrap();
    enter(&mut game, EventKind::Enhancement).unwrap();
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 2);
    game.debug_apply(ExpeditionDebugOp::RestartNode).unwrap();
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 2);
    let upgrade = |game: &Game, target: PieceType, count: u32| {
        action(
            game,
            json!({
                "type":"evolve","piece_id":4,"target":target,"stone":"perfect","count":count
            }),
        )
    };
    for invalid in [
        upgrade(&game, PAWN, 1),
        upgrade(&game, TEMPEST_QUEEN, 2),
        evolve(4, TEMPEST_QUEEN, "perfect", 1),
    ] {
        assert_rejected(&mut game, invalid);
    }
    let first = upgrade(&game, AMAZON, 1);
    game.dispatch(first.clone()).unwrap();
    assert_rejected(&mut game, first);
    assert_eq!(data(&game)["remaining"], 0);
    assert_eq!(data(&game)["targets"], json!([]));
    let skipped = upgrade(&game, TYPHOON_QUEEN, 1);
    assert_rejected(&mut game, skipped);
    assert_eq!(
        game.dispatch(upgrade(&game, TEMPEST_QUEEN, 1)).unwrap_err(),
        "이번 방문의 기물 강화 기회를 모두 사용했습니다."
    );
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 1);
    leave(&mut game);
    enter(&mut game, EventKind::Blacksmith).unwrap();
    assert_eq!(data(&game)["remaining"], 1);
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 1);
    let knight = hire(&mut game, KNIGHT, 1);
    let enhance = action(
        &game,
        json!({"type":"evolve","piece_id":knight.id,"target":DRONE,"stone":"perfect","count":1}),
    );
    game.dispatch(enhance).unwrap();
    assert_eq!(data(&game)["remaining"], 0);
    assert_eq!(data(&game)["targets"], json!([]));
    game.grant_item(PERFECT_EVOLUTION, 2).unwrap();
    let second = action(
        &game,
        json!({"type":"evolve","piece_id":4,"target":TEMPEST_QUEEN,"stone":"perfect","count":1}),
    );
    assert_eq!(
        game.dispatch(second).unwrap_err(),
        "이번 방문의 기물 강화 기회를 모두 사용했습니다."
    );
    leave(&mut game);
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 2);
}

#[test]
fn prayer_only_revives_one_valid_piece_with_its_growth() {
    let mut game = debugger();
    game.upgrade_piece(4, AMAZON, "test").unwrap();
    let original = piece(&game, AMAZON);
    let pawn = hire(&mut game, PAWN, 1);
    kill_roster_piece(&mut game, 4);
    kill_roster_piece(&mut game, pawn.id);
    game.gold = 0;
    enter(&mut game, EventKind::Prayer).unwrap();
    assert_eq!(data(&game)["targets"], json!([4, pawn.id]));
    for id in [5, 999] {
        let bad = action(&game, json!({"type":"revive","piece_id":id}));
        assert_rejected(&mut game, bad);
    }
    game.dispatch(action(&game, json!({"type":"revive","piece_id":4})))
        .unwrap();
    assert_eq!(piece(&game, AMAZON), original);
    let extra = action(&game, json!({"type":"revive","piece_id":pawn.id}));
    assert_rejected(&mut game, extra);
    assert_eq!(game.gold, 0);
    leave(&mut game);
}

#[test]
fn prayer_allows_entry_and_leave_without_revivable_targets_or_reward() {
    let mut no_dead = debugger();
    let gold_before = no_dead.gold;
    let outcome_before = no_dead.battle.outcome();
    let stones_before = no_dead.inventory().quantity(PERFECT_EVOLUTION);
    enter(&mut no_dead, EventKind::Prayer).unwrap();
    let visit = data(&no_dead);
    assert_eq!(visit["targets"], json!([]));
    assert_eq!(visit["remaining"], 1);
    assert_eq!(visit["cost"], 0);
    let revive = action(&no_dead, json!({"type":"revive","piece_id":4}));
    assert_rejected(&mut no_dead, revive);
    leave(&mut no_dead);
    assert_eq!(no_dead.gold, gold_before);
    assert_eq!(no_dead.battle.outcome(), outcome_before);
    assert_eq!(
        no_dead.inventory().quantity(PERFECT_EVOLUTION),
        stones_before
    );

    let mut blocked = debugger();
    let pawn = hire(&mut blocked, PAWN, 0);
    kill_roster_piece(&mut blocked, 4);
    let mut roster = blocked.battle.outcome();
    roster.iter_mut().find(|p| p.id == pawn.id).unwrap().position = Some(Position::new(3, 7));
    blocked.battle.replace_roster_at_rest(roster).unwrap();
    let blocked_gold = blocked.gold;
    let blocked_outcome = blocked.battle.outcome();
    enter(&mut blocked, EventKind::Prayer).unwrap();
    assert_eq!(data(&blocked)["targets"], json!([]));
    let revive_blocked = action(&blocked, json!({"type":"revive","piece_id":4}));
    assert_rejected(&mut blocked, revive_blocked);
    leave(&mut blocked);
    assert_eq!(blocked.gold, blocked_gold);
    assert_eq!(blocked.battle.outcome(), blocked_outcome);
}

#[test]
fn sacrifice_validates_entire_selection_and_removes_permanently() {
    let mut game = debugger();
    game.upgrade_piece(4, AMAZON, "test").unwrap();
    let pawn = hire(&mut game, PAWN, 0);
    let dead = hire(&mut game, BISHOP, 1);
    kill_roster_piece(&mut game, dead.id);
    let before = game.battle.outcome();
    enter(&mut game, EventKind::Sacrifice).unwrap();
    assert_eq!(data(&game)["targets"], json!([4, pawn.id]));
    for ids in [vec![4, 5], vec![4, 4], vec![4, dead.id], vec![4, 999]] {
        let bad = action(&game, json!({"type":"sacrifice","piece_ids":ids}));
        assert_rejected(&mut game, bad);
    }
    let mut cancel = game.clone();
    leave(&mut cancel);
    assert_eq!(cancel.battle.outcome(), before);
    let confirm = action(&game, json!({"type":"sacrifice","piece_ids":[4,pawn.id]}));
    let mut overflow = game.clone();
    overflow.grant_item(PERFECT_EVOLUTION, u32::MAX).unwrap();
    assert_rejected(&mut overflow, confirm.clone());
    game.dispatch(confirm.clone()).unwrap();
    assert_rejected(&mut game, confirm);
    let result = data(&game);
    assert_eq!(result["count"], 2);
    assert_eq!(result["stones_gained"], 2);
    assert_eq!(result["sacrificed"][0]["cell"], 59);
    assert_eq!(result["sacrificed"][1]["id"], pawn.id);
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 2);
    leave(&mut game);
    enter(&mut game, EventKind::Prayer).unwrap();
    assert_eq!(data(&game)["targets"], json!([dead.id]));
    let exploit = action(&game, json!({"type":"revive","piece_id":4}));
    assert_rejected(&mut game, exploit);
}

#[test]
fn minefield_removes_once_and_preserves_the_royal_and_other_pieces() {
    let mut game = debugger();
    hire(&mut game, PAWN, 1);
    enter(&mut game, EventKind::Minefield).unwrap();
    let result = data(&game);
    let before = game.battle.outcome();
    let lost: Vec<_> = before.iter().filter(|p| p.position.is_none()).collect();
    assert_eq!(lost.len(), 1);
    assert_ne!(lost[0].id, 5);
    assert_eq!(result["target"]["id"], lost[0].id);
    assert_eq!(result["target"]["cell"], battle_cell(lost[0].origin));
    game.debug_apply(ExpeditionDebugOp::RestartNode).unwrap();
    assert_eq!(data(&game), result);
    assert_eq!(game.battle.outcome(), before);
    leave(&mut game);
    assert!(game.snapshot().event.is_some());
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    assert!(game.snapshot().event.is_none());
}

#[test]
fn ambush_uses_real_actions_and_restores_only_the_confirmed_loss() {
    let mut setup = debugger();
    let pawn = hire(&mut setup, PAWN, 1);
    kill_roster_piece(&mut setup, pawn.id);
    setup.upgrade_piece(4, AMAZON, "test").unwrap();
    setup.upgrade_piece(4, BOUNCING_QUEEN, "test").unwrap();
    for win in [true, false] {
        let mut game = setup.clone();
        let mut original = game.battle.outcome();
        let gold = game.gold;
        enter(&mut game, EventKind::Ambush).unwrap();
        let opening = game.export_state();
        assert_eq!(game.battle_start_checkpoint.as_ref(), Some(&opening));
        game.dispatch(movement(52, 51)).unwrap();
        game.dispatch(Command::UndoBattleAction).unwrap();
        assert_eq!(game.export_state(), opening);
        assert_eq!(game.phase, RunPhase::Combat);
        assert_eq!(game.battle.player_pieces().len(), 1);
        assert_eq!(
            game.battle.player_pieces()[0].upgrades,
            original[0].upgrades
        );
        assert!(!game.battle.is_royal_piece(4));
        assert_eq!(
            game.battle.piece_position(4).unwrap().0,
            Position::new(4, 6)
        );
        assert_eq!(
            game.battle.piece_position(game.battle.royal_id).unwrap().0,
            Position::new(3, 0)
        );
        if win {
            game.dispatch(Command::EndTurn).unwrap();
            let index = game
                .battle
                .legal_actions(Position::new(3, 0))
                .unwrap()
                .iter()
                .position(|action| action.first.move_to == Position::new(4, 0))
                .unwrap();
            game.dispatch(Command::EnemyStepSelected {
                from: Some(3),
                index: Some(index),
            })
            .unwrap();
            game.dispatch(movement(52, 4)).unwrap();
        } else {
            game.dispatch(movement(52, 51)).unwrap();
            game.dispatch(Command::EndTurn).unwrap();
            game.dispatch(Command::EnemyStep).unwrap();
            original[0].position = None;
        }
        assert_eq!(game.phase, RunPhase::Event);
        assert!(!game.snapshot().can_undo);
        assert!(!game.snapshot().can_retry_battle);
        assert!(game.battle_start_checkpoint.is_none());
        assert_eq!(data(&game)["won"], win);
        assert_eq!(game.battle.outcome(), original);
        assert_eq!(game.battle.king_id, 5);
        assert_eq!(game.gold, gold);
        assert!(game.snapshot().reward_offers.is_empty());
        assert_eq!(game.cleared_stages, 0);
        leave(&mut game);
        assert_eq!(game.cleared_stages, 1);
        enter_battle(&mut game, NodeKind::Combat, EncounterTier::Normal);
        assert_eq!(game.battle.piece_position(4).is_some(), win);
    }
}

#[test]
fn event_consumables_and_failed_attempts_require_a_fresh_revision() {
    let mut game = debugger();
    game.grant_item(IMPERFECT_EVOLUTION, 10).unwrap();
    game.grant_item(PHILOSOPHERS, 2).unwrap();
    enter(&mut game, EventKind::Blacksmith).unwrap();
    assert_rejected(&mut game, use_item(PHILOSOPHERS, ItemTarget::None));
    let convert = action(
        &game,
        json!({"type":"use_item", "id":PHILOSOPHERS, "target":{"type":"none"}}),
    );
    game.dispatch(convert.clone()).unwrap();
    assert_rejected(&mut game, convert);
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 1);
    game.rng = rng_for_roll(99);
    let attempt = action(
        &game,
        json!({"type":"evolve","piece_id":4,"target":AMAZON,"stone":"imperfect","count":1}),
    );
    game.dispatch(attempt.clone()).unwrap();
    assert_rejected(&mut game, attempt);
    assert_eq!(data(&game)["remaining"], 0);
    assert_eq!(piece(&game, QUEEN).id, 4);
    assert_eq!(game.inventory().quantity(IMPERFECT_EVOLUTION), 5);
    let retry = action(
        &game,
        json!({"type":"evolve","piece_id":4,"target":AMAZON,"stone":"perfect","count":1}),
    );
    assert_eq!(
        game.dispatch(retry).unwrap_err(),
        "이번 방문의 기물 강화 기회를 모두 사용했습니다."
    );
    // Philosopher stone conversion remains allowed after enhance chance is spent.
    let convert_again = action(
        &game,
        json!({"type":"use_item", "id":PHILOSOPHERS, "target":{"type":"none"}}),
    );
    game.dispatch(convert_again).unwrap();
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 2);
    leave(&mut game);
    enter(&mut game, EventKind::Sacrifice).unwrap();
    assert!(game.item_targets(PHILOSOPHERS).is_empty());
    let wrong = action(
        &game,
        json!({"type":"use_item","id":PHILOSOPHERS,"target":{"type":"none"}}),
    );
    assert_rejected(&mut game, wrong);
}

#[test]
fn duel_preserves_nonparticipant_statuses_and_the_participants_mana_cost() {
    let mut game = debugger();
    kill_roster_piece(&mut game, 4);
    let pawn = hire(&mut game, PAWN, 2);
    game.debug_apply(
        serde_json::from_value(json!({"type":"set_status","id":5,"status":"ward","stacks":1}))
            .unwrap(),
    )
    .unwrap();
    enter(&mut game, EventKind::Ambush).unwrap();
    let actor = game.battle.piece_position(pawn.id).unwrap().1;
    assert_eq!(game.battle.move_mana_cost(actor), Some(1));
    game.debug_finish_battle(PLAYER).unwrap();
    assert_eq!(game.battle.piece_position(pawn.id).unwrap().0, pawn.origin);
    leave(&mut game);
    enter_battle(&mut game, NodeKind::Combat, EncounterTier::Normal);
    assert!(game.battle.has_ward(5));
}
