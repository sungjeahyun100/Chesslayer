use super::*;
use content::cards::avenger::Rarity;

fn play_test_card(game: &mut Game, kind: CardKind, target: Option<PieceId>) {
    let state = game.card_state_mut().unwrap();
    let id = state.next_card_id;
    state.next_card_id += 1;
    state.combat.hand.push(Card { id, kind });
    game.dispatch(Command::PlayCard { id, target }).unwrap();
}

fn expansion_battle() -> Game {
    let mut game = Game::new("avenger", 8).unwrap();
    game.dispatch(Command::SelectNode {
        id: game.available_nodes()[0],
    })
    .unwrap();
    assert_eq!(game.phase, RunPhase::Combat);
    game
}

#[test]
fn conditional_cards_use_the_current_board_and_leave_blocked_plays_unspent() {
    use crate::battle::PieceClass;
    use CardKind::*;
    let mut game = expansion_battle();
    game.battle.set_mana(0).unwrap();
    game.card_state_mut().unwrap().combat.hand = [Anarchist, Elitist, StandInHeaven, SupplySupport]
        .into_iter()
        .enumerate()
        .map(|(index, kind)| Card {
            id: 100 + index as u32,
            kind,
        })
        .collect();
    for (id, target) in [(100, Some(5)), (101, None), (102, None)] {
        let card = game
            .snapshot()
            .hand
            .into_iter()
            .find(|c| c.id == id)
            .unwrap();
        assert!(card.disabled_reason.is_some());
        assert!(game.dispatch(Command::PlayCard { id, target }).is_err());
    }
    assert_eq!((game.card_state().unwrap().combat.hand.len(), game.battle.mana().unwrap()), (4, 0));

    game.ammo = Some(7);
    game.dispatch(Command::PlayCard {
        id: 103,
        target: None,
    })
    .unwrap();
    assert_eq!((game.ammo, game.battle.mana().unwrap()), (Some(9), 0));

    for (class, id, target) in [
        (PieceClass::Pawn, 100, Some(5)),
        (PieceClass::Minor, 101, None),
        (PieceClass::Major, 102, None),
    ] {
        let ids: Vec<_> = game
            .battle
            .board
            .cells()
            .iter()
            .flatten()
            .filter(|p| p.owner == PLAYER && game.battle.piece_class(p.id) == class)
            .map(|p| p.id)
            .collect();
        game.battle.force_remove(&ids).unwrap();
        let card = game
            .snapshot()
            .hand
            .into_iter()
            .find(|c| c.id == id)
            .unwrap();
        assert_eq!(card.disabled_reason, None);
        if id == 100 {
            assert!(card.targets.contains(&5));
            assert!(!card.targets.contains(&game.battle.royal_id));
        }
        let hand_before = game.card_state().unwrap().combat.hand.len();
        game.dispatch(Command::PlayCard { id, target }).unwrap();
        assert_eq!(
            game.card_state().unwrap().combat.hand.len(),
            hand_before - 1 + if id == 101 { 3 } else { 0 }
        );
    }
    assert_eq!(game.battle.mana().unwrap(), 3);
    assert_eq!(game.battle.stats(5).move_rights, 1);
}

#[test]
fn excitement_grants_one_right_per_increase_and_can_be_cleared() {
    use CardKind::*;
    let mut game = expansion_battle();
    game.battle.set_mana(20).unwrap();
    let id = 9;
    let play = play_test_card;
    play(&mut game, Adrenaline, Some(id));
    play(&mut game, Adrenaline, Some(id));
    play(&mut game, Gambeson, Some(id));
    assert_eq!(game.battle.stats(id).health, 2);
    assert_eq!(game.battle.stats(id).max_health, 2);
    assert_eq!(game.battle.stats(id).move_rights, 0);
    play(&mut game, SwapStats, Some(id));
    play(&mut game, Anaerobics, Some(id));
    play(&mut game, Steroids, Some(id));
    play(&mut game, AllArmed, None);
    assert_eq!(game.battle.stats(id).attack, 9);
    assert_eq!(game.battle.stats(id).move_rights, 4);
    assert!(game.battle.status(id).excited);

    play(&mut game, NerveSeverance, Some(id));
    assert_eq!(game.battle.stats(id).attack, 0);
    assert_eq!(game.battle.stats(id).move_rights, 4);
    play(&mut game, Scp500, Some(id));
    assert!(!game.battle.status(id).excited);
    play(&mut game, Anaerobics, Some(id));
    assert_eq!(game.battle.stats(id).move_rights, 4);
    game.dispatch(Command::EndTurn).unwrap();
    assert_eq!(game.battle.stats(id).attack, 1);
}

