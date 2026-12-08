use super::{
    dictator::{self, choose_dictator, plan as choose_dictator_plan, Dictator},
    intent::WeightedIntent,
    standard::Standard,
    *,
};
use crate::{
    battle::{ENEMY, PLAYER},
    content::pieces,
    ActiveAbilityId, GameResult, Phase,
};

fn legal(battle: &Battle) -> Result<Vec<BattleAction>, Error> {
    Ok(super::legal(battle)?
        .into_iter()
        .map(|candidate| candidate.action().clone())
        .collect())
}
fn uses_ability(action: &BattleAction, id: ActiveAbilityId) -> bool {
    matches!(action, BattleAction::Ability(ability) if ability.id == id)
}
fn dictator_outcomes(
    battle: &Battle,
    action: &BattleAction,
    legacy: bool,
) -> Result<Vec<(Battle, f64)>, Error> {
    let candidate = battle
        .generated_battle_actions(action.from())?
        .into_iter()
        .find(|candidate| candidate.action() == action)
        .unwrap();
    dictator::outcomes(&candidate, legacy)
}
fn search_legal(battle: &Battle) -> Result<Vec<BattleAction>, Error> {
    Ok(candidates(Dictator, battle, false)?
        .into_iter()
        .map(|candidate| candidate.action().clone())
        .collect())
}
use crate::{
    battle::{BattleOptions, BattleStart, Encounter, EnemyPiece},
    content::{
        pieces::{KING, RIFLEMAN, UNICORN},
        Rng,
    },
};

fn scene(enemy_kind: u16, enemy_at: Position, king_at: Position) -> Battle {
    scene_with_options(enemy_kind, enemy_at, king_at, BattleOptions::default())
}

