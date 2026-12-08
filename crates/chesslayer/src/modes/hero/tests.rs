use super::growth::{
    EXTRACTION, IMPERFECT_EVOLUTION, IMPERFECT_EXTRACTION, PERFECT_EVOLUTION, PHILOSOPHERS,
};
use super::ID;
use crate::battle::CaptureOrigin;
use crate::content::pieces::*;
use crate::content::{encounters::EncounterTier, Rng};
use crate::game::{Command, Game, ItemTarget, Reward, RunPhase};
use crate::map::NodeKind;
use crate::{battle_cell, CaptureCause, PieceId, PieceType, PlayerPiece, Position, PLAYER};
use serde_json::{json, Value};

fn hero(seed: u32) -> Game {
    Game::new(ID, seed).unwrap()
}

fn piece(game: &Game, kind: PieceType) -> PlayerPiece {
    game.battle
        .outcome()
        .into_iter()
        .find(|piece| piece.kind == kind)
        .unwrap()
}

fn mode(command: Value) -> Command {
    Command::Mode {
        game_mode: ID.into(),
        command,
    }
}

fn evolve(piece_id: PieceId, target: PieceType, stone: &str, count: u32) -> Command {
    mode(
        json!({ "type": "evolve", "piece_id": piece_id, "target": target, "stone": stone, "count": count }),
    )
}

fn use_item(id: &str, target: ItemTarget) -> Command {
    Command::UseItem {
        id: id.into(),
        target,
    }
}

fn rng_for_roll(roll: usize) -> Rng {
    (0..10_000)
        .map(Rng::new)
        .find(|rng| rng.clone().index(100) == roll)
        .unwrap()
}

fn enter_battle(game: &mut Game, kind: NodeKind, tier: EncounterTier) {
    let encounter = super::DEFINITION
        .campaign_encounters()
        .find(|encounter| encounter.floor == 1 && encounter.tier == tier)
        .unwrap();
    game.debug_enter_node(kind, Some(encounter.index)).unwrap();
}

fn assert_rejected(game: &mut Game, command: Command) {
    let before = serde_json::to_value(game.snapshot()).unwrap();
    let roll = game.rng.clone().index(usize::MAX);
    assert!(game.dispatch_for_history(command).is_err());
    assert_eq!(serde_json::to_value(game.snapshot()).unwrap(), before);
    assert_eq!(game.rng.clone().index(usize::MAX), roll);
}

#[test]
fn victory_gold_guaranteed_items_and_bonus_thresholds() {
    for (kind, tier, gold, guaranteed, bonus, chance) in [
        (
            NodeKind::Combat,
            EncounterTier::Normal,
            14,
            IMPERFECT_EVOLUTION,
            IMPERFECT_EXTRACTION,
            30,
        ),
        (
            NodeKind::Elite,
            EncounterTier::Elite,
            50,
            PHILOSOPHERS,
            IMPERFECT_EXTRACTION,
            50,
        ),
        (
            NodeKind::Boss,
            EncounterTier::Boss,
            100,
            PERFECT_EVOLUTION,
            EXTRACTION,
            30,
        ),
    ] {
        for (roll, bonus_drops) in [(chance - 1, true), (chance, false)] {
            let mut game = hero(41);
            enter_battle(&mut game, kind, tier);
            game.rng = rng_for_roll(roll);
            game.debug_finish_battle(PLAYER).unwrap();
            assert_eq!(game.phase, RunPhase::Reward);
            assert_eq!(game.gold, gold);
            let expected = if bonus_drops {
                vec![guaranteed, bonus]
            } else {
                vec![guaranteed]
            };
            let offers = game.reward_offers().to_vec();
            assert_eq!(offers.len(), expected.len());
            for (offer, item) in offers.iter().zip(expected) {
                let Reward::Custom(reward) = &offer.reward else {
                    panic!("expected custom reward")
                };
                assert_eq!(reward.data["item_id"], item);
                assert_eq!(game.inventory().quantity(item), 0);
                game.dispatch(Command::ClaimRewardOffer { id: offer.id })
                    .unwrap();
                assert_eq!(game.inventory().quantity(item), 1);
                assert_rejected(&mut game, Command::ClaimRewardOffer { id: offer.id });
            }
        }
    }
}

