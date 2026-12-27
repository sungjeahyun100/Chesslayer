use chesslayer::content::dungeons::OPENING_ID;
use chesslayer::content::pieces::{BISHOP, KING, KNIGHT, PAWN, QUEEN, ROOK};
use chesslayer::game::{starting_roster, Command, Game};
use chesslayer::map::NodeKind;
use chesslayer::profile::{
    determine_sacrifice_shard_kind, AcquisitionSource, ClearRewardPolicy, ContractExchangeRates,
    ContractKind, ContractUseContext, ContractUsePolicy, ExpeditionSurvivor, FormationPolicy,
    PermanentEnhancementPolicy, PermanentRewardGrant, PieceGrant, Profile, ProfileCurrencies,
    ProfileError, RecruitmentSource, ShardKind, StartingPosition, StartingSlot,
};
use chesslayer::save::{
    ClearRewardCandidateSave, GameSave, PendingClearRewardSave, ProfileSave, SaveError,
    PROFILE_SCHEMA_VERSION,
};
use chesslayer::{PieceType, Position, RandomAbilityId};

fn grant(
    grant_id: &str,
    pieces: Vec<(PieceType, Option<AcquisitionSource>)>,
    join_contracts: u32,
    position_swaps: u32,
) -> PermanentRewardGrant {
    PermanentRewardGrant {
        grant_id: grant_id.to_string(),
        pieces: pieces
            .into_iter()
            .map(|(kind, source)| PieceGrant::new(kind, source))
            .collect(),
        join_shards: 0,
        position_shards: 0,
        join_contracts,
        position_swaps,
    }
}

#[test]
fn initial_profile_starting_position_matches_baseline_roster() {
    let profile = Profile::new();
    assert_eq!(profile.revision(), 0);
    assert!(profile.inventory().is_empty());
    assert_eq!(profile.currencies().join_shards, 0);
    assert_eq!(profile.currencies().position_shards, 0);
    assert_eq!(profile.currencies().join_contracts, 0);
    assert_eq!(profile.currencies().position_swaps, 0);
    assert!(profile.pending_clear_reward().is_none());

    let materialized = profile.starting_position().materialize_roster().unwrap();
    assert_eq!(materialized, starting_roster());
}

#[test]
fn permanent_inventory_handles_multiple_pieces_of_same_kind_without_collision() {
    let mut profile = Profile::new();
    let k1 = profile
        .register_owned_piece(
            KNIGHT,
            Some(AcquisitionSource::ExpeditionRecruit {
                expedition_id: "run-1".into(),
                source: RecruitmentSource::BattleCapture,
            }),
        )
        .unwrap();
    let k2 = profile
        .register_owned_piece(
            KNIGHT,
            Some(AcquisitionSource::ExpeditionRecruit {
                expedition_id: "run-2".into(),
                source: RecruitmentSource::Shop,
            }),
        )
        .unwrap();
    assert_ne!(k1, k2);
    assert_eq!(profile.inventory().len(), 2);
    assert_eq!(profile.inventory().count_kind(KNIGHT), 2);
    assert_eq!(profile.inventory().get(k1).unwrap().kind, KNIGHT);
    assert_eq!(profile.inventory().get(k2).unwrap().kind, KNIGHT);
}

#[test]
fn free_join_adds_piece_and_rejects_invalid_requests() {
    let mut profile = Profile::new();
    let receipt = profile
        .apply_reward_grant(grant(
            "starter-kit",
            vec![(KNIGHT, None), (ROOK, None)],
            0,
            0,
        ))
        .unwrap();
    let knight_id = receipt.registered_piece_ids[0];
    let rook_id = receipt.registered_piece_ids[1];
    let policy = FormationPolicy::default();

    // Unowned piece fails without changing the profile.
    let snapshot_before = profile.export_state();
    assert_eq!(
        profile.use_join_contract(999, Position::new(1, 7), &policy, Some("j-bad-1")),
        Err(ProfileError::PieceNotOwned(999))
    );
    assert_eq!(profile.export_state(), snapshot_before);

    // Out-of-board fails without changing the profile.
    assert_eq!(
        profile.use_join_contract(knight_id, Position::new(8, 7), &policy, Some("j-bad-2")),
        Err(ProfileError::InvalidPosition(Position::new(8, 7)))
    );
    assert_eq!(profile.export_state(), snapshot_before);

    // The designated royal on e1 cannot be replaced.
    assert_eq!(
        profile.use_join_contract(knight_id, Position::new(4, 7), &policy, Some("j-bad-3")),
        Err(ProfileError::CannotRemoveRoyal)
    );
    assert_eq!(profile.export_state(), snapshot_before);

    // Default policy rejects rank 3+ (internal rank <= 5) without changing the profile.
    assert_eq!(
        profile.use_join_contract(knight_id, Position::new(3, 5), &policy, Some("j-bad-rank")),
        Err(ProfileError::PositionOutsidePolicy(Position::new(3, 5)))
    );
    assert_eq!(profile.export_state(), snapshot_before);

    // Policy violation fails without changing the profile.
    let restricted = FormationPolicy {
        max_pieces: Some(2),
        allowed_ranks: Some(vec![7]),
        allow_duplicate_kinds: false,
    };
    assert_eq!(
        profile.use_join_contract(knight_id, Position::new(1, 7), &restricted, Some("j-bad-4")),
        Err(ProfileError::MaxPiecesReached(2))
    );
    assert_eq!(profile.export_state(), snapshot_before);

    // A valid join adds a slot with zero contracts.
    profile
        .use_join_contract(knight_id, Position::new(1, 7), &policy, Some("join-1"))
        .unwrap();
    assert_eq!(profile.currencies().join_contracts, 0);
    let slot = profile
        .starting_position()
        .slot_at(Position::new(1, 7))
        .unwrap();
    assert_eq!(slot.kind, KNIGHT);
    assert_eq!(slot.owned_piece_id, Some(knight_id));
    assert!(!slot.royal);

    // A duplicate request ID must not deploy a different piece.
    let before_dup = profile.export_state();
    assert_eq!(
        profile.use_join_contract(rook_id, Position::new(0, 7), &policy, Some("join-1")),
        Err(ProfileError::DuplicateTransaction("join-1".into()))
    );
    assert_eq!(profile.export_state(), before_dup);

    // Already deployed piece is rejected without changing the profile.
    assert_eq!(
        profile.use_join_contract(knight_id, Position::new(2, 7), &policy, Some("join-2")),
        Err(ProfileError::PieceAlreadyDeployed(knight_id))
    );
    assert_eq!(profile.export_state(), before_dup);

}

#[test]
fn free_replacement_at_capacity_and_return_preserve_displaced_pieces() {
    let mut profile = Profile::new();
    let queen_cell = Position::new(3, 7);
    let king_cell = Position::new(4, 7);
    let rook_id = profile.register_owned_piece(ROOK, None).unwrap();
    let other_rook_id = profile.register_owned_piece(ROOK, None).unwrap();
    let policy = FormationPolicy {
        max_pieces: Some(2),
        allow_duplicate_kinds: false,
        ..FormationPolicy::default()
    };

    profile.use_join_contract(rook_id, queen_cell, &policy, Some("replace-queen")).unwrap();
    assert_eq!(profile.starting_position().slots().len(), 2);
    assert_eq!(profile.inventory().count_kind(QUEEN), 1);

    // The outgoing rook occupies the same slot, so the resulting roster still has one rook.
    profile
        .use_join_contract(other_rook_id, queen_cell, &policy, Some("replace-rook"))
        .unwrap();
    let slot = profile.starting_position().slot_at(queen_cell).unwrap();
    assert_eq!(slot.owned_piece_id, Some(other_rook_id));
    assert!(!profile.starting_position().contains_owned(rook_id));
    assert!(profile.inventory().get(rook_id).is_some());

    let before_return = profile.export_state();
    assert_eq!(
        profile.return_starting_piece(king_cell, Some("return-piece")),
        Err(ProfileError::CannotRemoveRoyal)
    );
    assert_eq!(profile.export_state(), before_return);

    profile.return_starting_piece(queen_cell, Some("return-piece")).unwrap();
    assert!(profile.starting_position().slot_at(queen_cell).is_none());
    assert!(profile.inventory().get(other_rook_id).is_some());
    assert_eq!(profile.revision(), before_return.revision + 1);
    assert_eq!(profile.currencies(), ProfileCurrencies::default());

    let after_return = profile.export_state();
    assert_eq!(
        profile.return_starting_piece(queen_cell, Some(" return-piece ")),
        Err(ProfileError::DuplicateTransaction("return-piece".into()))
    );
    assert_eq!(profile.export_state(), after_return);
}

#[test]
fn free_position_swap_supports_move_and_swap_and_rejects_invalid_requests() {
    let mut profile = Profile::new();
    let policy = FormationPolicy::default();

    // No-op move (same cell) preserves the profile.
    let before_noop = profile.export_state();
    assert_eq!(
        profile.use_position_swap(Position::new(3, 7), Position::new(3, 7), &policy, Some("s-noop")),
        Err(ProfileError::NoOpMove(Position::new(3, 7)))
    );
    assert_eq!(profile.export_state(), before_noop);

    // Empty source cell preserves the profile.
    assert_eq!(
        profile.use_position_swap(Position::new(0, 7), Position::new(1, 7), &policy, Some("s-empty")),
        Err(ProfileError::CellEmpty(Position::new(0, 7)))
    );
    assert_eq!(profile.export_state(), before_noop);

    // Default policy rejects moving to rank 3+ (d3 = (3, 5)) without changing the profile.
    assert_eq!(
        profile.use_position_swap(Position::new(3, 7), Position::new(3, 5), &policy, Some("s-bad-rank")),
        Err(ProfileError::PositionOutsidePolicy(Position::new(3, 5)))
    );
    assert_eq!(profile.export_state(), before_noop);

    // Move Queen from d1 (3,7) to empty c2 (2,6).
    profile
        .use_position_swap(Position::new(3, 7), Position::new(2, 6), &policy, Some("swap-1"))
        .unwrap();
    assert_eq!(profile.currencies().position_swaps, 0);
    assert!(profile.starting_position().slot_at(Position::new(3, 7)).is_none());
    let moved_queen = profile
        .starting_position()
        .slot_at(Position::new(2, 6))
        .unwrap();
    assert_eq!(moved_queen.kind, QUEEN);
    assert!(!moved_queen.royal);

    // Swap Queen (2,6) and King (4,7), keeping the royal flag with King.
    profile
        .use_position_swap(Position::new(2, 6), Position::new(4, 7), &policy, Some("swap-2"))
        .unwrap();
    assert_eq!(profile.currencies().position_swaps, 0);
    let queen_now = profile
        .starting_position()
        .slot_at(Position::new(4, 7))
        .unwrap();
    let king_now = profile
        .starting_position()
        .slot_at(Position::new(2, 6))
        .unwrap();
    assert_eq!(queen_now.kind, QUEEN);
    assert!(!queen_now.royal);
    assert_eq!(king_now.kind, KING);
    assert!(king_now.royal);

    // A duplicate request ID leaves the formation unchanged.
    let before_duplicate = profile.export_state();
    assert_eq!(
        profile.use_position_swap(Position::new(4, 7), Position::new(3, 7), &policy, Some("swap-2")),
        Err(ProfileError::DuplicateTransaction("swap-2".into()))
    );
    assert_eq!(profile.export_state(), before_duplicate);
}