#[test]
fn ice_cream_carries_the_selected_stat_across_battles_by_roster_id() {
    for (relic, expected) in [
        (None, (1, 1, 1)),
        (Some(Relic::StrawberryIceCream), (3, 5, 1)),
        (Some(Relic::BlueberryIceCream), (1, 1, 6)),
    ] {
        let mut game = expansion_battle();
        game.relics.extend(relic);
        game.battle.set_mana(1).unwrap();
        let (ally, enemy) = (9, game.battle.royal_id);
        game.battle.set_health(ally, 3, 5);
        game.battle.set_attack(ally, 6);
        play_test_card(&mut game, CardKind::Steroids, Some(ally));
        game.battle.set_health(enemy, 7, 7);
        game.battle.set_attack(enemy, 10);
        game.battle.force_remove(&[enemy]).unwrap();
        game.check_finish().unwrap();
        assert_eq!(game.phase, RunPhase::Reward);
        let next = game
            .snapshot()
            .next_battle_pieces
            .into_iter()
            .find(|p| p.id == ally)
            .unwrap();
        assert_eq!(
            (next.stats.health, next.stats.max_health, next.stats.attack),
            expected
        );
        game.start_battle().unwrap();
        let stats = game.battle.stats(ally);
        assert_eq!((stats.health, stats.max_health, stats.attack), expected);
        assert_eq!(
            (
                game.battle.stats(enemy).health,
                game.battle.stats(enemy).attack
            ),
            (1, 1)
        );
    }
}

#[test]
fn ppongtta_requires_a_living_target_and_keeps_its_rights_on_each_battle() {
    let mut game = Game::new("avenger", 8).unwrap();
    let node = game.available_nodes()[0];
    let original_kind = game.map.nodes[node].kind;
    game.map.nodes[node].kind = NodeKind::Treasure;
    game.map.nodes[node].relic = Some(Relic::PpongttaIceCream);
    game.dispatch(Command::SelectNode { id: node }).unwrap();
    game.dispatch(Command::ClaimTreasure).unwrap();
    assert_eq!(game.snapshot().ppongtta_options.len(), 16);
    assert!(game
        .dispatch(Command::SelectNode {
            id: game.available_nodes()[0]
        })
        .is_err());
    assert!(game
        .dispatch(Command::ChoosePpongttaPiece {
            id: game.battle.royal_id
        })
        .is_err());
    game.dispatch(Command::ChoosePpongttaPiece { id: 9 })
        .unwrap();
    assert!(game.snapshot().ppongtta_options.is_empty());
    assert!(game
        .dispatch(Command::ChoosePpongttaPiece { id: 10 })
        .is_err());
    game.map.nodes[node].kind = original_kind;

    for _ in 0..2 {
        game.start_battle().unwrap();
        assert_eq!(game.battle.stats(9).move_rights, 0);
        game.battle.grant_move_rights(9, 2).unwrap();
        game.battle.grant_move_rights(10, 2).unwrap();
        game.dispatch(Command::EndTurn).unwrap();
        assert_eq!(game.battle.stats(9).move_rights, 2);
        assert_eq!(game.battle.stats(10).move_rights, 0);
        game.battle.force_remove(&[game.battle.royal_id]).unwrap();
        game.check_finish().unwrap();
    }
}

