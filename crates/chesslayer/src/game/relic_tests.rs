use super::expedition_tests::{assert_rejected, movement};
use super::*;

fn round_trip(game: &Game) -> Game {
    let save = game.export_state();
    let json = serde_json::to_string(&save).unwrap();
    let restored = Game::restore_state(GameSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(restored.export_state(), save);
    restored
}

#[test]
fn ambush_choice_survives_save_and_does_not_replace_the_quiet_move() {
    let mut game = Game::new(41).unwrap();
    game.grant_relic(Relic::IrregularAmbush);
    game.debug_enter_node(NodeKind::Combat, Some(3)).unwrap();
    // Qd1-d5, c7-c5. Both Qc6 and the ambush of c5 land on c6.
    let (from, to, victim) = (27, 18, 26);
    game.dispatch(movement(59, from)).unwrap();
    game.dispatch(Command::EndTurn).unwrap();
    let index = game
        .battle
        .legal_actions(Position::new(2, 1))
        .unwrap()
        .iter()
        .position(|a| battle_cell(a.first.move_to) == victim)
        .unwrap();
    game.dispatch(Command::EnemyStepSelected {
        from: Some(10),
        index: Some(index),
    })
    .unwrap();

    let mut restored = round_trip(&game);
    let moves: Vec<_> = restored
        .snapshot()
        .moves
        .into_iter()
        .filter(|m| m.from == from && m.to == to)
        .collect();
    assert_eq!(moves.len(), 2);
    assert!(moves
        .iter()
        .any(|m| m.ambush_target.is_none() && m.ambush_label.is_none()));
    assert!(moves.iter().any(|m| m.ambush_target == Some(victim)
        && m.ambush_label
            .as_deref()
            .is_some_and(|text| text.contains("c5"))));
    assert_rejected(
        &mut restored,
        Command::Ambush {
            from,
            to,
            victim: 4,
        },
    );

    let mut quiet = game.clone();
    quiet.dispatch(movement(from, to)).unwrap();
    assert!(quiet.capture_records().is_empty());
    assert_eq!(quiet.battle.mana(), Some(1));

    let before = game.export_state();
    for run in [&mut game, &mut restored] {
        run.dispatch(Command::Ambush { from, to, victim }).unwrap();
        assert_eq!(run.capture_records().len(), 1);
        assert_eq!(run.capture_records()[0].victim_kind, PAWN);
        assert_eq!(run.battle.mana(), Some(3));
    }
    assert_eq!(game.export_state(), restored.export_state());
    restored.dispatch(Command::UndoBattleAction).unwrap();
    assert_eq!(restored.export_state(), before);
}

#[test]
fn generated_elite_relic_is_claimable_once_after_restoring_the_reward() {
    let (seed, start, elite) = (0..64)
        .find_map(|seed| {
            let map = ActMap::generate(seed);
            map.starts().into_iter().find_map(|start| {
                map.nodes[start]
                    .next
                    .iter()
                    .copied()
                    .find(|&id| map.nodes[id].kind == NodeKind::Elite)
                    .map(|id| (seed, start, id))
            })
        })
        .unwrap();
    let mut game = Game::new(seed).unwrap();
    let relic = game.map.nodes[elite].relic.unwrap();
    assert!(content::relics::EXPEDITION_RELICS.contains(&relic));
    game.dispatch(Command::SelectNode { id: start }).unwrap();
    game.debug_finish_battle(PLAYER).unwrap();
    game.dispatch(Command::ContinueReward).unwrap();
    game.dispatch(Command::SelectNode { id: elite }).unwrap();
    game.debug_finish_battle(PLAYER).unwrap();

    let mut restored = round_trip(&game);
    let id = game
        .reward_offers()
        .iter()
        .find(|offer| offer.reward == Reward::Relic(relic))
        .unwrap()
        .id;
    for run in [&mut game, &mut restored] {
        run.dispatch(Command::ClaimRewardOffer { id }).unwrap();
        assert_eq!(run.relics, [relic]);
    }
    assert_eq!(game.export_state(), restored.export_state());
    assert_rejected(&mut restored, Command::ClaimRewardOffer { id });
}

#[test]
fn expedition_relic_pool_and_catalog_match_exact_19_relics() {
    let expected: HashSet<Relic> = [
        // Existing 11
        Relic::Sugar,
        Relic::DevilSugar,
        Relic::IceCream,
        Relic::FullyArmed,
        Relic::Pride,
        Relic::StrawberryIceCream,
        Relic::BlueberryIceCream,
        Relic::Reinforcement,
        Relic::SelfDefense,
        Relic::RecruitmentOffice,
        Relic::Initiative,
        // New 8
        Relic::AlekhineBattery,
        Relic::FrontlineLeap,
        Relic::IrregularAmbush,
        Relic::DesperationBanner,
        Relic::CellDivision,
        Relic::VanguardFrenzy,
        Relic::PhantomReinforcements,
        Relic::DressCode,
    ]
    .into_iter()
    .collect();

    let excluded = [
        Relic::GhostBoots,
        Relic::Haste,
        Relic::AlekhineMuzzle,
        Relic::PalaceFamily,
        Relic::Omnipotence,
        Relic::KingsIndian,
        Relic::QueensIndian,
        Relic::Hedgehog,
        Relic::CarnivalFlare,
        Relic::EmptyGoblet,
        Relic::TornMenu,
        Relic::LastPlate,
        Relic::GoldenTray,
        Relic::SmilingMask,
        Relic::EternalFeastBell,
        Relic::FireControl,
        Relic::BallisticComputer,
        Relic::ReconScope,
        Relic::Silencer,
        Relic::AmmunitionLine,
        Relic::GunMount,
    ];

    assert_eq!(content::relics::EXPEDITION_RELICS.len(), 19);
    assert_eq!(content::relics::CATALOG_RELICS.len(), 19);
    let pool_set: HashSet<Relic> = content::relics::EXPEDITION_RELICS.iter().copied().collect();
    let catalog_set: HashSet<Relic> = content::relics::CATALOG_RELICS.iter().copied().collect();
    assert_eq!(pool_set, expected);
    assert_eq!(catalog_set, expected);
    for relic in excluded {
        assert!(!pool_set.contains(&relic));
        assert!(!catalog_set.contains(&relic));
    }

    for seed in 0..64 {
        let map = ActMap::generate(seed);
        for node in map
            .nodes
            .iter()
            .filter(|node| matches!(node.kind, NodeKind::Treasure | NodeKind::Elite))
        {
            let relic = node.relic.expect("treasure/elite node must roll a relic");
            assert!(expected.contains(&relic));
            assert!(!excluded.contains(&relic));
        }
    }
}

fn find_clean_path_to_treasure() -> (u32, Vec<usize>) {
    for seed in 0..512 {
        let game = Game::new(seed).unwrap();
        let mut stack: Vec<Vec<usize>> = game.map.starts().into_iter().map(|id| vec![id]).collect();
        while let Some(path) = stack.pop() {
            let last = *path.last().unwrap();
            let node = &game.map.nodes[last];
            if node.kind == NodeKind::Treasure {
                return (seed, path);
            }
            for &next in &node.next {
                let next_node = &game.map.nodes[next];
                if !matches!(next_node.kind, NodeKind::Event | NodeKind::Boss) {
                    let mut extended = path.clone();
                    extended.push(next);
                    stack.push(extended);
                }
            }
        }
    }
    panic!("no clean path to treasure");
}

fn enter_treasure_via_clean_path() -> Game {
    let (seed, path) = find_clean_path_to_treasure();
    let mut game = Game::new(seed).unwrap();
    for &id in &path[..path.len() - 1] {
        let kind = game.map.nodes[id].kind;
        game.dispatch(Command::SelectNode { id }).unwrap();
        match kind {
            NodeKind::Combat | NodeKind::Elite | NodeKind::Boss => {
                game.debug_finish_battle(PLAYER).unwrap();
                game.dispatch(Command::ContinueReward).unwrap();
            }
            NodeKind::Rest => {
                game.dispatch(Command::RestSkip).unwrap();
            }
            NodeKind::Shop => {
                game.dispatch(Command::ShopLeave).unwrap();
            }
            other => panic!("unexpected node kind on clean path: {other:?}"),
        }
    }
    let treasure_id = *path.last().unwrap();
    game.dispatch(Command::SelectNode { id: treasure_id })
        .unwrap();
    game
}

#[test]
fn expedition_treasure_rolls_displays_claims_and_excludes_duplicates() {
    let mut game = enter_treasure_via_clean_path();
    assert_eq!(game.phase, RunPhase::Treasure);

    let snap = game.snapshot();
    let reward = snap.node_reward.expect("treasure reward must be present");
    assert!(content::relics::EXPEDITION_RELICS.contains(&reward.id));
    assert_eq!(reward.name, reward.id.name());
    assert_eq!(reward.description, reward.id.description());
    assert_eq!(reward.rarity, reward.id.rarity());
    assert_eq!(reward.status, None);

    let mut restored = round_trip(&game);
    for run in [&mut game, &mut restored] {
        run.dispatch(Command::ClaimTreasure).unwrap();
        assert_eq!(run.phase, RunPhase::Map);
        assert_eq!(run.relics, [reward.id]);
    }
    assert_eq!(game.export_state(), restored.export_state());

    // Duplicate exclusion when the player already owns the pre-assigned treasure relic.
    let (seed, path) = find_clean_path_to_treasure();
    let treasure_id = *path.last().unwrap();
    let mut dup = Game::new(seed).unwrap();
    let preassigned = dup.map.nodes[treasure_id].relic.unwrap();
    dup.grant_relic(preassigned);
    for &id in &path[..path.len() - 1] {
        let kind = dup.map.nodes[id].kind;
        dup.dispatch(Command::SelectNode { id }).unwrap();
        match kind {
            NodeKind::Combat | NodeKind::Elite | NodeKind::Boss => {
                dup.debug_finish_battle(PLAYER).unwrap();
                dup.dispatch(Command::ContinueReward).unwrap();
            }
            NodeKind::Rest => dup.dispatch(Command::RestSkip).unwrap(),
            NodeKind::Shop => dup.dispatch(Command::ShopLeave).unwrap(),
            other => panic!("unexpected node kind on clean path: {other:?}"),
        }
    }
    dup.dispatch(Command::SelectNode { id: treasure_id }).unwrap();
    let reward = dup.snapshot().node_reward.unwrap();
    assert_ne!(reward.id, preassigned);
    assert!(content::relics::EXPEDITION_RELICS.contains(&reward.id));
    assert_eq!(reward.status, None);
    dup.dispatch(Command::ClaimTreasure).unwrap();
    assert_eq!(dup.relics.len(), 2);
    assert!(dup.relics.contains(&preassigned));
    assert!(dup.relics.contains(&reward.id));

    // All-19-owned fallback awards +50 gold with status notice.
    let mut all_owned = Game::new(seed).unwrap();
    for &relic in content::relics::EXPEDITION_RELICS {
        all_owned.grant_relic(relic);
    }
    for &id in &path[..path.len() - 1] {
        let kind = all_owned.map.nodes[id].kind;
        all_owned.dispatch(Command::SelectNode { id }).unwrap();
        match kind {
            NodeKind::Combat | NodeKind::Elite | NodeKind::Boss => {
                all_owned.debug_finish_battle(PLAYER).unwrap();
                all_owned.dispatch(Command::ContinueReward).unwrap();
            }
            NodeKind::Rest => all_owned.dispatch(Command::RestSkip).unwrap(),
            NodeKind::Shop => all_owned.dispatch(Command::ShopLeave).unwrap(),
            other => panic!("unexpected node kind on clean path: {other:?}"),
        }
    }
    let gold_before = all_owned.gold;
    all_owned
        .dispatch(Command::SelectNode { id: treasure_id })
        .unwrap();
    let reward = all_owned.snapshot().node_reward.unwrap();
    assert!(reward.status.is_some());
    all_owned.dispatch(Command::ClaimTreasure).unwrap();
    assert_eq!(all_owned.relics.len(), 19);
    assert_eq!(all_owned.gold, gold_before + 50);

    // Forced debug entry rolls a valid relic and survives round-trip.
    let mut forced = Game::new(41).unwrap();
    forced.debug_enter_node(NodeKind::Treasure, None).unwrap();
    let forced_reward = forced.snapshot().node_reward.unwrap();
    assert!(content::relics::EXPEDITION_RELICS.contains(&forced_reward.id));
    let mut forced_restored = round_trip(&forced);
    for run in [&mut forced, &mut forced_restored] {
        run.dispatch(Command::ClaimTreasure).unwrap();
        assert_eq!(run.relics, [forced_reward.id]);
    }
    assert_eq!(forced.export_state(), forced_restored.export_state());
}

#[test]
fn elite_reward_rerolls_owned_relic_from_expedition_pool() {
    let (seed, start, elite) = (0..64)
        .find_map(|seed| {
            let map = ActMap::generate(seed);
            map.starts().into_iter().find_map(|start| {
                map.nodes[start]
                    .next
                    .iter()
                    .copied()
                    .find(|&id| map.nodes[id].kind == NodeKind::Elite)
                    .map(|id| (seed, start, id))
            })
        })
        .unwrap();
    let mut game = Game::new(seed).unwrap();
    let preassigned = game.map.nodes[elite].relic.unwrap();
    game.grant_relic(preassigned);
    game.dispatch(Command::SelectNode { id: start }).unwrap();
    game.debug_finish_battle(PLAYER).unwrap();
    game.dispatch(Command::ContinueReward).unwrap();
    game.dispatch(Command::SelectNode { id: elite }).unwrap();
    game.debug_finish_battle(PLAYER).unwrap();

    let offered = game
        .reward_offers()
        .iter()
        .find_map(|offer| match offer.reward {
            Reward::Relic(relic) => Some(relic),
            _ => None,
        })
        .expect("elite battle must offer a relic reward");
    assert_ne!(offered, preassigned);
    assert!(content::relics::EXPEDITION_RELICS.contains(&offered));
}

fn visual_state_of(game: &Game, relic: Relic) -> content::RelicVisualState {
    game.snapshot()
        .relics
        .into_iter()
        .find(|view| view.id == relic)
        .unwrap_or_else(|| panic!("relic missing from snapshot: {relic:?}"))
        .visual_state
}

#[test]
fn relic_visual_state_classifies_passive_active_and_inactive_in_snapshot() {
    use content::RelicVisualState::{Active, Inactive, Passive};

    let mut game = Game::new(41).unwrap();
    game.battle
        .replace_roster_at_rest(Battle::standard_roster())
        .unwrap();
    for relic in [
        Relic::Sugar,
        Relic::FullyArmed,
        Relic::Pride,
        Relic::SelfDefense,
        Relic::DressCode,
        Relic::Initiative,
        Relic::CellDivision,
        Relic::VanguardFrenzy,
        Relic::PhantomReinforcements,
        Relic::AlekhineBattery,
        Relic::FrontlineLeap,
    ] {
        game.grant_relic(relic);
    }
    game.debug_enter_node(NodeKind::Combat, Some(0)).unwrap();

    for relic in [
        Relic::Sugar,
        Relic::FullyArmed,
        Relic::Pride,
        Relic::SelfDefense,
    ] {
        assert_eq!(visual_state_of(&game, relic), Passive, "{relic:?}");
    }
    assert_eq!(visual_state_of(&game, Relic::DressCode), Inactive);
    assert_eq!(visual_state_of(&game, Relic::Initiative), Active);
    assert_eq!(visual_state_of(&game, Relic::CellDivision), Active);
    assert_eq!(visual_state_of(&game, Relic::VanguardFrenzy), Active);

    // PhantomReinforcements: Active when a1 is empty, Inactive when a1 is occupied by a non-free piece.
    assert_eq!(visual_state_of(&game, Relic::PhantomReinforcements), Inactive);
    let a1_piece = game.battle.board.piece_at(Position::new(0, 7)).unwrap().unwrap();
    game.battle.board.set_piece(Position::new(0, 7), None).unwrap();
    assert_eq!(visual_state_of(&game, Relic::PhantomReinforcements), Active);
    game.battle
        .board
        .set_piece(Position::new(0, 7), Some(a1_piece))
        .unwrap();
    assert_eq!(visual_state_of(&game, Relic::PhantomReinforcements), Inactive);

    // CellDivision & VanguardFrenzy are Active when pawns/frenzy marks are live.
    // Exhausted states (4 split pawns, cleared frenzy) are tested in battle::mechanics::relics::tests.

    // AlekhineBattery: move queen/rook to align with empty squares, then execute and verify Inactive.
    let mut battery = Game::new(41).unwrap();
    battery
        .battle
        .replace_roster_at_rest(Battle::standard_roster())
        .unwrap();
    battery.grant_relic(Relic::AlekhineBattery);
    battery.debug_enter_node(NodeKind::Combat, Some(0)).unwrap();
    assert_eq!(visual_state_of(&battery, Relic::AlekhineBattery), Inactive);
    // Clear d2 (cell 51) so d1 queen (cell 59) can align with a1 rook moved to d3 (cell 43).
    battery.battle.board.set_piece(Position::new(3, 6), None).unwrap();
    let rook = battery.battle.board.piece_at(Position::new(0, 7)).unwrap().unwrap();
    battery.battle.board.set_piece(Position::new(0, 7), None).unwrap();
    battery.battle.board.set_piece(Position::new(3, 5), Some(rook)).unwrap();
    assert_eq!(visual_state_of(&battery, Relic::AlekhineBattery), Active);
    battery
        .dispatch(Command::UseAbility {
            from: 43,
            ability: ActiveAbilityId::AlekhineBattery,
            targets: vec![59],
            copied_kind: None,
        })
        .unwrap();
    assert_eq!(visual_state_of(&battery, Relic::AlekhineBattery), Inactive);

    // FrontlineLeap: Active when a piece sits between two pawns and an empty square between two pawns exists; Inactive after 2 uses.
    let mut leap = Game::new(41).unwrap();
    leap.battle
        .replace_roster_at_rest(Battle::standard_roster())
        .unwrap();
    leap.grant_relic(Relic::FrontlineLeap);
    leap.debug_enter_node(NodeKind::Combat, Some(0)).unwrap();
    assert_eq!(visual_state_of(&leap, Relic::FrontlineLeap), Inactive);
    // Place rook at d3 (3,5) between pawns c3 (2,5) and e3 (4,5); leave g2 (6,6) empty between f2 (5,6) and h2 (7,6).
    let rook = leap.battle.board.piece_at(Position::new(0, 7)).unwrap().unwrap();
    leap.battle.board.set_piece(Position::new(0, 7), None).unwrap();
    leap.battle.board.set_piece(Position::new(3, 5), Some(rook)).unwrap();
    let c2 = leap.battle.board.piece_at(Position::new(2, 6)).unwrap().unwrap();
    let e2 = leap.battle.board.piece_at(Position::new(4, 6)).unwrap().unwrap();
    leap.battle.board.set_piece(Position::new(2, 6), None).unwrap();
    leap.battle.board.set_piece(Position::new(4, 6), None).unwrap();
    leap.battle.board.set_piece(Position::new(2, 5), Some(c2)).unwrap();
    leap.battle.board.set_piece(Position::new(4, 5), Some(e2)).unwrap();
    leap.battle.board.set_piece(Position::new(6, 6), None).unwrap();
    assert_eq!(visual_state_of(&leap, Relic::FrontlineLeap), Active);
    // Leap 1: d3 (43) -> g2 (54), Leap 2: g2 (54) -> d3 (43).
    leap.dispatch(Command::UseAbility {
        from: 43,
        ability: ActiveAbilityId::FrontlineLeap,
        targets: vec![54],
        copied_kind: None,
    })
    .unwrap();
    assert_eq!(visual_state_of(&leap, Relic::FrontlineLeap), Active);
    leap.dispatch(Command::UseAbility {
        from: 54,
        ability: ActiveAbilityId::FrontlineLeap,
        targets: vec![43],
        copied_kind: None,
    })
    .unwrap();
    assert_eq!(visual_state_of(&leap, Relic::FrontlineLeap), Inactive);

    // Initiative: becomes Inactive after a player capture succeeds.
    let mut init = Game::new(41).unwrap();
    init.battle
        .replace_roster_at_rest(Battle::standard_roster())
        .unwrap();
    init.grant_relic(Relic::Initiative);
    init.debug_enter_node(NodeKind::Combat, Some(0)).unwrap();
    assert_eq!(visual_state_of(&init, Relic::Initiative), Active);
    // Move an enemy pawn directly in front of white pawn e2 (4,6) -> d3 (3,5) so e2xd3 captures.
    let enemy_pawn = init.battle.board.piece_at(Position::new(3, 1)).unwrap().unwrap();
    init.battle.board.set_piece(Position::new(3, 1), None).unwrap();
    init.battle.board.set_piece(Position::new(3, 5), Some(enemy_pawn)).unwrap();
    init.dispatch(movement(52, 43)).unwrap();
    assert_eq!(visual_state_of(&init, Relic::Initiative), Inactive);

    // IrregularAmbush: Inactive initially -> Active when enemy moves 2+ squares adjacent to ally -> Inactive after EndTurn.
    let mut ambush = Game::new(41).unwrap();
    ambush.grant_relic(Relic::IrregularAmbush);
    ambush.debug_enter_node(NodeKind::Combat, Some(3)).unwrap();
    assert_eq!(visual_state_of(&ambush, Relic::IrregularAmbush), Inactive);
    ambush.dispatch(movement(59, 27)).unwrap();
    ambush.dispatch(Command::EndTurn).unwrap();
    let index = ambush
        .battle
        .legal_actions(Position::new(2, 1))
        .unwrap()
        .iter()
        .position(|a| battle_cell(a.first.move_to) == 26)
        .unwrap();
    ambush
        .dispatch(Command::EnemyStepSelected {
            from: Some(10),
            index: Some(index),
        })
        .unwrap();
    assert_eq!(visual_state_of(&ambush, Relic::IrregularAmbush), Active);
    ambush.dispatch(Command::EndTurn).unwrap();
    assert_eq!(visual_state_of(&ambush, Relic::IrregularAmbush), Inactive);
}

#[test]
fn pride_boosts_only_royals_and_sugar_recovers_after_restore() {
    for (sugar, mana) in [(Relic::Sugar, 5), (Relic::DevilSugar, 6)] {
        let mut game = Game::new(41).unwrap();
        game.battle
            .replace_roster_at_rest(Battle::standard_roster())
            .unwrap();
        game.grant_relic(Relic::Pride);
        game.grant_relic(sugar);
        game.debug_enter_node(NodeKind::Combat, Some(0)).unwrap();
        let allies: Vec<_> = game
            .battle
            .player_pieces()
            .iter()
            .filter(|p| p.position.is_some())
            .collect();
        assert_eq!(allies.len(), if sugar == Relic::Sugar { 16 } else { 15 });
        for p in allies {
            let stats = game.battle.stats(p.id);
            let expected = if game.battle.is_royal_piece(p.id) {
                2
            } else {
                1
            };
            assert_eq!(
                (stats.health, stats.max_health, stats.attack),
                (expected, expected, expected)
            );
        }
        assert_eq!(game.battle.mana(), Some(mana));
        let mut restored = round_trip(&game);
        for run in [&mut game, &mut restored] {
            run.battle.set_mana(0).unwrap();
            run.battle.end_turn().unwrap();
            run.battle.end_turn().unwrap();
            assert_eq!(run.battle.mana(), Some(mana));
        }
        assert_eq!(game.export_state(), restored.export_state());
    }
}