#[test]
fn reroll_consumes_undeployed_sacrifice_and_updates_the_deployed_target() {
    use chesslayer::profile::MAX_RANDOM_ABILITIES_PER_PIECE;
    use std::collections::HashSet;

    let mut profile = Profile::new();
    let target = profile
        .register_owned_piece_with_abilities(KNIGHT, vec![RandomAbilityId::MaxManaPlus1], None)
        .unwrap();
    let deployed = profile.register_owned_piece(ROOK, None).unwrap();
    let sac1 = profile.register_owned_piece(BISHOP, None).unwrap();
    let sac2 = profile.register_owned_piece(PAWN, None).unwrap();
    let sac3 = profile.register_owned_piece(PAWN, None).unwrap();
    let sac4 = profile.register_owned_piece(PAWN, None).unwrap();
    let policy = FormationPolicy::default();
    let target_cell = Position::new(1, 7);
    profile.use_join_contract(target, target_cell, &policy, None).unwrap();
    profile.use_join_contract(deployed, Position::new(0, 7), &policy, None).unwrap();
    let before = profile.export_state();

    let request = Some("reroll-knight");
    assert!(matches!(
        profile.reroll_random_abilities(target, &[], 7, request),
        Err(ProfileError::InvalidSacrificePieces(_))
    ));
    assert!(matches!(
        profile.reroll_random_abilities(target, &[sac1, sac2, sac3, sac4], 7, request),
        Err(ProfileError::InvalidSacrificePieces(_))
    ));
    assert!(matches!(
        profile.reroll_random_abilities(target, &[sac1, sac1], 7, request),
        Err(ProfileError::InvalidSacrificePieces(_))
    ));
    assert_eq!(
        profile.reroll_random_abilities(target, &[target], 7, request),
        Err(ProfileError::CannotSacrificeTarget)
    );
    assert_eq!(
        profile.reroll_random_abilities(target, &[deployed], 7, request),
        Err(ProfileError::PieceAlreadyDeployed(deployed))
    );
    assert_eq!(
        profile.reroll_random_abilities(999, &[sac1], 7, request),
        Err(ProfileError::PieceNotOwned(999))
    );
    assert_eq!(
        profile.reroll_random_abilities(target, &[999], 7, request),
        Err(ProfileError::PieceNotOwned(999))
    );
    assert_eq!(profile.export_state(), before);

    // 1) Sacrifice 1 piece -> 1 random ability rerolled.
    let res1 = profile
        .reroll_random_abilities(target, &[sac1], 7, request)
        .unwrap();
    assert_eq!(res1.target_piece_id, target);
    assert_eq!(res1.sacrificed_pieces.len(), 1);
    assert_eq!(res1.sacrificed_pieces[0].id, sac1);
    assert_eq!(res1.sacrificed_pieces[0].key, "bishop");
    assert_eq!(res1.previous_abilities, vec![RandomAbilityId::MaxManaPlus1.view()]);
    assert_eq!(res1.new_abilities.len(), 1);
    assert_ne!(res1.new_abilities, res1.previous_abilities);
    assert!(profile.inventory().get(sac1).is_none());
    assert!(profile.inventory().get(sac2).is_some());
    assert_eq!(profile.revision(), before.revision + 1);
    assert_eq!(profile.export_state().currencies, before.currencies);
    assert_eq!(
        profile.starting_position().slot_at(target_cell).unwrap().owned_piece_id,
        Some(target)
    );

    let after = profile.export_state();
    assert_eq!(
        profile.reroll_random_abilities(target, &[sac1], 7, Some(" reroll-knight ")),
        Err(ProfileError::DuplicateTransaction("reroll-knight".into()))
    );
    assert_eq!(profile.export_state(), after);

    // 2) Sacrifice 2 pieces -> 2 distinct categories rerolled.
    let extra1 = profile.register_owned_piece(PAWN, None).unwrap();
    let res2 = profile
        .reroll_random_abilities(target, &[sac2, extra1], 19, Some("reroll-two"))
        .unwrap();
    assert_eq!(res2.sacrificed_pieces.len(), 2);
    assert_eq!(res2.new_abilities.len(), 2);
    let cats2: HashSet<_> = res2.new_abilities.iter().map(|ab| ab.category).collect();
    assert_eq!(cats2.len(), 2);
    assert!(profile.inventory().get(sac2).is_none());
    assert!(profile.inventory().get(extra1).is_none());

    // 3) Sacrifice 3 pieces on deployed target -> 3 distinct categories reflected in materialize_starting_roster.
    let extra2 = profile.register_owned_piece(PAWN, None).unwrap();
    let res3 = profile
        .reroll_random_abilities(target, &[sac3, sac4, extra2], 31, Some("reroll-three"))
        .unwrap();
    assert_eq!(res3.sacrificed_pieces.len(), MAX_RANDOM_ABILITIES_PER_PIECE);
    assert_eq!(res3.new_abilities.len(), MAX_RANDOM_ABILITIES_PER_PIECE);
    let cats3: HashSet<_> = res3.new_abilities.iter().map(|ab| ab.category).collect();
    assert_eq!(cats3.len(), MAX_RANDOM_ABILITIES_PER_PIECE);
    assert!(profile.inventory().get(sac3).is_none());
    assert!(profile.inventory().get(sac4).is_none());
    assert!(profile.inventory().get(extra2).is_none());
    assert!(profile.inventory().get(deployed).is_some());

    let roster = profile.materialize_starting_roster().unwrap();
    let knight = roster.iter().find(|piece| piece.origin == target_cell).unwrap();
    assert_eq!(
        knight.random_abilities,
        res3.new_abilities.iter().map(|ab| ab.id).collect::<Vec<_>>()
    );
}

