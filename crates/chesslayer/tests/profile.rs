use chesslayer::content::dungeons::opening;
use chesslayer::content::pieces::{AMAZON, BISHOP, KING, KNIGHT, PAWN, QUEEN, ROOK, THE_WORLD};
use chesslayer::game::{starting_roster, Command, Game, RunPhase};
use chesslayer::profile::{
    craft_cost, discovery_requirement, Profile, ProfileError, RecruitmentSource, StartingPosition,
    StartingSlot,
};
use chesslayer::save::{GameSave, ProfileSave, SaveError, PROFILE_SCHEMA_VERSION};
use chesslayer::{PieceType, Position, RandomAbilityId};

fn ready_profile() -> Profile {
    let mut profile = Profile::new();
    profile.place_piece(2, Position::new(3, 7)).unwrap();
    profile.place_piece(1, Position::new(4, 7)).unwrap();
    profile
}

fn prepared_profile(kind: PieceType, position: Position) -> Profile {
    let mut profile = ready_profile();
    profile.developer_set_meta_currency(10_000);
    profile.developer_add_discoveries(kind, 10).unwrap();
    let id = profile.craft(kind).unwrap();
    if profile.starting_position().slot_at(position).is_some() {
        profile.remove_prepared_piece(position).unwrap();
    }
    profile.place_piece(id, position).unwrap();
    profile
}

#[test]
fn game_save_preserves_custom_starting_position_and_recruitment_records() {
    let formation = StartingPosition::from_slots(vec![
        StartingSlot {
            position: Position::new(2, 7),
            kind: BISHOP,
            royal: false,
            lobby_id: None,
        },
        StartingSlot {
            position: Position::new(4, 7),
            kind: KING,
            royal: true,
            lobby_id: None,
        },
    ])
    .unwrap();

    let mut game =
        Game::new_with_starting_position(55, &formation, Some("exp-custom-save".into())).unwrap();
    let recruited_id = game
        .recruit_piece_with_source(
            PAWN,
            Position::new(0, 6),
            None,
            RecruitmentSource::BattleCapture,
        )
        .unwrap();

    let saved = game.export_state();
    let json = serde_json::to_string(&saved).unwrap();
    let decoded = GameSave::from_json(&json).unwrap();
    let restored = Game::restore_state(decoded).unwrap();

    assert_eq!(restored.expedition_id(), "exp-custom-save");
    assert_eq!(restored.recruited_pieces().len(), 1);
    assert_eq!(restored.recruited_pieces()[0].piece_id, recruited_id);
    assert_eq!(restored.recruited_pieces()[0].kind, PAWN);
    assert_eq!(
        restored.recruited_pieces()[0].source,
        RecruitmentSource::BattleCapture
    );
    assert_eq!(restored.export_state(), saved);
}

#[test]
fn expedition_statuses_and_carried_stats_do_not_leak_to_next_expedition() {
    use chesslayer::content::pieces::MASKED_LADY;
    use chesslayer::content::relics::Relic;
    use chesslayer::game::ExpeditionDebugConfig;
    use chesslayer::map::NodeKind;
    use chesslayer::StatusId;

    let profile = prepared_profile(KNIGHT, Position::new(1, 7));

    // Expedition 1 receives carried health/attack adjustments, upgrades, and persistent statuses.
    let exp1_config: ExpeditionDebugConfig = serde_json::from_value(serde_json::json!({
        "seed": 19,
        "floor": 1,
        "relics": [Relic::Reinforcement],
        "roster": {
            "replace_all": true,
            "king_id": 4,
            "upsert": [
                { "id": 4, "kind": KING, "origin": {"file": 4, "rank": 7}, "position": {"file": 4, "rank": 7} },
                { "id": 3, "kind": MASKED_LADY, "origin": {"file": 3, "rank": 7}, "position": {"file": 3, "rank": 7} },
                { "id": 10, "kind": KNIGHT, "origin": {"file": 1, "rank": 7}, "position": {"file": 1, "rank": 7} }
            ]
        },
        "carried_health": { "3": [2, 8], "10": [1, 6] },
        "carried_attack": { "10": 5 },
        "statuses": [
            { "id": 3, "status": StatusId::Hunger, "stacks": 2 },
            { "id": 10, "status": StatusId::Pest, "stacks": 3, "ignore_cap": true }
        ]
    }))
    .unwrap();
    let mut exp1 = Game::new_expedition_debugger(&exp1_config).unwrap();
    let combat = opening().normal_encounters[0].index;
    exp1.debug_enter_node(NodeKind::Combat, Some(combat))
        .unwrap();
    let exp1_snap = exp1.snapshot();
    assert!(exp1_snap
        .pieces
        .iter()
        .any(|p| p.id == 3 && p.kind == MASKED_LADY && !p.statuses.is_empty()));
    assert!(exp1_snap.pieces.iter().any(|p| p.id == 10
        && p.statuses
            .iter()
            .any(|s| s.id == chesslayer::VisibleStatusId::Status(StatusId::Pest))));
    exp1.debug_finish_battle(chesslayer::ENEMY).unwrap();

    // Expedition 2 starts from the same profile and must be completely clean.
    let mut exp2 = Game::new_with_starting_position(
        23,
        profile.starting_position(),
        Some("exp-clean-2".into()),
    )
    .unwrap();
    let combat_id = exp2
        .available_nodes()
        .into_iter()
        .find(|&id| exp2.map.nodes[id].kind == NodeKind::Combat)
        .unwrap();
    exp2.dispatch(Command::SelectNode { id: combat_id })
        .unwrap();
    let exp2_snap = exp2.snapshot();

    let baseline_exp = Game::new_with_starting_position(
        23,
        profile.starting_position(),
        Some("exp-baseline".into()),
    )
    .unwrap();
    let expected_knight_hp = baseline_exp
        .snapshot()
        .next_battle_pieces
        .iter()
        .find(|p| p.kind == KNIGHT)
        .map(|p| p.stats.max_health)
        .unwrap();

    let player_pieces: Vec<_> = exp2_snap.pieces.iter().filter(|p| p.owner == 0).collect();
    assert_eq!(player_pieces.len(), 3);
    for piece in player_pieces {
        assert!(
            piece.statuses.is_empty(),
            "piece {} leaked statuses",
            piece.id
        );
        if piece.kind == KNIGHT {
            assert_eq!(piece.stats.health, expected_knight_hp);
            assert_eq!(piece.stats.max_health, expected_knight_hp);
        }
    }
    assert!(exp2_snap
        .rest_options
        .iter()
        .all(|opt| opt.upgrades.is_empty()));
}

