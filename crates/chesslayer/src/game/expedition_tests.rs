use super::economy::{
    EXTRACTION, IMPERFECT_EVOLUTION, IMPERFECT_EXTRACTION, PERFECT_EVOLUTION, PHILOSOPHERS,
};
use super::nodes::rest::REST_RECRUIT_SKIP_GOLD;
use super::roster::{starter_pool, REST_RECRUIT_OFFERS, REST_STARTER_POOL};
use crate::battle::CaptureOrigin;
use crate::content::pieces::*;
use crate::content::{
    encounters::{campaign_definitions, EncounterTier, StartRule},
    Rng,
};
use crate::game::economy::{get_incinerate_refund, get_piece_price, get_revive_cost, PiecePricing};
use crate::game::{
    Command, Game, ItemTarget, Reward, RunPhase, ShopProduct, SimulatorConfig,
};
use crate::map::NodeKind;
use crate::{
    battle_cell, Battle, BattleOptions, BattleStart, CaptureCause, Encounter, EnemyPiece,
    GameResult, ManaRecovery, PieceId, PieceType, PlayerPiece, Position, ENEMY, PLAYER,
};
use serde_json::{json, Value};

fn expedition(seed: u32) -> Game {
    Game::new(seed).unwrap()
}

pub(super) fn piece(game: &Game, kind: PieceType) -> PlayerPiece {
    game.battle
        .outcome()
        .into_iter()
        .find(|piece| piece.kind == kind)
        .unwrap()
}

pub(super) fn hire(game: &mut Game, kind: PieceType, file: i32) -> PlayerPiece {
    let id = game
        .recruit_piece(kind, Position::new(file, 6), None)
        .unwrap();
    game.battle
        .outcome()
        .into_iter()
        .find(|p| p.id == id)
        .unwrap()
}

pub(super) fn movement(from: usize, to: usize) -> Command {
    Command::Move {
        from,
        to,
        promotion: None,
    }
}

pub(super) fn command_from_json(command: Value) -> Command {
    serde_json::from_value(command).unwrap()
}

pub(super) fn evolve(piece_id: PieceId, target: PieceType, stone: &str, count: u32) -> Command {
    command_from_json(
        json!({ "type": "evolve", "piece_id": piece_id, "target": target, "stone": stone, "count": count }),
    )
}

pub(super) fn use_item(id: &str, target: ItemTarget) -> Command {
    Command::UseItem {
        id: id.into(),
        target,
    }
}

pub(super) fn rng_for_roll(roll: usize) -> Rng {
    (0..10_000)
        .map(Rng::new)
        .find(|rng| rng.clone().index(100) == roll)
        .unwrap()
}

pub(super) fn enter_battle(game: &mut Game, kind: NodeKind, tier: EncounterTier) {
    let encounter = crate::content::dungeons::opening()
        .encounters()
        .find(|encounter| encounter.tier == tier)
        .unwrap();
    game.debug_enter_node(kind, Some(encounter.index)).unwrap();
}

pub(super) fn assert_rejected(game: &mut Game, command: Command) {
    let before = serde_json::to_value(game.snapshot()).unwrap();
    let roll = game.rng.clone().index(usize::MAX);
    assert!(game.dispatch(command).is_err());
    assert_eq!(serde_json::to_value(game.snapshot()).unwrap(), before);
    assert_eq!(game.rng.clone().index(usize::MAX), roll);
}

#[test]
fn expedition_starts_with_only_a_queen_and_royal_king() {
    let mut game = expedition(41);
    let expected = vec![(QUEEN, 59, false, Some(3)), (KING, 60, true, Some(3))];
    let allies = |pieces: Vec<crate::game::PieceView>| {
        pieces
            .into_iter()
            .filter(|p| p.owner == PLAYER)
            .map(|p| (p.kind, p.cell, p.royal, p.move_mana_cost))
            .collect::<Vec<_>>()
    };
    let map = game.snapshot();
    assert_eq!(allies(map.pieces), expected);
    assert_eq!(allies(map.next_battle_pieces), expected);

    enter_battle(&mut game, NodeKind::Combat, EncounterTier::Normal);
    let combat = game.snapshot();
    assert_eq!(allies(combat.pieces), expected);
    let mana = combat.resources.mana.unwrap();
    assert_eq!(mana.amount, 4);
    assert_eq!(mana.policy.initial, 4);
    assert_eq!(mana.policy.turn_start, ManaRecovery::Reset(4));
    assert!(combat.can_end_turn);
}