#[test]
fn a_rank_summon_does_not_require_permanent_homes() {
    let mut game = Game::new("avenger", 8).unwrap();
    game.relics.push(Relic::PalaceFamily);
    game.dispatch(Command::SelectNode {
        id: game.available_nodes()[0],
    })
    .unwrap();

    let mut roster = game.battle.outcome();
    let occupied_homes: HashSet<_> = roster.iter().map(|piece| piece.origin).collect();
    let vacancies = (0..64).map(|cell| Position::new(cell % 8, cell / 8));
    roster.extend(
        vacancies
            .filter(|origin| !occupied_homes.contains(origin))
            .take(64 - roster.len())
            .enumerate()
            .map(|(index, origin)| PlayerPiece {
                id: 1_000 + index as u32,
                kind: PAWN,
                origin,
                position: None,
                moved: false,
                upgrades: vec![],
                persistent: BTreeMap::new(),
            }),
    );
    game.battle = Battle::new(BattleStart {
        players: roster,
        encounter: encounter(0),
    })
    .unwrap();
    game.battle.configure_mana(game.configured_mana_policy().unwrap());
    game.card_state_mut().unwrap().combat.hand = vec![Card {
        id: 999,
        kind: CardKind::BabyRank,
    }];
    let target = game.snapshot().hand[0].targets[0];
    game.dispatch(Command::PlayCard {
        id: 999,
        target: Some(target),
    })
    .unwrap();
    assert_eq!(game.battle.player_pieces().len(), 64);
    assert_eq!(game.card_state().unwrap().combat.discard[0].id, 999);
    assert_eq!(
        game.snapshot()
            .pieces
            .iter()
            .filter(|p| p.id >= 1_000_000)
            .count(),
        8
    );
}

fn event_game(seed: u32) -> Game {
    let mut g = Game::new("avenger", seed).unwrap();
    g.battle.phase = Phase::Finished;
    g.current_node = Some(0);
    g.map.nodes[0].kind = NodeKind::Event;
    g
}
#[test]
fn event_eligibility_repetition_and_seeded_choices() {
    let mut seen = HashSet::new();
    for seed in 0..200 {
        let mut g = event_game(seed);
        let mut same = g.clone();
        g.enter_random_event();
        same.enter_random_event();
        assert_eq!(
            serde_json::to_string(&g.snapshot().event).unwrap(),
            serde_json::to_string(&same.snapshot().event).unwrap()
        );
        let event = g.nodes.event.active.as_ref().unwrap();
        seen.insert(format!("{:?}", event.kind));
        assert!(event.choices.iter().any(|c| !c.disabled));
        let previous = event.kind;
        if previous == EventKind::LuckyDay {
            assert_eq!(event.choices.len(), 15);
            let kinds: HashSet<_> = event
                .choices
                .iter()
                .map(|c| c.card.as_ref().unwrap().kind)
                .collect();
            assert_eq!(kinds.len(), 15);
        }
        g.enter_random_event();
        assert_ne!(g.nodes.event.active.as_ref().unwrap().kind, previous);
        if previous == EventKind::Ambush {
            assert!(g.nodes.event.ambushed);
        }
        g.nodes.event.ambushed = true;
        g.card_state_mut().unwrap().deck.clear();
        let mut roster = g.battle.outcome();
        roster.retain(|p| p.id == g.battle.king_id);
        g.battle.replace_roster_at_rest(roster).unwrap();
        for _ in 0..12 {
            g.enter_random_event();
            assert!(!matches!(
                g.nodes.event.active.as_ref().unwrap().kind,
                EventKind::Ambush
                    | EventKind::Roulette
                    | EventKind::Disposal
                    | EventKind::RandomBurn
                    | EventKind::DoubleBurn
            ));
        }
    }
    assert_eq!(seen.len(), 10);
}

