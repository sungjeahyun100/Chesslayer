use super::*;
use crate::game::economy::IMPERFECT_EVOLUTION;
use crate::game::nodes::{BattleSpec, CustomActMap, CustomBossPolicy, CustomMapNode, DebugReward, NodeSpec};
use content::pieces::{KING, PAWN};

#[test]
fn captures_are_recorded_and_converted_into_recruit_rewards_after_victory() {
    let mut game = Game::new(7).unwrap();
    game.dispatch(Command::SelectNode { id: 0 }).unwrap();
    let king = game.battle.king_id;
    let at = Position::new(4, 3);
    game.battle
        .board
        .set_piece(
            at,
            Some(Piece {
                id: 901,
                kind: PAWN,
                owner: ENEMY,
            }),
        )
        .unwrap();
    let from = game.battle.piece_position(king).unwrap().0;
    let step = crate::ActionStep::new(from, at, at, crate::Effect::TakeMove);
    game.battle
        .apply_resolved_effect(&crate::DefaultAction::one(step))
        .unwrap();
    let royal = game.battle.royal_id;
    game.battle.force_remove(&[royal]).unwrap();
    game.check_finish().unwrap();
    assert_eq!(game.phase, RunPhase::Reward);
    assert!(game
        .capture_records()
        .iter()
        .any(|record| record.victim_id == 901 && record.victim_kind == PAWN));
    assert!(game
        .reward_offers()
        .iter()
        .any(|offer| matches!(offer.reward, Reward::Recruit { kind: PAWN })));
}

#[test]
fn reward_offer_claim_rolls_back_on_error_and_reopens_from_map() {
    let config = ExpeditionDebugConfig {
        ascension: 0,
        seed: 7,
        floor: 1,
        gold: 0,
        relics: vec![],
        upgrades: vec![],
        dead: vec![],
        cleared_stages: 0,
        bosses_defeated: 0,
        reinforcement_used: false,
        hunger_protection_used: false,
        last_event: None,
        roster: None,
        inventory: Default::default(),
        statuses: vec![],
        map: Some(CustomActMap {
            nodes: vec![
                CustomMapNode {
                    id: 0,
                    row: 0,
                    lane: 3,
                    kind: NodeKind::Combat,
                    next: vec![1],
                    spec: Some(NodeSpec::Battle(BattleSpec {
                        custom_encounter: None,
                        encounter: Some(0),
                        rewards: Some(vec![
                            DebugReward::Item {
                                id: IMPERFECT_EVOLUTION.into(),
                                quantity: 1,
                            },
                            DebugReward::Relic {
                                relic: Relic::Haste,
                            },
                        ]),
                        rules_floor: None,
                        arbiter: None,
                    })),
                },
                CustomMapNode {
                    id: 1,
                    row: 1,
                    lane: 3,
                    kind: NodeKind::Combat,
                    next: vec![],
                    spec: None,
                },
            ],
            boss_policy: CustomBossPolicy::Victory,
        }),
        carried_health: Default::default(),
        carried_attack: Default::default(),
    };
    let mut game = Game::new_expedition_debugger(&config).unwrap();
    game.dispatch(Command::SelectNode { id: 0 }).unwrap();
    game.debug_finish_battle(PLAYER).unwrap();
    let item_id = game.reward_offers()[0].id;
    let relic_id = game.reward_offers()[1].id;
    let invalid_id = game.reward_offers().last().unwrap().id + 99;

    assert!(game
        .dispatch(Command::ClaimRewardOffer { id: invalid_id })
        .is_err());
    game.dispatch(Command::ClaimRewardOffer { id: item_id }).unwrap();
    assert_eq!(game.inventory().quantity(IMPERFECT_EVOLUTION), 1);
    assert!(game
        .dispatch(Command::ClaimRewardOffer { id: item_id })
        .is_err());

    let node = game.current_node.unwrap();
    game.dispatch(Command::ContinueReward).unwrap();
    game.dispatch(Command::SelectNode { id: node }).unwrap();
    assert_eq!(
        game.reward_offers()
            .iter()
            .map(|o| o.claimed)
            .collect::<Vec<_>>(),
        vec![true, false]
    );
    game.dispatch(Command::ClaimRewardOffer { id: relic_id }).unwrap();
    assert!(game.relics.contains(&Relic::Haste));
    assert_eq!(game.reward_offers_claimed(), 2);

    // Next battle starts fresh without carrying an invalid king kind.
    assert!(game
        .battle
        .player_pieces()
        .iter()
        .any(|p| p.kind == KING && game.battle.is_royal_piece(p.id)));
}

#[test]
fn reward_allows_at_most_one_captured_recruit_per_battle() {
    let mut game = Game::new(7).unwrap();
    game.dispatch(Command::SelectNode { id: 0 }).unwrap();
    let king = game.battle.king_id;
    let first_target = Position::new(4, 3);
    let second_target = Position::new(4, 2);
    game.battle
        .board
        .set_piece(
            first_target,
            Some(Piece {
                id: 901,
                kind: PAWN,
                owner: ENEMY,
            }),
        )
        .unwrap();
    let from = game.battle.piece_position(king).unwrap().0;
    let step1 = crate::ActionStep::new(from, first_target, first_target, crate::Effect::TakeMove);
    game.battle
        .apply_resolved_effect(&crate::DefaultAction::one(step1))
        .unwrap();
    game.battle
        .board
        .set_piece(
            second_target,
            Some(Piece {
                id: 902,
                kind: content::pieces::KNIGHT,
                owner: ENEMY,
            }),
        )
        .unwrap();
    let step2 =
        crate::ActionStep::new(first_target, second_target, second_target, crate::Effect::TakeMove);
    game.battle
        .apply_resolved_effect(&crate::DefaultAction::one(step2))
        .unwrap();
    let royal = game.battle.royal_id;
    game.battle.force_remove(&[royal]).unwrap();
    game.check_finish().unwrap();
    assert_eq!(game.phase, RunPhase::Reward);

    let snap = game.snapshot();
    assert!(!snap.reward_recruit_claimed);
    let recruits: Vec<_> = snap
        .reward_offers
        .iter()
        .filter(|offer| matches!(offer.reward, RewardView::Recruit { .. }))
        .collect();
    assert!(recruits.len() >= 2);
    assert!(recruits.iter().all(|offer| offer.can_claim));
    let first_offer = recruits[0].id;
    let second_offer = recruits[1].id;
    let item_offer = snap
        .reward_offers
        .iter()
        .find(|offer| matches!(offer.reward, RewardView::Item { .. }))
        .unwrap()
        .id;

    game.dispatch(Command::Recruit {
        offer_id: first_offer,
        cell: 48,
        replace_id: None,
    })
    .unwrap();
    let snap = game.snapshot();
    assert!(snap.reward_recruit_claimed);
    let second_view = snap
        .reward_offers
        .iter()
        .find(|offer| offer.id == second_offer)
        .unwrap();
    assert!(!second_view.claimed);
    assert!(!second_view.can_claim);
    assert!(game
        .dispatch(Command::Recruit {
            offer_id: second_offer,
            cell: 49,
            replace_id: None,
        })
        .is_err());

    // Item rewards remain claimable after recruiting one captured piece.
    game.dispatch(Command::ClaimRewardOffer { id: item_offer })
        .unwrap();
    assert_eq!(game.reward_offers_claimed(), 2);
}
