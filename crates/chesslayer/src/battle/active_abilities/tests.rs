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
    let info = crate::content::compendium::AbilityEntry::for_battle_piece(
        &battle,
        actor,
        battle.piece_definition(actor.kind).unwrap(),
        battle.active_layer(actor),
    );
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