#[test]
fn new_orders_use_existing_move_rights_and_filter_targets() {
    use crate::battle::PieceClass;
    use CardKind::*;
    assert_eq!(BloodOffering.definition().cost, 0);
    assert_eq!(AbsoluteAuthority.definition().cost, 2);
    assert_eq!(AbsoluteAuthority.definition().rarity, Rarity::Epic);
    assert_eq!(AuthoritarianOrder.definition().cost, 1);
    assert_eq!(AuthoritarianOrder.definition().rarity, Rarity::Rare);
    assert!(content::cards::reward_pool("avenger").contains(&AbsoluteAuthority));
    assert!(content::cards::reward_pool("avenger").contains(&AuthoritarianOrder));
    let mut game = expansion_battle();
    game.battle.set_mana(4).unwrap();
    let all: HashSet<_> = game
        .battle
        .board
        .cells()
        .iter()
        .flatten()
        .map(|p| p.id)
        .collect();
    assert_eq!(
        (AbsoluteAuthority.definition().target_candidates)(&game.battle)
            .into_iter()
            .collect::<HashSet<_>>(),
        all
    );
    let restricted = (AuthoritarianOrder.definition().target_candidates)(&game.battle);
    assert!(!restricted.is_empty());
    for id in &restricted {
        let (_, piece) = game.battle.piece_position(*id).unwrap();
        assert_eq!(piece.owner, PLAYER);
        assert_ne!(game.battle.piece_class(*id), PieceClass::Major);
        assert!(!game.battle.is_royal_piece(*id));
    }
    let target = restricted[0];
    play_test_card(&mut game, AuthoritarianOrder, Some(target));
    play_test_card(&mut game, AuthoritarianOrder, Some(target));
    assert_eq!(game.battle.stats(target).move_rights, 2);
    let enemy = game.battle.royal_id;
    play_test_card(&mut game, AbsoluteAuthority, Some(enemy));
    assert_eq!(game.battle.stats(enemy).move_rights, 1);
}

#[test]
fn blood_offering_plays_with_zero_mana() {
    let mut game = expansion_battle();
    let id = (CardKind::BloodOffering.definition().target_candidates)(&game.battle)[0];
    let score = game.battle.piece_score(id) as u32;
    game.card_state_mut().unwrap().combat.hand = vec![Card {
        id: 999,
        kind: CardKind::BloodOffering,
    }];
    game.battle.set_mana(0).unwrap();
    game.dispatch(Command::PlayCard {
        id: 999,
        target: Some(id),
    })
    .unwrap();
    assert_eq!(game.battle.mana().unwrap(), score);
    assert!(game.card_state().unwrap().combat.hand.is_empty());
    assert!(game.card_state().unwrap().combat.discard.iter().any(|card| card.id == 999));
}

#[test]
fn legacy_blood_offering_cost_is_preserved_during_save_replay() {
    let mut game = expansion_battle();
    game.legacy_content = true;
    game.card_state_mut().unwrap().combat.hand = vec![
        Card {
            id: 998,
            kind: CardKind::Optimize,
        },
        Card {
            id: 999,
            kind: CardKind::BloodOffering,
        },
    ];
    game.battle.set_mana(3).unwrap();
    game.dispatch(Command::PlayCard {
        id: 998,
        target: None,
    })
    .unwrap();
    assert_eq!(game.card_state().unwrap().combat.cost_overrides.get(&999), Some(&1));
    let target = (CardKind::BloodOffering.definition().target_candidates)(&game.battle)[0];
    let score = game.battle.piece_score(target) as u32;
    game.dispatch(Command::PlayCard {
        id: 999,
        target: Some(target),
    })
    .unwrap();
    assert_eq!(game.battle.mana().unwrap(), 1 + score);
}