#[test]
fn evolution_chances_consume_stones_and_perfect_evolution_needs_no_roll() {
    for (count, chance) in [(1, 50), (2, 80), (3, 95)] {
        for (roll, succeeds) in [(chance - 1, true), (chance, false)] {
            let mut game = hero(5);
            let pawn = piece(&game, PAWN);
            game.grant_item(IMPERFECT_EVOLUTION, count + 1).unwrap();
            game.rng = rng_for_roll(roll);
            game.dispatch_for_history(evolve(pawn.id, TEMPEST_PAWN, "imperfect", count))
                .unwrap();
            assert_eq!(game.inventory().quantity(IMPERFECT_EVOLUTION), 1);
            if succeeds {
                let upgraded = piece(&game, TEMPEST_PAWN);
                assert_eq!(upgraded.id, pawn.id);
                assert_eq!(upgraded.upgrades, ["tempest"]);
            } else {
                assert_eq!(piece(&game, PAWN), pawn);
                assert!(game.log.last().unwrap().contains("실패"));
            }
        }
    }

    let mut game = hero(5);
    let pawn = piece(&game, PAWN);
    game.grant_item(PERFECT_EVOLUTION, 1).unwrap();
    game.rng = rng_for_roll(99);
    game.dispatch(evolve(pawn.id, TEMPEST_PAWN, "perfect", 1))
        .unwrap();
    assert_eq!(piece(&game, TEMPEST_PAWN).id, pawn.id);
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 0);
    assert_eq!(game.rng.index(100), 99);
}

#[test]
fn invalid_evolutions_preserve_the_roster_items_and_rng() {
    let mut game = hero(5);
    let pawn = piece(&game, PAWN);
    game.grant_item(IMPERFECT_EVOLUTION, 2).unwrap();
    game.grant_item(PERFECT_EVOLUTION, 2).unwrap();
    for command in [
        evolve(pawn.id, TEMPEST_PAWN, "imperfect", 3),
        evolve(pawn.id, TEMPEST_PAWN, "imperfect", 0),
        evolve(pawn.id, TEMPEST_PAWN, "imperfect", 4),
        evolve(pawn.id, TEMPEST_PAWN, "perfect", 2),
        evolve(pawn.id, TYPHOON_PAWN, "imperfect", 1),
        evolve(0, TEMPEST_PAWN, "imperfect", 1),
    ] {
        assert_rejected(&mut game, command);
    }

    let rook = piece(&game, ROOK);
    game.dispatch(evolve(rook.id, TEMPEST_ROOK, "perfect", 1))
        .unwrap();
    let other_origin = piece(&game, ROOK).origin;
    assert_rejected(
        &mut game,
        evolve(rook.id, BOUNCING_TEMPEST_ROOK, "perfect", 1),
    );
    let other_id = piece(&game, ROOK).id;
    game.recruit_piece(BOUNCING_ROOK, other_origin, Some(other_id))
        .unwrap();
    game.dispatch(evolve(rook.id, BOUNCING_TEMPEST_ROOK, "perfect", 1))
        .unwrap();

    let id = game
        .recruit_piece(AMAZON, pawn.origin, Some(pawn.id))
        .unwrap();
    assert!(super::DEFINITION
        .upgrades()
        .permanent_from(AMAZON)
        .next()
        .is_none());
    assert_rejected(&mut game, evolve(id, TEMPEST_PAWN, "imperfect", 1));
}