#[test]
fn reroll_round_trips_new_abilities_and_replays_the_next_request() {
    use chesslayer::profile::MAX_RANDOM_ABILITIES_PER_PIECE;
    use std::collections::HashSet;

    let mut profile = Profile::new();
    let empty = profile.register_owned_piece(KNIGHT, None).unwrap();
    let legacy_abilities = vec![RandomAbilityId::MaxManaPlus1; 5];
    let multi = profile
        .register_owned_piece_with_abilities(ROOK, legacy_abilities, None)
        .unwrap();
    let first = profile.register_owned_piece(PAWN, None).unwrap();
    let s1 = profile.register_owned_piece(PAWN, None).unwrap();
    let s2 = profile.register_owned_piece(PAWN, None).unwrap();
    let s3 = profile.register_owned_piece(PAWN, None).unwrap();

    let result = profile
        .reroll_random_abilities(empty, &[first], 29, Some("first"))
        .unwrap();
    assert!(result.previous_abilities.is_empty());
    assert_eq!(result.new_abilities.len(), 1);

    let saved = profile.export_state();
    let json = serde_json::to_string(&saved).unwrap();
    let mut restored = Profile::restore_state(ProfileSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(restored.export_state(), saved);
    assert_eq!(profile.snapshot(), restored.snapshot());
    assert_eq!(
        restored.reroll_random_abilities(empty, &[s1], 29, Some("first")),
        Err(ProfileError::DuplicateTransaction("first".into()))
    );

    let original = profile
        .reroll_random_abilities(multi, &[s1, s2, s3], 41, Some("next"))
        .unwrap();
    let replayed = restored
        .reroll_random_abilities(multi, &[s1, s2, s3], 41, Some("next"))
        .unwrap();
    assert_eq!(original, replayed);
    assert_eq!(original.previous_abilities.len(), 5);
    assert_eq!(original.new_abilities.len(), MAX_RANDOM_ABILITIES_PER_PIECE);
    let categories: HashSet<_> = original.new_abilities.iter().map(|ab| ab.category).collect();
    assert_eq!(categories.len(), MAX_RANDOM_ABILITIES_PER_PIECE);
    assert_eq!(profile.export_state(), restored.export_state());
}

#[test]
fn expedition_uses_custom_starting_position_and_remains_isolated_from_profile() {
    let mut profile = Profile::new();
    let receipt = profile
        .apply_reward_grant(grant("prep", vec![(KNIGHT, None)], 1, 1))
        .unwrap();
    let knight_id = receipt.registered_piece_ids[0];
    let policy = FormationPolicy::default();
    profile
        .use_join_contract(knight_id, Position::new(1, 7), &policy, Some("join-knight"))
        .unwrap();
    profile
        .use_position_swap(Position::new(3, 7), Position::new(3, 6), &policy, Some("move-queen"))
        .unwrap();

    let saved_profile_before_run = profile.export_state();

    let mut game = Game::new_dungeon_with_starting_position(
        29,
        OPENING_ID,
        profile.starting_position(),
        Some("exp-isolated-1".into()),
    )
    .unwrap();
    assert_eq!(game.expedition_id(), "exp-isolated-1");

    // Verify battle roster reflects the custom starting position.
    let first_node = game.available_nodes()[0];
    game.dispatch(Command::SelectNode { id: first_node }).unwrap();
    let knight_cell = (7 * 8 + 1) as usize;
    let queen_cell = (6 * 8 + 3) as usize;
    let king_cell = (7 * 8 + 4) as usize;
    let snapshot = game.snapshot();
    assert!(snapshot
        .pieces
        .iter()
        .any(|p| p.owner == 0 && p.key == "knight" && p.cell == knight_cell));
    assert!(snapshot
        .pieces
        .iter()
        .any(|p| p.owner == 0 && p.key == "queen" && p.cell == queen_cell));
    assert!(snapshot
        .pieces
        .iter()
        .any(|p| p.owner == 0 && p.key == "king" && p.cell == king_cell && p.royal));

    // Mutate expedition state: move knight, keeping profile untouched.
    let knight_move = snapshot
        .moves
        .iter()
        .find(|m| m.from == knight_cell)
        .expect("knight has a legal opening move");
    game.dispatch(Command::Move {
        from: knight_move.from,
        to: knight_move.to,
        promotion: None,
    })
    .unwrap();

    // Even if an expedition recruits or loses pieces, the persistent profile does not change.
    assert_eq!(profile.export_state(), saved_profile_before_run);
}

#[test]
fn reward_settlement_is_atomic_and_idempotent_across_retries_and_save_mismatches() {
    let mut profile = Profile::new();
    let game = Game::new_dungeon_with_starting_position(
        7,
        OPENING_ID,
        profile.starting_position(),
        Some("exp-settle-42".into()),
    )
    .unwrap();

    // Atomic validation failure: invalid piece kind inside grant rejects the whole bundle.
    let before_bad = profile.export_state();
    assert_eq!(
        profile.apply_reward_grant(PermanentRewardGrant {
            grant_id: "bad-grant".into(),
            pieces: vec![
                PieceGrant::new(PAWN, None),
                PieceGrant::new(9999, None),
            ],
            join_shards: 0,
            position_shards: 0,
            join_contracts: 2,
            position_swaps: 1,
        }),
        Err(ProfileError::UnknownPiece(9999))
    );
    assert_eq!(profile.export_state(), before_bad);
    assert!(!profile.has_applied_transaction("bad-grant"));

    let summary = game.expedition_summary();
    assert_eq!(summary.expedition_id, "exp-settle-42");
    assert_eq!(summary.settlement_id, "expedition:exp-settle-42");
    assert!(summary.is_product_run);

    // Suppose the run finished and permanent rewards are granted under settlement_id.
    let reward_bundle = PermanentRewardGrant {
        grant_id: summary.settlement_id.clone(),
        pieces: vec![PieceGrant::new(
            BISHOP,
            Some(AcquisitionSource::ExpeditionRecruit {
                expedition_id: summary.expedition_id.clone(),
                source: RecruitmentSource::Rest,
            }),
        )],
        join_shards: 0,
        position_shards: 0,
        join_contracts: 1,
        position_swaps: 1,
    };
    let receipt = profile.apply_reward_grant(reward_bundle.clone()).unwrap();
    assert_eq!(receipt.registered_piece_ids.len(), 1);
    assert_eq!(profile.inventory().len(), 1);
    assert_eq!(profile.currencies().join_contracts, 1);

    // Simulating an expedition save rollback / retry attempting the same settlement_id again:
    let saved_after_settle = profile.export_state();
    assert_eq!(
        profile.apply_reward_grant(reward_bundle),
        Err(ProfileError::DuplicateTransaction("expedition:exp-settle-42".into()))
    );
    assert_eq!(profile.export_state(), saved_after_settle);

    // Restoring profile save preserves applied_transactions so retries still cannot duplicate.
    let restored = Profile::restore_state(saved_after_settle).unwrap();
    assert!(restored.has_applied_transaction("expedition:exp-settle-42"));
    assert!(game.recruited_pieces().is_empty());
}

#[test]
fn profile_save_round_trips_and_continues_identically_after_restore() {
    let mut profile = Profile::new();
    let receipt = profile
        .apply_reward_grant(grant(
            "roundtrip-seed",
            vec![
                (
                    KNIGHT,
                    Some(AcquisitionSource::ExpeditionRecruit {
                        expedition_id: "exp-9".into(),
                        source: RecruitmentSource::BattleCapture,
                    }),
                ),
                (ROOK, Some(AcquisitionSource::Grant { label: "bonus".into() })),
            ],
            2,
            1,
        ))
        .unwrap();
    let knight_id = receipt.registered_piece_ids[0];
    let rook_id = receipt.registered_piece_ids[1];
    let policy = FormationPolicy::default();
    profile
        .use_join_contract(knight_id, Position::new(1, 7), &policy, Some("rt-join-1"))
        .unwrap();

    profile
        .use_join_contract(rook_id, Position::new(3, 7), &policy, Some("rt-replace-queen"))
        .unwrap();

    let saved = profile.export_state();
    let json = serde_json::to_string(&saved).unwrap();
    let decoded = ProfileSave::from_json(&json).unwrap();
    assert_eq!(saved, decoded);
    let mut restored = Profile::restore_state(decoded).unwrap();
    assert_eq!(profile.export_state(), restored.export_state());

    // Apply the same follow-up commands after restoring the displaced baseline queen.
    for profile in [&mut profile, &mut restored] {
        profile.return_starting_piece(Position::new(3, 7), Some("rt-return-rook")).unwrap();
        profile
            .use_join_contract(rook_id, Position::new(0, 7), &policy, Some("rt-join-2"))
            .unwrap();
        profile
            .use_position_swap(Position::new(0, 7), Position::new(0, 6), &policy, Some("rt-swap-1"))
            .unwrap();
        assert_eq!(profile.inventory().count_kind(QUEEN), 1);
        assert_eq!(profile.currencies().join_contracts, 2);
        assert_eq!(profile.currencies().position_swaps, 1);
    }

    assert_eq!(profile.export_state(), restored.export_state());
    assert_eq!(profile.snapshot(), restored.snapshot());
}

#[test]
fn previous_profile_schema_v3_migrates_without_losing_state_and_replays_next_action() {
    let mut profile = Profile::new();
    let receipt = profile
        .apply_reward_grant(grant("legacy-v3-seed", vec![(KNIGHT, None)], 1, 1))
        .unwrap();
    let knight_id = receipt.registered_piece_ids[0];
    let policy = FormationPolicy::default();
    profile
        .use_join_contract(knight_id, Position::new(1, 7), &policy, Some("legacy-join"))
        .unwrap();

    let saved_v3 = profile.export_state();
    let mut legacy = serde_json::to_value(&saved_v3).unwrap();
    legacy["header"]["schema_version"] = serde_json::json!(3);
    legacy["starting_position"]
        .as_object_mut()
        .unwrap()
        .remove("developer_modified");
    let legacy_json = serde_json::to_string(&legacy).unwrap();

    let migrated = ProfileSave::from_json(&legacy_json).unwrap();
    assert_eq!(migrated.header.schema_version, PROFILE_SCHEMA_VERSION);
    assert!(!migrated.starting_position.developer_modified);
    let mut restored = Profile::restore_state(migrated).unwrap();
    assert_eq!(restored.export_state(), saved_v3);
    assert_eq!(restored.snapshot(), profile.snapshot());

    for profile in [&mut profile, &mut restored] {
        profile.return_starting_piece(Position::new(3, 7), Some("legacy-return")).unwrap();
        assert!(profile.starting_position().slot_at(Position::new(3, 7)).is_none());
        assert_eq!(profile.inventory().count_kind(QUEEN), 1);
        assert_eq!(profile.export_state().currencies, saved_v3.currencies);
    }
    assert_eq!(profile.export_state(), restored.export_state());
    assert_eq!(profile.snapshot(), restored.snapshot());
}

#[test]
fn profile_restores_account_progress_from_profiles_with_legacy_pieces() {
    use chesslayer::content::pieces::{DOUBLE_KING, ROYAL_KNIGHT};
    use chesslayer::save::{ClearRewardCandidateSave, PendingClearRewardSave, PieceKey};

    let mut profile = Profile::new();
    let ids = profile
        .apply_reward_grant(grant(
            "legacy-pieces",
            vec![(KNIGHT, None), (ROOK, None), (QUEEN, None), (BISHOP, None)],
            1,
            1,
        ))
        .unwrap()
        .registered_piece_ids;
    profile
        .use_join_contract(ids[0], Position::new(1, 7), &FormationPolicy::default(), None)
        .unwrap();

    let mut legacy = profile.export_state();
    legacy.max_ascension_unlocked = 2;
    for (entry, key) in legacy.inventory.pieces.iter_mut().zip([
        "prime_minister", "centaur", "typhoon", "divine_egg",
    ]) {
        entry.piece = PieceKey(key.into());
    }
    legacy.pending_clear_reward = Some(PendingClearRewardSave {
        ascension_unlocked: None,
        expedition_id: "legacy-expedition".into(),
        dungeon_id: "mono".into(),
        claimed: false,
        candidates: vec![
            ClearRewardCandidateSave {
                source_piece_id: 200,
                piece: PieceKey("centaur".into()),
                random_abilities: vec![],
            },
            ClearRewardCandidateSave {
                source_piece_id: 201,
                piece: PieceKey("typhoon".into()),
                random_abilities: vec![],
            },
        ],
    });
    for slot in &mut legacy.starting_position.slots {
        if slot.owned_piece_id == Some(ids[0]) {
            slot.piece = PieceKey("prime_minister".into());
        } else if slot.royal {
            slot.piece = PieceKey("typhoon".into());
            slot.owned_piece_id = Some(ids[2]);
        }
    }

    let mut restored = Profile::restore_state(legacy.clone()).unwrap();
    assert_eq!(restored.inventory().get(ids[0]).unwrap().kind, DOUBLE_KING);
    assert_eq!(restored.inventory().get(ids[1]).unwrap().kind, ROYAL_KNIGHT);
    assert!(restored.inventory().get(ids[2]).is_none());
    assert!(restored.inventory().get(ids[3]).is_none());
    let royal_slot = restored.starting_position().slots().iter().find(|slot| slot.royal).unwrap();
    assert_eq!(royal_slot.kind, KING);
    assert_eq!(royal_slot.owned_piece_id, None);

    let migrated = restored.export_state();
    assert_eq!(migrated.currencies, legacy.currencies);
    assert_eq!(migrated.applied_transactions, legacy.applied_transactions);
    assert_eq!(migrated.max_ascension_unlocked, 2);
    assert_eq!(migrated.inventory.next_piece_id, legacy.inventory.next_piece_id);
    let mut reloaded = Profile::restore_state(migrated.clone()).unwrap();
    assert_eq!(reloaded.export_state(), migrated);
    for profile in [&mut restored, &mut reloaded] {
        let claimed = profile.claim_clear_reward("legacy-expedition", 200).unwrap();
        assert_eq!(profile.inventory().get(claimed).unwrap().kind, ROYAL_KNIGHT);
    }
    assert_eq!(reloaded.export_state(), restored.export_state());
}

#[test]
fn profile_save_rejects_corrupted_references_and_invalid_formations() {
    let mut profile = Profile::new();
    let id = profile.register_owned_piece(KNIGHT, None).unwrap();
    let base_save = profile.export_state();

    // Unsupported schema version
    let mut bad_schema = base_save.clone();
    bad_schema.header.schema_version = 999;
    let bad_schema_json = serde_json::to_string(&bad_schema).unwrap();
    assert!(matches!(
        ProfileSave::from_json(&bad_schema_json),
        Err(SaveError::UnsupportedSchema { found: 999, expected: PROFILE_SCHEMA_VERSION })
    ));

    // Dangling owned_piece_id reference in starting_position
    let mut dangling_ref = base_save.clone();
    dangling_ref.starting_position.slots.push(chesslayer::save::StartingSlotSave {
        cell: 56,
        piece: "knight".into(),
        owned_piece_id: Some(id + 50),
        royal: false,
    });
    assert!(matches!(
        Profile::restore_state(dangling_ref),
        Err(SaveError::InvalidReference { .. })
    ));

    // Missing royal slot
    let mut no_royal = base_save.clone();
    for slot in &mut no_royal.starting_position.slots {
        slot.royal = false;
    }
    assert!(matches!(
        Profile::restore_state(no_royal.clone()),
        Err(SaveError::InvalidState { .. })
    ));

    // Empty starting position without the developer marker is still rejected.
    let mut empty = base_save.clone();
    empty.starting_position.slots.clear();
    assert!(matches!(
        Profile::restore_state(empty),
        Err(SaveError::InvalidState { .. })
    ));

    // Developer marker waives emptiness/royal checks only, not structural validation.
    let mut no_royal_dev = no_royal;
    no_royal_dev.starting_position.developer_modified = true;
    assert!(Profile::restore_state(no_royal_dev).is_ok());

    // Duplicate cell in starting_position
    let mut dup_cell = base_save;
    dup_cell.starting_position.slots[1].cell = dup_cell.starting_position.slots[0].cell;
    assert!(matches!(
        Profile::restore_state(dup_cell.clone()),
        Err(SaveError::DuplicateId { .. })
    ));
    dup_cell.starting_position.developer_modified = true;
    assert!(matches!(
        Profile::restore_state(dup_cell),
        Err(SaveError::DuplicateId { .. })
    ));
}

#[test]
fn developer_formation_actions_return_or_remove_pieces_and_round_trip_modified_states() {
    let mut profile = Profile::new();
    let queen_position = Position::new(3, 7);
    let king_position = Position::new(4, 7);
    let policy = FormationPolicy::default();

    // Returning a baseline slot without an owned id registers a new inventory piece.
    let revision = profile.revision();
    profile.developer_return_starting_piece(queen_position).unwrap();
    assert_eq!(profile.revision(), revision + 1);
    assert!(profile.starting_position().slot_at(queen_position).is_none());
    assert_eq!(profile.inventory().len(), 1);
    let returned_id = profile.inventory().pieces().next().unwrap().id;
    assert_eq!(profile.inventory().get(returned_id).unwrap().kind, QUEEN);
    let snapshot = profile.snapshot();
    assert!(!snapshot
        .inventory
        .iter()
        .find(|piece| piece.id == returned_id)
        .unwrap()
        .deployed);

    // Valid non-empty formation remains accepted without the developer marker.
    let valid_saved = profile.export_state();
    assert!(!valid_saved.starting_position.developer_modified);
    let restored_valid = Profile::restore_state(
        ProfileSave::from_json(&serde_json::to_string(&valid_saved).unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(restored_valid.export_state(), valid_saved);

    // Royal pieces are protected from both return and removal.
    let before_royal = profile.export_state();
    let revision_before_royal = profile.revision();
    assert_eq!(
        profile.developer_return_starting_piece(king_position),
        Err(ProfileError::CannotRemoveRoyal)
    );
    assert_eq!(
        profile.developer_remove_starting_piece(king_position),
        Err(ProfileError::CannotRemoveRoyal)
    );
    assert_eq!(profile.revision(), revision_before_royal);
    assert_eq!(profile.export_state(), before_royal);
    let royal_slot = profile.starting_position().slot_at(king_position).unwrap();
    assert_eq!(royal_slot.kind, KING);
    assert!(royal_slot.royal);

    // Clearing with only a royal left is a no-op.
    profile.developer_clear_starting_position();
    assert_eq!(profile.revision(), revision_before_royal);
    assert_eq!(profile.starting_position().slots().len(), 1);
    assert!(profile.starting_position().slots()[0].royal);

    profile.developer_reset_starting_position();
    assert_eq!(
        profile.starting_position(),
        &StartingPosition::default_formation()
    );
    assert_eq!(profile.inventory().len(), 1);

    // Missing cells fail without mutating the profile.
    let before_missing = profile.export_state();
    assert_eq!(
        profile.developer_return_starting_piece(Position::new(0, 7)),
        Err(ProfileError::CellEmpty(Position::new(0, 7)))
    );
    assert_eq!(
        profile.developer_remove_starting_piece(Position::new(0, 7)),
        Err(ProfileError::CellEmpty(Position::new(0, 7)))
    );
    assert_eq!(profile.export_state(), before_missing);

    // Clearing returns non-royal baseline slots, keeps the royal slot, and leaves owned pieces in inventory.
    let mut cleared = Profile::new();
    let receipt = cleared
        .apply_reward_grant(grant("dev-clear-setup", vec![(KNIGHT, None)], 1, 0))
        .unwrap();
    let knight_id = receipt.registered_piece_ids[0];
    cleared
        .use_join_contract(knight_id, Position::new(1, 7), &policy, Some("dev-clear-join"))
        .unwrap();
    let revision = cleared.revision();
    cleared.developer_clear_starting_position();
    assert_eq!(cleared.revision(), revision + 1);
    assert_eq!(cleared.starting_position().slots().len(), 1);
    let royal_slot = &cleared.starting_position().slots()[0];
    assert_eq!(royal_slot.kind, KING);
    assert!(royal_slot.royal);
    assert_eq!(royal_slot.position, Position::new(4, 7));
    assert_eq!(cleared.inventory().len(), 2);
    assert_eq!(cleared.inventory().count_kind(QUEEN), 1);
    assert_eq!(cleared.inventory().count_kind(KING), 0);
    assert_eq!(cleared.inventory().count_kind(KNIGHT), 1);
    assert_eq!(cleared.inventory().get(knight_id).unwrap().kind, KNIGHT);
    assert!(cleared.snapshot().inventory.iter().all(|piece| !piece.deployed));

    let cleared_saved = cleared.export_state();
    assert!(!cleared_saved.starting_position.developer_modified);
    let mut restored_cleared = Profile::restore_state(
        ProfileSave::from_json(&serde_json::to_string(&cleared_saved).unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(restored_cleared.export_state(), cleared_saved);
    assert_eq!(restored_cleared.snapshot(), cleared.snapshot());

    let revision = restored_cleared.revision();
    restored_cleared.developer_clear_starting_position();
    assert_eq!(restored_cleared.revision(), revision);
    cleared.developer_reset_starting_position();
    restored_cleared.developer_reset_starting_position();
    assert_eq!(cleared.export_state(), restored_cleared.export_state());
    assert_eq!(cleared.snapshot(), restored_cleared.snapshot());

    // Removing a deployed owned piece deletes it from the permanent inventory too.
    let mut removed = Profile::new();
    let receipt = removed
        .apply_reward_grant(grant("dev-remove-setup", vec![(ROOK, None)], 1, 0))
        .unwrap();
    let rook_id = receipt.registered_piece_ids[0];
    removed
        .use_join_contract(rook_id, Position::new(0, 7), &policy, Some("dev-remove-join"))
        .unwrap();
    removed
        .developer_remove_starting_piece(Position::new(0, 7))
        .unwrap();
    assert!(removed.starting_position().slot_at(Position::new(0, 7)).is_none());
    assert!(removed.inventory().get(rook_id).is_none());
    assert_eq!(removed.inventory().len(), 0);
}

#[test]
fn developer_inventory_deletion_removes_pieces_and_deployed_slots_and_round_trips() {
    let mut profile = Profile::new();
    let policy = FormationPolicy::default();
    let receipt = profile
        .apply_reward_grant(grant(
            "dev-inv-del-setup",
            vec![(KNIGHT, None), (BISHOP, None), (ROOK, None)],
            1,
            0,
        ))
        .unwrap();
    let knight_id = receipt.registered_piece_ids[0];
    let bishop_id = receipt.registered_piece_ids[1];
    let rook_id = receipt.registered_piece_ids[2];
    profile
        .use_join_contract(knight_id, Position::new(1, 7), &policy, Some("dev-inv-del-join"))
        .unwrap();
    assert!(profile.snapshot().inventory.iter().any(|piece| piece.id == knight_id && piece.deployed));

    // Undeployed piece deletion only affects the inventory.
    let revision = profile.revision();
    profile.developer_remove_owned_piece(bishop_id).unwrap();
    assert_eq!(profile.revision(), revision + 1);
    assert!(profile.inventory().get(bishop_id).is_none());
    assert_eq!(profile.starting_position().slots().len(), 3);

    // Missing ids fail without mutating the profile.
    let before_missing = profile.export_state();
    let revision = profile.revision();
    assert_eq!(
        profile.developer_remove_owned_piece(bishop_id),
        Err(ProfileError::PieceNotOwned(bishop_id))
    );
    assert_eq!(profile.revision(), revision);
    assert_eq!(profile.export_state(), before_missing);

    // Removing an undeployed piece keeps the same state across save/restore and the same next action.
    let saved = profile.export_state();
    let mut restored = Profile::restore_state(
        ProfileSave::from_json(&serde_json::to_string(&saved).unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(restored.export_state(), saved);
    assert_eq!(restored.snapshot(), profile.snapshot());

    for target in [&mut profile, &mut restored] {
        target.developer_remove_owned_piece(knight_id).unwrap();
    }
    assert!(profile.starting_position().slot_at(Position::new(1, 7)).is_none());
    assert!(profile.inventory().get(knight_id).is_none());
    assert_eq!(restored.export_state(), profile.export_state());
    assert_eq!(restored.snapshot(), profile.snapshot());

    // Clearing the inventory removes remaining owned pieces and any deployed owned slots,
    // while preserving baseline royal/non-royal slots.
    for target in [&mut profile, &mut restored] {
        let revision = target.revision();
        target.developer_clear_inventory();
        assert_eq!(target.revision(), revision + 1);
    }
    assert!(profile.inventory().is_empty());
    assert!(profile.inventory().get(rook_id).is_none());
    assert_eq!(profile.starting_position().slots().len(), 2);
    assert!(profile.starting_position().slot_at(Position::new(3, 7)).is_some());
    let royal = profile.starting_position().slot_at(Position::new(4, 7)).unwrap();
    assert!(royal.royal);
    assert_eq!(restored.export_state(), profile.export_state());
    assert_eq!(restored.snapshot(), profile.snapshot());

    // Clearing an already empty inventory is a no-op.
    let revision = profile.revision();
    profile.developer_clear_inventory();
    assert_eq!(profile.revision(), revision);
    let cleared = profile.export_state();
    let restored_cleared = Profile::restore_state(
        ProfileSave::from_json(&serde_json::to_string(&cleared).unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(restored_cleared.export_state(), cleared);
    assert_eq!(restored_cleared.snapshot(), profile.snapshot());
}

#[test]
fn developer_delete_starting_pieces_removes_non_royal_and_deployed_owned_and_round_trips() {
    let mut profile = Profile::new();
    let policy = FormationPolicy::default();
    let receipt = profile
        .apply_reward_grant(grant(
            "dev-del-all-setup",
            vec![(KNIGHT, None), (BISHOP, None)],
            1,
            0,
        ))
        .unwrap();
    let knight_id = receipt.registered_piece_ids[0];
    let bishop_id = receipt.registered_piece_ids[1];
    profile
        .use_join_contract(knight_id, Position::new(1, 7), &policy, Some("dev-del-all-join"))
        .unwrap();

    let revision = profile.revision();
    profile.developer_delete_starting_pieces();
    assert_eq!(profile.revision(), revision + 1);
    assert_eq!(profile.starting_position().slots().len(), 1);
    let royal = &profile.starting_position().slots()[0];
    assert_eq!(royal.kind, KING);
    assert!(royal.royal);
    assert_eq!(royal.position, Position::new(4, 7));
    // Baseline queen slot deleted without creating an inventory piece; deployed knight deleted.
    assert_eq!(profile.inventory().len(), 1);
    assert!(profile.inventory().get(knight_id).is_none());
    assert!(profile.inventory().get(bishop_id).is_some());

    // Only a royal remains: deletion is a no-op.
    let revision = profile.revision();
    profile.developer_delete_starting_pieces();
    assert_eq!(profile.revision(), revision);

    let saved = profile.export_state();
    let mut restored = Profile::restore_state(
        ProfileSave::from_json(&serde_json::to_string(&saved).unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(restored.export_state(), saved);
    assert_eq!(restored.snapshot(), profile.snapshot());

    // Same next command after restore produces the same state.
    profile.developer_reset_starting_position();
    restored.developer_reset_starting_position();
    assert_eq!(restored.export_state(), profile.export_state());
    assert_eq!(restored.snapshot(), profile.snapshot());
}

#[test]
fn game_save_preserves_custom_starting_position_and_recruitment_records() {
    let formation = StartingPosition::from_slots(vec![
        StartingSlot {
            position: Position::new(2, 7),
            kind: BISHOP,
            owned_piece_id: None,
            royal: false,
        },
        StartingSlot {
            position: Position::new(4, 7),
            kind: KING,
            owned_piece_id: None,
            royal: true,
        },
    ])
    .unwrap();

    let mut game = Game::new_dungeon_with_starting_position(
        55,
        OPENING_ID,
        &formation,
        Some("exp-custom-save".into()),
    )
    .unwrap();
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

    let mut profile = Profile::new();
    let policy = FormationPolicy::default();
    let grant_receipt = profile
        .apply_reward_grant(grant("prep-leak", vec![(KNIGHT, None)], 1, 0))
        .unwrap();
    let knight_id = grant_receipt.registered_piece_ids[0];
    profile
        .use_join_contract(knight_id, Position::new(1, 7), &policy, Some("join-leak"))
        .unwrap();

    // Expedition 1 receives carried health/attack adjustments, upgrades, and persistent statuses.
    let exp1_config: ExpeditionDebugConfig = serde_json::from_value(serde_json::json!({
        "seed": 19,
        "dungeon": OPENING_ID,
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
    let combat = exp1.active_dungeon().normal_encounters[0].index;
    exp1.debug_enter_node(NodeKind::Combat, Some(combat)).unwrap();
    let exp1_snap = exp1.snapshot();
    assert!(exp1_snap.pieces.iter().any(|p| p.id == 3 && p.kind == MASKED_LADY && !p.statuses.is_empty()));
    assert!(exp1_snap.pieces.iter().any(|p| p.id == 10 && p.statuses.iter().any(|s| s.id == chesslayer::VisibleStatusId::Status(StatusId::Pest))));
    exp1.debug_finish_battle(chesslayer::ENEMY).unwrap();

    // Expedition 2 starts from the same profile and must be completely clean.
    let mut exp2 = Game::new_dungeon_with_starting_position(
        23,
        OPENING_ID,
        profile.starting_position(),
        Some("exp-clean-2".into()),
    )
    .unwrap();
    let combat_id = exp2
        .available_nodes()
        .into_iter()
        .find(|&id| exp2.map.nodes[id].kind == NodeKind::Combat)
        .unwrap();
    exp2.dispatch(Command::SelectNode { id: combat_id }).unwrap();
    let exp2_snap = exp2.snapshot();

    let baseline_exp = Game::new_dungeon_with_starting_position(
        23,
        OPENING_ID,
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
        assert!(piece.statuses.is_empty(), "piece {} leaked statuses", piece.id);
        if piece.kind == KNIGHT {
            assert_eq!(piece.stats.health, expected_knight_hp);
            assert_eq!(piece.stats.max_health, expected_knight_hp);
        }
    }
    assert!(exp2_snap.rest_options.iter().all(|opt| opt.upgrades.is_empty()));
}

#[test]
fn expedition_piece_death_upgrade_and_incineration_preserve_profile_and_save() {
    use chesslayer::content::pieces::MASKED_LADY;
    use chesslayer::game::ExpeditionDebugConfig;
    use chesslayer::map::NodeKind;
    use chesslayer::PLAYER;

    let mut profile = Profile::new();
    let policy = FormationPolicy::default();
    let receipt = profile
        .apply_reward_grant(grant("prep-mutate", vec![(KNIGHT, None)], 1, 0))
        .unwrap();
    profile
        .use_join_contract(
            receipt.registered_piece_ids[0],
            Position::new(1, 7),
            &policy,
            Some("join-mutate"),
        )
        .unwrap();
    let profile_before = profile.export_state();

    // Start an expedition from a custom roster matching the profile, then dead + upgrade + incinerate.
    let config: ExpeditionDebugConfig = serde_json::from_value(serde_json::json!({
        "seed": 31,
        "dungeon": OPENING_ID,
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
    let combat = game.active_dungeon().normal_encounters[0].index;
    game.debug_enter_node(NodeKind::Combat, Some(combat)).unwrap();
    game.debug_finish_battle(PLAYER).unwrap();
    game.dispatch(Command::ContinueReward).unwrap();

    let saved = game.export_state();
    let decoded = GameSave::from_json(&serde_json::to_string(&saved).unwrap()).unwrap();
    let restored = Game::restore_state(decoded).unwrap();
    assert_eq!(restored.export_state(), saved);
    assert!(restored.snapshot().next_battle_pieces.iter().any(|p| p.id == 3 && p.kind == MASKED_LADY));
    assert!(!restored.snapshot().next_battle_pieces.iter().any(|p| p.id == 10));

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

    // Custom starting position: Queen moved to (3, 6), and (3, 7) is occupied by a Pawn!
    let mut profile = Profile::new();
    let policy = FormationPolicy::default();
    let receipt = profile
        .apply_reward_grant(grant("prep-reinf", vec![(PAWN, None)], 1, 1))
        .unwrap();
    profile
        .use_position_swap(
            Position::new(3, 7),
            Position::new(3, 6),
            &policy,
            Some("swap-queen-up"),
        )
        .unwrap();
    profile
        .use_join_contract(
            receipt.registered_piece_ids[0],
            Position::new(3, 7),
            &policy,
            Some("join-pawn-d1"),
        )
        .unwrap();
    assert_eq!(profile.starting_position().slots().len(), 3);

    // Build an expedition with a dead upgraded Queen (id < FIRST_RECRUIT_ID) at custom origin (3, 6)
    // and Pawn at (3, 7), with Relic::Reinforcement enabled.
    let config: ExpeditionDebugConfig = serde_json::from_value(serde_json::json!({
        "seed": 41,
        "dungeon": OPENING_ID,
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
    let combat = game.active_dungeon().normal_encounters[0].index;
    game.debug_enter_node(NodeKind::Combat, Some(combat)).unwrap();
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
fn profile_rejects_empty_expedition_id_corpse_and_trimmed_duplicate_transactions() {
    use chesslayer::content::pieces::CORPSE;

    let mut profile = Profile::new();
    let policy = FormationPolicy::default();

    assert_eq!(
        profile.register_owned_piece(CORPSE, None),
        Err(ProfileError::UnknownPiece(CORPSE))
    );
    assert_eq!(
        profile.apply_reward_grant(grant("bad-corpse", vec![(CORPSE, None)], 1, 0)),
        Err(ProfileError::UnknownPiece(CORPSE))
    );
    assert_eq!(profile.inventory().pieces().count(), 0);

    assert!(matches!(
        profile.register_owned_piece(
            PAWN,
            Some(AcquisitionSource::ExpeditionRecruit {
                expedition_id: "   ".into(),
                source: RecruitmentSource::BattleCapture,
            })
        ),
        Err(ProfileError::InvalidSource(_))
    ));
    assert!(matches!(
        profile.apply_reward_grant(grant(
            "bad-source",
            vec![(
                PAWN,
                Some(AcquisitionSource::ExpeditionRecruit {
                    expedition_id: "".into(),
                    source: RecruitmentSource::BattleCapture,
                })
            )],
            1,
            0
        )),
        Err(ProfileError::InvalidSource(_))
    ));

    let receipt = profile
        .apply_reward_grant(grant("g-trim", vec![(KNIGHT, None)], 2, 1))
        .unwrap();
    let knight_id = receipt.registered_piece_ids[0];
    assert_eq!(
        profile.apply_reward_grant(grant(" g-trim ", vec![], 1, 0)),
        Err(ProfileError::DuplicateTransaction("g-trim".into()))
    );

    profile
        .use_join_contract(knight_id, Position::new(1, 7), &policy, Some("req-j"))
        .unwrap();
    assert_eq!(
        profile.use_join_contract(knight_id, Position::new(2, 7), &policy, Some(" req-j ")),
        Err(ProfileError::DuplicateTransaction("req-j".into()))
    );

    profile
        .use_position_swap(
            Position::new(1, 7),
            Position::new(2, 7),
            &policy,
            Some("req-s"),
        )
        .unwrap();
    assert_eq!(
        profile.use_position_swap(
            Position::new(2, 7),
            Position::new(1, 7),
            &policy,
            Some(" req-s "),
        ),
        Err(ProfileError::DuplicateTransaction("req-s".into()))
    );

    // Save restoration must also reject CORPSE in owned_pieces or starting_position.
    let mut bad_owned = profile.export_state();
    bad_owned.inventory.pieces[0].piece = "corpse".into();
    assert!(matches!(
        Profile::restore_state(bad_owned),
        Err(SaveError::MissingDefinition { .. })
    ));

    let mut bad_slot = profile.export_state();
    bad_slot.starting_position.slots[0].piece = "corpse".into();
    assert!(matches!(
        Profile::restore_state(bad_slot),
        Err(SaveError::MissingDefinition { .. })
    ));
}

#[test]
fn chronicle_with_starting_position_round_trips_and_recruited_save_rejects_duplicates() {
    let mut profile = Profile::new();
    let policy = FormationPolicy::default();
    let receipt = profile
        .apply_reward_grant(grant("chronicle-prep", vec![(BISHOP, None)], 1, 0))
        .unwrap();
    profile
        .use_join_contract(
            receipt.registered_piece_ids[0],
            Position::new(2, 7),
            &policy,
            Some("chronicle-join"),
        )
        .unwrap();

    let mut chronicle = Game::new_chronicle_with_starting_position(
        77,
        profile.starting_position(),
        Some("exp-chronicle-custom".into()),
    )
    .unwrap();
    assert_eq!(chronicle.snapshot().expedition.total_floors, 3);
    assert_eq!(chronicle.snapshot().next_battle_pieces.len(), 3);

    let recruited_id = chronicle
        .recruit_piece_with_source(
            ROOK,
            Position::new(0, 7),
            None,
            RecruitmentSource::BattleCapture,
        )
        .unwrap();
    let saved = chronicle.export_state();
    let json = serde_json::to_string(&saved).unwrap();
    let decoded = GameSave::from_json(&json).unwrap();
    let restored = Game::restore_state(decoded).unwrap();
    assert_eq!(restored.expedition_id(), "exp-chronicle-custom");
    assert_eq!(restored.recruited_pieces().len(), 1);
    assert_eq!(restored.recruited_pieces()[0].piece_id, recruited_id);
    assert_eq!(restored.export_state(), saved);

    // Duplicate piece_id in recruited_pieces save must be rejected cleanly.
    let mut corrupted = saved;
    let dup = corrupted.current.recruited_pieces[0].clone();
    corrupted.current.recruited_pieces.push(dup);
    assert!(matches!(
        Game::restore_state(corrupted),
        Err(SaveError::DuplicateId { .. })
    ));
}

#[test]
fn permanent_inventory_stores_over_64_pieces_with_independent_random_abilities_and_round_trips() {
    let mut profile = Profile::new();
    let policy = FormationPolicy::default();

    // Register 70 knights (> 64 board squares) to verify no arbitrary 64-piece cap exists.
    let mut ids = Vec::new();
    for i in 0..70 {
        let abilities = if i % 2 == 0 {
            vec![RandomAbilityId::MaxManaPlus1]
        } else {
            vec![RandomAbilityId::MoveManaMinus1]
        };
        let id = profile
            .register_owned_piece_with_abilities(KNIGHT, abilities, None)
            .unwrap();
        ids.push(id);
    }
    assert_eq!(profile.inventory().len(), 70);
    assert_eq!(profile.inventory().count_kind(KNIGHT), 70);
    assert_eq!(
        profile.inventory().get(ids[0]).unwrap().random_abilities,
        vec![RandomAbilityId::MaxManaPlus1]
    );
    assert_eq!(
        profile.inventory().get(ids[1]).unwrap().random_abilities,
        vec![RandomAbilityId::MoveManaMinus1]
    );

    // Grant all 4 currencies and verify overflow protection + round-trip.
    let receipt = profile
        .apply_reward_grant(PermanentRewardGrant {
            grant_id: "shards-and-contracts".into(),
            pieces: vec![],
            join_shards: 15,
            position_shards: 20,
            join_contracts: 1,
            position_swaps: 1,
        })
        .unwrap();
    assert_eq!(receipt.join_shards_added, 15);
    assert_eq!(receipt.position_shards_added, 20);
    assert_eq!(profile.currencies().join_shards, 15);
    assert_eq!(profile.currencies().position_shards, 20);

    let overflow = profile.apply_reward_grant(PermanentRewardGrant {
        grant_id: "overflow-shards".into(),
        pieces: vec![],
        join_shards: u32::MAX,
        position_shards: 0,
        join_contracts: 0,
        position_swaps: 0,
    });
    assert_eq!(overflow, Err(ProfileError::CurrencyOverflow));
    assert_eq!(profile.currencies().join_shards, 15);

    // Save -> Restore round-trip and compare after identical next command.
    let saved = profile.export_state();
    assert_eq!(saved.header.schema_version, PROFILE_SCHEMA_VERSION);
    let json = serde_json::to_string(&saved).unwrap();
    let mut restored = Profile::restore_state(ProfileSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(restored.export_state(), saved);
    assert_eq!(restored.snapshot(), profile.snapshot());

    profile
        .use_join_contract(ids[0], Position::new(1, 7), &policy, Some("join-0"))
        .unwrap();
    restored
        .use_join_contract(ids[0], Position::new(1, 7), &policy, Some("join-0"))
        .unwrap();
    assert_eq!(profile.export_state(), restored.export_state());
    assert_eq!(profile.snapshot(), restored.snapshot());
}

#[test]
fn pending_clear_reward_and_schema_validation_reject_corrupted_or_old_saves() {
    let mut save = Profile::new().export_state();
    save.pending_clear_reward = Some(PendingClearRewardSave {
        ascension_unlocked: None,
        expedition_id: "exp-clear-1".into(),
        dungeon_id: OPENING_ID.into(),
        candidates: vec![
            ClearRewardCandidateSave {
                source_piece_id: 4,
                piece: "queen".into(),
                random_abilities: vec!["max_mana_plus_1".into()],
            },
            ClearRewardCandidateSave {
                source_piece_id: 6,
                piece: "rook".into(),
                random_abilities: vec![],
            },
        ],
        claimed: false,
    });
    let json = serde_json::to_string(&save).unwrap();
    let restored = Profile::restore_state(ProfileSave::from_json(&json).unwrap()).unwrap();
    let pending = restored.pending_clear_reward().unwrap();
    assert_eq!(pending.expedition_id, "exp-clear-1");
    assert_eq!(pending.dungeon_id, OPENING_ID);
    assert_eq!(pending.candidates.len(), 2);
    assert!(!pending.claimed);
    assert_eq!(restored.export_state(), save);

    // Reject duplicate candidate source_piece_id.
    let mut dup_cand = save.clone();
    dup_cand.pending_clear_reward.as_mut().unwrap().candidates[1].source_piece_id = 4;
    assert!(matches!(
        Profile::restore_state(dup_cand),
        Err(SaveError::DuplicateId { .. })
    ));

    // Reject CORPSE in clear reward candidates.
    let mut corpse_cand = save.clone();
    corpse_cand.pending_clear_reward.as_mut().unwrap().candidates[0].piece = "corpse".into();
    assert!(matches!(
        Profile::restore_state(corpse_cand),
        Err(SaveError::MissingDefinition { .. })
    ));

    // Reject empty random ability key in inventory.
    let mut bad_ability = save.clone();
    let mut p = Profile::new();
    p.register_owned_piece(ROOK, None).unwrap();
    let mut s = p.export_state();
    s.inventory.pieces[0].random_abilities.push("  ".into());
    assert!(matches!(
        Profile::restore_state(s),
        Err(SaveError::InvalidState { .. })
    ));
    let _ = &mut bad_ability;

    // Reject schema v1 save explicitly.
    let mut old_schema = save;
    old_schema.header.schema_version = 1;
    let old_json = serde_json::to_string(&old_schema).unwrap();
    assert!(matches!(
        ProfileSave::from_json(&old_json),
        Err(SaveError::UnsupportedSchema {
            found: 1,
            expected: PROFILE_SCHEMA_VERSION
        })
    ));

    // Reject unknown random ability key on restore.
    let mut unknown_ability = p.export_state();
    unknown_ability.inventory.pieces[0]
        .random_abilities
        .push("nonexistent_random_ability".into());
    assert!(matches!(
        Profile::restore_state(unknown_ability),
        Err(SaveError::MissingDefinition { .. })
    ));
}

#[test]
fn random_ability_catalog_keys_round_trip_through_profile_and_game_saves() {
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
        assert_eq!(serde_json::from_value::<RandomAbilityId>(key.into()).unwrap(), id);
        let stored_key = match id {
            MaxManaPlus1 => "max_mana_plus1",
            MoveManaMinus1 => "move_mana_minus1",
            _ => key,
        };
        assert_eq!(serde_json::to_value(id).unwrap(), stored_key);
    }
    let abilities: Vec<_> = catalog.into_iter().map(|(id, _)| id).collect();
    let mut profile = Profile::new();
    let receipt = profile
        .apply_reward_grant(PermanentRewardGrant {
            pieces: vec![PieceGrant {
                kind: KNIGHT,
                random_abilities: abilities.clone(),
                source: None,
            }],
            ..grant("catalog-round-trip", vec![], 1, 0)
        })
        .unwrap();
    let id = receipt.registered_piece_ids[0];
    profile
        .use_join_contract(id, Position::new(1, 7), &FormationPolicy::default(), None)
        .unwrap();
    let saved = profile.export_state();
    let json = serde_json::to_string(&saved).unwrap();
    let profile = Profile::restore_state(ProfileSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(profile.export_state(), saved);
    assert_eq!(profile.inventory().get(id).unwrap().random_abilities, abilities);

    let mut game = Game::new_dungeon_with_profile(19, OPENING_ID, &profile, None).unwrap();
    let node = game.available_nodes()[0];
    game.dispatch(Command::SelectNode { id: node }).unwrap();
    let snap = game.snapshot();
    let knight = snap.pieces.iter().find(|p| p.cell == 57).unwrap();
    assert_eq!(knight.random_abilities, abilities.iter().map(|id| id.view()).collect::<Vec<_>>());
    assert_eq!((knight.stats.attack, knight.stats.health, knight.stats.max_health), (4, 4, 4));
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
    let mut profile = Profile::new();
    let policy = FormationPolicy::default();
    let receipt = profile
        .apply_reward_grant(PermanentRewardGrant {
            grant_id: "random-ability-test".into(),
            pieces: vec![
                PieceGrant {
                    kind: KNIGHT,
                    random_abilities: vec![RandomAbilityId::MaxManaPlus1],
                    source: None,
                },
                PieceGrant {
                    kind: KNIGHT,
                    random_abilities: vec![RandomAbilityId::MoveManaMinus1],
                    source: None,
                },
            ],
            join_shards: 0,
            position_shards: 0,
            join_contracts: 2,
            position_swaps: 0,
        })
        .unwrap();
    let mana_knight = receipt.registered_piece_ids[0];
    let swift_knight = receipt.registered_piece_ids[1];
    profile
        .use_join_contract(mana_knight, Position::new(1, 7), &policy, Some("j1"))
        .unwrap();
    profile
        .use_join_contract(swift_knight, Position::new(6, 7), &policy, Some("j2"))
        .unwrap();

    let mut game = Game::new_dungeon_with_profile(
        19,
        OPENING_ID,
        &profile,
        Some("exp-random-abilities".into()),
    )
    .unwrap();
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
        restored.snapshot().pieces.iter().find(|p| p.cell == 45).unwrap().move_mana_cost,
        Some(1)
    );

    // Next turn recovers 5 mana on both live and restored games.
    game.dispatch(Command::EndTurn).unwrap();
    restored.dispatch(Command::EndTurn).unwrap();
    game.dispatch(Command::EnemyStep).unwrap();
    restored.dispatch(Command::EnemyStep).unwrap();
    assert_eq!(game.battle.mana(), Some(5));
    assert_eq!(restored.battle.mana(), Some(5));

    // Removing the MaxManaPlus1 knight reverts max mana back to baseline 4 on next turn.
    let mana_knight_battle_id = b1.id;
    game.battle.force_remove(&[mana_knight_battle_id]).unwrap();
    game.dispatch(Command::EndTurn).unwrap();
    game.dispatch(Command::EnemyStep).unwrap();
    assert_eq!(game.battle.mana(), Some(4));
}

#[test]
fn clear_reward_excludes_dead_pieces_prevents_reroll_and_blocks_duplicate_claims() {
    let mut profile = Profile::new();
    let policy = FormationPolicy::default();
    let receipt = profile
        .apply_reward_grant(PermanentRewardGrant {
            grant_id: "clear-setup".into(),
            pieces: vec![
                PieceGrant {
                    kind: KNIGHT,
                    random_abilities: vec![RandomAbilityId::MaxManaPlus1],
                    source: None,
                },
                PieceGrant {
                    kind: ROOK,
                    random_abilities: vec![RandomAbilityId::MoveManaMinus1],
                    source: None,
                },
            ],
            join_shards: 0,
            position_shards: 0,
            join_contracts: 2,
            position_swaps: 0,
        })
        .unwrap();
    profile
        .use_join_contract(receipt.registered_piece_ids[0], Position::new(1, 7), &policy, Some("c-j1"))
        .unwrap();
    profile
        .use_join_contract(receipt.registered_piece_ids[1], Position::new(0, 7), &policy, Some("c-j2"))
        .unwrap();

    let mut game = Game::new_dungeon_with_profile(
        29,
        OPENING_ID,
        &profile,
        Some("exp-clear-flow".into()),
    )
    .unwrap();
    let boss_encounter = game
        .map
        .nodes
        .iter()
        .find(|n| n.kind == NodeKind::Boss)
        .and_then(|n| n.encounter);
    game.debug_enter_node(NodeKind::Boss, boss_encounter).unwrap();
    // Kill the starting Queen (piece_id = 4) before finishing the boss battle.
    game.battle.force_remove(&[4]).unwrap();
    game.debug_finish_battle(chesslayer::PLAYER).unwrap();
    game.dispatch(Command::ContinueReward).unwrap();
    assert_eq!(
        game.outcome(),
        Some(chesslayer::game::ExpeditionOutcome::Victory)
    );

    // Victory must NOT revive dead Queen, so survivors exclude source_piece_id == 4.
    let survivors = game.surviving_pieces();
    assert!(survivors.iter().all(|s| s.source_piece_id != 4));
    assert_eq!(survivors.len(), 3); // King + Knight + Rook

    let prepared = profile
        .prepare_clear_reward_from_game(&game, &ClearRewardPolicy::default())
        .unwrap()
        .clone();
    assert_eq!(prepared.expedition_id, "exp-clear-flow");
    assert_eq!(prepared.dungeon_id, OPENING_ID);
    assert!(!prepared.claimed);
    assert_eq!(prepared.candidates.len(), 3);
    assert!(prepared.candidates.iter().all(|c| c.source_piece_id != 4));

    // Candidates must contain unique source_piece_ids.
    let unique_ids: std::collections::BTreeSet<_> =
        prepared.candidates.iter().map(|c| c.source_piece_id).collect();
    assert_eq!(unique_ids.len(), prepared.candidates.len());

    // Save/load before claiming must preserve exact candidates and never re-roll.
    let saved_pending = profile.export_state();
    let mut restored_pending =
        Profile::restore_state(ProfileSave::from_json(&serde_json::to_string(&saved_pending).unwrap()).unwrap())
            .unwrap();
    let prepared_again = restored_pending
        .prepare_clear_reward_from_game(&game, &ClearRewardPolicy::default())
        .unwrap()
        .clone();
    assert_eq!(prepared_again, prepared);

    // Claim the Knight candidate (kind == KNIGHT) which carries MaxManaPlus1.
    let chosen = prepared
        .candidates
        .iter()
        .find(|c| c.kind == KNIGHT)
        .unwrap()
        .clone();
    let before_count = profile.inventory().len();
    let owned_id = profile
        .claim_clear_reward("exp-clear-flow", chosen.source_piece_id)
        .unwrap();
    assert_eq!(profile.inventory().len(), before_count + 1);
    let owned = profile.inventory().get(owned_id).unwrap();
    assert_eq!(owned.kind, KNIGHT);
    assert_eq!(owned.random_abilities, vec![RandomAbilityId::MaxManaPlus1]);
    assert_eq!(
        owned.source,
        Some(AcquisitionSource::DungeonClear {
            expedition_id: "exp-clear-flow".into(),
            dungeon_id: OPENING_ID.into(),
        })
    );
    assert!(profile.pending_clear_reward().unwrap().claimed);

    // Duplicate claim on the same expedition must be rejected.
    let other_id = prepared
        .candidates
        .iter()
        .find(|c| c.source_piece_id != chosen.source_piece_id)
        .unwrap()
        .source_piece_id;
    assert_eq!(
        profile.claim_clear_reward("exp-clear-flow", other_id),
        Err(ProfileError::ClearRewardAlreadyClaimed("exp-clear-flow".into()))
    );
    assert_eq!(profile.inventory().len(), before_count + 1);

    // After reload, duplicate claim or re-prepare of the same expedition cannot grant another piece.
    let saved_claimed = profile.export_state();
    let mut restored_claimed =
        Profile::restore_state(ProfileSave::from_json(&serde_json::to_string(&saved_claimed).unwrap()).unwrap())
            .unwrap();
    assert_eq!(restored_claimed.export_state(), saved_claimed);
    assert_eq!(
        restored_claimed.claim_clear_reward("exp-clear-flow", chosen.source_piece_id),
        Err(ProfileError::ClearRewardAlreadyClaimed("exp-clear-flow".into()))
    );
    let still_claimed = restored_claimed
        .prepare_clear_reward_from_game(&game, &ClearRewardPolicy::default())
        .unwrap();
    assert!(still_claimed.claimed);
}

#[test]
fn clear_reward_policy_filters_deduplicates_and_validates_run_state() {
    let mut profile = Profile::new();

    // Non-victorious run rejected.
    let ongoing = Game::new_dungeon_with_profile(5, OPENING_ID, &profile, Some("exp-ongoing".into()))
        .unwrap();
    assert_eq!(
        profile.prepare_clear_reward_from_game(&ongoing, &ClearRewardPolicy::default()),
        Err(ProfileError::ExpeditionNotVictorious)
    );

    // Simulator run rejected.
    let mut sim = Game::new_simulator(&chesslayer::game::SimulatorConfig {
        encounter: 0,
        seed: 5,
        relics: vec![],
        upgrades: vec![],
    })
    .unwrap();
    sim.debug_finish_battle(chesslayer::PLAYER).ok();
    assert_eq!(
        profile.prepare_clear_reward_from_game(&sim, &ClearRewardPolicy::default()),
        Err(ProfileError::NonProductRun)
    );

    // Filter out royal, starting pieces, deployed owned pieces, and duplicate IDs.
    let survivors = vec![
        ExpeditionSurvivor {
            source_piece_id: 5,
            kind: KING,
            random_abilities: vec![],
            royal: true,
            is_starting: true,
            from_permanent_inventory: false,
        },
        ExpeditionSurvivor {
            source_piece_id: 4,
            kind: QUEEN,
            random_abilities: vec![],
            royal: false,
            is_starting: true,
            from_permanent_inventory: true,
        },
        ExpeditionSurvivor {
            source_piece_id: 3_000_001,
            kind: BISHOP,
            random_abilities: vec![RandomAbilityId::MoveManaMinus1],
            royal: false,
            is_starting: false,
            from_permanent_inventory: false,
        },
        ExpeditionSurvivor {
            source_piece_id: 3_000_001,
            kind: BISHOP,
            random_abilities: vec![RandomAbilityId::MoveManaMinus1],
            royal: false,
            is_starting: false,
            from_permanent_inventory: false,
        },
    ];
    let strict_policy = ClearRewardPolicy {
        candidate_count: 3,
        include_royal: false,
        include_starting_pieces: false,
        include_deployed_owned_pieces: false,
        ..ClearRewardPolicy::default()
    };
    let pending = profile
        .prepare_clear_reward("exp-policy", OPENING_ID, &survivors, 99, &strict_policy)
        .unwrap();
    assert_eq!(pending.candidates.len(), 1);
    assert_eq!(pending.candidates[0].source_piece_id, 3_000_001);
    assert_eq!(pending.candidates[0].kind, BISHOP);
    assert!(!pending.claimed);
}

#[test]
fn sacrifice_piece_removes_atomically_grants_single_shard_type_at_50_50_and_round_trips() {
    let mut profile = Profile::new();
    let policy = FormationPolicy::default();

    // Register Queen (score 9 with random ability -> still grants exact score 9),
    // Rook (score 5), and deployed Knight (score 3, cannot sacrifice while deployed).
    let queen_id = profile
        .register_owned_piece_with_abilities(QUEEN, vec![RandomAbilityId::MaxManaPlus1], None)
        .unwrap();
    let rook_id = profile.register_owned_piece(ROOK, None).unwrap();
    let receipt = profile
        .apply_reward_grant(PermanentRewardGrant {
            grant_id: "setup-deployed-knight".into(),
            pieces: vec![PieceGrant::new(KNIGHT, None)],
            join_shards: 0,
            position_shards: 0,
            join_contracts: 1,
            position_swaps: 0,
        })
        .unwrap();
    let deployed_knight_id = receipt.registered_piece_ids[0];
    profile
        .use_join_contract(deployed_knight_id, Position::new(1, 7), &policy, Some("deploy-knight"))
        .unwrap();

    // Deployed piece must be rejected without touching inventory or shards.
    assert_eq!(
        profile.sacrifice_piece(deployed_knight_id, Some("sac-deployed")),
        Err(ProfileError::PieceAlreadyDeployed(deployed_knight_id))
    );
    assert!(profile.inventory().get(deployed_knight_id).is_some());
    assert_eq!(profile.currencies().join_shards, 0);
    assert_eq!(profile.currencies().position_shards, 0);

    // Verify 50/50 split uniformity across 1,000 piece IDs and determinism.
    let mut join_count = 0usize;
    let mut pos_count = 0usize;
    for id in 1u64..=1000 {
        let first = determine_sacrifice_shard_kind(id, ROOK);
        let second = determine_sacrifice_shard_kind(id, ROOK);
        assert_eq!(first, second);
        match first {
            ShardKind::JoinShard => join_count += 1,
            ShardKind::PositionShard => pos_count += 1,
        }
    }
    assert!((450..=550).contains(&join_count), "join_count={join_count}");
    assert_eq!(join_count + pos_count, 1000);

    // Sacrifice Queen (score 9, NO extra reward for MaxManaPlus1) and verify single shard kind only.
    let queen_score = profile
        .snapshot()
        .inventory
        .iter()
        .find(|piece| piece.id == queen_id)
        .unwrap()
        .score;
    assert_eq!(queen_score, 9);
    let expected_shard = determine_sacrifice_shard_kind(queen_id, QUEEN);
    let result = profile
        .sacrifice_piece(queen_id, Some("sac-queen"))
        .unwrap();
    assert_eq!(result.sacrificed_piece_id, queen_id);
    assert_eq!(result.shard_kind, expected_shard);
    assert_eq!(result.shard_amount, 9);
    assert!(profile.inventory().get(queen_id).is_none());

    match expected_shard {
        ShardKind::JoinShard => {
            assert_eq!(profile.currencies().join_shards, 9);
            assert_eq!(profile.currencies().position_shards, 0);
        }
        ShardKind::PositionShard => {
            assert_eq!(profile.currencies().join_shards, 0);
            assert_eq!(profile.currencies().position_shards, 9);
        }
    }

    // Repeated sacrifice of same piece or duplicate request_id must fail without side effects.
    let currencies_after = profile.currencies();
    assert_eq!(
        profile.sacrifice_piece(queen_id, Some("sac-queen-again")),
        Err(ProfileError::PieceNotOwned(queen_id))
    );
    assert_eq!(
        profile.sacrifice_piece(rook_id, Some(" sac-queen ")),
        Err(ProfileError::DuplicateTransaction("sac-queen".into()))
    );
    assert_eq!(profile.currencies(), currencies_after);
    assert!(profile.inventory().get(rook_id).is_some());

    // Save/restore round-trip and compare after identical next sacrifice command.
    let saved = profile.export_state();
    let mut restored =
        Profile::restore_state(ProfileSave::from_json(&serde_json::to_string(&saved).unwrap()).unwrap())
            .unwrap();
    assert_eq!(restored.export_state(), saved);

    let live_res = profile.sacrifice_piece(rook_id, Some("sac-rook")).unwrap();
    let restored_res = restored.sacrifice_piece(rook_id, Some("sac-rook")).unwrap();
    assert_eq!(live_res, restored_res);
    assert_eq!(profile.export_state(), restored.export_state());
    assert_eq!(profile.snapshot(), restored.snapshot());
}

#[test]
fn contract_exchange_enforces_costs_updates_balances_and_round_trips() {
    let mut profile = Profile::new();
    let rates = ContractExchangeRates::default();
    assert_eq!(rates.join_contract_cost, 50);
    assert_eq!(rates.position_contract_cost, 30);

    // Seed 49 join shards and 29 position shards -> both exchanges must fail without mutating state.
    profile
        .apply_reward_grant(PermanentRewardGrant {
            grant_id: "short-shards".into(),
            pieces: vec![],
            join_shards: 49,
            position_shards: 29,
            join_contracts: 0,
            position_swaps: 0,
        })
        .unwrap();
    assert_eq!(
        profile.exchange_shards_for_contract(ContractKind::JoinContract, &rates, Some("ex-fail-1")),
        Err(ProfileError::InsufficientCurrency)
    );
    assert_eq!(
        profile.exchange_shards_for_contract(
            ContractKind::PositionContract,
            &rates,
            Some("ex-fail-2")
        ),
        Err(ProfileError::InsufficientCurrency)
    );
    assert_eq!(profile.currencies().join_shards, 49);
    assert_eq!(profile.currencies().position_shards, 29);

    // Top up +1/+1 to reach exact 50 / 30 thresholds, exchange both contracts, then round-trip.
    profile
        .apply_reward_grant(PermanentRewardGrant {
            grant_id: "exact-shards".into(),
            pieces: vec![],
            join_shards: 10,
            position_shards: 1,
            join_contracts: 0,
            position_swaps: 0,
        })
        .unwrap();
    assert_eq!(profile.currencies().join_shards, 59);
    assert_eq!(profile.currencies().position_shards, 30);

    let join_ex = profile
        .exchange_shards_for_contract(ContractKind::JoinContract, &rates, Some("ex-join-1"))
        .unwrap();
    assert_eq!(join_ex.shards_spent, 50);
    assert_eq!(join_ex.contracts_gained, 1);
    assert_eq!(profile.currencies().join_shards, 9);
    assert_eq!(profile.currencies().join_contracts, 1);

    // Insufficient again after spending 50 (9 < 50).
    assert_eq!(
        profile.exchange_shards_for_contract(ContractKind::JoinContract, &rates, Some("ex-join-2")),
        Err(ProfileError::InsufficientCurrency)
    );

    let saved = profile.export_state();
    let mut restored =
        Profile::restore_state(ProfileSave::from_json(&serde_json::to_string(&saved).unwrap()).unwrap())
            .unwrap();
    assert_eq!(restored.export_state(), saved);

    let pos_live = profile
        .exchange_shards_for_contract(ContractKind::PositionContract, &rates, Some("ex-pos-1"))
        .unwrap();
    let pos_restored = restored
        .exchange_shards_for_contract(ContractKind::PositionContract, &rates, Some("ex-pos-1"))
        .unwrap();
    assert_eq!(pos_live, pos_restored);
    assert_eq!(profile.currencies().position_shards, 0);
    assert_eq!(profile.currencies().position_swaps, 1);
    assert_eq!(profile.export_state(), restored.export_state());

    // Custom rates override works without touching engine rules.
    let discounted = ContractExchangeRates {
        join_contract_cost: 9,
        position_contract_cost: 10,
    };
    profile
        .exchange_shards_for_contract(ContractKind::JoinContract, &discounted, Some("ex-discount"))
        .unwrap();
    assert_eq!(profile.currencies().join_shards, 0);
    assert_eq!(profile.currencies().join_contracts, 2);
}

#[test]
fn permanent_enhancement_and_contract_extension_hooks_default_to_uncommitted_rules() {
    let enhancement_policy = PermanentEnhancementPolicy::default();
    assert!(enhancement_policy.enabled);

    let contract_policy = ContractUsePolicy::default();
    assert!(contract_policy.hub_formation_enabled);
    assert!(!contract_policy.expedition_item_bridge_enabled);
    assert_ne!(
        ContractUseContext::HubFormation,
        ContractUseContext::Expedition
    );

    let profile = Profile::new();
    let snap = profile.snapshot();
    assert!(snap.enhancement_enabled);
    assert!(!snap.upgrade_paths.is_empty());
}

#[test]
fn enhance_piece_succeeds_upgrades_kind_grants_random_ability_and_roundtrips() {
    use chesslayer::content::pieces::{
        BOUNCING_ROOK, KNIGHTRIDER, TEMPEST_ROOK,
    };

    let mut profile = Profile::new();
    profile
        .apply_reward_grant(PermanentRewardGrant {
            grant_id: "enh-success-setup".into(),
            pieces: vec![
                PieceGrant::new(KNIGHT, None),
                PieceGrant::new(ROOK, None),
                PieceGrant::new(ROOK, None),
                PieceGrant::new(ROOK, None),
            ],
            join_shards: 0,
            position_shards: 0,
            join_contracts: 1,
            position_swaps: 0,
        })
        .unwrap();

    // Deploy target knight onto starting formation to verify slot.kind syncs on success.
    let target_id = 1;
    profile
        .use_join_contract(
            target_id,
            Position::new(1, 7),
            &FormationPolicy::default(),
            Some("enh-deploy-target"),
        )
        .unwrap();

    // Find a deterministic seed that succeeds at 30% (3 * Rook(5) * 2 = 30%).
    let winning_seed = (0u32..500)
        .find(|&s| {
            let mut probe = profile.clone();
            probe
                .enhance_piece(target_id, KNIGHTRIDER, &[2, 3, 4], s, Some("probe"))
                .unwrap()
                .succeeded
        })
        .expect("a seed should succeed at 30%");

    let result = profile
        .enhance_piece(
            target_id,
            KNIGHTRIDER,
            &[2, 3, 4],
            winning_seed,
            Some("enh-win-1"),
        )
        .unwrap();
    assert!(result.succeeded);
    assert_eq!(result.chance_percent, 30);
    assert_eq!(result.before_kind, KNIGHT);
    assert_eq!(result.target_kind, KNIGHTRIDER);
    assert_eq!(result.consumed_piece_ids, vec![2, 3, 4]);
    assert!(result.granted_ability.is_some());

    // Materials removed; target upgraded and granted ability.
    assert_eq!(profile.inventory().len(), 1);
    let upgraded = profile.inventory().get(target_id).unwrap();
    assert_eq!(upgraded.kind, KNIGHTRIDER);
    assert_eq!(upgraded.random_abilities.len(), 1);

    // Deployed slot kind updated to match upgraded owned piece.
    let slot = profile
        .starting_position()
        .slot_at(Position::new(1, 7))
        .unwrap();
    assert_eq!(slot.kind, KNIGHTRIDER);

    // Save/restore roundtrip preserves upgraded piece, random ability, and starting slot.
    let saved = profile.export_state();
    let restored = Profile::restore_state(saved).expect("roundtrip restore should succeed");
    assert_eq!(restored.inventory().get(target_id).unwrap().kind, KNIGHTRIDER);
    assert_eq!(
        restored.inventory().get(target_id).unwrap().random_abilities,
        upgraded.random_abilities
    );
    assert_eq!(
        restored
            .starting_position()
            .slot_at(Position::new(1, 7))
            .unwrap()
            .kind,
        KNIGHTRIDER
    );

    // Duplicate request_id is rejected.
    assert!(matches!(
        profile.enhance_piece(target_id, TEMPEST_ROOK, &[1], 0, Some("enh-win-1")),
        Err(ProfileError::DuplicateTransaction(_))
    ));
    let _ = BOUNCING_ROOK;
}

#[test]
fn permanent_enhancement_accepts_the_mono_upgrade_targets() {
    use chesslayer::content::{pieces::*, Rng};

    let seed = (0..100).find(|&seed| Rng::new(seed).index(100) < 18).unwrap();
    for (from, to) in [
        (COMMANDO, GUARDSMAN),
        (BANQUET_LADY, KILLER_QUEEN),
        (INVITING_LADY, THE_WORLD),
        (RED_LADY, VAMPIRE),
        (RED_LADY, PREGNANT_GHOST),
        (TYPHOON_KNIGHT, THE_HAND),
        (UNICORN, DIMENSIONAL_GUERRILLA),
        (SLAUGHTER_CART, MONSTER),
        (ROOK, SLIME),
        (BISHOP, STEALTH_BISHOP),
        (BOUNCING_BISHOP, TELEPORTER),
    ] {
        let mut profile = Profile::new();
        profile.apply_reward_grant(PermanentRewardGrant {
            grant_id: "mono-enhancement".into(),
            pieces: vec![PieceGrant::new(from, None), PieceGrant::new(QUEEN, None)],
            join_shards: 0,
            position_shards: 0,
            join_contracts: 0,
            position_swaps: 0,
        }).unwrap();
        assert!(profile.enhance_piece(1, to, &[2], seed, None).unwrap().succeeded);
        let saved = profile.export_state();
        let restored = Profile::restore_state(saved.clone()).unwrap();
        assert_eq!(restored.export_state(), saved);
        assert_eq!(restored.inventory().get(1).unwrap().kind, to);
    }
}

#[test]
fn enhance_piece_failure_consumes_materials_without_changing_target() {
    use chesslayer::content::pieces::KNIGHTRIDER;

    let mut profile = Profile::new();
    let target_id = profile.register_owned_piece(KNIGHT, None).unwrap();
    let mat_id = profile.register_owned_piece(PAWN, None).unwrap(); // score 1 * 2 -> 2%

    let failing_seed = (0u32..500)
        .find(|&s| {
            let mut probe = profile.clone();
            !probe
                .enhance_piece(target_id, KNIGHTRIDER, &[mat_id], s, None)
                .unwrap()
                .succeeded
        })
        .expect("a seed should fail at 2%");

    let result = profile
        .enhance_piece(target_id, KNIGHTRIDER, &[mat_id], failing_seed, Some("enh-fail"))
        .unwrap();
    assert!(!result.succeeded);
    assert_eq!(result.chance_percent, 2);
    assert_eq!(result.consumed_piece_ids, vec![mat_id]);
    assert!(result.granted_ability.is_none());

    assert!(profile.inventory().get(mat_id).is_none());
    let unchanged = profile.inventory().get(target_id).unwrap();
    assert_eq!(unchanged.kind, KNIGHT);
    assert!(unchanged.random_abilities.is_empty());

    let restored = Profile::restore_state(profile.export_state()).unwrap();
    assert_eq!(restored.inventory().len(), 1);
    assert_eq!(restored.inventory().get(target_id).unwrap().kind, KNIGHT);
}

#[test]
fn enhance_piece_clamps_chance_at_100_and_validates_inputs() {
    use chesslayer::content::pieces::{
        BOUNCING_TEMPEST_ROOK, KNIGHTRIDER, TEMPEST_ROOK, TYPHOON_QUEEN,
    };

    let mut profile = Profile::new();
    profile
        .apply_reward_grant(PermanentRewardGrant {
            grant_id: "enh-validation-setup".into(),
            pieces: vec![
                PieceGrant::new(KNIGHT, None),
                PieceGrant::new(TYPHOON_QUEEN, None),
                PieceGrant::new(TYPHOON_QUEEN, None),
                PieceGrant::new(TYPHOON_QUEEN, None),
                PieceGrant::new(PAWN, None),
                PieceGrant::new(TEMPEST_ROOK, None),
            ],
            join_shards: 0,
            position_shards: 0,
            join_contracts: 1,
            position_swaps: 0,
        })
        .unwrap();

    // Deploy piece #5 (pawn) so it cannot be used as material.
    profile
        .use_join_contract(5, Position::new(0, 6), &FormationPolicy::default(), None)
        .unwrap();

    // Empty materials rejected.
    assert!(matches!(
        profile.enhance_piece(1, KNIGHTRIDER, &[], 0, None),
        Err(ProfileError::InvalidEnhancementMaterials(_))
    ));
    // >3 materials rejected.
    assert!(matches!(
        profile.enhance_piece(1, KNIGHTRIDER, &[2, 3, 4, 6], 0, None),
        Err(ProfileError::InvalidEnhancementMaterials(_))
    ));
    // Duplicate material rejected.
    assert!(matches!(
        profile.enhance_piece(1, KNIGHTRIDER, &[2, 2], 0, None),
        Err(ProfileError::InvalidEnhancementMaterials(_))
    ));
    // Target used as material rejected.
    assert!(matches!(
        profile.enhance_piece(1, KNIGHTRIDER, &[1], 0, None),
        Err(ProfileError::InvalidEnhancementMaterials(_))
    ));
    // Deployed material rejected.
    assert!(matches!(
        profile.enhance_piece(1, KNIGHTRIDER, &[5], 0, None),
        Err(ProfileError::PieceAlreadyDeployed(5))
    ));
    // Invalid upgrade target rejected.
    assert!(matches!(
        profile.enhance_piece(1, ROOK, &[2], 0, None),
        Err(ProfileError::InvalidUpgradeTarget { .. })
    ));
    // Unmet required_owned (BOUNCING_TEMPEST_ROOK requires BOUNCING_ROOK + TEMPEST_ROOK).
    assert!(matches!(
        profile.enhance_piece(6, BOUNCING_TEMPEST_ROOK, &[2], 0, None),
        Err(ProfileError::UpgradeRequirementNotMet(_))
    ));

    // 3x Typhoon Queen (score 9 * 2 each) yields 54% success chance.
    let winning_seed = (0u32..500)
        .find(|&s| {
            let mut probe = profile.clone();
            probe
                .enhance_piece(1, KNIGHTRIDER, &[2, 3, 4], s, None)
                .unwrap()
                .succeeded
        })
        .expect("a seed should succeed at 54%");
    let result = profile
        .enhance_piece(1, KNIGHTRIDER, &[2, 3, 4], winning_seed, Some("enh-54"))
        .unwrap();
    assert_eq!(result.chance_percent, 54);
    assert!(result.succeeded);
}

#[test]
fn enhance_piece_respects_max_random_abilities_cap() {
    use chesslayer::content::pieces::KNIGHTRIDER;
    use chesslayer::profile::MAX_RANDOM_ABILITIES_PER_PIECE;

    let mut profile = Profile::new();
    let initial = vec![
        RandomAbilityId::MaxManaPlus1,
        RandomAbilityId::AttackPlus1,
        RandomAbilityId::HealthPlus1,
    ];
    let target_id = profile
        .register_owned_piece_with_abilities(KNIGHT, initial.clone(), None)
        .unwrap();
    let mat1 = profile.register_owned_piece(QUEEN, None).unwrap();
    let mat2 = profile.register_owned_piece(QUEEN, None).unwrap();
    let mat3 = profile.register_owned_piece(QUEEN, None).unwrap();
    let mats = [mat1, mat2, mat3];

    let winning_seed = (0u32..500)
        .find(|&s| {
            let mut probe = profile.clone();
            probe
                .enhance_piece(target_id, KNIGHTRIDER, &mats, s, None)
                .unwrap()
                .succeeded
        })
        .expect("a seed should succeed at 54%");
    let result = profile
        .enhance_piece(target_id, KNIGHTRIDER, &mats, winning_seed, Some("enh-cap"))
        .unwrap();
    assert!(result.succeeded);
    assert_eq!(result.granted_ability, None);
    let upgraded = profile.inventory().get(target_id).unwrap();
    assert_eq!(upgraded.kind, KNIGHTRIDER);
    assert_eq!(upgraded.random_abilities.len(), MAX_RANDOM_ABILITIES_PER_PIECE);
    assert_eq!(upgraded.random_abilities, initial);
}

#[test]
fn developer_set_currencies_updates_revision_and_survives_roundtrip() {
    let mut profile = Profile::new();
    let initial_rev = profile.revision();
    let target = ProfileCurrencies {
        join_shards: 120,
        position_shards: 85,
        join_contracts: 4,
        position_swaps: 7,
    };
    profile.developer_set_currencies(target);
    assert_eq!(profile.revision(), initial_rev + 1);
    assert_eq!(profile.currencies(), target);

    let saved = profile.export_state();
    let restored = Profile::restore_state(saved).expect("roundtrip restore should succeed");
    assert_eq!(restored.currencies(), target);
    assert_eq!(restored.revision(), initial_rev + 1);
}
