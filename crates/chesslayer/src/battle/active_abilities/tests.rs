use super::*;
use std::sync::LazyLock;

const ID: CustomActiveAbilityId = CustomActiveAbilityId::new("test_rally");
const ORIGIN: Position = Position::new(4, 7);
const FIRST: Position = Position::new(4, 6);
const SECOND: Position = Position::new(4, 5);
const RALLY: ActiveAbilityDefinition = ActiveAbilityDefinition::custom(CustomActiveAbility {
    id: ID,
    name: "집결",
    description: "정해진 순서로 칸을 선택하고 자신을 회복합니다.",
    icon: "✦",
    presentation_condition: Some("마나 2"),
    effect_id: "rally",
    mana_cost: 2,
    ends_turn: true,
    target_count: 2,
    targets: |_, _, _| vec![vec![FIRST, SECOND]],
    execute: |battle, actor, _| {
        battle.execute_effect(EffectCommand::SetHealth {
            target: actor.id,
            health: 2,
            max_health: 2,
        })?;
        Ok(ActionResult::None)
    },
});
static CATALOG: LazyLock<PieceCatalog> = LazyLock::new(|| {
    static DEFINITIONS: &[PieceDefinition] = &[PieceDefinition {
        active_abilities: &[RALLY],
        ..pieces::king::DEFINITION
    }];
    PieceCatalog::new(DEFINITIONS, &[])
});