fn scene_with_options(
    enemy_kind: u16,
    enemy_at: Position,
    king_at: Position,
    options: BattleOptions,
) -> Battle {
    let mut players = Battle::standard_roster();
    for piece in &mut players {
        piece.position = None;
    }
    players[4].position = Some(king_at);
    let mut battle = Battle::with_options(
        BattleStart {
            players,
            encounter: Encounter {
                enemies: vec![EnemyPiece {
                    id: 100,
                    kind: enemy_kind,
                    position: enemy_at,
                }],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        },
        options,
        &mut Rng::new(5),
    )
    .unwrap();
    battle.end_turn().unwrap();
    battle
}

#[test]
fn movement_default_announces_each_opening_slot() {
    let from = Position::new(3, 3);
    let target = Position::new(4, 4);
    let battle = scene_with_options(
        pieces::VANGUARD_COMMANDER,
        from,
        target,
        BattleOptions {
            actions_per_turn: 2,
            ..Default::default()
        },
    );
    let before = battle.search_hash();
    let announcement = announce(
        &battle,
        None,
        IntentSeed {
            run_seed: 5,
            battle_id: [1, 0, 0, 0],
            round: 1,
        },
        &Default::default(),
    )
    .unwrap();
    assert_eq!(announcement, vec![EnemyIntent::Move.into(); 2]);
    assert_eq!(battle.search_hash(), before);
}

#[test]
fn weighted_intents_require_a_legal_action_and_the_table_condition() {
    use std::collections::{BTreeMap, BTreeSet};

    const PLANT: EnemyIntent = EnemyIntent::Ability {
        ability: ActiveAbilityId::PlantExplosive,
    };
    let policy = Some(IntentPolicy::Random(&[
        WeightedIntent {
            intent: PLANT,
            weight: 3,
            condition: Some(|_, round, last_used| {
                last_used.get(&ActiveAbilityId::PlantExplosive) != Some(&round)
            }),
        },
        WeightedIntent {
            intent: EnemyIntent::Move,
            weight: 1,
            condition: Some(|battle, round, _| battle.turn == ENEMY && round > 1),
        },
        WeightedIntent {
            intent: EnemyIntent::Ability {
                ability: ActiveAbilityId::IgniteExplosives,
            },
            weight: 100,
            condition: None,
        },
    ]));
    let mut battle = scene(pieces::KILLER_QUEEN, Position::new(3, 3), Position::new(4, 4));
    battle.end_turn().unwrap();
    let before = battle.search_hash();
    let last_used = BTreeMap::from([(ActiveAbilityId::PlantExplosive, 1)]);
    let announce = |run_seed, round, history: &BTreeMap<ActiveAbilityId, u32>| {
        announce(
            &battle,
            policy,
            IntentSeed {
                run_seed,
                battle_id: [1, 2, 10, 0],
                round,
            },
            history,
        )
        .unwrap()
    };
    let mut drawn = BTreeSet::new();
    for seed in 0..32 {
        assert_eq!(announce(seed, 1, &BTreeMap::new()), [PLANT.into()]);
        assert_eq!(announce(seed, 1, &last_used), [EnemyIntent::Wait.into()]);
        let plan = announce(seed, 2, &last_used);
        assert_eq!(plan, announce(seed, 2, &last_used));
        drawn.insert(plan[0].intent);
    }
    assert_eq!(drawn, BTreeSet::from([PLANT, EnemyIntent::Move]));
    assert_eq!(battle.search_hash(), before);
}

#[test]
fn killer_queen_search_can_plant_and_ignite_a_surviving_royal() {
    let from = Position::new(3, 3);
    let target = Position::new(4, 4);
    let mut battle = scene(pieces::KILLER_QUEEN, from, target);
    battle.enable_card_movement();
    battle.set_health(battle.king_id, 4, 4);
    let policy = EnemyPolicy::Standard(StandardTier::Normal);
    let assert_intent = |battle: &Battle, ability| {
        let announcement = policy.announce_search_history(battle, false).unwrap();
        assert_eq!(announcement, vec![EnemyIntent::Ability { ability }.into()]);
    };
    assert_intent(&battle, ActiveAbilityId::PlantExplosive);
    let plant = StandardTier::Normal.choose(&battle, false, false).unwrap().unwrap();
    assert!(uses_ability(&plant, ActiveAbilityId::PlantExplosive), "{plant:?}");
    battle.apply_battle_action(&plant).unwrap();
    battle.end_turn().unwrap();
    assert_intent(&battle, ActiveAbilityId::IgniteExplosives);
    let ignite = StandardTier::Normal.choose(&battle, false, false).unwrap().unwrap();
    assert!(uses_ability(&ignite, ActiveAbilityId::IgniteExplosives), "{ignite:?}");
    battle.apply_battle_action(&ignite).unwrap();
    assert!(matches!(battle.result, GameResult::Win { winner: ENEMY, .. }));
}

fn dictator_scene(king: Position, targets: &[(u16, Position)], allies: Vec<EnemyPiece>) -> Battle {
    let mut players = Battle::standard_roster();
    for player in &mut players {
        player.position = None;
    }
    players[4].position = Some(king);
    for (index, &(kind, at)) in targets.iter().enumerate() {
        players[index].kind = kind;
        players[index].position = Some(at);
    }
    let mut enemies = vec![EnemyPiece {
        id: 100,
        kind: pieces::TRIBAL_DICTATOR,
        position: Position::new(3, 3),
    }];
    enemies.extend(allies);
    let mut battle = Battle::new(BattleStart {
        players,
        encounter: Encounter {
            enemies,
            royal_id: 100,
            additional_royal_ids: vec![],
        },
    })
    .unwrap();
    battle.end_turn().unwrap();
    battle
}

#[test]
fn encounter_policy_respects_tier_doctrine_and_royal_override() {
    use crate::{
        content::{
            encounters::{encounter, DICTATOR_BOSS},
            endless::{Modifier, Scaling},
        },
        map::NodeKind,
    };
    let normal = encounter(0);
    for (node, tier) in [
        (NodeKind::Combat, StandardTier::Normal),
        (NodeKind::Elite, StandardTier::Elite),
        (NodeKind::Boss, StandardTier::Boss),
    ] {
        assert_eq!(
            EnemyPolicy::for_encounter(&normal, node, None, pieces::default_catalog()),
            EnemyPolicy::Standard(tier)
        );
    }
    let mut scaling = Scaling::for_stage(1, 1);
    scaling.modifiers.push(Modifier::TacticalDoctrine);
    assert_eq!(
        EnemyPolicy::for_encounter(
            &normal,
            NodeKind::Elite,
            Some(&scaling),
            pieces::default_catalog()
        ),
        EnemyPolicy::Standard(StandardTier::Boss)
    );
    let dictator = encounter(DICTATOR_BOSS);
    assert_eq!(
        EnemyPolicy::for_encounter(
            &dictator,
            NodeKind::Combat,
            Some(&scaling),
            pieces::default_catalog()
        ),
        EnemyPolicy::TribalDictator
    );
}

#[test]
fn dictator_prioritizes_royal_shot_over_two_pawns() {
    let king = Position::new(3, 6);
    let battle = dictator_scene(
        king,
        &[
            (pieces::PAWN, Position::new(2, 2)),
            (pieces::PAWN, Position::new(4, 2)),
        ],
        vec![],
    );
    let hash = battle.search_hash();
    let plan = choose_dictator_plan(&battle).unwrap();
    let (before_shot, action) = plan
        .iter()
        .find(|(_, action)| uses_ability(action, ActiveAbilityId::BossShot))
        .expect("the two-action plan should threaten the royal with a shot");
    assert!(before_shot.boss_battle_shot_area(action).1.contains(&king));
    assert_eq!(
        battle.search_hash(),
        hash,
        "planning cannot advance the live state or RNG"
    );
    assert_eq!(
        choose_dictator_plan(&battle)
            .unwrap()
            .into_iter()
            .map(|(_, action)| action)
            .collect::<Vec<_>>(),
        plan.into_iter()
            .map(|(_, action)| action)
            .collect::<Vec<_>>()
    );
}

#[test]
fn dictator_uses_spread_and_enumerates_independent_actual_hits() {
    let targets = [
        (pieces::QUEEN, Position::new(1, 1)),
        (pieces::ROOK, Position::new(3, 1)),
        (pieces::BISHOP, Position::new(5, 1)),
    ];
    let mut battle = dictator_scene(Position::new(7, 6), &targets, vec![]);
    let movement = legal(&battle)
        .unwrap()
        .into_iter()
        .find(Battle::boss_battle_action_is_movement)
        .unwrap();
    battle.forfeit_boss_battle_action(&movement).unwrap();
    let action = choose_dictator(&battle).unwrap().unwrap();
    assert!(uses_ability(&action, ActiveAbilityId::BossShot));
    assert_eq!(battle.boss_battle_shot_area(&action).1.len(), 3);
    let outcomes = dictator_outcomes(&battle, &action, false).unwrap();
    assert_eq!(outcomes.len(), 8);
    assert!((outcomes.iter().map(|(_, p)| p).sum::<f64>() - 1.0).abs() < 1e-9);
    let mut live = battle.clone();
    live.apply_battle_action(&action).unwrap();
    assert!(
        outcomes
            .iter()
            .any(|(next, _)| next.search_hash() == live.search_hash()),
        "a simulated outcome must match the actual board, statuses and RNG progression"
    );
    for (_, at) in targets {
        let hit_probability: f64 = outcomes
            .iter()
            .filter(|(next, _)| next.board.piece_at(at).unwrap().is_none())
            .map(|(_, p)| p)
            .sum();
        assert!(
            (hit_probability - f64::from(battle.hit_chance(action.from(), at).unwrap()) / 100.0)
                .abs()
                < 1e-9
        );
    }
}

#[test]
fn dictator_does_not_fire_at_only_its_own_piece() {
    let mut battle = dictator_scene(
        Position::new(7, 6),
        &[],
        vec![EnemyPiece {
            id: 101,
            kind: pieces::QUEEN,
            position: Position::new(3, 0),
        }],
    );
    let action = choose_dictator(&battle).unwrap().unwrap();
    assert!(!uses_ability(&action, ActiveAbilityId::BossShot));
    battle.forfeit_boss_battle_action(&action).unwrap();
    assert!(choose_dictator_plan(&battle).unwrap().is_empty());
}

#[test]
fn dictator_preserves_ammo_when_no_shot_is_useful() {
    let mut battle = dictator_scene(Position::new(7, 7), &[], vec![]);
    let boss = battle.board.piece_at(Position::new(3, 3)).unwrap();
    battle.board.set_piece(Position::new(3, 3), None).unwrap();
    battle.board.set_piece(Position::new(0, 0), boss).unwrap();
    let ammo = battle.boss().unwrap().ammo;
    let plan = choose_dictator_plan(&battle).unwrap();
    assert_eq!(plan.len(), 1, "an unused shooting slot is optional");
    assert!(Battle::boss_battle_action_is_movement(&plan[0].1));
    battle.apply_battle_action(&plan[0].1).unwrap();
    assert!(search_legal(&battle)
        .unwrap()
        .iter()
        .any(|action| uses_ability(action, ActiveAbilityId::BossShot)));
    assert!(choose_dictator_plan(&battle).unwrap().is_empty());
    assert_eq!(battle.boss().unwrap().ammo, ammo);
}

#[test]
fn dictator_values_hp_and_searches_learned_actions_with_two_distinct_slots() {
    let mut battle = dictator_scene(
        Position::new(7, 6),
        &[(RIFLEMAN, Position::new(2, 3))],
        vec![],
    );
    let healthy = Dictator.evaluate(&battle);
    for _ in 0..4 {
        battle.remove_nonroyals(&[100]).unwrap();
    }
    assert!(healthy - Dictator.evaluate(&battle) > 900);
    battle.remove_nonroyals(&[1]).unwrap();
    let actions = legal(&battle).unwrap();
    assert_eq!(actions, battle.boss_battle_action_candidates());
    assert!(actions.iter().any(|action| matches!(
        action,
        BattleAction::Ability(ability) if ability.copied_kind == Some(RIFLEMAN)
    ) || matches!(action, BattleAction::Move(movement)
        if movement.first.transition.as_deref().is_some_and(|tag| tag.starts_with("boss_copy:"))
    )));
    battle.grant_agility(100, 2);
    let action = actions
        .into_iter()
        .find(|a| Battle::boss_battle_action_is_movement(a))
        .unwrap();
    for (next, _) in dictator_outcomes(&battle, &action, false).unwrap() {
        assert_eq!(next.turn, ENEMY);
        let remaining = search_legal(&next).unwrap();
        assert!(!remaining.is_empty());
        assert!(remaining
            .iter()
            .all(|a| !Battle::boss_battle_action_is_movement(a)));
        for (finished, _) in dictator_outcomes(&next, &remaining[0], false).unwrap() {
            assert_eq!(finished.turn, PLAYER, "agility cannot grant a third slot");
        }
    }
}

#[test]
fn dictator_moves_into_royal_shot_range_before_firing() {
    let king = Position::new(7, 6);
    let battle = dictator_scene(king, &[], vec![]);
    assert!(legal(&battle).unwrap().iter().all(|action| {
        !uses_ability(action, ActiveAbilityId::BossShot)
            || !battle.boss_battle_shot_area(action).1.contains(&king)
    }));
    let fallback = Search::new(Budget { nodes: 0, turns: 4 }, Dictator, false)
        .choose(&battle)
        .unwrap()
        .unwrap()
        .into_action();
    let mut after_fallback = battle.clone();
    after_fallback.apply_battle_action(&fallback).unwrap();
    assert!(legal(&after_fallback).unwrap().iter().any(|action| {
        uses_ability(action, ActiveAbilityId::BossShot)
            && after_fallback
                .boss_battle_shot_area(action)
                .1
                .contains(&king)
    }));
    let plan = choose_dictator_plan(&battle).unwrap();
    assert_eq!(plan.len(), 2);
    assert!(Battle::boss_battle_action_is_movement(&plan[0].1));
    assert_eq!(plan[1].1.from(), plan[0].1.destination());
    assert!(uses_ability(&plan[1].1, ActiveAbilityId::BossShot));
    assert!(plan[1]
        .0
        .boss_battle_shot_area(&plan[1].1)
        .1
        .contains(&king));
    let mut actual = battle.clone();
    actual.apply_battle_action(&plan[0].1).unwrap();
    assert_eq!(actual.turn, ENEMY);
    assert_eq!(actual.search_hash(), plan[1].0.search_hash());
    actual.apply_battle_action(&plan[1].1).unwrap();
    assert!(actual.turn == PLAYER || actual.phase != Phase::Active);
}

#[test]
fn dictator_can_fire_then_use_newly_acquired_movement() {
    let king = Position::new(7, 7);
    let battle = dictator_scene(king, &[(pieces::QUEEN, Position::new(2, 2))], vec![]);
    let plan = choose_dictator_plan(&battle).unwrap();
    assert_eq!(plan.len(), 2);
    assert!(uses_ability(&plan[0].1, ActiveAbilityId::BossShot));
    assert!(Battle::boss_battle_action_is_movement(&plan[1].1));
    assert_eq!(plan[1].1.target(), king);
    let mut actual = battle.clone();
    actual.apply_battle_action(&plan[0].1).unwrap();
    assert_eq!(actual.turn, ENEMY);
    assert!(actual.absorbed_kinds(100).contains(&pieces::QUEEN));
    actual.apply_battle_action(&plan[1].1).unwrap();
    assert!(matches!(
        actual.result,
        GameResult::Win { winner: ENEMY, .. }
    ));
}

#[test]
fn dictator_search_replays_damage_and_hook_before_the_reply() {
    let mut battle = dictator_scene(
        Position::new(7, 6),
        &[(pieces::ROOK, Position::new(3, 5))],
        vec![],
    );
    battle.end_turn().unwrap();
    let attack = battle
        .battle_actions(Position::new(3, 5))
        .unwrap()
        .into_iter()
        .find(|a| a.target() == Position::new(3, 3))
        .unwrap();
    let mut live = battle.clone();
    live.apply_battle_action(&attack).unwrap();
    let outcomes = dictator_outcomes(&battle, &attack, false).unwrap();
    assert_eq!(outcomes.len(), 1);
    let next = &outcomes[0].0;
    assert_eq!(next.search_hash(), live.search_hash());
    assert_eq!(next.boss().unwrap().hp, 4);
    assert_eq!(next.boss().unwrap().hook, None);
    assert_ne!(next.piece_position(1).unwrap().0, Position::new(3, 5));
    assert_eq!(next.turn, ENEMY);
}

#[test]
fn fairy_move_comes_from_legal_generator() {
    let battle = scene(UNICORN, Position::new(4, 0), Position::new(7, 7));
    let action = StandardTier::Normal
        .choose(&battle, false, false)
        .unwrap()
        .unwrap();
    assert!(battle
        .battle_actions(action.from())
        .unwrap()
        .contains(&action));
    assert_eq!(
        battle.board.piece_at(action.from()).unwrap().unwrap().kind,
        UNICORN
    );
    let mut next = battle.clone();
    next.apply_battle_action(&action).unwrap();
}

#[test]
fn likely_shot_at_king_is_preferred() {
    let battle = scene(RIFLEMAN, Position::new(4, 3), Position::new(4, 5));
    assert_eq!(
        battle
            .board
            .piece_at(Position::new(4, 5))
            .unwrap()
            .unwrap()
            .kind,
        KING
    );
    let action = StandardTier::Elite.choose(&battle, false, false).unwrap().unwrap();
    assert!(uses_ability(&action, ActiveAbilityId::Shoot));
    assert_eq!(action.target(), Position::new(4, 5));
    assert_eq!(battle.hit_chance(action.from(), action.target()), Some(90));
}

#[test]
fn search_playouts_accept_original_elite_and_boss_fights() {
    for index in [4, 13, 19, 27, 35] {
        let mut battle = Battle::new(BattleStart {
            players: Battle::standard_roster(),
            encounter: crate::content::encounters::encounter(index),
        })
        .unwrap();
        let mut actions = 0;
        for _ in 0..24 {
            if battle.phase != Phase::Active {
                break;
            }
            let evaluation = evaluation::Evaluation::new(&battle, false);
            let Some(action) = Search::new(
                Budget {
                    nodes: 50,
                    turns: 2,
                },
                Standard::new(&evaluation),
                false,
            )
            .choose(&battle)
            .unwrap() else {
                battle.end_turn().unwrap();
                continue;
            };
            let action = action.into_action();
            battle.apply_battle_action(&action).unwrap();
            actions += 1;
        }
        assert!(
            actions > 0,
            "{}",
            crate::content::encounters::ENCOUNTERS[index].id
        );
    }
}
