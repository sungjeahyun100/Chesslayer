use super::*;

fn expansion_battle() -> Game {
    let mut game = Game::new(8).unwrap();
    game.dispatch(Command::SelectNode {
        id: game.available_nodes()[0],
    })
    .unwrap();
    assert_eq!(game.phase, RunPhase::Combat);
    game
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
        game.battle.set_mana(4).unwrap();
        let (ally, enemy) = (4, game.battle.royal_id);
        game.battle.set_health(ally, 3, 5);
        game.battle.set_attack(ally, 6);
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
}

#[test]
fn last_formation_and_nonstacking_mana_relics() {
    let mut g = Game::new(2).unwrap();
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
        1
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
            content::encounters::defend_normal(&mut encounter, &positions);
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
    let mut g = Game::new(33).unwrap();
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