#[test]
fn conversion_checks_both_inputs_and_rolls_back_on_grant_error() {
    let mut game = hero(53);
    let convert = || use_item(PHILOSOPHERS, ItemTarget::None);
    game.grant_item(IMPERFECT_EVOLUTION, 3).unwrap();
    assert_rejected(&mut game, convert());
    game.grant_item(PHILOSOPHERS, 2).unwrap();
    assert_rejected(&mut game, convert());
    game.grant_item(IMPERFECT_EVOLUTION, 1).unwrap();
    game.dispatch(convert()).unwrap();
    assert_eq!(game.inventory().quantity(PHILOSOPHERS), 1);
    assert_eq!(game.inventory().quantity(IMPERFECT_EVOLUTION), 0);
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 1);

    game.grant_item(IMPERFECT_EVOLUTION, 4).unwrap();
    game.grant_item(PERFECT_EVOLUTION, u32::MAX - 1).unwrap();
    assert_rejected(&mut game, convert());
}

#[test]
fn extraction_refunds_recorded_nodes_and_restores_the_recorded_root() {
    for (extractor, refund, expected) in [
        (IMPERFECT_EXTRACTION, IMPERFECT_EVOLUTION, 6),
        (EXTRACTION, PERFECT_EVOLUTION, 2),
    ] {
        let mut game = hero(5);
        let bishop = piece(&game, BISHOP);
        let target = ItemTarget::Piece { id: bishop.id };
        game.grant_item(extractor, 1).unwrap();
        game.grant_item(PERFECT_EVOLUTION, 2).unwrap();
        assert_rejected(&mut game, use_item(extractor, target));
        game.dispatch(evolve(bishop.id, RIFLEMAN, "perfect", 1))
            .unwrap();
        game.dispatch(evolve(bishop.id, SNIPER, "perfect", 1))
            .unwrap();
        assert_eq!(game.item_targets(extractor), [target]);
        let preview = super::growth_view(&game).unwrap();
        assert_eq!(
            preview["extractions"][0]["acquired"],
            json!([RIFLEMAN, SNIPER])
        );
        assert_eq!(preview["extractions"][0]["imperfect"], 6);
        assert_eq!(preview["extractions"][0]["perfect"], 2);
        game.dispatch(use_item(extractor, target)).unwrap();
        assert_eq!(piece(&game, BISHOP), bishop);
        assert_eq!(game.inventory().quantity(extractor), 0);
        assert_eq!(game.inventory().quantity(refund), expected);
    }

    let mut game = hero(5);
    let bishop = piece(&game, BISHOP);
    let id = game
        .recruit_piece(RIFLEMAN, bishop.origin, Some(bishop.id))
        .unwrap();
    let target = ItemTarget::Piece { id };
    game.grant_item(EXTRACTION, 1).unwrap();
    game.grant_item(PERFECT_EVOLUTION, 1).unwrap();
    assert_rejected(&mut game, use_item(EXTRACTION, target));
    game.dispatch(evolve(id, SNIPER, "perfect", 1)).unwrap();
    game.dispatch(use_item(EXTRACTION, target)).unwrap();
    let restored = piece(&game, RIFLEMAN);
    assert_eq!(restored.id, id);
    assert!(restored.upgrades.is_empty());
}

#[test]
fn growth_is_available_only_on_the_map() {
    let mut game = hero(5);
    let pawn = piece(&game, PAWN);
    let bishop = piece(&game, BISHOP);
    game.grant_item(PERFECT_EVOLUTION, 2).unwrap();
    game.grant_item(IMPERFECT_EVOLUTION, 4).unwrap();
    game.grant_item(PHILOSOPHERS, 1).unwrap();
    game.grant_item(EXTRACTION, 1).unwrap();
    game.grant_item(IMPERFECT_EXTRACTION, 1).unwrap();
    game.dispatch(evolve(bishop.id, RIFLEMAN, "perfect", 1))
        .unwrap();
    let target = ItemTarget::Piece { id: bishop.id };
    let commands = [
        evolve(pawn.id, TEMPEST_PAWN, "perfect", 1),
        use_item(PHILOSOPHERS, ItemTarget::None),
        use_item(EXTRACTION, target),
        use_item(IMPERFECT_EXTRACTION, target),
    ];
    for phase in [
        RunPhase::Combat,
        RunPhase::Rest,
        RunPhase::Reward,
        RunPhase::Shop,
        RunPhase::Event,
        RunPhase::Treasure,
        RunPhase::Victory,
        RunPhase::Defeat,
    ] {
        game.phase = phase;
        for command in &commands {
            assert_rejected(&mut game, command.clone());
        }
    }
    game.phase = RunPhase::Rest;
    assert_rejected(
        &mut game,
        Command::RestUpgrade {
            id: pawn.id,
            target: TEMPEST_PAWN,
        },
    );
    game.phase = RunPhase::Map;
    for command in commands.iter().take(3) {
        game.dispatch(command.clone()).unwrap();
    }
    assert_rejected(&mut game, use_item(IMPERFECT_EXTRACTION, target));
}