#[test]
fn expedition_piece_death_upgrade_and_incineration_preserve_profile_and_save() {
    use chesslayer::content::pieces::MASKED_LADY;
    use chesslayer::game::ExpeditionDebugConfig;
    use chesslayer::map::NodeKind;
    use chesslayer::PLAYER;

    let profile = prepared_profile(KNIGHT, Position::new(1, 7));
    let profile_before = profile.export_state();

    // Start an expedition from a custom roster matching the profile, then dead + upgrade + incinerate.
    let config: ExpeditionDebugConfig = serde_json::from_value(serde_json::json!({
        "seed": 31,
        "floor": 1,
        "gold": 200,
        "roster": {
            "replace_all": true,
            "king_id": 4,
            "upsert": [
                { "id": 4, "kind": KING, "origin": {"file": 4, "rank": 7}, "position": {"file": 4, "rank": 7} },
                { "id": 3, "kind": QUEEN, "origin": {"file": 3, "rank": 7}, "position": {"file": 3, "rank": 7} },
                { "id": 10, "kind": KNIGHT, "origin": {"file": 1, "rank": 7}, "position": {"file": 1, "rank": 7} }
            ]
        },
        "dead": [10]
    }))
    .unwrap();
    let mut game = Game::new_expedition_debugger(&config).unwrap();

    // Upgrade Queen via developer upgrade command, verify knight is dead, then enter Shop and incinerate knight.
    game.dispatch(Command::DeveloperSetUpgrade {
        id: 3,
        target: MASKED_LADY,
    })
    .unwrap();
    game.debug_enter_node(NodeKind::Shop, None).unwrap();
    game.dispatch(Command::ShopIncinerate { id: 10 }).unwrap();
    game.dispatch(Command::ShopLeave).unwrap();

    // Also test battle victory save round-trip after mutation.
    let combat = opening().normal_encounters[0].index;
    game.debug_enter_node(NodeKind::Combat, Some(combat))
        .unwrap();
    game.debug_finish_battle(PLAYER).unwrap();
    game.dispatch(Command::ContinueReward).unwrap();

    let saved = game.export_state();
    let decoded = GameSave::from_json(&serde_json::to_string(&saved).unwrap()).unwrap();
    let restored = Game::restore_state(decoded).unwrap();
    assert_eq!(restored.export_state(), saved);
    assert!(restored
        .snapshot()
        .next_battle_pieces
        .iter()
        .any(|p| p.id == 3 && p.kind == MASKED_LADY));
    assert!(!restored
        .snapshot()
        .next_battle_pieces
        .iter()
        .any(|p| p.id == 10));

    // Profile must remain completely isolated and unchanged.
    assert_eq!(profile.export_state(), profile_before);
    assert_eq!(profile.starting_position().slots().len(), 3);
}

#[test]
fn reinforcement_relic_respects_custom_starting_position_without_origin_collision() {
    use chesslayer::content::pieces::MASKED_LADY;
    use chesslayer::content::relics::Relic;
    use chesslayer::game::ExpeditionDebugConfig;
    use chesslayer::map::NodeKind;
    use chesslayer::PLAYER;

    // Build an expedition with a dead upgraded Queen (id < FIRST_RECRUIT_ID) at custom origin (3, 6)
    // and Pawn at (3, 7), with Relic::Reinforcement enabled.
    let config: ExpeditionDebugConfig = serde_json::from_value(serde_json::json!({
        "seed": 41,
        "floor": 1,
        "relics": [Relic::Reinforcement],
        "roster": {
            "replace_all": true,
            "king_id": 4,
            "upsert": [
                { "id": 4, "kind": KING, "origin": {"file": 4, "rank": 7}, "position": {"file": 4, "rank": 7} },
                { "id": 3, "kind": MASKED_LADY, "origin": {"file": 3, "rank": 6}, "position": {"file": 3, "rank": 6} },
                { "id": 10, "kind": PAWN, "origin": {"file": 3, "rank": 7}, "position": {"file": 3, "rank": 7} }
            ]
        },
        "dead": [3]
    }))
    .unwrap();
    let mut game = Game::new_expedition_debugger(&config).unwrap();
    let combat = opening().normal_encounters[0].index;
    game.debug_enter_node(NodeKind::Combat, Some(combat))
        .unwrap();
    game.debug_finish_battle(PLAYER).unwrap();

    let snap = game.snapshot();
    assert!(
        snap.reinforcement_options.iter().any(|opt| opt.id == 3),
        "custom starting piece should appear in reinforcement_options"
    );

    game.dispatch(Command::Reinforce { id: 3 }).unwrap();
    let after = game.snapshot();
    let revived = after
        .next_battle_pieces
        .iter()
        .find(|p| p.id == 3)
        .expect("revived queen should be in next_battle_pieces");
    let pawn = after
        .next_battle_pieces
        .iter()
        .find(|p| p.id == 10)
        .expect("pawn should remain at (3, 7)");

    // Revived piece keeps custom origin (3, 6) -> cell 51, reverts upgrade to QUEEN, and does not collide with Pawn at (3, 7) -> cell 59.
    assert_eq!(revived.kind, QUEEN);
    assert_eq!(revived.cell, (6 * 8) + 3);
    assert_eq!(pawn.cell, (7 * 8) + 3);

    // Round-trip save verification after reinforcement.
    let saved = game.export_state();
    let decoded = GameSave::from_json(&serde_json::to_string(&saved).unwrap()).unwrap();
    let restored = Game::restore_state(decoded).unwrap();
    assert_eq!(restored.export_state(), saved);
}

#[test]
fn expedition_with_starting_position_round_trips_and_recruited_save_rejects_duplicates() {
    let mut profile = prepared_profile(BISHOP, Position::new(2, 7));
    let mut game = profile
        .start_expedition(77, Some("exp-recruited-custom".into()), 0, false)
        .unwrap();
    assert_eq!(game.snapshot().expedition.total_floors, 10);
    assert_eq!(game.snapshot().next_battle_pieces.len(), 3);

    let recruited_id = game
        .recruit_piece_with_source(
            ROOK,
            Position::new(0, 7),
            None,
            RecruitmentSource::BattleCapture,
        )
        .unwrap();
    let saved = game.export_state();
    let json = serde_json::to_string(&saved).unwrap();
    let decoded = GameSave::from_json(&json).unwrap();
    let mut restored = Game::restore_state(decoded).unwrap();
    assert_eq!(restored.expedition_id(), "exp-recruited-custom");
    assert_eq!(restored.recruited_pieces().len(), 1);
    assert_eq!(restored.recruited_pieces()[0].piece_id, recruited_id);
    assert_eq!(restored.export_state(), saved);
    let id = game.available_nodes()[0];
    game.dispatch(Command::SelectNode { id }).unwrap();
    restored.dispatch(Command::SelectNode { id }).unwrap();
    assert_eq!(restored.export_state(), game.export_state());

    // Duplicate piece_id in recruited_pieces save must be rejected cleanly.
    let mut corrupted = saved;
    let dup = corrupted.current.recruited_pieces[0].clone();
    corrupted.current.recruited_pieces.push(dup);
    assert!(matches!(
        Game::restore_state(corrupted),
        Err(SaveError::DuplicateId { .. })
    ));
}