#[test]
fn random_ability_stats_are_carried_once_and_reinforcement_gets_fresh_bonuses() {
    use crate::content::relics::Relic;
    use crate::save::GameSave;
    use crate::RandomAbilityId::*;

    let mut game = expedition(41);
    game.relics = vec![
        Relic::StrawberryIceCream,
        Relic::BlueberryIceCream,
        Relic::Reinforcement,
    ];
    let mut roster = game.battle.outcome();
    let queen = roster.iter_mut().find(|piece| piece.kind == QUEEN).unwrap();
    queen.random_abilities = vec![AttackPlus2, HealthPlus2];
    let queen_id = queen.id;
    let mut knight = Battle::standard_roster()
        .into_iter()
        .find(|piece| piece.origin == Position::new(1, 7))
        .unwrap();
    knight.random_abilities = vec![AttackPlus1, HealthPlus1];
    let knight_id = knight.id;
    roster.push(knight);
    game.battle.replace_roster_at_rest(roster).unwrap();

    enter_battle(&mut game, NodeKind::Combat, EncounterTier::Normal);
    let queen = game.battle.stats(queen_id);
    assert_eq!((queen.attack, queen.health, queen.max_health), (3, 3, 3));
    game.battle.set_health(queen_id, 1, 3);
    game.battle.set_attack(queen_id, 4);
    game.battle.force_remove(&[knight_id]).unwrap();
    game.debug_finish_battle(PLAYER).unwrap();
    game.dispatch(Command::Reinforce { id: knight_id }).unwrap();
    let preview = game.snapshot().next_battle_pieces;
    let knight = preview.iter().find(|piece| piece.id == knight_id).unwrap();
    assert_eq!((knight.stats.attack, knight.stats.health, knight.stats.max_health), (2, 2, 2));

    let saved = game.export_state();
    let json = serde_json::to_string(&saved).unwrap();
    let mut restored = Game::restore_state(GameSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(restored.export_state(), saved);
    for game in [&mut game, &mut restored] {
        game.dispatch(Command::ContinueReward).unwrap();
        enter_battle(game, NodeKind::Combat, EncounterTier::Normal);
        let queen = game.battle.stats(queen_id);
        assert_eq!((queen.attack, queen.health, queen.max_health), (4, 1, 3));
        let knight = game.battle.stats(knight_id);
        assert_eq!((knight.attack, knight.health, knight.max_health), (2, 2, 2));
    }
    assert_eq!(restored.export_state(), game.export_state());
}

#[test]
fn piece_costs_gate_moves_without_spending_turns_and_mana_resets() {
    let mut game = expedition(41);
    hire(&mut game, PAWN, 0);
    hire(&mut game, KNIGHT, 1);
    enter_battle(&mut game, NodeKind::Combat, EncounterTier::Normal);
    let snapshot = game.snapshot();
    for (from, cost) in [(48, 1), (49, 2), (59, 3), (60, 3)] {
        let mut moves = snapshot.moves.iter().filter(|m| m.from == from).peekable();
        assert!(moves.peek().is_some(), "no move from {from}");
        assert!(moves.all(|m| m.mana_cost == Some(cost)));
    }
    game.dispatch(movement(48, 40)).unwrap();
    assert_eq!(game.battle.mana(), Some(3));
    game.dispatch(movement(49, 34)).unwrap();
    assert_eq!(game.battle.mana(), Some(1));
    assert_rejected(&mut game, movement(59, 51));
    game.dispatch(movement(40, 32)).unwrap();
    assert_eq!(game.battle.mana(), Some(0));
    assert_eq!(game.battle.turn, PLAYER);
    assert!(game.snapshot().can_end_turn);
    assert!(game.snapshot().moves.is_empty());
    let queen = game
        .snapshot()
        .pieces
        .into_iter()
        .find(|p| p.kind == QUEEN && p.owner == PLAYER)
        .unwrap();
    assert_eq!(queen.move_mana_cost, Some(3));
    assert_rejected(&mut game, movement(32, 24));

    for _ in 0..2 {
        game.dispatch(Command::EndTurn).unwrap();
        assert_eq!(game.battle.turn, ENEMY);
        game.dispatch(Command::EnemyStep).unwrap();
        assert_eq!(game.battle.turn, PLAYER);
        assert_eq!(game.battle.mana(), Some(4));
    }
}

#[test]
fn evolved_queen_uses_its_own_movement_cost() {
    let mut game = expedition(41);
    let queen = piece(&game, QUEEN);
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    game.grant_item(PERFECT_EVOLUTION, 2).unwrap();
    game.dispatch(evolve(queen.id, AMAZON, "perfect", 1)).unwrap();
    game.dispatch(Command::RestSkip).unwrap();
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    game.dispatch(evolve(queen.id, TEMPEST_QUEEN, "perfect", 1))
        .unwrap();
    let rest = game.snapshot();
    for pieces in [rest.pieces, rest.next_battle_pieces] {
        let upgraded = pieces
            .into_iter()
            .find(|piece| piece.id == queen.id)
            .unwrap();
        assert_eq!(
            (upgraded.kind, upgraded.move_mana_cost),
            (TEMPEST_QUEEN, Some(3))
        );
    }
    game.dispatch(Command::RestSkip).unwrap();
    enter_battle(&mut game, NodeKind::Combat, EncounterTier::Normal);
    let opening = game.snapshot();
    let published_cost = opening
        .moves
        .iter()
        .find(|movement| (movement.from, movement.to) == (59, 51))
        .unwrap()
        .mana_cost;
    assert_eq!(published_cost, Some(3));
    let before = game.battle.mana().unwrap();
    game.dispatch(movement(59, 51)).unwrap();
    assert_eq!(Some(before - game.battle.mana().unwrap()), published_cost);
}

#[test]
fn arbiter_ends_the_player_turn_after_a_successful_move() {
    let encounter = campaign_definitions()
        .find(|encounter| {
            encounter.floor == 2
                && encounter.tier == EncounterTier::Normal
                && encounter.has_start_rule(StartRule::Arbiter)
        })
        .unwrap();
    let mut game = Game::new_simulator(&SimulatorConfig {
        encounter: encounter.index,
        seed: 41,
        relics: vec![],
        upgrades: vec![],
    })
    .unwrap();
    game.dispatch(movement(60, 61)).unwrap();
    assert_eq!(game.battle.turn, ENEMY);
    assert_eq!(game.battle.mana(), Some(1));
}

#[test]
fn confirmed_capture_creates_one_hire_at_the_selected_home_without_changing_the_royal() {
    // Both ordinary royal kinds and the artillery objective are recruitable.
    for kind in [KING, WAREHOUSE] {
        let mut game = expedition(19);
        enter_battle(&mut game, NodeKind::Combat, EncounterTier::Normal);
        game.battle = Battle::with_rules(
            BattleStart {
                players: super::starting_roster(),
                encounter: Encounter {
                    enemies: vec![EnemyPiece {
                        id: 100,
                        kind,
                        position: Position::new(3, 6),
                        stats_override: None,
                    }],
                    royal_id: 100,
                    additional_royal_ids: vec![],
                },
            },
            BattleOptions::default(),
            &mut Rng::new(19),
            registry(),
            crate::content::upgrades::upgrade_tree(),
            crate::battle::movement_costs::expedition_rules(),
        )
        .unwrap();
        let king = game.battle.king_id;
        // The warehouse has HP. Exercise the same resolved capture path with one HP left.
        game.battle.set_health(100, 1, 1);
        game.dispatch(movement(59, 51)).unwrap();
        assert_eq!(game.phase, RunPhase::Reward);
        assert_eq!(game.capture_records().len(), 1);
        assert_eq!(piece(&game, QUEEN).position, Some(Position::new(3, 7)));

        let offers: Vec<_> = game.reward_offers().iter().filter(|offer| {
            matches!(offer.reward, Reward::Recruit { kind: actual } if actual == kind)
        }).collect();
        assert_eq!(offers.len(), 1);
        let command = command_from_json(json!({
            "type": "recruit", "offer_id": offers[0].id, "cell": 48, "replace_id": null,
        }));
        game.dispatch(command.clone()).unwrap();
        assert_rejected(&mut game, command);
        let home = Position::new(0, 6);
        let hired = game
            .battle
            .outcome()
            .into_iter()
            .find(|p| p.origin == home)
            .unwrap();
        assert_eq!(hired.kind, kind);
        assert!(!game.battle.is_royal_piece(hired.id));

        game.dispatch(Command::ContinueReward).unwrap();
        let preview = game
            .snapshot()
            .next_battle_pieces
            .into_iter()
            .find(|p| p.id == hired.id)
            .unwrap();
        assert_eq!((preview.cell, preview.royal), (48, false));
        enter_battle(&mut game, NodeKind::Combat, EncounterTier::Normal);
        assert_eq!(game.battle.piece_position(hired.id).unwrap().0, home);
        assert_eq!(game.battle.king_id, king);
        assert!(!game.battle.is_royal_piece(hired.id));
        game.battle.force_remove(&[king]).unwrap();
        assert!(matches!(
            game.battle.result,
            GameResult::Win { winner: ENEMY, .. }
        ));
    }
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
            let mut game = expedition(41);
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
                assert!(matches!(offer.reward, Reward::Item { id, quantity: 1, .. } if id == item));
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
fn battle_gold_scales_by_expedition_tier() {
    for (floor, expected) in [(1, [14, 50, 100]), (6, [21, 75, 150]), (10, [28, 100, 200])] {
        for ((kind, tier), gold) in [
            (NodeKind::Combat, EncounterTier::Normal),
            (NodeKind::Elite, EncounterTier::Elite),
            (NodeKind::Boss, EncounterTier::Boss),
        ]
        .into_iter()
        .zip(expected)
        {
            let mut game = Game::new(41).unwrap();
            game.expedition_debugger = true;
            game.debug_jump(floor, 0).unwrap();
            assert_eq!(game.gold, 0);
            enter_battle(&mut game, kind, tier);
            game.debug_finish_battle(PLAYER).unwrap();
            assert_eq!(game.gold, gold);
        }
    }
}

#[test]
fn shop_tracks_wares_purchases_incineration_and_rerolls() {
    let mut game = Game::new(41).unwrap();
    game.expedition_debugger = true;
    game.debug_jump(6, 0).unwrap();
    let rng = game.rng.clone().index(usize::MAX);
    game.debug_enter_node(NodeKind::Shop, None).unwrap();
    assert_eq!(game.snapshot().shop_reroll_cost, Some(20));
    let offers = game.shop_products();
    let kinds: std::collections::BTreeSet<_> = offers
        .iter()
        .filter_map(|view| {
            let ShopProduct::Piece { kind } = view.offer.product else {
                return None;
            };
            assert!(registry().definition(kind).is_some());
            assert_eq!(
                view.offer.price,
                get_piece_price(game.piece_pricing(kind).unwrap())
            );
            Some(kind)
        })
        .collect();
    assert_eq!(kinds.len(), 3);
    let items: std::collections::BTreeMap<_, _> = offers
        .iter()
        .filter_map(|view| {
            let ShopProduct::Item { id, quantity: 1 } = view.offer.product else {
                return None;
            };
            Some((id, view.offer.price))
        })
        .collect();
    assert_eq!(
        items,
        [
            (IMPERFECT_EVOLUTION, 50),
            (PERFECT_EVOLUTION, 120),
            (IMPERFECT_EXTRACTION, 140),
            (PHILOSOPHERS, 220),
            (EXTRACTION, 250),
        ]
        .into()
    );
    assert_eq!(
        game.piece_pricing(BANQUET_LADY),
        Some(PiecePricing {
            base_kind: QUEEN,
            upgrade_level: 3
        })
    );
    assert_eq!(
        game.piece_pricing(PISTOL_INFANTRY),
        Some(PiecePricing {
            base_kind: PAWN,
            upgrade_level: 5
        })
    );
    assert_rejected(&mut game, Command::ShopBuy { index: 0 });
    assert_rejected(&mut game, Command::ShopReroll);
    let king_id = game.battle.king_id;
    assert_rejected(&mut game, Command::ShopIncinerate { id: king_id });

    let starting_gold = 1_000;
    game.gold = starting_gold;
    let ShopProduct::Piece { kind } = offers[0].offer.product else {
        panic!("expected a piece")
    };
    let cost = offers[0].offer.price;
    game.dispatch(Command::ShopBuy { index: 0 }).unwrap();
    let hired = game
        .battle
        .outcome()
        .into_iter()
        .find(|piece| battle_cell(piece.origin) == 48)
        .unwrap();
    assert_eq!(hired.kind, kind);
    assert!(!game.battle.is_royal_piece(hired.id));
    assert_eq!(game.gold, starting_gold - cost);
    assert_rejected(&mut game, Command::ShopBuy { index: 0 });
    let refund = get_incinerate_refund(game.piece_pricing(hired.kind).unwrap());
    game.dispatch(Command::ShopIncinerate { id: hired.id })
        .unwrap();
    assert_eq!(game.gold, starting_gold - cost + refund);
    assert_rejected(&mut game, Command::ShopIncinerate { id: hired.id });

    let stone = offers
        .iter()
        .find(|view| {
            matches!(
                view.offer.product,
                ShopProduct::Item {
                    id: IMPERFECT_EVOLUTION,
                    ..
                }
            )
        })
        .unwrap();
    game.dispatch(Command::ShopBuy { index: stone.index })
        .unwrap();
    assert_eq!(game.inventory().quantity(IMPERFECT_EVOLUTION), 1);
    game.dispatch(Command::ShopReroll).unwrap();
    assert_eq!(
        game.gold,
        starting_gold - cost + refund - stone.offer.price - 20
    );
    assert_eq!(game.snapshot().shop_reroll_cost, Some(25));
    assert!(game.shop_products().iter().all(|view| !view.purchased));
    assert_eq!(game.rng.clone().index(usize::MAX), rng);
}

#[test]
fn shop_keeps_occupied_homes_until_incineration_opens_a_slot() {
    let mut game = expedition(41);
    for cell in (48..64).filter(|cell| !matches!(cell, 59 | 60)) {
        let origin = crate::battle_position(cell).unwrap();
        game.recruit_piece(PAWN, origin, None).unwrap();
    }
    game.gold = 500;
    game.debug_enter_node(NodeKind::Shop, None).unwrap();
    assert!(!game.snapshot().shop_roster.unwrap().has_free_slot);
    assert_rejected(&mut game, Command::ShopBuy { index: 0 });
    let pawn = piece(&game, PAWN);
    game.dispatch(Command::ShopIncinerate { id: pawn.id })
        .unwrap();
    assert!(game.snapshot().shop_roster.unwrap().has_free_slot);
    game.dispatch(Command::ShopBuy { index: 0 }).unwrap();
    assert!(!game.snapshot().shop_roster.unwrap().has_free_slot);
}

#[test]
fn evolution_chances_consume_stones_and_perfect_evolution_needs_no_roll() {
    for (count, chance) in [(1, 50), (2, 80), (3, 95)] {
        for (roll, succeeds) in [(chance - 1, true), (chance, false)] {
            let mut game = expedition(5);
            let pawn = hire(&mut game, PAWN, 0);
            game.debug_enter_node(NodeKind::Rest, None).unwrap();
            game.grant_item(IMPERFECT_EVOLUTION, count + 1).unwrap();
            game.rng = rng_for_roll(roll);
            game.dispatch(evolve(pawn.id, LOBSTER, "imperfect", count))
                .unwrap();
            assert_eq!(game.inventory().quantity(IMPERFECT_EVOLUTION), 1);
            if succeeds {
                let upgraded = piece(&game, LOBSTER);
                assert_eq!(upgraded.id, pawn.id);
                assert_eq!(upgraded.upgrades, ["lobster"]);
            } else {
                assert_eq!(piece(&game, PAWN), pawn);
                assert!(game.log.last().unwrap().contains("실패"));
            }
        }
    }

    let mut game = expedition(5);
    let pawn = hire(&mut game, PAWN, 0);
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    game.grant_item(PERFECT_EVOLUTION, 1).unwrap();
    game.rng = rng_for_roll(99);
    game.dispatch(evolve(pawn.id, LOBSTER, "perfect", 1))
        .unwrap();
    assert_eq!(piece(&game, LOBSTER).id, pawn.id);
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 0);
    assert_eq!(game.rng.index(100), 99);
}

#[test]
fn invalid_evolutions_preserve_the_roster_items_and_rng() {
    let mut game = expedition(5);
    let pawn = hire(&mut game, PAWN, 0);
    let rook = hire(&mut game, ROOK, 1);
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    game.grant_item(IMPERFECT_EVOLUTION, 2).unwrap();
    game.grant_item(PERFECT_EVOLUTION, 2).unwrap();
    for command in [
        evolve(pawn.id, LOBSTER, "imperfect", 3),
        evolve(pawn.id, LOBSTER, "imperfect", 0),
        evolve(pawn.id, LOBSTER, "imperfect", 4),
        evolve(pawn.id, LOBSTER, "perfect", 2),
        evolve(pawn.id, TYPHOON_PAWN, "imperfect", 1),
        evolve(0, LOBSTER, "imperfect", 1),
    ] {
        assert_rejected(&mut game, command);
    }

    game.dispatch(evolve(rook.id, TEMPEST_ROOK, "perfect", 1))
        .unwrap();
    game.dispatch(Command::RestSkip).unwrap();
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    assert_rejected(
        &mut game,
        evolve(rook.id, BOUNCING_TEMPEST_ROOK, "perfect", 1),
    );
    hire(&mut game, BOUNCING_ROOK, 2);
    game.dispatch(evolve(rook.id, BOUNCING_TEMPEST_ROOK, "perfect", 1))
        .unwrap();

    let id = game
        .recruit_piece(SHADOW_COMMANDER, pawn.origin, Some(pawn.id))
        .unwrap();
    assert!(crate::content::upgrades::upgrade_tree()
        .permanent_from(SHADOW_COMMANDER)
        .next()
        .is_none());
    assert_rejected(&mut game, evolve(id, LOBSTER, "imperfect", 1));
}

#[test]
fn conversion_checks_both_inputs_and_rolls_back_on_grant_error() {
    let mut game = expedition(53);
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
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
        (IMPERFECT_EXTRACTION, IMPERFECT_EVOLUTION, 9),
        (EXTRACTION, PERFECT_EVOLUTION, 3),
    ] {
        let mut game = expedition(5);
        let bishop = hire(&mut game, BISHOP, 0);
        let target = ItemTarget::Piece { id: bishop.id };
        game.debug_enter_node(NodeKind::Rest, None).unwrap();
        game.grant_item(extractor, 1).unwrap();
        game.grant_item(PERFECT_EVOLUTION, 3).unwrap();
        assert_rejected(&mut game, use_item(extractor, target));
        game.dispatch(evolve(bishop.id, STEALTH_BISHOP, "perfect", 1))
            .unwrap();
        game.dispatch(Command::RestSkip).unwrap();
        game.debug_enter_node(NodeKind::Rest, None).unwrap();
        game.dispatch(evolve(bishop.id, RIFLEMAN, "perfect", 1))
            .unwrap();
        game.dispatch(Command::RestSkip).unwrap();
        game.debug_enter_node(NodeKind::Rest, None).unwrap();
        game.dispatch(evolve(bishop.id, SNIPER, "perfect", 1))
            .unwrap();
        assert_eq!(game.item_targets(extractor), [target]);
        let preview = serde_json::to_value(game.snapshot().growth.unwrap()).unwrap();
        assert_eq!(
            preview["extractions"][0]["acquired"],
            json!([STEALTH_BISHOP, RIFLEMAN, SNIPER])
        );
        assert_eq!(preview["extractions"][0]["imperfect"], 9);
        assert_eq!(preview["extractions"][0]["perfect"], 3);
        game.dispatch(use_item(extractor, target)).unwrap();
        assert_eq!(piece(&game, BISHOP), bishop);
        assert_eq!(game.inventory().quantity(extractor), 0);
        assert_eq!(game.inventory().quantity(refund), expected);
    }

    let mut game = expedition(5);
    let rifleman = hire(&mut game, RIFLEMAN, 0);
    let id = rifleman.id;
    let target = ItemTarget::Piece { id };
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    game.grant_item(EXTRACTION, 1).unwrap();
    game.grant_item(PERFECT_EVOLUTION, 1).unwrap();
    game.dispatch(evolve(id, SNIPER, "perfect", 1)).unwrap();
    game.dispatch(use_item(EXTRACTION, target)).unwrap();
    let restored = piece(&game, RIFLEMAN);
    assert_eq!(restored, rifleman);
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 1);
}