#[test]
fn upgrade_lineage_matches_only_traversed_branches_and_gun_formation() {
    use content::pieces::*;
    let mut roster = Battle::standard_roster();
    for piece in &mut roster {
        if piece.kind != KING {
            piece.position = None;
        }
    }
    let queen = roster.iter_mut().find(|p| p.kind == QUEEN).unwrap();
    queen.kind = MOVEMENT_GOD;
    queen.upgrades = vec!["bouncing".into(), "movement_god".into()];
    queen.position = Some(Position::new(3, 7));
    let qid = queen.id;
    let mut rooks: Vec<_> = roster.iter_mut().filter(|p| p.kind == ROOK).collect();
    let front = rooks[0].id;
    rooks[0].position = Some(Position::new(3, 5));
    rooks[1].position = Some(Position::new(3, 6));
    let battle = Battle::new(BattleStart {
        players: roster,
        encounter: encounter(0),
    })
    .unwrap();
    let queen = battle.piece_position(qid).unwrap().1;
    for kind in [QUEEN, BOUNCING_QUEEN, MOVEMENT_GOD] {
        assert!(battle.matches_kind(queen, kind));
    }
    assert!(!battle.matches_kind(queen, TEMPEST_QUEEN));
    assert!(!battle.matches_kind(queen, BOUNCING_TEMPEST_QUEEN));
    assert!(battle
        .gun_formations(PLAYER)
        .iter()
        .any(|formation| formation[0] == front));
    assert!((CardKind::AlekhineGun.definition().target_candidates)(&battle).contains(&front));
}

#[test]
fn rewards_and_shops_offer_distinct_registered_cards() {
    for seed in 0..40 {
        let mut game = Game::new("avenger", seed).unwrap();
        let rewards = (game.definition.rewards.offers)(&mut game);
        let kinds: Vec<_> = rewards
            .iter()
            .filter_map(|r| match r {
                Reward::Card(k) => Some(*k),
                _ => None,
            })
            .collect();
        assert!(!kinds.is_empty());
        assert_eq!(kinds.len(), rewards.len());
        assert!(kinds
            .iter()
            .all(|k| content::cards::reward_pool("avenger").contains(k)));
        assert_eq!(
            kinds.iter().copied().collect::<HashSet<_>>().len(),
            kinds.len()
        );
        game.generate_shop_offers();
        let (offers, _) = game.legacy_card_shop();
        assert!(!offers.is_empty());
        assert!(offers
            .iter()
            .all(|k| content::cards::reward_pool("avenger").contains(k)));
        assert_eq!(
            offers
                .iter()
                .copied()
                .collect::<HashSet<_>>()
                .len(),
            offers.len()
        );
    }
}