#[test]
fn capture_claims_and_growth_commands_replay_deterministically() {
    fn fixture() -> (Game, PieceType) {
        let mut game = hero(19);
        enter_battle(&mut game, NodeKind::Combat, EncounterTier::Normal);
        let royal = game.battle.royal_id;
        let captured = game.battle.piece_position(royal).unwrap().1.kind;
        game.battle.with_capture_origin(
            CaptureOrigin::from_owner(CaptureCause::Movement, PLAYER),
            |battle| {
                battle.force_remove(&[royal]).unwrap();
            },
        );
        game.debug_finish_battle(PLAYER).unwrap();
        game.grant_item(IMPERFECT_EVOLUTION, 4).unwrap();
        game.grant_item(PHILOSOPHERS, 1).unwrap();
        game.grant_item(EXTRACTION, 1).unwrap();
        game.rng = rng_for_roll(99);
        (game, captured)
    }

    let (mut game, captured) = fixture();
    let pawn = piece(&game, PAWN);
    let bishop = piece(&game, BISHOP);
    let last = game.reward_offers().last().unwrap();
    let recruit_id = last.id;
    let recruit = mode(json!({
        "type": "recruit", "offer_id": recruit_id,
        "cell": battle_cell(bishop.origin), "replace_id": bishop.id,
    }));
    assert_rejected(&mut game, Command::ClaimRewardOffer { id: recruit_id });
    let king_id = game.battle.king_id;
    assert_rejected(
        &mut game,
        mode(json!({
            "type": "recruit", "offer_id": recruit_id,
            "cell": battle_cell(Position::new(4, 7)), "replace_id": king_id,
        })),
    );

    let commands = [
        Command::ClaimRewardOffer {
            id: game.reward_offers()[0].id,
        },
        recruit,
        Command::ContinueReward,
        evolve(pawn.id, TEMPEST_PAWN, "imperfect", 1),
        use_item(PHILOSOPHERS, ItemTarget::None),
        evolve(pawn.id, TEMPEST_PAWN, "perfect", 1),
        use_item(EXTRACTION, ItemTarget::Piece { id: pawn.id }),
    ];
    let history: Vec<_> = commands
        .into_iter()
        .map(|command| game.dispatch_for_history(command).unwrap())
        .collect();
    let hired = game
        .battle
        .outcome()
        .into_iter()
        .find(|piece| piece.origin == bishop.origin)
        .unwrap();
    assert_ne!(hired.id, bishop.id);
    assert_eq!(hired.kind, captured);
    assert!(hired.upgrades.is_empty());
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 1);
    assert_eq!(game.inventory().quantity(IMPERFECT_EVOLUTION), 0);
    assert!(game.log.iter().any(|line| line.contains("강화 실패")));

    let encoded = serde_json::to_string(&history).unwrap();
    let (mut replay, _) = fixture();
    for command in serde_json::from_str::<Vec<Command>>(&encoded).unwrap() {
        replay.replay_command(command).unwrap();
    }
    assert_eq!(
        serde_json::to_value(replay.snapshot()).unwrap(),
        serde_json::to_value(game.snapshot()).unwrap()
    );
    assert_eq!(replay.rng.index(usize::MAX), game.rng.index(usize::MAX));
}