#[test]
fn extraction_supports_pre_upgraded_pieces_without_upgrade_history() {
    let catalog = crate::content::pieces::registry();
    for (extractor, refund, per_step) in [
        (IMPERFECT_EXTRACTION, IMPERFECT_EVOLUTION, 3),
        (EXTRACTION, PERFECT_EVOLUTION, 1),
    ] {
        let mut game = expedition(5);
        let lobster = hire(&mut game, LOBSTER, 0);
        let rifleman = hire(&mut game, RIFLEMAN, 1);
        let pawn = hire(&mut game, PAWN, 2);
        let knight = hire(&mut game, KNIGHT, 3);
        let king = hire(&mut game, KING, 4);
        assert!(lobster.upgrades.is_empty());
        assert!(rifleman.upgrades.is_empty());

        game.debug_enter_node(NodeKind::Rest, None).unwrap();
        game.grant_item(extractor, 2).unwrap();

        let lobster_target = ItemTarget::Piece { id: lobster.id };
        let rifleman_target = ItemTarget::Piece { id: rifleman.id };
        let targets = game.item_targets(extractor);
        assert!(targets.contains(&lobster_target));
        assert!(targets.contains(&rifleman_target));
        for excluded in [pawn.id, knight.id, king.id] {
            let excluded_target = ItemTarget::Piece { id: excluded };
            assert!(!targets.contains(&excluded_target));
            assert_rejected(&mut game, use_item(extractor, excluded_target));
        }

        let preview = serde_json::to_value(game.snapshot().growth.unwrap()).unwrap();
        let extractions = preview["extractions"].as_array().unwrap();
        let lobster_view = extractions
            .iter()
            .find(|entry| entry["piece_id"] == lobster.id)
            .unwrap();
        assert_eq!(lobster_view["root_name"], catalog.piece_name(PAWN));
        assert_eq!(lobster_view["acquired"], json!([LOBSTER]));
        assert_eq!(lobster_view["imperfect"], 3);
        assert_eq!(lobster_view["perfect"], 1);

        let rifleman_view = extractions
            .iter()
            .find(|entry| entry["piece_id"] == rifleman.id)
            .unwrap();
        assert_eq!(rifleman_view["root_name"], catalog.piece_name(BISHOP));
        assert_eq!(rifleman_view["acquired"], json!([STEALTH_BISHOP, RIFLEMAN]));
        assert_eq!(rifleman_view["imperfect"], 6);
        assert_eq!(rifleman_view["perfect"], 2);

        for excluded in [pawn.id, knight.id, king.id] {
            assert!(extractions.iter().all(|entry| entry["piece_id"] != excluded));
        }

        game.dispatch(use_item(extractor, lobster_target)).unwrap();
        let restored_lobster = game
            .battle
            .outcome()
            .into_iter()
            .find(|p| p.id == lobster.id)
            .unwrap();
        assert_eq!(restored_lobster.kind, PAWN);
        assert!(restored_lobster.upgrades.is_empty());
        assert_eq!(game.inventory().quantity(refund), per_step);

        game.dispatch(use_item(extractor, rifleman_target)).unwrap();
        let restored_rifleman = game
            .battle
            .outcome()
            .into_iter()
            .find(|p| p.id == rifleman.id)
            .unwrap();
        assert_eq!(restored_rifleman.kind, BISHOP);
        assert!(restored_rifleman.upgrades.is_empty());
        assert_eq!(game.inventory().quantity(refund), 3 * per_step);
        assert_eq!(game.inventory().quantity(extractor), 0);
    }
}