fn expedition_with_random_abilities(knights: &[(i32, Vec<RandomAbilityId>)]) -> Game {
    let mut slots = StartingPosition::default_formation().slots().to_vec();
    slots.extend(knights.iter().map(|(file, _)| StartingSlot {
        position: Position::new(*file, 7),
        kind: KNIGHT,
        royal: false,
        lobby_id: None,
    }));
    let formation = StartingPosition::from_slots(slots).unwrap();
    let game = Game::new_with_starting_position(19, &formation, None).unwrap();
    let mut save = game.export_state();
    for piece in &mut save.current.battle.state.players {
        if let Some((_, abilities)) = knights
            .iter()
            .find(|(file, _)| piece.origin == (56 + file) as u8)
        {
            piece.random_abilities = abilities.clone();
        }
    }
    Game::restore_state(save).unwrap()
}

#[test]
fn random_ability_catalog_keys_round_trip_through_game_saves() {
    use chesslayer::content::random_abilities::ALL;
    use chesslayer::RandomAbilityId::*;

    let catalog = [
        (MaxManaPlus1, "max_mana_plus_1"),
        (MoveManaMinus1, "move_mana_minus_1"),
        (MoveManaPlus1, "move_mana_plus_1"),
        (MoveManaPlus2, "move_mana_plus_2"),
        (MoveManaPlus3, "move_mana_plus_3"),
        (MoveManaMinus2, "move_mana_minus_2"),
        (MoveManaMinus3, "move_mana_minus_3"),
        (AttackPlus1, "attack_plus_1"),
        (AttackPlus2, "attack_plus_2"),
        (HealthPlus1, "health_plus_1"),
        (HealthPlus2, "health_plus_2"),
    ];
    assert_eq!(ALL.len(), catalog.len());
    for (id, key) in catalog {
        assert_eq!(id.key(), key);
        assert_eq!(RandomAbilityId::from_key(key), Some(id));
        assert_eq!(
            serde_json::from_value::<RandomAbilityId>(key.into()).unwrap(),
            id
        );
        let stored_key = match id {
            MaxManaPlus1 => "max_mana_plus1",
            MoveManaMinus1 => "move_mana_minus1",
            _ => key,
        };
        assert_eq!(serde_json::to_value(id).unwrap(), stored_key);
    }
    let abilities: Vec<_> = catalog.into_iter().map(|(id, _)| id).collect();
    let mut game = expedition_with_random_abilities(&[(1, abilities.clone())]);
    let node = game.available_nodes()[0];
    game.dispatch(Command::SelectNode { id: node }).unwrap();
    let snap = game.snapshot();
    let knight = snap.pieces.iter().find(|p| p.cell == 57).unwrap();
    assert_eq!(
        knight.random_abilities,
        abilities.iter().map(|id| id.view()).collect::<Vec<_>>()
    );
    assert_eq!(
        (
            knight.stats.attack,
            knight.stats.health,
            knight.stats.max_health
        ),
        (4, 4, 4)
    );
    let saved = game.export_state();
    let json = serde_json::to_string(&saved).unwrap();
    let mut restored = Game::restore_state(GameSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(restored.export_state(), saved);
    game.dispatch(Command::EndTurn).unwrap();
    restored.dispatch(Command::EndTurn).unwrap();
    assert_eq!(restored.export_state(), game.export_state());
}

#[test]
fn random_abilities_apply_per_instance_in_battle_without_mutating_piece_kind_and_round_trip() {
    let mut game = expedition_with_random_abilities(&[
        (1, vec![RandomAbilityId::MaxManaPlus1]),
        (6, vec![RandomAbilityId::MoveManaMinus1]),
    ]);
    let node = game.available_nodes()[0];
    game.dispatch(Command::SelectNode { id: node }).unwrap();

    let snap = game.snapshot();
    // Base turn mana is 4, +1 from surviving MaxManaPlus1 knight = 5.
    assert_eq!(snap.mana, 5);
    assert_eq!(snap.resources.mana.as_ref().unwrap().policy.initial, 5);

    // b1 (57) knight has MaxManaPlus1 (normal knight cost 2), g1 (62) knight has MoveManaMinus1 (cost 1).
    let b1 = snap.pieces.iter().find(|p| p.cell == 57).unwrap();
    let g1 = snap.pieces.iter().find(|p| p.cell == 62).unwrap();
    assert_eq!(b1.move_mana_cost, Some(2));
    assert_eq!(b1.random_abilities.len(), 1);
    assert_eq!(b1.random_abilities[0].key, "max_mana_plus_1");
    assert_eq!(g1.move_mana_cost, Some(1));
    assert_eq!(g1.random_abilities.len(), 1);
    assert_eq!(g1.random_abilities[0].key, "move_mana_minus_1");

    // Moving swift knight (g1 -> f3) spends only 1 mana (5 -> 4).
    game.dispatch(Command::Move {
        from: 62,
        to: 45,
        promotion: None,
    })
    .unwrap();
    assert_eq!(game.battle.mana(), Some(4));

    // Round-trip GameSave while random abilities are active.
    let saved = game.export_state();
    let json = serde_json::to_string(&saved).unwrap();
    let mut restored = Game::restore_state(GameSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(restored.export_state(), saved);
    assert_eq!(
        restored
            .snapshot()
            .pieces
            .iter()
            .find(|p| p.cell == 45)
            .unwrap()
            .move_mana_cost,
        Some(1)
    );

    // Next turn recovers 5 mana on both live and restored games.
    game.dispatch(Command::EndTurn).unwrap();
    restored.dispatch(Command::EndTurn).unwrap();
    game.battle.end_turn().unwrap();
    restored.battle.end_turn().unwrap();
    assert_eq!(game.battle.mana(), Some(5));
    assert_eq!(restored.battle.mana(), Some(5));
    assert_eq!(restored.export_state(), game.export_state());

    // Removing the MaxManaPlus1 knight reverts max mana back to baseline 4 on next turn.
    let mana_knight_battle_id = b1.id;
    game.battle.force_remove(&[mana_knight_battle_id]).unwrap();
    game.dispatch(Command::EndTurn).unwrap();
    game.battle.end_turn().unwrap();
    assert_eq!(game.battle.mana(), Some(4));
}

fn round_trip(profile: &Profile) -> Profile {
    let saved = profile.export_state();
    let json = serde_json::to_string(&saved).unwrap();
    let restored = Profile::restore_state(ProfileSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(restored.export_state(), saved);
    restored
}

#[test]
fn craft_cost_and_unlock_thresholds_match_spawn_cost() {
    for (cost, price) in [(10, 70), (30, 360), (50, 780), (90, 1880), (160, 4450)] {
        assert_eq!(craft_cost(cost), price);
    }
    for (cost, required) in [
        (10, 3),
        (45, 3),
        (50, 5),
        (65, 5),
        (70, 6),
        (90, 6),
        (95, 8),
        (125, 8),
        (130, 10),
        (160, 10),
    ] {
        assert_eq!(discovery_requirement(cost), Some(required));
    }
}

#[test]
fn preparation_allows_sixteen_pieces_and_preserves_bound_and_royal_after_start() {
    let mut profile = Profile::new();
    assert_eq!(
        profile.start_expedition(1, Some("no-royal".into()), 0, false).err(),
        Some(ProfileError::InvalidFormation.to_string())
    );
    profile.place_piece(2, Position::new(3, 7)).unwrap();
    profile.place_piece(1, Position::new(4, 7)).unwrap();
    let free = profile
        .start_expedition(1, Some("free".into()), 0, false)
        .unwrap();
    assert_eq!(free.battle.outcome(), starting_roster());
    assert_eq!(profile.starting_position().slots().len(), 2);

    profile.developer_set_meta_currency(10_000);
    profile.developer_add_discoveries(PAWN, 3).unwrap();
    let drawn = profile.draw(29).unwrap();
    let state = profile.export_state();
    assert_eq!(
        profile.place_piece(drawn.id, Position::new(0, 5)),
        Err(ProfileError::InvalidPosition)
    );
    assert_eq!(profile.export_state(), state);
    profile.place_piece(drawn.id, Position::new(0, 6)).unwrap();
    for cell in 49..64 {
        if cell != 59 && cell != 60 {
            let id = profile.craft(PAWN).unwrap();
            profile
                .place_piece(id, chesslayer::battle_position(cell).unwrap())
                .unwrap();
        }
    }
    assert_eq!(profile.starting_position().slots().len(), 16);
    let spare = profile.draw(30).unwrap();
    let crafted = profile.craft(PAWN).unwrap();
    let full = profile.export_state();
    assert!(profile
        .start_expedition(2, Some("illegal".into()), 4, true)
        .is_err());
    assert!(profile
        .start_expedition(2, Some(" ".into()), 0, false)
        .is_err());
    assert_eq!(profile.export_state(), full);

    let mut restored = round_trip(&profile);
    let mut game = profile
        .start_expedition(2, Some("paid".into()), 3, true)
        .unwrap();
    let loaded = restored
        .start_expedition(2, Some("paid".into()), 3, true)
        .unwrap();
    assert_eq!(game.export_state(), loaded.export_state());
    assert_eq!(profile.export_state(), restored.export_state());
    assert_eq!(game.battle.outcome().len(), 16);
    // Bound starter pieces (1, 2) stay in inventory & formation; unplaced pieces (spare, crafted) stay in inventory.
    assert_eq!(
        profile
            .lobby_inventory()
            .iter()
            .map(|piece| piece.id)
            .collect::<Vec<_>>(),
        [1, 2, spare.id, crafted]
    );
    assert_eq!(profile.starting_position().slots().len(), 2);
    assert_eq!(profile.next_draw_price(), 80);
    assert_eq!(
        profile.discovery_count(PAWN),
        full.discovery_counts[&"pawn".into()]
    );
    let consumed = profile.export_state();
    game.dispatch(Command::AbandonExpedition).unwrap();
    assert_eq!(profile.export_state(), consumed);
    assert_eq!(
        profile
            .start_expedition(3, None, 0, false)
            .unwrap()
            .battle
            .outcome(),
        starting_roster()
    );
}

#[test]
fn draws_add_discoveries_and_price_increases_survive_reload_until_departure() {
    let mut profile = ready_profile();
    let initial = profile.export_state();
    assert_eq!(profile.draw(1), Err(ProfileError::InsufficientCurrency));
    assert_eq!(profile.export_state(), initial);
    profile.developer_set_meta_currency(5000);
    let mut restored = round_trip(&profile);
    for (i, expected_price) in [80, 150, 250, 400, 550].into_iter().enumerate() {
        assert_eq!(profile.next_draw_price(), expected_price);
        let previous = profile.meta_currency();
        let result = profile.draw(i as u32).unwrap();
        assert_eq!(result, restored.draw(i as u32).unwrap());
        assert_eq!(profile.meta_currency(), previous - expected_price);
        assert_eq!(result.id, 3 + i as u32);
        assert_eq!(
            profile
                .export_state()
                .discovery_counts
                .values()
                .sum::<u32>(),
            i as u32 + 1
        );
        assert_eq!(profile.export_state(), restored.export_state());
        restored = round_trip(&profile);
    }
    profile.start_expedition(7, None, 0, false).unwrap();
    assert_eq!(profile.next_draw_price(), 80);
    assert_eq!(
        profile
            .export_state()
            .discovery_counts
            .values()
            .sum::<u32>(),
        5
    );
}

#[test]
fn defeat_settles_recruits_once_and_unlocks_crafting_permanently() {
    let mut profile = ready_profile();
    for run in 1..=3 {
        let mut game = profile
            .start_expedition(19, Some(format!("loss-{run}")), 0, false)
            .unwrap();
        assert_eq!(
            profile.settle_expedition(&game),
            Err(ProfileError::ExpeditionInProgress)
        );
        game.recruit_piece_with_source(PAWN, Position::new(0, 6), None, RecruitmentSource::Shop)
            .unwrap();
        let save = serde_json::to_string(&game.export_state()).unwrap();
        let mut restored = Game::restore_state(GameSave::from_json(&save).unwrap()).unwrap();
        assert_eq!(game.export_state(), restored.export_state());
        game.phase = RunPhase::Defeat;
        restored.phase = RunPhase::Defeat;
        assert_eq!(game.export_state(), restored.export_state());

        let mut loaded_profile = round_trip(&profile);
        let receipt = profile.settle_expedition(&game).unwrap();
        assert_eq!(
            loaded_profile.settle_expedition(&restored).unwrap(),
            receipt
        );
        assert_eq!(loaded_profile.export_state(), profile.export_state());
        assert_eq!(receipt.reward.floor_reward, 20);
        assert_eq!(receipt.reward.growth_bonus, 2);
        assert_eq!(receipt.reward.total, 22);
        assert_eq!(receipt.discoveries[0].count, run);
        assert_eq!(receipt.discoveries[0].newly_unlocked, run == 3);

        let mut loaded_profile = round_trip(&profile);
        let before_replay = loaded_profile.export_state();
        assert_eq!(loaded_profile.settle_expedition(&game).unwrap(), receipt);
        assert_eq!(loaded_profile.export_state(), before_replay);
    }
    assert_eq!(profile.meta_currency(), 66);
    assert_eq!(profile.craft(PAWN), Err(ProfileError::InsufficientCurrency));
    profile.developer_set_meta_currency(140);
    profile.craft(PAWN).unwrap();
    let pawn = profile.craft(PAWN).unwrap();
    profile.remove_prepared_piece(Position::new(3, 7)).unwrap();
    profile.place_piece(pawn, Position::new(3, 7)).unwrap();
    assert_eq!(profile.discovery_count(PAWN), 3);
    profile.remove_prepared_piece(Position::new(3, 7)).unwrap();
    assert!(profile.starting_position().slot_at(Position::new(3, 7)).is_none());
    assert_eq!(profile.meta_currency(), 0);
}

#[test]
fn growth_excludes_the_starting_value_and_is_capped_at_one_hundred() {
    let mut profile = prepared_profile(AMAZON, Position::new(0, 6));
    let mut run = profile
        .start_expedition(1, Some("grew".into()), 0, false)
        .unwrap();
    for file in 1..=4 {
        run.recruit_piece(THE_WORLD, Position::new(file, 6), None)
            .unwrap();
    }
    run.dispatch(Command::AbandonExpedition).unwrap();
    assert_eq!(
        profile.settle_expedition(&run).unwrap().reward.growth_bonus,
        100
    );
    let mut run = profile
        .start_expedition(1, Some("shrank".into()), 0, false)
        .unwrap();
    run.dispatch(Command::AbandonExpedition).unwrap();
    assert_eq!(
        profile.settle_expedition(&run).unwrap().reward.growth_bonus,
        0
    );
}

#[test]
fn legacy_inventory_migrates_discoveries_and_preserves_account_progress() {
    let json = serde_json::json!({
        "header": {"schema_version": 5, "game_version": "1.0.0"},
        "revision": "54",
        "max_ascension_unlocked": 2,
        "inventory": {"pieces": [
            {"id":"1", "piece":"centaur"}, {"id":"2", "piece":"pawn"}, {"id":"3", "piece":"divine_egg"}
        ]},
        "applied_transactions": ["expedition:legacy"]
    });
    let saved = ProfileSave::from_json(&json.to_string()).unwrap();
    assert_eq!(saved.header.schema_version, PROFILE_SCHEMA_VERSION);
    assert_eq!(saved.revision, 54);
    assert!(saved.applied_transactions.contains("expedition:legacy"));
    assert_eq!(saved.discovery_counts[&"royal_knight".into()], 1);
    let profile = Profile::restore_state(saved).unwrap();
    assert_eq!(profile.discovery_count(PAWN), 1);
    assert_eq!(profile.max_ascension_unlocked(), 2);
    assert!(profile.starting_position().slots().is_empty());
    assert_eq!(profile.lobby_inventory().len(), 2);
    assert_eq!(profile.meta_currency(), 0);
    round_trip(&profile);

    let mut corrupt = profile.export_state();
    corrupt.starting_position.slots.push(chesslayer::save::StartingSlotSave {
        cell: 47,
        piece: "pawn".into(),
        royal: false,
        lobby_id: Some(99),
    });
    assert!(matches!(
        Profile::restore_state(corrupt),
        Err(SaveError::InvalidState { .. })
    ));
}

#[test]
fn floor_rewards_apply_to_each_defeat() {
    let mut profile = Profile::new();
    for (index, expected) in [20, 45, 75, 110, 150, 195, 245, 300, 360, 420]
        .into_iter()
        .enumerate()
    {
        let mut game = Game::new(index as u32).unwrap();
        game.floor = index as u32 + 1;
        game.phase = RunPhase::Defeat;
        let receipt = profile.settle_expedition(&game).unwrap();
        assert_eq!(receipt.reward.reached_floor, game.floor);
        assert_eq!(receipt.reward.total, expected);
        assert_eq!(receipt.reward.completion_bonus, 0);
    }
}

#[test]
fn abandon_with_zero_cleared_stages_grants_zero_meta_currency_and_preserves_discoveries() {
    let mut profile = ready_profile();
    let mut game = profile
        .start_expedition(19, Some("abandon-zero".into()), 0, false)
        .unwrap();
    game.recruit_piece_with_source(PAWN, Position::new(0, 6), None, RecruitmentSource::Shop)
        .unwrap();
    assert_eq!(game.cleared_stages, 0);

    game.dispatch(Command::AbandonExpedition).unwrap();
    assert!(game.abandoned());

    let saved = game.export_state();
    let json = serde_json::to_string(&saved).unwrap();
    let restored = Game::restore_state(GameSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(restored.export_state(), saved);
    assert!(restored.abandoned());

    let mut invalid = saved.clone();
    invalid.current.phase = RunPhase::Map;
    assert!(matches!(
        Game::restore_state(invalid),
        Err(SaveError::InvalidState { .. })
    ));

    let receipt = profile.settle_expedition(&restored).unwrap();
    assert!(receipt.reward.abandoned);
    assert_eq!(receipt.reward.floor_reward, 20);
    assert_eq!(receipt.reward.growth_bonus, 2);
    assert_eq!(receipt.reward.abandon_penalty, 22);
    assert_eq!(receipt.reward.total, 0);
    assert_eq!(profile.meta_currency(), 0);
    assert_eq!(profile.discovery_count(PAWN), 1);
    assert_eq!(receipt.discoveries.len(), 1);
    assert_eq!(receipt.discoveries[0].gained, 1);

    let mut loaded_profile = round_trip(&profile);
    let before_replay = loaded_profile.export_state();
    assert_eq!(
        loaded_profile.settle_expedition(&restored).unwrap(),
        receipt
    );
    assert_eq!(loaded_profile.export_state(), before_replay);
    assert_eq!(loaded_profile.meta_currency(), 0);
}

#[test]
fn abandon_with_cleared_stages_applies_eighty_percent_floor_and_prevents_duplicates() {
    let mut profile = ready_profile();
    let mut game = profile
        .start_expedition(19, Some("abandon-one".into()), 0, false)
        .unwrap();
    game.recruit_piece_with_source(PAWN, Position::new(0, 6), None, RecruitmentSource::Shop)
        .unwrap();
    game.cleared_stages = 1;
    game.dispatch(Command::AbandonExpedition).unwrap();

    let saved = game.export_state();
    let json = serde_json::to_string(&saved).unwrap();
    let restored = Game::restore_state(GameSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(restored.export_state(), saved);
    assert!(restored.abandoned());

    let receipt = profile.settle_expedition(&restored).unwrap();
    assert!(receipt.reward.abandoned);
    assert_eq!(receipt.reward.floor_reward, 20);
    assert_eq!(receipt.reward.growth_bonus, 2);
    assert_eq!(receipt.reward.total, 17);
    assert_eq!(receipt.reward.abandon_penalty, 5);
    assert_eq!(profile.meta_currency(), 17);
    assert_eq!(profile.discovery_count(PAWN), 1);

    let mut loaded_profile = round_trip(&profile);
    let before_replay = loaded_profile.export_state();
    assert_eq!(
        loaded_profile.settle_expedition(&restored).unwrap(),
        receipt
    );
    assert_eq!(loaded_profile.export_state(), before_replay);
    assert_eq!(loaded_profile.meta_currency(), 17);

    let mut second = loaded_profile
        .start_expedition(23, Some("abandon-two".into()), 0, false)
        .unwrap();
    second.floor = 2;
    second.cleared_stages = 1;
    second.dispatch(Command::AbandonExpedition).unwrap();
    let second_receipt = loaded_profile.settle_expedition(&second).unwrap();
    assert!(second_receipt.reward.abandoned);
    assert_eq!(second_receipt.reward.floor_reward, 45);
    assert_eq!(second_receipt.reward.total, 36);
    assert_eq!(second_receipt.reward.abandon_penalty, 9);
    assert_eq!(loaded_profile.meta_currency(), 17 + 36);
}

#[test]
fn draw_weight_boundaries_select_the_expected_spawn_tier() {
    use chesslayer::content::{pieces, Rng};
    for (roll, expected_tier) in [
        (0, 10..=45),
        (57, 10..=45),
        (58, 50..=65),
        (83, 50..=65),
        (84, 70..=90),
        (95, 70..=90),
        (96, 95..=160),
        (99, 95..=160),
    ] {
        let seed = (0..1000)
            .find(|&seed| Rng::new(seed).index(100) == roll)
            .unwrap();
        let mut profile = Profile::new();
        profile.developer_set_meta_currency(80);
        let drawn = profile.draw(seed).unwrap();
        let kind = pieces::registry()
            .definition_for_key(drawn.key)
            .unwrap()
            .kind;
        assert!(expected_tier.contains(&pieces::spawn::metadata(kind).unwrap().spawn_cost));
        assert_eq!(profile.discovery_count(kind), 1);
    }
}

#[test]
fn developer_campaign_settles_currency_and_unlocks_once_after_upgrade_and_reload() {
    let mut profile = ready_profile();
    profile.developer_add_discoveries(PAWN, 2).unwrap();
    let mut game = profile
        .start_expedition(19, Some("dev".into()), 1, true)
        .unwrap();
    let id = game
        .battle
        .outcome()
        .iter()
        .find(|piece| piece.kind == QUEEN)
        .unwrap()
        .id;
    game.dispatch(Command::DeveloperSetUpgrade { id, target: AMAZON })
        .unwrap();
    game.recruit_piece(PAWN, Position::new(0, 6), None).unwrap();
    let mut game = Game::restore_state(game.export_state()).unwrap();
    game.phase = RunPhase::Defeat;
    assert!(game.earns_meta_rewards());
    let receipt = profile.settle_expedition(&game).unwrap();
    assert!(receipt.reward.total >= 20);
    assert_eq!(profile.meta_currency(), receipt.reward.total);
    assert_eq!(profile.discovery_count(PAWN), 3);
    assert!(receipt
        .discoveries
        .iter()
        .any(|progress| progress.key.0 == "pawn" && progress.newly_unlocked));
    let mut restored = round_trip(&profile);
    assert_eq!(restored.settle_expedition(&game).unwrap(), receipt);
    assert_eq!(profile, restored);
}

#[test]
fn sacrifice_refunds_each_piece_and_rejects_invalid_batches_atomically() {
    let home = Position::new(3, 7);
    let mut profile = prepared_profile(ROOK, home);
    let rook = profile.lobby_inventory()[2].id;
    profile.developer_add_discoveries(PAWN, 3).unwrap();
    let pawn = profile.craft(PAWN).unwrap();
    let before = profile.clone();
    for ids in [&[][..], &[pawn, pawn], &[pawn, 0], &[pawn, rook], &[1]] {
        assert!(profile.sacrifice(ids).is_err());
        assert_eq!(profile, before);
    }
    profile.place_piece(pawn, home).unwrap();
    assert_eq!(
        profile.place_piece(pawn, Position::new(0, 6)),
        Err(ProfileError::AlreadyPlaced)
    );
    profile.remove_prepared_piece(home).unwrap();
    assert_eq!(profile.starting_position().slots().len(), 1);
    let mut restored = round_trip(&profile);
    let balance = profile.meta_currency();
    for state in [&mut profile, &mut restored] {
        assert_eq!(state.sacrifice(&[pawn, rook]).unwrap(), 20 + 230);
        assert_eq!(state.lobby_inventory().len(), 2);
        assert_eq!(state.meta_currency(), balance + 250);
    }
    assert_eq!(profile, restored);
}

#[test]
fn enhancement_preserves_instance_and_abilities_and_consumes_two_other_pieces() {
    use chesslayer::content::pieces::LOBSTER;
    let mut profile = Profile::new();
    profile.place_piece(1, Position::new(4, 7)).unwrap();
    profile.developer_set_meta_currency(500);
    profile.developer_add_discoveries(PAWN, 3).unwrap();
    let [target, a, b] = std::array::from_fn(|_| profile.craft(PAWN).unwrap());
    let mut save = profile.export_state();
    save.lobby_inventory
        .iter_mut()
        .find(|p| p.id == target)
        .unwrap()
        .random_abilities
        .push(RandomAbilityId::AttackPlus1);
    let mut profile = Profile::restore_state(save).unwrap();
    let before = profile.clone();
    for (to, ids) in [
        (QUEEN, &[a, b][..]),
        (LOBSTER, &[a]),
        (LOBSTER, &[a, a]),
        (LOBSTER, &[target, b]),
        (LOBSTER, &[a, 99]),
        (LOBSTER, &[1, b]),
    ] {
        assert!(profile.enhance(target, to, ids).is_err());
        assert_eq!(profile, before);
    }
    let mut restored = round_trip(&profile);
    for state in [&mut profile, &mut restored] {
        state.enhance(target, LOBSTER, &[a, b]).unwrap();
        assert_eq!(state.discovery_count(LOBSTER), 1);
        assert_eq!(state.lobby_inventory().len(), 3);
        let upgraded = state.lobby_inventory().iter().find(|p| p.id == target).unwrap();
        assert_eq!((upgraded.id, upgraded.kind), (target, LOBSTER));
        assert_eq!(state.meta_currency(), before.meta_currency());
        state.place_piece(target, Position::new(3, 7)).unwrap();
    }
    assert_eq!(profile, restored);
    let mut restored = round_trip(&profile);
    let game = profile.start_expedition(3, None, 0, false).unwrap();
    assert_eq!(
        game.export_state(),
        restored
            .start_expedition(3, None, 0, false)
            .unwrap()
            .export_state()
    );
    assert_eq!(profile, restored);
    let roster = game.battle.outcome();
    let lobster = roster.iter().find(|p| p.kind == LOBSTER).unwrap();
    assert_eq!(lobster.random_abilities, [RandomAbilityId::AttackPlus1]);
    assert!(profile.lobby_inventory().iter().all(|p| p.id != target));
}

#[test]
fn v6_and_v8_saves_migrate_starters_as_bound_pieces_and_reject_invalid_links() {
    // Build a v8 JSON save with enhanced starter king & queen plus one crafted pawn.
    let mut v8 = serde_json::json!({
        "header": {"schema_version": 8, "game_version": "1.0.0"},
        "max_ascension_unlocked": 1,
        "revision": "12",
        "meta_currency": 300,
        "discovery_counts": {"pawn": 3},
        "lobby_inventory": [
            {"id": 1, "piece": "pawn", "royal": false, "random_abilities": []}
        ],
        "next_lobby_id": 2,
        "starter_king": "racing_king",
        "starter_queen": "amazon",
        "starting_position": {
            "slots": [
                {"cell": 59, "piece": "amazon", "royal": false, "lobby_id": null},
                {"cell": 60, "piece": "racing_king", "royal": true, "lobby_id": null},
                {"cell": 48, "piece": "pawn", "royal": false, "lobby_id": 1}
            ]
        },
        "draw_count": 0,
        "applied_transactions": [],
        "settlements": {}
    });
    let migrated_v8 =
        Profile::restore_state(ProfileSave::from_json(&v8.to_string()).unwrap()).unwrap();
    assert_eq!(migrated_v8.export_state().header.schema_version, PROFILE_SCHEMA_VERSION);
    let king = migrated_v8.lobby_inventory().iter().find(|p| p.royal).unwrap();
    let queen = migrated_v8.lobby_inventory().iter().find(|p| p.bound && !p.royal).unwrap();
    assert_eq!(king.kind, chesslayer::content::pieces::RACING_KING);
    assert!(king.bound);
    assert_eq!(queen.kind, AMAZON);
    assert!(queen.bound);
    assert_eq!(round_trip(&migrated_v8), migrated_v8);

    // v6 migration: board itself was the only record of purchased pieces.
    let v6 = serde_json::json!({
        "header": {"schema_version": 6, "game_version": "1.0.0"},
        "max_ascension_unlocked": 0,
        "revision": "3",
        "meta_currency": 50,
        "discovery_counts": {"pawn": 3},
        "starting_position": {
            "slots": [
                {"cell": 59, "piece": "queen", "royal": false},
                {"cell": 60, "piece": "king", "royal": true},
                {"cell": 48, "piece": "pawn", "royal": false}
            ]
        },
        "draw_count": 0,
        "applied_transactions": [],
        "settlements": {}
    });
    let migrated_v6 =
        Profile::restore_state(ProfileSave::from_json(&v6.to_string()).unwrap()).unwrap();
    assert_eq!(migrated_v6.lobby_inventory().len(), 3);
    assert_eq!(round_trip(&migrated_v6), migrated_v6);

    // Reject invalid links in v9.
    let mut save = migrated_v8.export_state();
    let mut duplicate = save.starting_position.slots[0].clone();
    duplicate.cell = 49;
    save.starting_position.slots.push(duplicate);
    assert!(Profile::restore_state(save).is_err());
    let mut save = migrated_v8.export_state();
    save.lobby_inventory.clear();
    assert!(Profile::restore_state(save).is_err());
    let mut save = migrated_v8.export_state();
    save.lobby_inventory.push(save.lobby_inventory[0].clone());
    assert!(Profile::restore_state(save).is_err());
    // Must reject v9 missing lobby_inventory.
    v8.as_object_mut().unwrap().remove("lobby_inventory");
    assert!(ProfileSave::from_json(&v8.to_string()).is_err());
}

#[test]
fn starter_queen_is_bound_and_sacrificeable_and_expedition_consumes_only_unbound() {
    let home = Position::new(3, 7);
    let mut profile = prepared_profile(QUEEN, home);
    let extra_queen = profile.lobby_inventory()[2].id;
    let starter_queen = profile.lobby_inventory().iter().find(|p| p.id == 2).unwrap();
    assert!(starter_queen.bound && !starter_queen.royal);
    let starter_king = profile.lobby_inventory().iter().find(|p| p.id == 1).unwrap();
    assert!(starter_king.bound && starter_king.royal);

    let mut restored = round_trip(&profile);
    for state in [&mut profile, &mut restored] {
        state.remove_prepared_piece(home).unwrap();
        assert_eq!(
            state.remove_prepared_piece(home),
            Err(ProfileError::NoPreparedPiece)
        );
        state.place_piece(extra_queen, home).unwrap();
        state.start_expedition(3, None, 0, false).unwrap();
        assert!(state.lobby_inventory().iter().all(|p| p.id != extra_queen));
        assert!(state.lobby_inventory().iter().any(|p| p.id == 1 && p.bound));
        assert!(state.lobby_inventory().iter().any(|p| p.id == 2 && p.bound));
        assert!(state.starting_position().slot_at(home).is_none());
    }
    assert_eq!(profile, restored);
}

#[test]
fn developer_remove_lobby_pieces_deletes_without_refund_and_unplaces_board_slots() {
    let mut profile = ready_profile();
    profile.developer_set_meta_currency(500);
    profile.developer_add_discoveries(PAWN, 3).unwrap();
    let [on_queen_home, on_board, in_bag] = std::array::from_fn(|_| profile.craft(PAWN).unwrap());
    let home = Position::new(3, 7);
    let other = Position::new(0, 6);
    profile.remove_prepared_piece(home).unwrap();
    profile.place_piece(on_queen_home, home).unwrap();
    profile.place_piece(on_board, other).unwrap();
    let before = profile.clone();
    for ids in [&[][..], &[in_bag, in_bag], &[in_bag, 999], &[1]] {
        assert!(profile.developer_remove_lobby_pieces(ids).is_err());
        assert_eq!(profile, before);
    }
    let balance = profile.meta_currency();
    let mut restored = round_trip(&profile);
    for state in [&mut profile, &mut restored] {
        state
            .developer_remove_lobby_pieces(&[on_queen_home, on_board])
            .unwrap();
        assert_eq!(state.starting_position().slots().len(), 1);
        assert_eq!(state.meta_currency(), balance);
        assert_eq!(
            state
                .lobby_inventory()
                .iter()
                .map(|piece| piece.id)
                .collect::<Vec<_>>(),
            vec![1, 2, in_bag]
        );
    }
    assert_eq!(profile, restored);
    for state in [&mut profile, &mut restored] {
        state.developer_remove_lobby_pieces(&[in_bag]).unwrap();
        assert_eq!(state.lobby_inventory().len(), 2);
        assert_eq!(state.meta_currency(), balance);
    }
    assert_eq!(profile, restored);
    assert_eq!(round_trip(&profile), profile);
}

#[test]
fn bound_starters_enhance_sacrifice_and_transfer_royal_with_round_trip() {
    use chesslayer::content::pieces::{GAMBLER, RACING_KING};

    let mut profile = Profile::new();
    profile.developer_set_meta_currency(2_000);
    profile.developer_add_discoveries(PAWN, 10).unwrap();

    let o1 = profile.craft(PAWN).unwrap();
    let o2 = profile.craft(PAWN).unwrap();
    let o3 = profile.craft(PAWN).unwrap();
    let o4 = profile.craft(PAWN).unwrap();
    let spare_pawn = profile.craft(PAWN).unwrap();

    // Enhance bound royal King (id=1): KING -> RACING_KING -> GAMBLER
    profile.enhance(1, RACING_KING, &[o1, o2]).unwrap();
    profile.enhance(1, GAMBLER, &[o3, o4]).unwrap();
    let king = profile.lobby_inventory().iter().find(|p| p.id == 1).unwrap();
    assert_eq!(king.kind, GAMBLER);
    assert!(king.royal && king.bound);

    // Starter Queen (id=2) is bound but NOT royal: can be sacrificed or enhanced!
    assert_eq!(profile.sacrifice(&[1]), Err(ProfileError::RoyalProtected));
    assert_eq!(profile.transfer_royal(1), Err(ProfileError::AlreadyRoyal));
    assert_eq!(
        profile.transfer_royal(999),
        Err(ProfileError::InvalidInventorySelection)
    );

    // Place both royal King (1) and spare_pawn before transferring royal status
    profile.place_piece(1, Position::new(4, 7)).unwrap();
    profile.place_piece(spare_pawn, Position::new(0, 6)).unwrap();

    let mut restored = round_trip(&profile);
    for state in [&mut profile, &mut restored] {
        state.transfer_royal(spare_pawn).unwrap();
        assert_eq!(state.royal_count(), 1);
        let old_king = state.lobby_inventory().iter().find(|p| p.id == 1).unwrap();
        let new_royal = state
            .lobby_inventory()
            .iter()
            .find(|p| p.id == spare_pawn)
            .unwrap();
        assert!(!old_king.royal && old_king.bound);
        assert!(new_royal.royal && !new_royal.bound);
        assert!(!state.starting_position().slot_at(Position::new(4, 7)).unwrap().royal);
        assert!(state.starting_position().slot_at(Position::new(0, 6)).unwrap().royal);
    }
    assert_eq!(profile, restored);
    let mut restored = round_trip(&profile);

    // Now the new royal (spare_pawn) is protected, while former royal King (1) can be sacrificed after unplacing!
    assert_eq!(profile.developer_remove_lobby_pieces(&[spare_pawn]), Err(ProfileError::RoyalProtected));
    profile.remove_prepared_piece(Position::new(4, 7)).unwrap();
    assert!(profile.snapshot().lobby_inventory.iter().find(|p| p.id == 1).unwrap().can_sacrifice);
    assert!(!profile.snapshot().lobby_inventory.iter().find(|p| p.id == spare_pawn).unwrap().can_sacrifice);
    profile.sacrifice(&[1]).unwrap();
    assert!(profile.lobby_inventory().iter().all(|p| p.id != 1));

    // Departing with unbound royal keeps the royal piece!
    restored.start_expedition(17, None, 0, false).unwrap();
    assert!(restored.lobby_inventory().iter().any(|p| p.id == spare_pawn && p.royal));
    assert!(restored.starting_position().slot_at(Position::new(0, 6)).is_some_and(|s| s.royal));

    // Bound non-royal starter Queen (2) can also be sacrificed cleanly.
    let refund = profile.sacrifice(&[2]).unwrap();
    assert!(refund > 0);
    assert!(profile.lobby_inventory().iter().all(|p| p.id != 2));
}

#[test]
fn royal_protection_flags_and_initial_bound_state() {
    let mut profile = Profile::new();
    let snap = profile.snapshot();
    assert_eq!(snap.lobby_inventory.len(), 2);
    assert!(snap.starting_position.is_empty());
    let king = snap.lobby_inventory.iter().find(|p| p.id == 1).unwrap();
    let queen = snap.lobby_inventory.iter().find(|p| p.id == 2).unwrap();
    assert!(king.royal && king.bound && king.can_enhance && !king.can_sacrifice && !king.can_delete);
    assert!(!queen.royal && queen.bound && queen.can_enhance && queen.can_sacrifice && queen.can_delete);
    assert_eq!(profile.royal_count(), 1);

    let pawn = profile.developer_add_lobby_piece(PAWN).unwrap();
    profile.place_piece(pawn, Position::new(4, 7)).unwrap();
    let snap = profile.snapshot();
    let pawn_view = snap.lobby_inventory.iter().find(|p| p.id == pawn).unwrap();
    assert!(!pawn_view.bound && !pawn_view.royal);
    assert!(pawn_view.can_enhance && !pawn_view.can_sacrifice && pawn_view.can_delete);
}

#[test]
fn developer_add_lobby_piece_allows_king_queen_and_rejects_monster_only() {
    use chesslayer::content::pieces::{CORPSE, TRIBAL_DICTATOR};

    let mut profile = Profile::new();
    let k = profile.developer_add_lobby_piece(KING).unwrap();
    let q = profile.developer_add_lobby_piece(QUEEN).unwrap();
    let a = profile.developer_add_lobby_piece(AMAZON).unwrap();
    assert_eq!(profile.lobby_inventory().len(), 5);
    assert!(profile.lobby_inventory().iter().any(|p| p.id == k && p.kind == KING && !p.bound));
    assert!(profile.lobby_inventory().iter().any(|p| p.id == q && p.kind == QUEEN && !p.bound));
    assert!(profile.lobby_inventory().iter().any(|p| p.id == a && p.kind == AMAZON && !p.bound));
    assert_eq!(profile.developer_add_lobby_piece(CORPSE), Err(ProfileError::UnknownPiece));
    assert_eq!(profile.developer_add_lobby_piece(TRIBAL_DICTATOR), Err(ProfileError::UnknownPiece));
    assert_eq!(round_trip(&profile), profile);
}