#[test]
fn event_burns_remove_instances_without_changing_shop_price() {
    for kind in [
        EventKind::Disposal,
        EventKind::RandomBurn,
        EventKind::DoubleBurn,
    ] {
        let mut game = (0..200)
            .map(event_game)
            .find(|candidate| {
                let mut candidate = candidate.clone();
                candidate.enter_random_event();
                candidate.nodes.event.active.as_ref().unwrap().kind == kind
            })
            .unwrap();
        let first = game.card_state().unwrap().deck[0].clone();
        game.card_state_mut().unwrap().deck.push(first);
        game.card_state_mut().unwrap().deck.last_mut().unwrap().id = 999;
        let count = game.card_state().unwrap().deck.len();
        let price = game.next_burn_cost();
        game.card_state_mut().unwrap().combat.hand = game.card_state().unwrap().deck.clone();
        game.card_state_mut().unwrap().combat.draw = game.card_state().unwrap().deck.clone();
        game.card_state_mut().unwrap().combat.discard = game.card_state().unwrap().deck.clone();
        game.card_state_mut().unwrap().combat.exhausted = game.card_state().unwrap().deck.clone();
        let before: HashSet<_> = game.card_state().unwrap().deck.iter().map(|card| card.id).collect();
        game.enter_random_event();
        assert_eq!(game.nodes.event.active.as_ref().unwrap().kind, kind);
        if kind == EventKind::DoubleBurn {
            let ids: Vec<_> = game
                .nodes.event
                .active
                .as_ref()
                .unwrap()
                .choices
                .iter()
                .take(2)
                .map(|c| c.id.clone())
                .collect();
            game.test_choose_event(&ids[0], None).unwrap();
            let partial = game.snapshot().event.unwrap();
            assert_eq!(partial.stage, EventStage::Choosing);
            let progress = partial.burn.unwrap();
            assert_eq!(progress.remaining, 1);
            assert_eq!(progress.selected[0].id.to_string(), ids[0]);
            assert_eq!(game.card_state().unwrap().deck.len(), count);
            assert!(game.test_choose_event(&ids[0], None).is_err());
            game.test_choose_event(&ids[1], None).unwrap();
            assert_eq!(game.card_state().unwrap().deck.len(), count - 2);
        } else {
            if kind == EventKind::Disposal {
                game.test_choose_event("999", None).unwrap();
            } else {
                let event = game.snapshot().event.unwrap();
                let Some(EventEntryDraw::CardBurn {
                    candidates,
                    selected: Some(card),
                }) = event.entry_draw
                else {
                    panic!("the random burn should retain its candidates and selected instance");
                };
                assert_eq!(
                    candidates
                        .iter()
                        .map(|card| card.id)
                        .collect::<HashSet<_>>(),
                    before
                );
                assert!(
                    matches!(event.result.unwrap().effects.as_slice(), [EventEffect::CardBurn { card: burned }] if burned.id == card.id)
                );
            }
            assert_eq!(game.card_state().unwrap().deck.len(), count - 1);
        }
        assert_eq!(game.next_burn_cost(), price);
        let event = game.snapshot().event.unwrap();
        assert_eq!(event.stage, EventStage::Resolved);
        let after: HashSet<_> = game.card_state().unwrap().deck.iter().map(|card| card.id).collect();
        let effects = event.result.unwrap().effects;
        assert_eq!(effects.len(), before.difference(&after).count());
        assert!(effects.iter().all(|effect| matches!(
            effect, EventEffect::CardBurn { card } if before.contains(&card.id) && !after.contains(&card.id)
        )));
        if kind == EventKind::Disposal {
            assert!(!after.contains(&999));
        }
        for id in before.difference(&after) {
            for pile in [
                &game.card_state().unwrap().combat.hand,
                &game.card_state().unwrap().combat.draw,
                &game.card_state().unwrap().combat.discard,
                &game.card_state().unwrap().combat.exhausted,
            ] {
                assert!(!pile.iter().any(|card| card.id == *id));
            }
        }
    }
}