#[test]
fn growth_is_available_only_at_rest() {
    let mut game = expedition(5);
    let pawn = hire(&mut game, PAWN, 0);
    let bishop = hire(&mut game, BISHOP, 1);
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    game.grant_item(PERFECT_EVOLUTION, 2).unwrap();
    game.grant_item(IMPERFECT_EVOLUTION, 4).unwrap();
    game.grant_item(PHILOSOPHERS, 1).unwrap();
    game.grant_item(EXTRACTION, 1).unwrap();
    game.grant_item(IMPERFECT_EXTRACTION, 1).unwrap();
    game.dispatch(evolve(bishop.id, STEALTH_BISHOP, "perfect", 1))
        .unwrap();
    let target = ItemTarget::Piece { id: bishop.id };
    let commands = [
        evolve(pawn.id, LOBSTER, "perfect", 1),
        use_item(PHILOSOPHERS, ItemTarget::None),
        use_item(EXTRACTION, target),
        use_item(IMPERFECT_EXTRACTION, target),
    ];
    for phase in [
        RunPhase::Map,
        RunPhase::Combat,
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
    // The setup evolution already spent this visit's evolve chance.
    assert_rejected(&mut game, commands[0].clone());
    game.dispatch(commands[1].clone()).unwrap();
    game.dispatch(commands[2].clone()).unwrap();
    assert_rejected(&mut game, use_item(IMPERFECT_EXTRACTION, target));
    assert_eq!(game.phase, RunPhase::Rest);
    game.dispatch(Command::RestSkip).unwrap();
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    game.dispatch(commands[0].clone()).unwrap();
    assert_eq!(game.phase, RunPhase::Rest);
}

#[test]
fn capture_claims_and_growth_commands_persist() {
    fn fixture() -> (Game, PieceType, usize) {
        let mut game = expedition(19);
        hire(&mut game, PAWN, 0);
        hire(&mut game, BISHOP, 1);
        enter_battle(&mut game, NodeKind::Combat, EncounterTier::Normal);
        let current_node = game.current_node.unwrap();
        let rest_node = game.map.nodes[current_node].next[0];
        game.map.nodes[rest_node].kind = NodeKind::Rest;
        game.map.nodes[rest_node].encounter = None;
        game.map.nodes[rest_node].relic = None;
        let royal = game.battle.royal_id;
        let captured = game.battle.piece_position(royal).unwrap().1.kind;
        let self_removed = game
            .battle
            .board
            .cells()
            .iter()
            .flatten()
            .find(|p| p.owner == ENEMY && p.id != royal)
            .copied()
            .unwrap();
        game.battle.with_capture_origin(
            CaptureOrigin::from_piece(CaptureCause::SelfDestruct, self_removed),
            |battle| {
                battle.force_remove(&[self_removed.id]).unwrap();
            },
        );
        let player_king = game.battle.piece_position(game.battle.king_id()).unwrap().1;
        game.battle.with_capture_origin(
            CaptureOrigin::from_piece(CaptureCause::Movement, player_king),
            |battle| {
                battle.force_remove(&[royal]).unwrap();
            },
        );
        game.debug_finish_battle(PLAYER).unwrap();
        game.grant_item(IMPERFECT_EVOLUTION, 4).unwrap();
        game.grant_item(PHILOSOPHERS, 1).unwrap();
        game.grant_item(EXTRACTION, 1).unwrap();
        game.rng = rng_for_roll(99);
        (game, captured, rest_node)
    }

    let (mut game, captured, rest_node) = fixture();
    let pawn = piece(&game, PAWN);
    let bishop = piece(&game, BISHOP);
    let offers: Vec<_> = game.reward_offers().iter().filter(|offer| {
        matches!(offer.reward, Reward::Recruit { .. })
    }).collect();
    assert_eq!(offers.len(), 1);
    let recruit_id = offers[0].id;
    let recruit = command_from_json(json!({
        "type": "recruit", "offer_id": recruit_id,
        "cell": battle_cell(bishop.origin), "replace_id": bishop.id,
    }));
    assert_rejected(&mut game, Command::ClaimRewardOffer { id: recruit_id });
    let king_id = game.battle.king_id;
    assert_rejected(
        &mut game,
        command_from_json(json!({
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
        Command::SelectNode { id: rest_node },
        evolve(pawn.id, LOBSTER, "imperfect", 1),
        use_item(PHILOSOPHERS, ItemTarget::None),
        Command::RestSkip,
    ];
    let mut restored = Game::restore_state(game.export_state()).unwrap();
    for command in commands {
        restored.dispatch(command.clone()).unwrap();
        game.dispatch(command).unwrap();
    }
    // Failed imperfect evolution already consumed the visit's evolve opportunity.
    let mut check_rest = Game::restore_state(game.export_state()).unwrap();
    check_rest.debug_enter_node(NodeKind::Rest, None).unwrap();
    check_rest
        .dispatch(evolve(pawn.id, LOBSTER, "perfect", 1))
        .unwrap();
    check_rest
        .dispatch(use_item(EXTRACTION, ItemTarget::Piece { id: pawn.id }))
        .unwrap();
    assert_eq!(check_rest.inventory().quantity(PERFECT_EVOLUTION), 1);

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
    assert_eq!(game.phase, RunPhase::Map);
    assert!(game.log.iter().any(|line| line.contains("강화 실패")));

    assert_eq!(
        serde_json::to_value(restored.snapshot()).unwrap(),
        serde_json::to_value(game.snapshot()).unwrap()
    );
    assert_eq!(restored.rng.index(usize::MAX), game.rng.index(usize::MAX));
}

pub(super) fn rest_recruit(offer_index: usize, cell: usize, replace_id: Option<PieceId>) -> Command {
    command_from_json(json!({
        "type": "rest_recruit",
        "offer_index": offer_index,
        "cell": cell,
        "replace_id": replace_id,
    }))
}

fn rest_skip_recruit() -> Command {
    command_from_json(json!({ "type": "rest_skip_recruit" }))
}

fn rest_clear_slot(piece_id: PieceId) -> Command {
    command_from_json(json!({ "type": "rest_clear_slot", "piece_id": piece_id }))
}

pub(super) fn kill_roster_piece(game: &mut Game, id: PieceId) {
    let mut roster = game.battle.outcome();
    let target = roster.iter_mut().find(|p| p.id == id).unwrap();
    target.position = None;
    game.battle.replace_roster_at_rest(roster).unwrap();
}

#[test]
fn starter_pool_whitelist_contains_only_non_monster_base_pieces() {
    let catalog = registry();
    let pool = starter_pool(catalog);
    assert_eq!(pool.len(), REST_STARTER_POOL.len());
    for &kind in &pool {
        assert!(!catalog.is_monster_only(kind));
        assert!(!catalog.has_boss_rules(kind));
        assert_eq!(
            game_piece_upgrade_level(kind),
            0,
            "starter kind {kind} should be base tier"
        );
    }

    let mut game = expedition(17);
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    let custom = json!({ "rest_hub": game.snapshot().rest.unwrap(), "extractions": game.snapshot().growth.unwrap().extractions });
    let offers = custom["rest_hub"]["recruit_offers"].as_array().unwrap();
    assert_eq!(offers.len(), REST_RECRUIT_OFFERS);
    let kinds: std::collections::BTreeSet<u64> = offers
        .iter()
        .map(|o| o["kind"].as_u64().unwrap())
        .collect();
    assert_eq!(kinds.len(), REST_RECRUIT_OFFERS);
    for kind in kinds {
        assert!(REST_STARTER_POOL.contains(&(kind as PieceType)));
    }
}

fn game_piece_upgrade_level(kind: PieceType) -> u32 {
    let game = expedition(1);
    game.piece_pricing(kind).unwrap().upgrade_level
}

#[test]
fn rest_hub_stays_open_across_actions_and_exits_only_on_rest_skip() {
    let mut game = expedition(23);
    let dead_pawn = hire(&mut game, PAWN, 0);
    kill_roster_piece(&mut game, dead_pawn.id);
    let revive_cost = get_revive_cost(game.piece_pricing(PAWN).unwrap());
    game.gold = revive_cost;
    game.grant_item(PERFECT_EVOLUTION, 2).unwrap();
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    assert_eq!(game.phase, RunPhase::Rest);

    game.dispatch(rest_recruit(0, 49, None)).unwrap();
    assert_eq!(game.phase, RunPhase::Rest);

    game.dispatch(Command::RestRevive { id: dead_pawn.id }).unwrap();
    assert_eq!(game.phase, RunPhase::Rest);

    game.dispatch(evolve(dead_pawn.id, LOBSTER, "perfect", 1))
        .unwrap();
    assert_eq!(game.phase, RunPhase::Rest);
    let hub = game.snapshot().rest.unwrap();
    assert!(hub.recruit_done && hub.revive_done && hub.evolve_done);
    assert_rejected(&mut game, evolve(dead_pawn.id, TEMPEST_PAWN, "perfect", 1));
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 1);

    game.dispatch(Command::RestSkip).unwrap();
    assert_eq!(game.phase, RunPhase::Map);
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    let hub = game.snapshot().rest.unwrap();
    assert!(!hub.recruit_done && !hub.revive_done && !hub.evolve_done);
}

#[test]
fn rest_recruit_is_once_per_visit_and_handles_full_roster_replace_or_skip() {
    let mut game = expedition(31);
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    game.dispatch(rest_recruit(0, 48, None)).unwrap();
    assert_rejected(&mut game, rest_recruit(1, 49, None));
    assert_rejected(&mut game, rest_skip_recruit());
    assert!(serde_json::to_value(game.snapshot().rest.unwrap()).unwrap()["recruit_done"]
        .as_bool()
        .unwrap());
    game.dispatch(Command::RestSkip).unwrap();

    // Fill all 16 home slots (cells 48..64, 59 and 60 are already occupied by Queen and King).
    let mut full = expedition(31);
    for cell in (48..64).filter(|cell| !matches!(cell, 59 | 60)) {
        let origin = crate::battle_position(cell).unwrap();
        full.recruit_piece(PAWN, origin, None).unwrap();
    }
    let dead_pawn = full
        .battle
        .outcome()
        .into_iter()
        .find(|p| p.kind == PAWN && battle_cell(p.origin) == 48)
        .unwrap();
    kill_roster_piece(&mut full, dead_pawn.id);

    full.debug_enter_node(NodeKind::Rest, None).unwrap();
    let hub = serde_json::to_value(full.snapshot().rest.unwrap()).unwrap().clone();
    assert_eq!(hub["has_free_slot"], json!(false));

    // Replacing royal king is rejected.
    let king_id = full.battle.king_id;
    assert_rejected(&mut full, rest_recruit(0, 60, Some(king_id)));

    // Skipping recruit when full grants 10G and completes recruit.
    let mut skip_branch = full.clone();
    skip_branch.dispatch(rest_skip_recruit()).unwrap();
    assert_eq!(skip_branch.gold, REST_RECRUIT_SKIP_GOLD);
    let actions = skip_branch.snapshot().node_actions;
    assert!(!actions.contains(&"rest_recruit") && !actions.contains(&"rest_skip_recruit"));
    assert_rejected(&mut skip_branch, rest_skip_recruit());
    assert_rejected(&mut skip_branch, rest_recruit(0, 48, Some(dead_pawn.id)));

    // Replacing the dead slot with a starter succeeds when full.
    let expected_kind = hub["recruit_offers"][0]["kind"].as_u64().unwrap() as PieceType;
    full.dispatch(rest_recruit(0, 48, Some(dead_pawn.id)))
        .unwrap();
    let replaced = full
        .battle
        .outcome()
        .into_iter()
        .find(|p| battle_cell(p.origin) == 48)
        .unwrap();
    assert_ne!(replaced.id, dead_pawn.id);
    assert_eq!(replaced.kind, expected_kind);
    assert!(replaced.position.is_some());
}

#[test]
fn ghost_slot_revive_and_clear_slot_enforce_gold_and_preserve_hub() {
    let mut game = expedition(43);
    let dead_knight = hire(&mut game, KNIGHT, 0);
    let dead_rook = hire(&mut game, ROOK, 1);
    kill_roster_piece(&mut game, dead_knight.id);
    kill_roster_piece(&mut game, dead_rook.id);

    let knight_cost = get_revive_cost(game.piece_pricing(KNIGHT).unwrap());
    let rook_cost = get_revive_cost(game.piece_pricing(ROOK).unwrap());
    assert_eq!(
        knight_cost,
        ((u64::from(get_piece_price(PiecePricing { base_kind: KNIGHT, upgrade_level: 0 })) * 35 + 50) / 100) as u32
    );

    game.gold = knight_cost - 1;
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    assert_rejected(&mut game, Command::RestRevive { id: dead_knight.id });

    game.gold = knight_cost;
    game.dispatch(Command::RestRevive { id: dead_knight.id }).unwrap();
    assert_eq!(game.gold, 0);
    assert_eq!(game.phase, RunPhase::Rest);
    assert!(piece(&game, KNIGHT).position.is_some());

    // Cannot clear a living piece or the royal king, only dead non-royal pieces.
    let king_id = game.battle.king_id;
    assert_rejected(&mut game, rest_clear_slot(dead_knight.id));
    assert_rejected(&mut game, rest_clear_slot(king_id));
    game.dispatch(rest_clear_slot(dead_rook.id)).unwrap();
    assert!(game.battle.outcome().iter().all(|p| p.id != dead_rook.id));
    assert_eq!(game.phase, RunPhase::Rest);
    assert!(rook_cost > 0);
}

#[test]
fn dead_pieces_cannot_be_enhanced_or_extracted_at_rest() {
    let mut game = expedition(51);
    let pawn = hire(&mut game, PAWN, 0);
    game.grant_item(PERFECT_EVOLUTION, 2).unwrap();
    game.grant_item(EXTRACTION, 1).unwrap();
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    game.dispatch(evolve(pawn.id, LOBSTER, "perfect", 1))
        .unwrap();
    kill_roster_piece(&mut game, pawn.id);

    assert_rejected(&mut game, evolve(pawn.id, TYPHOON_PAWN, "perfect", 1));
    assert_rejected(
        &mut game,
        use_item(EXTRACTION, ItemTarget::Piece { id: pawn.id }),
    );
}

#[test]
fn rest_hub_recruited_and_revived_pieces_can_be_enhanced_and_restored() {
    fn fixture() -> Game {
        let mut game = expedition(77);
        let dead_pawn = hire(&mut game, PAWN, 0);
        let dead_bishop = hire(&mut game, BISHOP, 1);
        kill_roster_piece(&mut game, dead_pawn.id);
        kill_roster_piece(&mut game, dead_bishop.id);
        game.gold = 100;
        game.grant_item(PERFECT_EVOLUTION, 3).unwrap();
        let next_id = game.available_nodes()[0];
        game.map.nodes[next_id].kind = NodeKind::Rest;
        game.map.nodes[next_id].encounter = None;
        game.map.nodes[next_id].relic = None;
        game
    }

    let mut game = fixture();
    let rest_node = game.available_nodes()[0];
    let dead_pawn = piece(&game, PAWN);
    let dead_bishop = piece(&game, BISHOP);

    game.dispatch(Command::SelectNode { id: rest_node }).unwrap();
    let hub = serde_json::to_value(game.snapshot().rest.unwrap()).unwrap().clone();
    let offered_kind = hub["recruit_offers"][0]["kind"].as_u64().unwrap() as PieceType;
    let first_target = crate::content::upgrades::upgrade_tree()
        .permanent_from(offered_kind)
        .next()
        .unwrap()
        .to;

    let step_commands = vec![
        rest_recruit(0, 50, None),
        Command::RestRevive { id: dead_pawn.id },
        rest_clear_slot(dead_bishop.id),
        evolve(dead_pawn.id, LOBSTER, "perfect", 1),
    ];
    for cmd in step_commands {
        game.dispatch(cmd).unwrap();
    }
    let recruited = game
        .battle
        .outcome()
        .into_iter()
        .find(|p| battle_cell(p.origin) == 50)
        .unwrap();
    assert_rejected(&mut game, evolve(recruited.id, first_target, "perfect", 1));
    let mut restored = Game::restore_state(game.export_state()).unwrap();
    assert_rejected(&mut restored, evolve(recruited.id, first_target, "perfect", 1));
    restored.dispatch(Command::RestSkip).unwrap();
    game.dispatch(Command::RestSkip).unwrap();

    assert_eq!(game.phase, RunPhase::Map);
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 2);
    assert_eq!(piece(&game, LOBSTER).id, dead_pawn.id);
    assert_eq!(
        game.battle
            .outcome()
            .into_iter()
            .find(|p| p.id == recruited.id)
            .unwrap()
            .kind,
        offered_kind
    );

    assert_eq!(
        serde_json::to_value(restored.snapshot()).unwrap(),
        serde_json::to_value(game.snapshot()).unwrap()
    );
    assert_eq!(restored.rng.index(usize::MAX), game.rng.index(usize::MAX));
}

#[test]
fn rest_hub_limits_recruit_revive_and_evolve_to_once_each_including_failed_attempts() {
    let mut game = expedition(83);
    let dead_pawn = hire(&mut game, PAWN, 0);
    let dead_knight = hire(&mut game, KNIGHT, 1);
    let dead_rook = hire(&mut game, ROOK, 2);
    let living_pawn = hire(&mut game, PAWN, 3);
    kill_roster_piece(&mut game, dead_pawn.id);
    kill_roster_piece(&mut game, dead_knight.id);
    kill_roster_piece(&mut game, dead_rook.id);

    game.gold = 500;
    game.grant_item(IMPERFECT_EVOLUTION, 10).unwrap();
    game.grant_item(PHILOSOPHERS, 1).unwrap();
    game.grant_item(PERFECT_EVOLUTION, 1).unwrap();
    game.debug_enter_node(NodeKind::Rest, None).unwrap();

    let snap = game.snapshot();
    assert!(snap.node_actions.contains(&"rest_revive"));
    let hub = snap.rest.unwrap();
    assert!(!hub.recruit_done && !hub.revive_done && !hub.evolve_done);

    // Clear slot and philosopher stone conversion do not consume evolve_done or revive_done.
    game.dispatch(rest_clear_slot(dead_rook.id)).unwrap();
    game.dispatch(use_item(PHILOSOPHERS, ItemTarget::None)).unwrap();
    let hub = game.snapshot().rest.unwrap();
    assert!(!hub.revive_done && !hub.evolve_done);

    // Recruit once succeeds, second is rejected.
    game.dispatch(rest_recruit(0, 52, None)).unwrap();
    assert_rejected(&mut game, rest_recruit(1, 53, None));
    assert_rejected(&mut game, rest_skip_recruit());
    let actions = game.snapshot().node_actions;
    assert!(!actions.contains(&"rest_recruit") && !actions.contains(&"rest_skip_recruit"));

    // Revive once succeeds, second is rejected and removed from available_actions.
    game.dispatch(Command::RestRevive { id: dead_pawn.id }).unwrap();
    assert_eq!(
        game.dispatch(Command::RestRevive { id: dead_knight.id }).unwrap_err(),
        "이번 휴식의 기물 부활은 이미 완료했습니다."
    );
    let snap = game.snapshot();
    assert!(snap.rest.unwrap().revive_done);
    assert!(!snap.node_actions.contains(&"rest_revive"));
    assert!(snap.rest_options.iter().all(|opt| !opt.can_revive));

    // Failed imperfect evolution consumes evolve_done as well.
    game.rng = rng_for_roll(99);
    game.dispatch(evolve(living_pawn.id, LOBSTER, "imperfect", 1))
        .unwrap();
    let snap = game.snapshot();
    assert!(snap.rest.unwrap().evolve_done);
    assert_eq!(
        super::growth::evolve(
            &mut game,
            living_pawn.id,
            LOBSTER,
            super::EvolutionStoneKind::Perfect,
            1,
        )
        .unwrap_err(),
        "이번 휴식의 기물 강화는 이미 완료했습니다."
    );
    assert_eq!(
        game.dispatch(evolve(living_pawn.id, LOBSTER, "perfect", 1))
            .unwrap_err(),
        "이번 휴식의 기물 강화는 이미 완료했습니다."
    );
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 2);
}

#[test]
fn rest_extraction_does_not_consume_evolve_chance() {
    let mut game = expedition(89);
    let queen = piece(&game, QUEEN);
    game.upgrade_piece(queen.id, AMAZON, "test").unwrap();
    game.grant_item(EXTRACTION, 1).unwrap();
    game.debug_enter_node(NodeKind::Rest, None).unwrap();

    game.dispatch(use_item(EXTRACTION, ItemTarget::Piece { id: queen.id }))
        .unwrap();
    assert!(!game.snapshot().rest.unwrap().evolve_done);
    assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 1);

    game.dispatch(evolve(queen.id, AMAZON, "perfect", 1)).unwrap();
    assert!(game.snapshot().rest.unwrap().evolve_done);
    assert_rejected(&mut game, evolve(queen.id, TEMPEST_QUEEN, "perfect", 1));
}

