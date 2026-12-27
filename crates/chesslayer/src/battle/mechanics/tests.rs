use super::*;
use crate::ActionStep;

#[test]
fn pistol_and_rifle_accuracy_keep_existing_ranges() {
    let from = Position::new(4, 0);
    let mut battle = Battle::sandbox().unwrap();
    battle
        .sandbox_place(1, pieces::PISTOL_INFANTRY, ENEMY, from)
        .unwrap();
    let scenarios = [
        (
            pieces::PISTOL_INFANTRY,
            [(1, Some(100)), (2, Some(95)), (7, Some(70))],
        ),
        (
            pieces::MACHINE_GUN_DRONE,
            [(1, Some(90)), (4, Some(75)), (5, None)],
        ),
        (
            pieces::GRENADE_LAUNCHER_DRONE,
            [(1, Some(90)), (4, Some(75)), (5, None)],
        ),
        (pieces::RIFLEMAN, [(1, Some(95)), (6, Some(70)), (7, None)]),
    ];
    for (kind, shots) in scenarios {
        battle.sandbox_change_kind(from, kind).unwrap();
        for (rank, chance) in shots {
            assert_eq!(battle.hit_chance(from, Position::new(4, rank)), chance);
        }
    }
}

mod smoke {
    use super::*;
    fn fixture(kind: PieceType) -> Battle {
        let mut roster = Battle::standard_roster();
        roster.retain(|p| p.id == 1 || p.id == 5);
        roster[0].kind = kind;
        roster[0].position = Some(Position::new(3, 4));
        Battle::new(BattleStart {
            players: roster,
            encounter: Encounter {
                enemies: vec![
                    EnemyPiece {
                        id: 101,
                        kind: PAWN,
                        position: Position::new(3, 3),
                        stats_override: None,
                    },
                    EnemyPiece {
                        id: 100,
                        kind: KING,
                        position: Position::new(7, 0),
                        stats_override: None,
                    },
                ],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        })
        .unwrap()
    }
    #[test]
    fn meal_relics_keep_independent_turn_and_battle_limits() {
        let mut battle = fixture(ROOK);
        let relics = [
            Relic::SmilingMask,
            Relic::GoldenTray,
            Relic::EmptyGoblet,
            Relic::CarnivalFlare,
            Relic::TornMenu,
        ];
        battle.configure_relics(&relics);
        battle.configure_relics(&relics);
        assert_eq!(battle.status(101).hunger, 1);

        battle.eat_corpse(1).unwrap();
        assert_eq!(battle.pending_choice().unwrap().targets, [101]);
        battle.resolve_choice(101).unwrap();
        battle.eat_corpse(1).unwrap();
        assert!(battle.pending_choice().is_none());
        assert_eq!(battle.take_resource_effects(), 4);
        assert_eq!(battle.status(101).hunger, 2);

        battle.end_turn().unwrap();
        battle.end_turn().unwrap();
        battle.eat_corpse(1).unwrap();
        assert!(battle.pending_choice().is_none());
        assert_eq!(battle.take_resource_effects(), 3);
        assert_eq!(battle.status(101).hunger, 2);
    }

    #[test]
    fn hungry_follower_and_upgrades_do_not_jump_over_named_families() {
        let from = Position::new(3, 4);
        let beyond = Position::new(3, 2);
        for kind in [
            pieces::HUNGRY_FOLLOWER,
            pieces::GLUTTON_FOLLOWER,
            pieces::INVITING_FOLLOWER,
        ] {
            let mut b = fixture(kind);
            b.board
                .set_piece(
                    Position::new(3, 3),
                    Some(Piece {
                        id: 101,
                        kind: pieces::TOAST_LORD,
                        owner: ENEMY,
                    }),
                )
                .unwrap();
            assert!(
                !b.legal_actions(from)
                    .unwrap()
                    .iter()
                    .any(|a| a.first.move_to == beyond),
                "kind {kind} must not leap"
            );
        }
    }
    #[test]
    fn named_families_jump_over_hungry_follower_and_upgrades() {
        let from = Position::new(3, 4);
        for kind in [
            pieces::INTOXICATED_PRIEST,
            pieces::FEAST_PRIEST,
            pieces::LOCUST_HIGH_PRIEST,
            pieces::HUNGER_PRIEST,
            pieces::BUTCHER_CART,
            pieces::FUNERAL_CART,
            pieces::SLAUGHTER_CART,
            pieces::FEAST_CART,
            pieces::MASKED_LADY,
            pieces::RED_LADY,
            pieces::BANQUET_LADY,
            pieces::INVITING_LADY,
            pieces::TOAST_LORD,
            pieces::ECSTATIC_LORD,
            pieces::ETERNAL_GUEST,
        ] {
            let diagonal = matches!(
                kind,
                pieces::INTOXICATED_PRIEST
                    | pieces::FEAST_PRIEST
                    | pieces::LOCUST_HIGH_PRIEST
                    | pieces::HUNGER_PRIEST
            );
            let blocker = if diagonal {
                Position::new(4, 3)
            } else {
                Position::new(3, 3)
            };
            let beyond = if diagonal {
                Position::new(5, 2)
            } else {
                Position::new(3, 2)
            };
            for follower in [
                pieces::HUNGRY_FOLLOWER,
                pieces::GLUTTON_FOLLOWER,
                pieces::INVITING_FOLLOWER,
            ] {
                let mut b = Battle::sandbox().unwrap();
                b.sandbox_place(1, kind, PLAYER, from).unwrap();
                b.sandbox_place(2, follower, PLAYER, blocker).unwrap();
                let action = b
                    .sandbox_actions(from)
                    .unwrap()
                    .into_iter()
                    .find(|a| a.first.move_to == beyond)
                    .unwrap_or_else(|| panic!("kind {kind} must jump over follower {follower}"));
                b.sandbox_apply_action(&action).unwrap();
                assert_eq!(b.board.piece_at(blocker).unwrap().unwrap().kind, follower);

                let mut enemy = Battle::sandbox().unwrap();
                enemy.sandbox_place(1, kind, PLAYER, from).unwrap();
                enemy.sandbox_place(2, follower, ENEMY, blocker).unwrap();
                assert!(
                    !enemy
                        .sandbox_actions(from)
                        .unwrap()
                        .iter()
                        .any(|a| a.first.move_to == beyond),
                    "kind {kind} must not jump over enemy follower {follower}"
                );
            }
        }
        for kind in [
            pieces::FRENZIED_DANCER,
            pieces::MASKED_DANCER,
            pieces::ECSTATIC_DANCER,
            pieces::TEMPTING_DANCER,
        ] {
            let mut b = Battle::sandbox().unwrap();
            b.sandbox_place(1, kind, PLAYER, from).unwrap();
            b.sandbox_place(2, pieces::HUNGRY_FOLLOWER, PLAYER, Position::new(3, 3))
                .unwrap();
            assert!(b
                .sandbox_actions(from)
                .unwrap()
                .iter()
                .any(|a| a.first.move_to == Position::new(4, 2)));
        }
    }
    #[test]
    fn follower_jump_still_respects_other_blockers_and_can_capture_after_landing() {
        let from = Position::new(3, 4);
        let mut b = Battle::sandbox().unwrap();
        b.sandbox_place(1, pieces::BUTCHER_CART, PLAYER, from)
            .unwrap();
        b.sandbox_place(2, pieces::HUNGRY_FOLLOWER, PLAYER, Position::new(3, 3))
            .unwrap();
        b.sandbox_place(3, pieces::PAWN, ENEMY, Position::new(3, 2))
            .unwrap();
        let capture = b
            .sandbox_actions(from)
            .unwrap()
            .into_iter()
            .find(|a| a.first.move_to == Position::new(3, 2))
            .unwrap();
        b.sandbox_apply_action(&capture).unwrap();
        assert_eq!(
            b.board.piece_at(Position::new(3, 3)).unwrap().unwrap().kind,
            pieces::HUNGRY_FOLLOWER
        );
        assert_eq!(
            b.board.piece_at(Position::new(3, 2)).unwrap().unwrap().kind,
            pieces::BUTCHER_CART
        );

        let mut blocked = fixture(pieces::BUTCHER_CART);
        assert!(!blocked
            .legal_actions(from)
            .unwrap()
            .iter()
            .any(|a| a.first.move_to == Position::new(3, 2)));
        blocked.board.set_piece(Position::new(3, 3), None).unwrap();
        blocked
            .board
            .set_piece(
                Position::new(3, 2),
                Some(Piece {
                    id: 102,
                    kind: pieces::HUNGRY_FOLLOWER,
                    owner: ENEMY,
                }),
            )
            .unwrap();
        blocked
            .board
            .set_piece(
                Position::new(3, 3),
                Some(Piece {
                    id: 101,
                    kind: pieces::PAWN,
                    owner: PLAYER,
                }),
            )
            .unwrap();
        assert!(!blocked
            .legal_actions(from)
            .unwrap()
            .iter()
            .any(|a| a.first.move_to == Position::new(3, 1)));
    }
    #[test]
    fn funeral_cart_keeps_its_corpse_passage_when_jumping_a_follower() {
        let from = Position::new(3, 4);
        let mut b = Battle::sandbox().unwrap();
        b.sandbox_place(1, pieces::FUNERAL_CART, PLAYER, from)
            .unwrap();
        b.board
            .set_piece(
                Position::new(3, 3),
                Some(Piece {
                    id: 3,
                    kind: pieces::CORPSE,
                    owner: 2,
                }),
            )
            .unwrap();
        b.sandbox_place(2, pieces::HUNGRY_FOLLOWER, PLAYER, Position::new(3, 2))
            .unwrap();
        assert!(b
            .sandbox_actions(from)
            .unwrap()
            .iter()
            .any(|a| a.first.move_to == Position::new(3, 1)));
    }
    #[test]
    fn lord_jump_ends_on_the_square_after_the_follower() {
        let from = Position::new(3, 4);
        let mut b = Battle::sandbox().unwrap();
        b.sandbox_place(1, pieces::TOAST_LORD, PLAYER, from)
            .unwrap();
        b.sandbox_place(2, pieces::HUNGRY_FOLLOWER, PLAYER, Position::new(3, 3))
            .unwrap();
        let actions = b.sandbox_actions(from).unwrap();
        assert!(actions
            .iter()
            .any(|a| a.first.move_to == Position::new(3, 2)));
        assert!(!actions
            .iter()
            .any(|a| a.first.move_to == Position::new(3, 1)));
    }
    #[test]
    fn glutton_receives_one_move_right_per_corpse_without_negative_effects() {
        let mut b = fixture(pieces::GLUTTON_FOLLOWER);
        b.eat_corpse(1).unwrap();
        b.eat_corpse(1).unwrap();
        assert_eq!(b.stats(1).move_rights, 2);
        let mut dancer = fixture(pieces::ECSTATIC_DANCER);
        dancer.eat_corpse(1).unwrap();
        assert_eq!(dancer.stats(1).move_rights, 2);
        assert_eq!(dancer.status(1).madness + dancer.status(1).guilt, 0);
    }
    #[test]
    fn lady_can_make_enemy_pawn_a_corpse() {
        let mut b = fixture(pieces::MASKED_LADY);
        let from = Position::new(3, 4);
        let to = Position::new(3, 3);
        let action = b
            .legal_actions(from)
            .unwrap()
            .into_iter()
            .find(|a| a.first.effect == Effect::Catch && a.first.take == to)
            .unwrap();
        b.apply_piece_action(&action).unwrap();
        assert_eq!(b.board.piece_at(to).unwrap().unwrap().kind, pieces::CORPSE);
    }
    #[test]
    fn once_per_turn_ability_is_spent_only_by_the_actor_that_resolved_it() {
        let mut battle = Battle::sandbox().unwrap();
        let first = Position::new(3, 4);
        let second = Position::new(5, 4);
        let warded = Position::new(3, 3);
        let shared = Position::new(4, 3);
        battle
            .sandbox_place(1, pieces::MASKED_LADY, PLAYER, first)
            .unwrap();
        battle
            .sandbox_place(2, pieces::RED_LADY, PLAYER, second)
            .unwrap();
        battle.sandbox_place(3, PAWN, ENEMY, warded).unwrap();
        battle.sandbox_place(4, PAWN, ENEMY, shared).unwrap();
        battle.grant_ward(3).unwrap();

        let sacrifice = |from, target| {
            BattleAction::Ability(AbilityAction {
                from,
                id: ActiveAbilityId::Sacrifice,
                targets: vec![target],
                copied_kind: None,
            })
        };
        let first_use = sacrifice(first, warded);
        let repeated_use = sacrifice(first, shared);
        let other_actor = sacrifice(second, shared);
        battle.sandbox_apply_battle_action(&first_use).unwrap();
        assert!(battle
            .sandbox_battle_actions(first)
            .unwrap()
            .contains(&first_use));
        battle.sandbox_apply_battle_action(&first_use).unwrap();

        assert!(!battle
            .sandbox_battle_actions(first)
            .unwrap()
            .contains(&repeated_use));
        assert_eq!(
            battle.sandbox_apply_battle_action(&repeated_use),
            Err(Error::IllegalAction)
        );
        assert!(battle
            .sandbox_battle_actions(second)
            .unwrap()
            .contains(&other_actor));

        battle.sandbox_progress_effects().unwrap();
        battle.sandbox_apply_battle_action(&repeated_use).unwrap();
    }
    #[test]
    fn removals_preserve_the_current_action_budget() {
        let mut battle = fixture(ROOK);
        battle.grant_ward(1).unwrap();
        battle.set_health(1, 5, 5);
        let actions_left = battle.actions_left;

        let mut area = battle.clone();
        assert_eq!(area.remove_nonroyals(&[1]), Ok(1));
        assert_eq!(area.actions_left, actions_left);

        assert_eq!(
            battle.execute_effect(EffectCommand::ForceRemove { targets: &[1] }),
            Ok(EffectOutcome::Removed(1))
        );
        assert!(battle.piece_position(1).is_none());
        assert!(!battle.has_ward(1));
        assert_eq!(battle.actions_left, actions_left);
    }
    #[test]
    fn follower_last_rank_chooses_a_nonroyal_enemy_to_remove() {
        let mut b = fixture(pieces::PROCESSION_FOLLOWER);
        let from = Position::new(3, 1);
        let actor = b.board.piece_at(Position::new(3, 4)).unwrap().unwrap();
        b.board.set_piece(Position::new(3, 4), None).unwrap();
        b.board.set_piece(from, Some(actor)).unwrap();
        let action = b
            .legal_actions(from)
            .unwrap()
            .into_iter()
            .find(|a| a.first.move_to == Position::new(3, 0))
            .unwrap();
        b.apply_piece_action(&action).unwrap();
        let choice = b.pending_choice().unwrap();
        assert_eq!(choice.targets, vec![101]);
        b.resolve_choice(101).unwrap();
        assert!(b.piece_position(101).is_none());
        assert_eq!(
            b.piece_position(1).unwrap().1.kind,
            pieces::PROCESSION_FOLLOWER
        );
    }
    #[test]
    fn corpse_throw_creates_plague_and_entry_applies_both_statuses() {
        let mut b = fixture(pieces::SLAUGHTER_CART);
        b.mechanics.statuses.entry(1).or_default().corpse_bags = 1;
        b.mechanics.enemy_actions = 2;
        let from = Position::new(3, 4);
        let to = Position::new(4, 4);
        let enemy_from = Position::new(4, 3);
        let enemy = b.board.piece_at(Position::new(3, 3)).unwrap().unwrap();
        b.board.set_piece(Position::new(3, 3), None).unwrap();
        b.board.set_piece(enemy_from, Some(enemy)).unwrap();
        let action = b
            .legal_actions(from)
            .unwrap()
            .into_iter()
            .find(|a| a.first.effect == Effect::Catch && a.first.take == to)
            .unwrap();
        b.apply_piece_action(&action).unwrap();
        assert_eq!(b.status(1).corpse_bags, 0);
        assert_eq!(
            b.plague_cells()
                .iter()
                .find(|(at, _)| *at == to)
                .map(|(_, n)| *n),
            Some(2)
        );
        let entry = b
            .legal_actions(enemy_from)
            .unwrap()
            .into_iter()
            .find(|a| a.first.move_to == to)
            .unwrap();
        b.apply_piece_action(&entry).unwrap();
        assert!(b.status(enemy.id).ingredient);
        assert_eq!(b.status(enemy.id).pest, 3);
    }
    #[test]
    fn pest_expiry_on_enemy_royal_finishes_battle_immediately() {
        let mut b = fixture(pieces::ROOK);
        b.mechanics.statuses.entry(100).or_default().pest = 1;
        b.end_turn().unwrap();
        assert!(b.piece_position(100).is_none());
        assert_eq!(b.phase, Phase::Finished);
        assert!(matches!(b.result, GameResult::Win { winner: PLAYER, .. }));
    }
    #[test]
    fn repeated_piece_setup_preserves_consumed_starting_bonuses() {
        let mut battle = fixture(pieces::SHADOW_COMMANDER);
        battle.configure_relics(&[]);
        let actions = battle.actions_left;
        assert!(battle.wards.remove(&1));
        battle.configure_relics(&[]);
        assert_eq!(battle.actions_left, actions);
        assert!(!battle.wards.contains(&1));
    }

    #[test]
    fn hunger_priest_queues_move_rights_before_the_selected_enemy_status() {
        let mut battle = fixture(pieces::HUNGER_PRIEST);
        battle.mechanics.statuses.entry(101).or_default().hunger = 2;
        battle.eat_corpse(1).unwrap();
        assert!(battle.pending_choice().unwrap().targets.contains(&5));
        battle.resolve_choice(5).unwrap();
        assert_eq!(battle.stats(5).move_rights, 1);
        assert_eq!(battle.pending_choice().unwrap().targets, vec![101]);

        // A previously queued priest choice follows the recorded ID after removal.
        battle.force_remove(&[101]).unwrap();
        battle.resolve_choice(101).unwrap();
        assert_eq!(battle.status(101).hunger, 1);
        assert!(battle.pending_choice().is_none());
    }

    #[test]
    fn ordinary_lord_marks_both_sides_as_ingredients_without_blessing() {
        let mut b = fixture(pieces::ROOK);
        b.board
            .set_piece(
                Position::new(3, 3),
                Some(Piece {
                    id: 101,
                    kind: pieces::TOAST_LORD,
                    owner: ENEMY,
                }),
            )
            .unwrap();
        b.configure_relics(&[]);
        assert!(b.status(1).ingredient);
        assert!(b.status(101).ingredient);
        assert!(!b.status(1).blessing);
        assert!(!b.status(101).blessing);
    }
    #[test]
    fn incapacitation_keeps_its_full_stack_on_the_application_turn() {
        let mut b = fixture(pieces::ROOK);
        b.execute_effect(EffectCommand::ChangeStatus {
            target: 1,
            change: StatusChange::Grant(StatusId::Incapacitated, 3),
        })
        .unwrap();
        b.end_turn().unwrap();
        assert_eq!(b.status(1).incapacitated, 3);
        b.end_turn().unwrap();
        b.end_turn().unwrap();
        assert_eq!(b.status(1).incapacitated, 2);
    }
    #[test]
    fn ingredient_capture_stays_then_corpse_capture_ends_turn_after_effects() {
        let mut b = fixture(ROOK);
        b.mechanics.statuses.entry(101).or_default().ingredient = true;
        b.mechanics.statuses.entry(1).or_default().blessing = true;
        let from = Position::new(3, 4);
        let to = Position::new(3, 3);
        let a = b
            .legal_actions(from)
            .unwrap()
            .into_iter()
            .find(|a| a.first.move_to == to)
            .unwrap();
        b.apply_piece_action(&a).unwrap();
        assert_eq!(b.board.piece_at(from).unwrap().unwrap().id, 1);
        assert_eq!(b.board.piece_at(to).unwrap().unwrap().kind, pieces::CORPSE);
        assert_eq!(b.board.piece_at(to).unwrap().unwrap().owner, 2);
        assert_eq!(b.capture_records().len(), 1);
        assert_eq!(b.capture_records()[0].victim_id, 101);
        b.end_turn().unwrap();
        b.mechanics.statuses.entry(1).or_default().hunger = 3;
        let actions = b.legal_actions(from).unwrap();
        assert!(actions.iter().all(|a| a.first.take == to));
        b.apply_piece_action(&actions[0]).unwrap();
        assert_eq!(b.board.piece_at(to).unwrap().unwrap().id, 1);
        assert_eq!(b.status(1).hunger, 0);
        assert_eq!(b.mechanics.corpse_eaten[0], 1);
        assert_eq!(b.capture_records().len(), 1);
        assert_eq!(b.turn, ENEMY);
    }
    #[test]
    fn blessing_yields_mana_or_one_reservation_per_enemy_turn() {
        let mut b = fixture(ROOK);
        for id in [1, 101] {
            let status = b.mechanics.statuses.entry(id).or_default();
            status.blessing = true;
            status.hunger = 2;
        }
        b.eat_corpse(1).unwrap();
        b.eat_corpse(1).unwrap();
        assert_eq!(b.take_resource_effects(), 2);
        assert_eq!(b.actions_left, 1);
        b.end_turn().unwrap();
        b.eat_corpse(101).unwrap();
        b.eat_corpse(101).unwrap();
        assert_eq!(b.actions_left, 1);
        for id in [1, 101] {
            let status = b.status(id);
            assert_eq!((status.hunger, status.madness, status.guilt), (0, 0, 0));
        }

        let mut without_reward = b.clone();
        without_reward.mechanics.pending_enemy_blessing = false;
        assert_ne!(b.search_hash(), without_reward.search_hash());
        b.end_turn().unwrap();
        assert_eq!(b.enemy_bonus_moves(), 3);
        b.end_turn().unwrap();
        assert_eq!(b.enemy_bonus_moves(), 3);
        assert_eq!(b.actions_left, 4);
        assert!(!b.mechanics.pending_enemy_blessing);

        b.end_turn().unwrap();
        b.end_turn().unwrap();
        assert_eq!(b.enemy_bonus_moves(), 0);
        assert_eq!(b.actions_left, 1);
    }
    #[test]
    fn conscience_and_hunger_persist_once() {
        let mut b = fixture(ROOK);
        b.execute_effect(EffectCommand::ChangeStatus {
            target: 1,
            change: StatusChange::Grant(StatusId::Guilt, 2),
        })
        .unwrap();
        assert!(b.status(1).incapacitated > 0);
        assert!(b.legal_actions(Position::new(3, 4)).unwrap().is_empty());
        b.mechanics.statuses.entry(1).or_default().hunger = 1;
        b.finish_persistent_statuses();
        b.finish_persistent_statuses();
        let out = b.outcome();
        let p = out.iter().find(|p| p.id == 1).unwrap();
        assert_eq!(p.persistent.get("hunger"), Some(&2));
        assert_eq!(p.persistent.get("incapacitated"), Some(&1));
        let mut b = fixture(ROOK);
        b.execute_effect(EffectCommand::ChangeStatus {
            target: 1,
            change: StatusChange::Grant(StatusId::Madness, 3),
        })
        .unwrap();
        assert_eq!(b.piece_position(1).unwrap().1.owner, ENEMY);
        assert!(b.status(1).blessing);
        assert_eq!(b.status(1).madness, 0);
    }
    #[test]
    fn status_grants_refresh_cap_and_cleanse_without_spending_a_ward() {
        let mut b = fixture(ROOK);
        for (id, amount) in [
            (StatusId::Ward, 1),
            (StatusId::Pest, 3),
            (StatusId::Hunger, 2),
        ] {
            for _ in 0..2 {
                b.execute_effect(EffectCommand::ChangeStatus {
                    target: 1,
                    change: StatusChange::Grant(id, amount),
                })
                .unwrap();
            }
        }
        assert_eq!(b.status(1).pest, 3);
        assert_eq!(b.status(1).hunger, 3);
        assert_eq!(
            b.outcome()
                .iter()
                .find(|p| p.id == 1)
                .unwrap()
                .persistent
                .get("hunger"),
            Some(&3)
        );
        b.clear_status_effects(1).unwrap();
        assert!(b.has_ward(1));
        assert_eq!(b.status(1).pest, 0);
        assert!(!b
            .outcome()
            .iter()
            .find(|p| p.id == 1)
            .unwrap()
            .persistent
            .contains_key("hunger"));
    }

    #[test]
    fn shooting_applies_cooldown_without_moving_and_allows_movement() {
        let mut b = fixture(pieces::RIFLEMAN);
        b.force_search_shot(true);
        b.grant_ward(101).unwrap();
        let from = Position::new(3, 4);
        let shot = b
            .special_actions(from)
            .into_iter()
            .find(|a| a.first.effect == Effect::Catch && a.first.take == Position::new(3, 3))
            .unwrap();
        b.apply_piece_action(&shot).unwrap();
        assert_eq!(b.board.piece_at(from).unwrap().unwrap().id, 1);
        assert_eq!(b.take_resource_effects(), 0);
        assert_eq!(b.ability_cooldown(1, ActiveAbilityId::Shoot), 1);
        assert!(matches!(
            b.combat_events.last(),
            Some(CombatEvent::ActionResolved {
                action_id: ActionId::Ability(ActiveAbilityId::Shoot),
                result: ActionResult::Ward,
                targets,
                ..
            }) if targets == &[(Position::new(3, 3), Some(101))]
        ));
        assert!(!b.has_ward(101));
        assert_eq!(
            b.board.piece_at(Position::new(3, 3)).unwrap().unwrap().kind,
            PAWN
        );

        // Next owner turn decrements 1 -> 0 so shooting is available again.
        assert_eq!(b.turn, ENEMY);
        assert_eq!(b.ability_cooldown(1, ActiveAbilityId::Shoot), 1);
        b.end_turn().unwrap();
        assert_eq!(b.turn, PLAYER);
        assert_eq!(b.ability_cooldown(1, ActiveAbilityId::Shoot), 0);
        assert!(!b.special_actions(from).is_empty());
    }

    #[test]
    fn tank_cooldown_is_independent_per_instance_blocks_ability_allows_move_and_resets() {
        let mut b = Battle::new(BattleStart {
            players: vec![
                PlayerPiece {
                    id: 1,
                    kind: pieces::TANK,
                    origin: Position::new(2, 6),
                    position: Some(Position::new(2, 6)),
                    moved: false,
                    upgrades: vec![],
                    persistent: BTreeMap::new(),
                    random_abilities: vec![],
                },
                PlayerPiece {
                    id: 2,
                    kind: pieces::TANK,
                    origin: Position::new(5, 6),
                    position: Some(Position::new(5, 6)),
                    moved: false,
                    upgrades: vec![],
                    persistent: BTreeMap::new(),
                    random_abilities: vec![],
                },
                PlayerPiece {
                    id: 3,
                    kind: KING,
                    origin: Position::new(4, 7),
                    position: Some(Position::new(4, 7)),
                    moved: false,
                    upgrades: vec![],
                    persistent: [("royal".into(), 1)].into(),
                    random_abilities: vec![],
                },
            ],
            encounter: Encounter {
                enemies: vec![
                    EnemyPiece {
                        id: 100,
                        kind: KING,
                        position: Position::new(7, 0),
                        stats_override: None,
                    },
                    EnemyPiece {
                        id: 101,
                        kind: PAWN,
                        position: Position::new(2, 3),
                        stats_override: None,
                    },
                    EnemyPiece {
                        id: 102,
                        kind: PAWN,
                        position: Position::new(5, 3),
                        stats_override: None,
                    },
                ],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        })
        .unwrap();
        b.force_search_shot(false);
        let shot1 = b
            .ability_candidates(Position::new(2, 6))
            .unwrap()
            .into_iter()
            .find(|c| c.id == ActiveAbilityId::Shoot)
            .unwrap()
            .action(vec![Position::new(2, 3)]);
        b.apply_battle_action(&BattleAction::Ability(shot1.clone())).unwrap();
        assert_eq!(b.ability_cooldown(1, ActiveAbilityId::Shoot), 2);
        assert_eq!(b.ability_cooldown(2, ActiveAbilityId::Shoot), 0);

        // Enemy turn start does not decrement player cooldowns.
        assert_eq!(b.turn, ENEMY);
        assert_eq!(b.ability_cooldown(1, ActiveAbilityId::Shoot), 2);
        b.end_turn().unwrap();

        // Player turn 2: Tank 1 decrements 2 -> 1; still blocked from shooting, but can move. Tank 2 can shoot.
        assert_eq!(b.turn, PLAYER);
        assert_eq!(b.ability_cooldown(1, ActiveAbilityId::Shoot), 1);
        assert_eq!(b.ability_cooldown(2, ActiveAbilityId::Shoot), 0);
        assert!(b.ability_candidates(Position::new(2, 6)).unwrap().is_empty());
        assert_eq!(
            b.apply_battle_action(&BattleAction::Ability(shot1)),
            Err(Error::IllegalAction)
        );
        assert!(!b.battle_actions(Position::new(2, 6)).unwrap().is_empty());
        assert!(!b.ability_candidates(Position::new(5, 6)).unwrap().is_empty());

        // Normal move is allowed while on cooldown.
        let move1 = b
            .battle_actions(Position::new(2, 6))
            .unwrap()
            .into_iter()
            .find(|a| matches!(a, BattleAction::Move(_)) && a.destination() == Position::new(2, 5))
            .unwrap();
        b.apply_battle_action(&move1).unwrap();

        // Enemy turn start (auto-ended after 1 action): player cooldown stays 1.
        assert_eq!(b.turn, ENEMY);
        assert_eq!(b.ability_cooldown(1, ActiveAbilityId::Shoot), 1);
        b.end_turn().unwrap();

        // Player turn 3: Tank 1 decrements 1 -> 0; shooting is available again.
        assert_eq!(b.turn, PLAYER);
        assert_eq!(b.ability_cooldown(1, ActiveAbilityId::Shoot), 0);
        assert!(!b.ability_candidates(Position::new(2, 5)).unwrap().is_empty());

        // Resetting roster for a new battle clears cooldowns.
        b.apply_battle_action(&BattleAction::Ability(
            b.ability_candidates(Position::new(2, 5))
                .unwrap()
                .into_iter()
                .find(|c| c.id == ActiveAbilityId::Shoot)
                .unwrap()
                .action(vec![Position::new(2, 3)]),
        ))
        .unwrap();
        assert_eq!(b.ability_cooldown(1, ActiveAbilityId::Shoot), 2);
        let roster = b.outcome();
        b.phase = Phase::Finished;
        b.replace_roster_at_rest(roster).unwrap();
        assert_eq!(b.ability_cooldown(1, ActiveAbilityId::Shoot), 0);
    }

    #[test]
    fn enemy_pieces_follow_identical_cooldown_rules() {
        let mut b = Battle::new(BattleStart {
            players: vec![
                PlayerPiece {
                    id: 1,
                    kind: KING,
                    origin: Position::new(4, 7),
                    position: Some(Position::new(4, 7)),
                    moved: false,
                    upgrades: vec![],
                    persistent: [("royal".into(), 1)].into(),
                    random_abilities: vec![],
                },
                PlayerPiece {
                    id: 2,
                    kind: PAWN,
                    origin: Position::new(3, 5),
                    position: Some(Position::new(3, 5)),
                    moved: false,
                    upgrades: vec![],
                    persistent: BTreeMap::new(),
                    random_abilities: vec![],
                },
            ],
            encounter: Encounter {
                enemies: vec![
                    EnemyPiece {
                        id: 100,
                        kind: KING,
                        position: Position::new(7, 0),
                        stats_override: None,
                    },
                    EnemyPiece {
                        id: 101,
                        kind: pieces::MORTAR,
                        position: Position::new(3, 1),
                        stats_override: None,
                    },
                ],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        })
        .unwrap();
        b.end_turn().unwrap();
        assert_eq!(b.turn, ENEMY);
        b.force_search_shot(false);
        let shot = b
            .ability_candidates(Position::new(3, 1))
            .unwrap()
            .into_iter()
            .find(|c| c.id == ActiveAbilityId::Shoot)
            .unwrap()
            .action(vec![Position::new(3, 5)]);
        b.apply_battle_action(&BattleAction::Ability(shot)).unwrap();
        assert_eq!(b.ability_cooldown(101, ActiveAbilityId::Shoot), 3);

        // Player turn start does not reduce enemy cooldown.
        assert_eq!(b.turn, PLAYER);
        assert_eq!(b.ability_cooldown(101, ActiveAbilityId::Shoot), 3);
        b.end_turn().unwrap();

        // Enemy turn 2: decrements 3 -> 2; shot blocked, move allowed.
        assert_eq!(b.turn, ENEMY);
        assert_eq!(b.ability_cooldown(101, ActiveAbilityId::Shoot), 2);
        assert!(b.ability_candidates(Position::new(3, 1)).unwrap().is_empty());
        assert!(!b.battle_actions(Position::new(3, 1)).unwrap().is_empty());

        b.end_turn().unwrap();
        b.end_turn().unwrap();
        assert_eq!(b.ability_cooldown(101, ActiveAbilityId::Shoot), 1);

        b.end_turn().unwrap();
        b.end_turn().unwrap();
        assert_eq!(b.ability_cooldown(101, ActiveAbilityId::Shoot), 0);
        assert!(!b.ability_candidates(Position::new(3, 1)).unwrap().is_empty());
    }
    #[test]
    fn weakness_follows_the_recorded_upgrade_path() {
        let mut battle = fixture(pieces::SNIPER);
        battle
            .players
            .iter_mut()
            .find(|p| p.id == 1)
            .unwrap()
            .upgrades = vec!["stealth_bishop".into(), "rifleman".into(), "sniper".into()];
        battle.mechanics.statuses.entry(1).or_default().weakness = 3;
        battle.start_mechanics_turn().unwrap();
        assert_eq!(battle.piece_position(1).unwrap().1.kind, BISHOP);
        let owned = battle.players.iter().find(|p| p.id == 1).unwrap();
        assert!(owned.upgrades.is_empty());
        assert!(battle.piece_catalog().is_infantry(pieces::SNIPER));
        assert!(!battle.piece_catalog().is_infantry(BISHOP));
    }
    #[test]
    fn eternal_guest_grants_the_first_three_corpse_bonuses_on_either_side() {
        for owner in [PLAYER, ENEMY] {
            let mut players = Battle::standard_roster();
            for p in &mut players {
                if p.id != 5 {
                    p.position = None;
                }
            }
            if owner == PLAYER {
                players[4].kind = pieces::ETERNAL_GUEST;
            }
            let mut battle = Battle::new(BattleStart {
                players,
                encounter: Encounter {
                    enemies: vec![EnemyPiece {
                        id: 100,
                        kind: if owner == ENEMY {
                            pieces::ETERNAL_GUEST
                        } else {
                            KING
                        },
                        position: Position::new(4, 0),
                        stats_override: None,
                    }],
                    royal_id: 100,
                    additional_royal_ids: vec![],
                },
            })
            .unwrap();
            let guest = if owner == PLAYER { 5 } else { 100 };
            battle.configure_relics(&[]);
            battle.turn = owner;
            for n in 1..=4 {
                battle.eat_corpse(guest).unwrap();
                if owner == PLAYER {
                    assert_eq!(battle.take_resource_effects(), if n <= 3 { 2 } else { 1 });
                } else {
                    assert!(battle.mechanics.pending_enemy_blessing);
                    assert_eq!(battle.mechanics.pending_enemy_guest_moves, n.min(3));
                }
            }
        }
    }
    #[test]
    fn missed_shot_ends_turn_despite_remaining_actions() {
        let mut b = fixture(pieces::RIFLEMAN);
        b.actions_left = 3;
        b.force_search_shot(false);
        let from = Position::new(3, 4);
        let shot = b
            .special_actions(from)
            .into_iter()
            .find(|a| a.first.take == Position::new(3, 3))
            .unwrap();
        b.apply_piece_action(&shot).unwrap();
        assert_eq!(b.turn, ENEMY);
        assert_eq!(
            b.board.piece_at(Position::new(3, 3)).unwrap().unwrap().id,
            101
        );
    }
    #[test]
    fn resolved_shot_and_corpse_capture_end_turn() {
        let mut shot = fixture(pieces::RIFLEMAN);
        shot.actions_left = 3;
        shot.force_search_shot(false);
        shot.free_counterattack(1, 101, true).unwrap();
        shot.finish_forced_turn().unwrap();
        assert_eq!(shot.turn, ENEMY);

        let mut corpse = fixture(ROOK);
        let from = Position::new(3, 4);
        let to = Position::new(3, 3);
        corpse
            .board
            .set_piece(
                to,
                Some(Piece {
                    id: 101,
                    kind: pieces::CORPSE,
                    owner: 2,
                }),
            )
            .unwrap();
        corpse.actions_left = 3;
        let action = DefaultAction::one(ActionStep::new(from, to, to, Effect::Take));
        corpse.apply_resolved_effect(&action).unwrap();
        corpse.finish_forced_turn().unwrap();
        assert_eq!(corpse.turn, ENEMY);
    }
    #[test]
    fn death_threshold_persists_then_triggers_once_before_next_action() {
        let mut first = fixture(ROOK);
        first.grant_death_threshold(1).unwrap();
        assert!(first.piece_position(1).is_some());
        assert!(first.status(1).death_threshold);
        let players = first.outcome();
        assert_eq!(
            players
                .iter()
                .find(|p| p.id == 1)
                .unwrap()
                .persistent
                .get("death_threshold"),
            Some(&1)
        );
        let second = Battle::new(BattleStart {
            players,
            encounter: Encounter {
                enemies: vec![EnemyPiece {
                    id: 100,
                    kind: KING,
                    position: Position::new(7, 0),
                    stats_override: None,
                }],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        })
        .unwrap();
        assert!(second.piece_position(1).is_none());
        assert!(!second.status(1).death_threshold);
        assert!(!second
            .outcome()
            .iter()
            .find(|p| p.id == 1)
            .unwrap()
            .persistent
            .contains_key("death_threshold"));
        assert_eq!(
            second
                .events
                .iter()
                .filter(|event| event.contains("죽음의 문턱"))
                .count(),
            1
        );
    }
}

mod ordnance_tests {
    use super::*;
    fn p(file: i32, rank: i32) -> Position {
        Position::new(file, rank)
    }

    #[test]
    fn drone_tree_keeps_movement_and_nuclear_blast_has_seventeen_cells() {
        for kind in [
            pieces::C4_DRONE,
            pieces::MACHINE_GUN_DRONE,
            pieces::TACTICAL_NUKE_DRONE,
            pieces::GRENADE_LAUNCHER_DRONE,
        ] {
            assert_eq!(
                (pieces::definition(kind).unwrap().movement)(),
                (pieces::definition(pieces::DRONE).unwrap().movement)()
            );
        }
        let battle = Battle::sandbox().unwrap();
        assert_eq!(battle.blast_preview(pieces::DRONE, p(3, 3)).len(), 5);
        assert_eq!(battle.blast_preview(pieces::C4_DRONE, p(3, 3)).len(), 9);
        assert_eq!(
            battle
                .blast_preview(pieces::TACTICAL_NUKE_DRONE, p(3, 3))
                .len(),
            17
        );
        assert_eq!(
            battle
                .blast_preview(pieces::TACTICAL_NUKE_DRONE, p(0, 0))
                .len(),
            6
        );
    }

    #[test]
    fn self_destruct_removes_both_sides_and_simultaneous_royals_favor_enemy() {
        let mut players = Battle::standard_roster();
        players.retain(|piece| piece.id == 1 || piece.id == 5);
        players[0].kind = pieces::TACTICAL_NUKE_DRONE;
        players[0].position = Some(p(3, 4));
        players[1].position = Some(p(4, 4));
        let mut battle = Battle::new(BattleStart {
            players,
            encounter: Encounter {
                enemies: vec![EnemyPiece {
                    id: 100,
                    kind: KING,
                    position: p(3, 3),
                    stats_override: None,
                }],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        })
        .unwrap();
        battle.use_drone_ability(p(3, 4)).unwrap();
        assert!(battle.board.piece_at(p(3, 4)).unwrap().is_none());
        assert!(battle.board.piece_at(p(4, 4)).unwrap().is_none());
        assert!(battle.board.piece_at(p(3, 3)).unwrap().is_none());
        assert!(matches!(
            battle.result,
            GameResult::Win { winner: ENEMY, .. }
        ));
        let fallout = battle.fallout_cells();
        assert_eq!(fallout.len(), 17);
        assert!(matches!(
            battle.combat_events.last(),
            Some(CombatEvent::ActionResolved {
                action_id: ActionId::Ability(ActiveAbilityId::SelfDestruct),
                effect_id: "nuclear_explosion",
                actor_id: 1,
                destination: None,
                area,
                ..
            }) if area.len() == fallout.len() && area.iter().all(|at| battle.fallout_remaining(*at) > 0)
        ));
        battle.reset_after_battle().unwrap();
        assert!(battle.fallout_cells().is_empty());
    }

    #[test]
    fn fallout_damages_on_own_turn_end_and_expires_after_two_rounds() {
        let mut battle = Battle::sandbox().unwrap();
        battle
            .sandbox_place(1, pieces::TACTICAL_NUKE_DRONE, PLAYER, p(3, 3))
            .unwrap();
        battle.sandbox_drone_ability(p(3, 3)).unwrap();
        assert_eq!(battle.fallout_remaining(p(3, 3)), 2);
        battle
            .sandbox_place(2, pieces::PAWN, PLAYER, p(3, 3))
            .unwrap();
        battle.sandbox_progress_effects().unwrap();
        assert!(battle.board.piece_at(p(3, 3)).unwrap().is_none());
        assert_eq!(battle.fallout_remaining(p(3, 3)), 1);
        battle.sandbox_progress_effects().unwrap();
        assert_eq!(battle.fallout_remaining(p(3, 3)), 0);
        battle
            .sandbox_place(3, pieces::PAWN, PLAYER, p(3, 3))
            .unwrap();
        battle.sandbox_progress_effects().unwrap();
        assert!(battle.board.piece_at(p(3, 3)).unwrap().is_some());
    }

    #[test]
    fn high_explosive_shot_hits_allies_and_enemies_without_extra_rolls() {
        let mut battle = Battle::sandbox().unwrap();
        battle
            .sandbox_place(1, pieces::HE_TANK, PLAYER, p(3, 4))
            .unwrap();
        battle
            .sandbox_place(2, pieces::PAWN, ENEMY, p(3, 2))
            .unwrap();
        battle
            .sandbox_place(3, pieces::PAWN, PLAYER, p(4, 2))
            .unwrap();
        battle
            .sandbox_place(4, pieces::PAWN, ENEMY, p(2, 2))
            .unwrap();
        battle.force_search_shot(true);
        let action = battle
            .sandbox_actions(p(3, 4))
            .unwrap()
            .into_iter()
            .find(|a| a.first.effect == Effect::Catch && a.first.take == p(3, 2))
            .unwrap();
        battle.sandbox_apply_action(&action).unwrap();
        for pos in [p(3, 2), p(4, 2), p(2, 2)] {
            assert!(battle.board.piece_at(pos).unwrap().is_none());
        }
        assert!(battle.board.piece_at(p(3, 4)).unwrap().is_some());
    }

    #[test]
    fn missed_high_explosive_shot_does_not_explode() {
        let mut battle = Battle::sandbox().unwrap();
        battle
            .sandbox_place(1, pieces::HE_TANK, PLAYER, p(3, 4))
            .unwrap();
        battle
            .sandbox_place(2, pieces::PAWN, ENEMY, p(3, 2))
            .unwrap();
        battle
            .sandbox_place(3, pieces::PAWN, PLAYER, p(4, 2))
            .unwrap();
        battle.force_search_shot(false);
        let action = battle
            .sandbox_actions(p(3, 4))
            .unwrap()
            .into_iter()
            .find(|a| a.first.effect == Effect::Catch && a.first.take == p(3, 2))
            .unwrap();
        battle.sandbox_apply_action(&action).unwrap();
        assert!(battle.board.piece_at(p(3, 2)).unwrap().is_some());
        assert!(battle.board.piece_at(p(4, 2)).unwrap().is_some());
    }

    #[test]
    fn grenade_launcher_and_double_barrel_share_the_hit_blast() {
        for (kind, target, neighbor) in [
            (pieces::GRENADE_LAUNCHER_DRONE, p(3, 2), p(4, 2)),
            (pieces::DOUBLE_BARREL, p(4, 2), p(5, 2)),
        ] {
            let mut battle = Battle::sandbox().unwrap();
            battle.sandbox_place(1, kind, PLAYER, p(3, 4)).unwrap();
            battle
                .sandbox_place(2, pieces::PAWN, ENEMY, target)
                .unwrap();
            battle
                .sandbox_place(3, pieces::PAWN, PLAYER, neighbor)
                .unwrap();
            battle.force_search_shot(true);
            let action = battle
                .sandbox_actions(p(3, 4))
                .unwrap()
                .into_iter()
                .find(|a| a.first.effect == Effect::Catch && a.first.take == target)
                .unwrap();
            battle.sandbox_apply_action(&action).unwrap();
            assert!(
                battle.board.piece_at(target).unwrap().is_none(),
                "kind {kind}"
            );
            assert!(
                battle.board.piece_at(neighbor).unwrap().is_none(),
                "kind {kind}"
            );
        }
    }

    #[test]
    fn double_barrel_shoots_a_tempest_rook_destination() {
        let mut battle = Battle::sandbox().unwrap();
        battle
            .sandbox_place(1, pieces::DOUBLE_BARREL, PLAYER, p(3, 4))
            .unwrap();
        battle
            .sandbox_place(2, pieces::PAWN, ENEMY, p(4, 2))
            .unwrap();
        assert_eq!(battle.hit_chance(p(3, 4), p(4, 2)), Some(90));
        battle.sandbox_change_kind(p(3, 4), pieces::TANK).unwrap();
        assert_eq!(battle.hit_chance(p(3, 4), p(4, 2)), None);

        let mut edge_battle = Battle::sandbox().unwrap();
        edge_battle
            .sandbox_place(1, pieces::DOUBLE_BARREL, PLAYER, p(3, 4))
            .unwrap();
        edge_battle
            .sandbox_place(2, pieces::PAWN, ENEMY, p(4, 0))
            .unwrap();
        assert_eq!(edge_battle.hit_chance(p(3, 4), p(4, 0)), Some(90));
    }

    #[test]
    fn tanks_can_shoot_pieces_on_the_far_board_edge() {
        for kind in [
            pieces::TANK,
            pieces::HE_TANK,
            pieces::AP_TANK,
            pieces::FRAGMENT_TANK,
        ] {
            for (from, to) in [(p(3, 7), p(3, 0)), (p(0, 4), p(7, 4)), (p(3, 4), p(3, 0))] {
                let mut battle = Battle::sandbox().unwrap();
                battle.sandbox_place(1, kind, PLAYER, from).unwrap();
                battle.sandbox_place(2, pieces::PAWN, ENEMY, to).unwrap();
                assert_eq!(battle.hit_chance(from, to), Some(90), "kind {kind}");
                assert!(
                    battle.sandbox_actions(from).unwrap().iter().any(|action| {
                        action.first.effect == Effect::Catch && action.first.take == to
                    }),
                    "kind {kind}"
                );
            }
        }
    }

    #[test]
    fn tank_shot_to_board_edge_still_stops_at_an_intervening_piece() {
        let mut battle = Battle::sandbox().unwrap();
        battle
            .sandbox_place(1, pieces::TANK, PLAYER, p(3, 7))
            .unwrap();
        battle
            .sandbox_place(2, pieces::PAWN, PLAYER, p(3, 4))
            .unwrap();
        battle
            .sandbox_place(3, pieces::PAWN, ENEMY, p(3, 0))
            .unwrap();
        assert_eq!(battle.hit_chance(p(3, 7), p(3, 0)), None);
    }

    #[test]
    fn penetration_counts_hits_not_empty_cells_and_fragments_rotate_relative_to_shot() {
        assert_eq!(
            (0..5)
                .map(|n| penetration_chance(80, 20, n))
                .collect::<Vec<_>>(),
            [80, 60, 40, 20, 0]
        );
        assert_eq!(
            (0..4)
                .map(|n| penetration_chance(75, 25, n))
                .collect::<Vec<_>>(),
            [75, 50, 25, 0]
        );
        let mut battle = Battle::sandbox().unwrap();
        battle
            .sandbox_place(1, pieces::AP_TANK, PLAYER, p(3, 6))
            .unwrap();
        battle
            .sandbox_place(2, pieces::PAWN, ENEMY, p(3, 1))
            .unwrap();
        let shooter = battle.board.piece_at(p(3, 6)).unwrap().unwrap();
        battle.force_search_shot(true);
        battle
            .penetrate(p(3, 4), (0, -1), 80, 20, None, shooter)
            .unwrap();
        assert!(battle.board.piece_at(p(3, 1)).unwrap().is_none());
        let (_, paths) = battle.shot_effect_preview(pieces::FRAGMENT_TANK, p(3, 6), p(3, 4));
        assert_eq!(
            paths.iter().map(|path| path[0]).collect::<Vec<_>>(),
            [p(3, 3), p(2, 3), p(4, 3)]
        );
    }

    #[test]
    fn artillery_boss_enemy_drone_can_choose_self_destruct() {
        let index = crate::content::encounters::ENCOUNTERS
            .iter()
            .position(|entry| entry.id == "3F-B01")
            .unwrap();
        let mut battle = Battle::new(BattleStart {
            players: Battle::standard_roster(),
            encounter: crate::content::encounters::encounter(index),
        })
        .unwrap();
        battle.turn = ENEMY;
        let (from, _) = battle
            .living(ENEMY)
            .into_iter()
            .find(|(_, piece)| piece.kind == pieces::DRONE)
            .unwrap();
        assert!(battle.legal_actions(from).unwrap().iter().any(|action| {
            action.first.effect == Effect::Catch
                && action.first.take == from
                && action.first.move_to == from
        }));
    }
}