#[test]
fn double_burn_accepts_a_single_remaining_card() {
    let mut game = (0..200)
        .map(event_game)
        .find(|candidate| {
            let mut candidate = candidate.clone();
            candidate.enter_random_event();
            candidate.nodes.event.active.as_ref().unwrap().kind == EventKind::DoubleBurn
        })
        .unwrap();
    game.card_state_mut().unwrap().deck.truncate(1);
    let id = game.card_state().unwrap().deck[0].id.to_string();
    game.enter_random_event();
    assert_eq!(
        game.nodes.event.active.as_ref().unwrap().kind,
        EventKind::DoubleBurn
    );
    game.test_choose_event(&id, None).unwrap();
    assert!(game.card_state().unwrap().deck.is_empty());
    assert_eq!(game.next_burn_cost(), 100);
}
#[test]
fn events_present_results_and_grant_only_one_selected_card() {
    let mut count = 0;
    for seed in 0..100 {
        let mut g = event_game(seed);
        g.enter_random_event();
        if g.nodes.event.active.as_ref().unwrap().kind != EventKind::LuckyDay {
            continue;
        }
        let before = g.card_state().unwrap().deck.len();
        let selected = g.nodes.event.active.as_ref().unwrap().choices[7]
            .card
            .as_ref()
            .unwrap()
            .kind;
        g.test_choose_event("7", None).unwrap();
        assert_eq!(g.card_state().unwrap().deck.len(), before + 1);
        assert_eq!(g.card_state().unwrap().deck.last().unwrap().kind, selected);
        assert!(g.nodes.event.active.as_ref().unwrap().result.is_some());
        assert_eq!(g.phase, RunPhase::Event);
        assert!(g.test_choose_event("7", None).is_err());
        g.test_choose_event("continue", None).unwrap();
        assert_eq!(g.phase, RunPhase::Map);
        count += 1;
    }
    assert!(count > 0);
}
#[test]
fn event_losses_are_persistent_and_next_battle_penalty_is_once() {
    let mut checked = false;
    for seed in 0..100 {
        let mut g = event_game(seed);
        g.enter_random_event();
        if g.nodes.event.active.as_ref().unwrap().kind != EventKind::UnluckyDay {
            continue;
        }
        let before = g.battle.mana().unwrap();
        assert!(g.test_choose_event("gold", None).is_err());
        assert_eq!(before, g.battle.mana().unwrap());
        g.test_choose_event("penalty", None).unwrap();
        g.test_choose_event("continue", None).unwrap();
        g.map.nodes[0].encounter = Some(0);
        g.relics.push(Relic::Sugar);
        g.start_battle().unwrap();
        assert_eq!(g.battle.mana().unwrap(), 3);
        assert_eq!(g.card_state().unwrap().combat.hand.len(), 4);
        assert!(!g.nodes.event.next_battle_penalty);
        checked = true;
        break;
    }
    assert!(checked);
}
#[test]
fn ambush_does_not_advance_floor_or_unlock_boss_and_rewards_epic_plus() {
    for (floor, route) in [
        (1, CampaignRoute::ThreeFloors),
        (2, CampaignRoute::ThreeFloors),
        (3, CampaignRoute::ThreeFloors),
        (3, CampaignRoute::Legacy),
    ] {
        let mut g = (0..200)
            .find_map(|seed| {
                let mut candidate = event_game(seed);
                candidate.floor = floor;
                candidate.campaign_route = route;
                candidate.enter_random_event();
                (candidate.nodes.event.active.as_ref().unwrap().kind == EventKind::Ambush)
                    .then_some(candidate)
            })
            .expect("ambush not sampled");
        let preview = g.snapshot().event.unwrap();
        let battle = preview.battle.unwrap();
        assert_eq!(preview.stage, EventStage::Choosing);
        assert!(preview
            .choices
            .iter()
            .any(|c| c.id == "bypass" && !c.disabled));
        let mut bypass = g.clone();
        bypass
            .test_choose_event("bypass", Some(preview.instance_id))
            .unwrap();
        assert_eq!(bypass.phase, RunPhase::Map);
        assert_eq!(bypass.completed, [0]);
        assert_eq!(bypass.gold, 0);
        assert!(bypass.reward_offers().is_empty());
        assert!(bypass.nodes.event.ambushed);
        assert!(!bypass.nodes.event.ambush_combat);
        assert_eq!(bypass.map.nodes[0].encounter, g.map.nodes[0].encounter);
        let bypassed = bypass.snapshot().event.unwrap();
        assert_eq!(bypassed.stage, EventStage::Completed);
        assert!(bypassed.result.unwrap().effects.is_empty());
        assert!(bypass
            .test_choose_event("fight", Some(preview.instance_id))
            .is_err());

        g.test_choose_event("fight", Some(preview.instance_id)).unwrap();
        let index = g.map.nodes[0].encounter.unwrap();
        assert_eq!(index, battle.index);
        assert_eq!(g.snapshot().event.unwrap().stage, EventStage::Resolved);
        match content::encounters::revised_floor(floor)
            .filter(|_| route == CampaignRoute::ThreeFloors)
        {
            Some(pool) => assert!(pool.elites.contains(&index)),
            None => assert_eq!(index, content::encounters::VANGUARD_BOSS),
        }
        let enemies: Vec<_> = g
            .battle
            .board
            .cells()
            .iter()
            .flatten()
            .filter(|p| p.owner == ENEMY)
            .map(|p| p.id)
            .collect();
        assert!(enemies
            .iter()
            .all(|&id| g.battle.status(id).arbiter == (floor == 2)));
        g.battle.force_remove(&enemies).unwrap();
        g.check_finish().unwrap();
        assert_eq!(g.gold, battle.victory_gold);
        assert_eq!(g.gold, 45);
        assert_eq!(g.bosses_defeated, 0);
        assert!(g
            .reward_offers()
            .iter()
            .all(|offer| matches!(offer.reward, Reward::Card(k) if k.definition().rarity >= Rarity::Epic)));
        g.dispatch(Command::ContinueReward).unwrap();
        assert_eq!(g.snapshot().event.unwrap().stage, EventStage::Completed);
        assert_eq!(g.floor, floor);
        assert_eq!(g.phase, RunPhase::Map);
    }
}