#[test]
fn piece_defined_active_action_uses_the_normal_cost_target_and_projection_paths() {
    let id = ActiveAbilityId::Custom(ID);
    assert_eq!(serde_json::to_string(&id).unwrap(), r#""custom:test_rally""#);
    assert_eq!(serde_json::from_str::<ActiveAbilityId>(r#""custom:test_rally""#).unwrap(), id);
    assert_eq!(serde_json::from_str::<ActiveAbilityId>(r#""shoot""#).unwrap(), ActiveAbilityId::Shoot);
    assert!(serde_json::from_str::<ActiveAbilityId>(r#""unknown_ability""#).is_err());

    let mut battle = Battle::with_rules(
        BattleStart {
            players: Battle::standard_roster().into_iter().filter(|piece| piece.kind == KING).collect(),
            encounter: Encounter {
                enemies: vec![EnemyPiece {
                    id: 100,
                    kind: KING,
                    position: Position::new(4, 0),
                    stats_override: None,
                }],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        },
        BattleOptions::default(),
        &mut Rng::new(1),
        &CATALOG,
        crate::content::upgrades::UpgradeTree::EMPTY,
        BattleRules {
            player_movement: PlayerMovement::Mana(class_mana_cost),
            mana: Some(ManaPolicy { initial: 3, turn_start: ManaRecovery::Add(0) }),
            ability_mana_cost: Some(|_, _, _| 1),
        },
    )
    .unwrap();
    let legal = BattleAction::Ability(AbilityAction {
        from: ORIGIN,
        id,
        targets: vec![FIRST, SECOND],
        copied_kind: None,
    });

    let mut poor = battle.clone();
    poor.set_mana(2).unwrap();
    assert!(poor.ability_candidates(ORIGIN).unwrap().is_empty());
    assert_eq!(poor.apply_battle_action(&legal), Err(Error::IllegalAction));
    assert_eq!(poor.mana(), Some(2));
    let invalid = BattleAction::Ability(AbilityAction {
        from: ORIGIN,
        id,
        targets: vec![SECOND, FIRST],
        copied_kind: None,
    });
    assert_eq!(battle.apply_battle_action(&invalid), Err(Error::IllegalAction));
    assert_eq!(battle.mana(), Some(3));

    let candidates = battle.ability_candidates(ORIGIN).unwrap();
    assert_eq!(candidates[0].ordered_targets, [vec![FIRST, SECOND]]);
    let actor = battle.board.piece_at(ORIGIN).unwrap().unwrap();
    let views = crate::game::AbilityView::for_piece(&battle, actor.id, &candidates);
    assert_eq!(views[0].mana_cost, 3);
    assert_eq!(views[0].cooldown, 0);
    let info = crate::content::compendium::AbilityEntry::for_battle_piece(&battle, actor);
    assert_eq!(info[0].mana_cost, 3);
    assert_eq!(info[0].cooldown, 0);
    let projected = battle.generated_battle_actions(ORIGIN).unwrap().into_iter()
        .find(|candidate| candidate.action() == &legal).unwrap().project(None, None, 0).unwrap();
    battle.apply_battle_action(&legal).unwrap();
    assert_eq!(battle.mana(), Some(0));
    assert_eq!(battle.turn, ENEMY);
    assert_eq!(battle.stats(battle.king_id).health, 2);
    assert_eq!(battle.search_hash(), projected.search_hash());
}

#[test]
fn marksman_shot_enters_cooldown_blocks_same_turn_reuse_and_updates_snapshot() {
    let from = Position::new(4, 6);
    let target = Position::new(4, 5);
    let backup_target = Position::new(4, 3);
    let from_cell = (from.rank * 8 + from.file) as usize;
    let target_cell = (target.rank * 8 + target.file) as usize;
    let backup_cell = (backup_target.rank * 8 + backup_target.file) as usize;

    let mut players = Battle::standard_roster();
    players.retain(|piece| piece.kind == KING || piece.kind == QUEEN);
    let marksman = players.iter_mut().find(|piece| piece.kind == QUEEN).unwrap();
    marksman.kind = pieces::MARKSMAN;
    marksman.position = Some(from);
    let marksman_id = marksman.id;

    let mut game = crate::game::Game::new_chronicle(13).unwrap();
    let battle = Battle::with_rules(
        BattleStart {
            players,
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
                        position: target,
                        stats_override: None,
                    },
                    EnemyPiece {
                        id: 102,
                        kind: PAWN,
                        position: backup_target,
                        stats_override: None,
                    },
                ],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        },
        BattleOptions::default(),
        &mut Rng::new(7),
        pieces::registry(),
        crate::content::upgrades::upgrade_tree(),
        crate::battle::movement_costs::expedition_rules(),
    )
    .unwrap();
    game.battle = battle;
    game.phase = crate::game::RunPhase::Combat;

    // Before shooting: cooldown is 1 on metadata, remaining is 0, candidate is live.
    assert_eq!(game.battle.ability_cooldown(marksman_id, ActiveAbilityId::Shoot), 0);
    let before = game.snapshot();
    let before_piece = before.pieces.iter().find(|p| p.id == marksman_id).unwrap();
    let before_info = before_piece
        .active_ability_info
        .iter()
        .find(|ab| ab.id == ActiveAbilityId::Shoot)
        .unwrap();
    assert_eq!(before_info.cooldown, 1);
    assert!(before_piece.ability_cooldowns.iter().all(|cd| cd.remaining == 0));
    assert!(before
        .abilities
        .iter()
        .any(|ab| ab.piece_id == marksman_id && ab.id == ActiveAbilityId::Shoot));

    // Shoot at distance 1 (100% hit chance) in mana movement mode (turn stays PLAYER).
    game.dispatch(crate::game::Command::UseAbility {
        from: from_cell,
        ability: ActiveAbilityId::Shoot,
        targets: vec![target_cell],
        copied_kind: None,
    })
    .unwrap();

    assert_eq!(game.battle.turn, PLAYER);
    assert_eq!(game.battle.ability_cooldown(marksman_id, ActiveAbilityId::Shoot), 1);
    assert!(game
        .battle
        .ability_candidates(from)
        .unwrap()
        .iter()
        .all(|c| c.id != ActiveAbilityId::Shoot));

    // Direct reuse on the same turn must be rejected even though backup_target is in range.
    let retry_action = BattleAction::Ability(AbilityAction {
        from,
        id: ActiveAbilityId::Shoot,
        targets: vec![backup_target],
        copied_kind: None,
    });
    assert_eq!(game.battle.apply_battle_action(&retry_action), Err(Error::IllegalAction));
    assert!(game
        .dispatch(crate::game::Command::UseAbility {
            from: from_cell,
            ability: ActiveAbilityId::Shoot,
            targets: vec![backup_cell],
            copied_kind: None,
        })
        .is_err());

    // Snapshot reflects unavailable live ability and remaining cooldown of 1.
    let after = game.snapshot();
    let after_piece = after.pieces.iter().find(|p| p.id == marksman_id).unwrap();
    assert!(after
        .abilities
        .iter()
        .all(|ab| !(ab.piece_id == marksman_id && ab.id == ActiveAbilityId::Shoot)));
    let cd = after_piece
        .ability_cooldowns
        .iter()
        .find(|cd| cd.id == ActiveAbilityId::Shoot)
        .unwrap();
    assert_eq!(cd.cooldown, 1);
    assert_eq!(cd.remaining, 1);

    // Next player turn decrements cooldown 1 -> 0 and restores the Shoot candidate.
    game.battle.end_turn().unwrap();
    assert_eq!(game.battle.turn, ENEMY);
    assert_eq!(game.battle.ability_cooldown(marksman_id, ActiveAbilityId::Shoot), 1);
    game.battle.end_turn().unwrap();
    assert_eq!(game.battle.turn, PLAYER);
    assert_eq!(game.battle.ability_cooldown(marksman_id, ActiveAbilityId::Shoot), 0);
    assert!(game
        .battle
        .ability_candidates(from)
        .unwrap()
        .iter()
        .any(|c| c.id == ActiveAbilityId::Shoot));
}