#[test]
fn boss_rewards_only_offer_legendary_cards() {
    let mut g = Game::new("avenger", 123).unwrap();
    g.current_node = Some(0);
    g.map.nodes[0].kind = NodeKind::Boss;
    for _ in 0..8 {
        let rewards = (g.definition.rewards.offers)(&mut g);
        assert!(!rewards.is_empty());
        assert!(rewards.iter()
            .all(|r| matches!(r,Reward::Card(k) if k.definition().rarity==Rarity::Legendary)));
    }
}
#[test]
fn last_formation_and_nonstacking_mana_relics() {
    let mut g = Game::new("avenger", 2).unwrap();
    g.relics.extend([
        Relic::PalaceFamily,
        Relic::AlekhineMuzzle,
        Relic::DevilSugar,
        Relic::Sugar,
    ]);
    g.dispatch(Command::SelectNode {
        id: g.available_nodes()[0],
    })
    .unwrap();
    assert_eq!(g.battle.mana().unwrap(), 4);
    assert_eq!(
        g.battle
            .board
            .cells()
            .iter()
            .flatten()
            .filter(|p| p.owner == PLAYER)
            .count(),
        15
    );
    for p in g
        .battle
        .player_pieces()
        .iter()
        .filter(|p| p.position.is_some())
    {
        assert_eq!(p.position, Relic::AlekhineMuzzle.position(p.id));
    }
}
#[test]
fn ordinary_encounters_have_major_defense_and_no_unassisted_opening_royal_capture() {
    for floor in 1..=4 {
        for &index in content::encounters::floor_normals(floor) {
            let players = Battle::standard_roster();
            let positions: Vec<_> = players.iter().filter_map(|p| p.position).collect();
            let mut encounter = content::encounter(index);
            content::endless::defend_normal(&mut encounter, &positions);
            assert!(encounter.enemies.iter().any(|p| p.id != encounter.royal_id
                && crate::battle::classification(p.kind).0 == crate::battle::PieceClass::Major));
            let b = Battle::new(BattleStart { players, encounter }).unwrap();
            let royal = b.piece_position(b.royal_id).unwrap().0;
            for p in b.player_pieces() {
                if let Some(at) = p.position {
                    assert!(b
                        .legal_actions(at)
                        .unwrap()
                        .iter()
                        .all(|a| a.steps().all(|s| s.take != royal)));
                }
            }
        }
    }
}

#[test]
fn omnipotence_is_active_before_entry_death_thresholds() {
    let mut g = Game::new("avenger", 33).unwrap();
    g.battle.phase = Phase::Finished;
    g.relics.push(Relic::Omnipotence);
    let mut roster = g.battle.outcome();
    let royal = roster
        .iter_mut()
        .find(|p| p.id == g.battle.king_id)
        .unwrap();
    royal.persistent.insert("death_threshold".into(), 1);
    g.battle.replace_roster_at_rest(roster).unwrap();
    g.dispatch(Command::SelectNode {
        id: g.available_nodes()[0],
    })
    .unwrap();
    assert_eq!(g.phase, RunPhase::Combat);
    assert_eq!(g.battle.enemy_racing_goal, Some(7));
    assert!(g.battle.piece_position(g.battle.king_id).is_none());
}


impl Game {
    fn test_choose_event(&mut self, choice: &str, instance_id: Option<u32>) -> Result<(), String> {
        self.dispatch(Command::EventChoice { choice: choice.into(), instance_id })
    }
}
