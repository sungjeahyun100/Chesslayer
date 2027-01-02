//! Every registration generates a real, individually runnable mirrored test.
use chesslayer::content::{pieces as p, Rng};
use chesslayer::{ActiveAbilityId::*, *};
use std::collections::{BTreeMap, BTreeSet};

macro_rules! scenarios {
    ($($scenario:ident: [$($key:ident),+]),+ $(,)?) => {
        const KEYS: &[&str] = &[$($(stringify!($key)),+),+];
        $($(
            #[test]
            fn $key() {
                let kind = p::registry().definition_for_key(stringify!($key)).unwrap().kind;
                for side in [PLAYER, ENEMY] {
                    $scenario(side, kind);
                }
            }
        )+)+
    };
}
scenarios! {
    reflection: [bouncing_pawn, elastic_body],
    goal: [racing_king, jockey, hill_king],
    dice: [gambler],
    swap: [tempest_king, typhoon_king, typhoon_pawn, teleporter],
    absorb: [emperor],
    twice: [vanguard_commander, mounted_commander],
    banquet: [smiling_king, toast_lord, ecstatic_lord, eternal_guest],
    sacrifice: [masked_lady, red_lady, banquet_lady, inviting_lady],
    cart: [butcher_cart, funeral_cart, feast_cart],
    throw: [slaughter_cart],
    meal: [intoxicated_priest, feast_priest, locust_high_priest, hunger_priest,
        frenzied_dancer, masked_dancer, ecstatic_dancer, tempting_dancer],
    follower: [procession_follower, hungry_follower, glutton_follower, inviting_follower],
    stationary: [corpse, warehouse, barrier],
    ranged: [pistol_infantry, rifleman, mortar, tank, he_tank, ap_tank, double_barrel,
        fragment_tank, commando, elite_commando, sniper, marksman, special_commander,
        shadow_commander],
    detonate: [drone, c4_drone, machine_gun_drone, tactical_nuke_drone,
        grenade_launcher_drone],
    guard: [scout],
    conceal: [phantom_scout, stealth_bishop],
    magazine: [tribal_dictator],
    explosives: [killer_queen],
    exchange: [pregnant_ghost],
    drain: [vampire],
    expand: [dimensional_guerrilla],
    freeze: [the_world],
    pull: [the_hand],
    build: [guardsman],
    split: [slime],
    shock: [monster],
    hatch: [nova_phoenix],
}

#[test]
fn every_special_piece_has_a_dedicated_scenario_test() {
    let expected: BTreeSet<_> = p::registry()
        .battle_definitions()
        .filter(|d| d.has_special_rules())
        .map(|d| d.key)
        .collect();
    let registered: BTreeSet<_> = KEYS.iter().copied().collect();
    assert_eq!(registered.len(), KEYS.len());
    let missing: Vec<_> = expected.difference(&registered).collect();
    assert!(
        missing.is_empty(),
        "register mirrored scenarios for {missing:?}"
    );
    assert_eq!(
        expected, registered,
        "remove obsolete scenario registrations"
    );
}

const ACTOR: PieceId = 10;
const VICTIM: PieceId = 13;
const OTHER: PieceId = 14;
const EXTRA: PieceId = 15;
// Positions are written from the enemy side. Rotate both axes for PLAYER.
fn pos(side: PlayerId, cell: usize) -> Position {
    battle_position(if side == PLAYER { 63 - cell } else { cell }).unwrap()
}

fn setup(
    side: PlayerId,
    kind: PieceType,
    from: usize,
    extra: &[(PieceId, PieceType, bool, usize)],
) -> Battle {
    let mut players = vec![];
    let mut enemies = vec![];
    for (id, kind, ally, cell) in [
        (11, KING, true, 7),
        (12, KING, false, 56),
        (ACTOR, kind, true, from),
    ]
    .into_iter()
    .chain(extra.iter().copied())
    {
        let position = pos(side, cell);
        if ally == (side == PLAYER) {
            players.push(PlayerPiece {
                id,
                kind,
                origin: position,
                position: Some(position),
                moved: false,
                upgrades: vec![],
                persistent: BTreeMap::from([("royal".into(), i32::from(id == 11 || id == 12))]),
                random_abilities: vec![],
            });
        } else {
            enemies.push(EnemyPiece {
                id,
                kind,
                position,
                stats_override: None,
            });
        }
    }
    let mut battle = Battle::with_options(
        BattleStart {
            players,
            encounter: Encounter {
                enemies,
                royal_id: if side == ENEMY { 11 } else { 12 },
                additional_royal_ids: vec![],
            },
        },
        BattleOptions {
            actions_per_turn: if matches!(
                kind,
                p::VANGUARD_COMMANDER | p::MOUNTED_COMMANDER | p::DIMENSIONAL_GUERRILLA
            ) {
                1
            } else {
                4
            },
            ..Default::default()
        },
        &mut Rng::new(1),
    )
    .unwrap();
    if matches!(
        kind,
        p::BOUNCING_PAWN
            | p::ELASTIC_BODY
            | p::GLUTTON_FOLLOWER
            | p::FEAST_PRIEST
            | p::HUNGER_PRIEST
            | p::LOCUST_HIGH_PRIEST
            | p::INTOXICATED_PRIEST
            | p::MASKED_DANCER
            | p::ECSTATIC_DANCER
    ) {
        // Free moves are awarded under the registered expedition profile.
        let mut save = battle.export_state();
        save.state.rules = save::BattleRulesSave {
            profile: save::RulesProfile::Expedition,
            mana: save::ManaProfile::Expedition,
        };
        save.state.turn.mana = 4;
        battle = Battle::restore_state(save).unwrap();
    }
    battle.configure_relics(&[]);
    if side == ENEMY {
        battle.end_turn().unwrap();
    }
    battle
}

#[track_caller]
fn replay(battle: &mut Battle, cmd: impl Fn(&mut Battle)) {
    let saved = battle.export_state();
    let mut loaded = Battle::restore_state(saved.clone()).unwrap();
    assert_eq!(loaded.export_state(), saved);
    cmd(battle);
    cmd(&mut loaded);
    assert_eq!(battle.export_state(), loaded.export_state());
}

fn end(battle: &mut Battle) {
    replay(battle, |battle| battle.end_turn().unwrap());
}

fn next(battle: &mut Battle, side: PlayerId) {
    if battle.turn == side {
        end(battle);
    }
    end(battle);
    assert_eq!(battle.turn, side);
}

fn at(battle: &Battle, id: PieceId) -> Position {
    battle.piece_position(id).unwrap().0
}

fn occupant(battle: &Battle, side: PlayerId, cell: usize) -> Piece {
    battle.board.piece_at(pos(side, cell)).unwrap().unwrap()
}

#[track_caller]
fn play(battle: &mut Battle, id: PieceId, to: Position) {
    let action = battle
        .battle_actions(at(battle, id))
        .unwrap()
        .into_iter()
        .find(|a| matches!(a, BattleAction::Move(_)) && a.destination() == to)
        .expect("missing move");
    replay(battle, |battle| {
        battle.apply_battle_action(&action).unwrap()
    });
}

fn skill(battle: &Battle, side: PlayerId, id: ActiveAbilityId, cells: &[usize]) -> BattleAction {
    BattleAction::Ability(AbilityAction {
        from: at(battle, ACTOR),
        id,
        targets: cells.iter().map(|&c| pos(side, c)).collect(),
        copied_kind: None,
    })
}

#[track_caller]
fn cast(battle: &mut Battle, side: PlayerId, id: ActiveAbilityId, cells: &[usize]) {
    let a = skill(battle, side, id, cells);
    replay(battle, |battle| {
        battle
            .apply_battle_action(&a)
            .unwrap_or_else(|e| panic!("{a:?} {e:?}"))
    });
}

fn reject(battle: &mut Battle, side: PlayerId, id: ActiveAbilityId, cells: &[usize]) {
    let a = skill(battle, side, id, cells);
    let before = battle.export_state();
    assert!(battle.apply_battle_action(&a).is_err(), "{a:?}");
    assert_eq!(battle.export_state(), before);
}

fn choose(battle: &mut Battle, id: PieceId) {
    if let Some(c) = battle.pending_choice() {
        assert!(c.targets.contains(&id), "{:?}", c.targets);
        replay(battle, |battle| battle.resolve_choice(id).unwrap());
    }
}

fn throw(side: PlayerId, kind: PieceType) {
    let mut battle = setup(
        side,
        kind,
        19,
        &[
            (EXTRA, p::CORPSE, false, 27),
            (VICTIM, ROOK, false, 51),
            (OTHER, PAWN, true, 50),
            (16, p::CORPSE, false, 29),
            (17, PAWN, true, 25),
        ],
    );
    reject(&mut battle, side, CorpseThrow, &[51]);
    play(&mut battle, ACTOR, pos(side, 27));
    assert!(battle.piece_position(EXTRA).is_none());
    assert_eq!(battle.status(ACTOR).corpse_bags, 1);
    assert_eq!(battle.take_resource_effects(), i32::from(side == PLAYER));
    next(&mut battle, side);
    let mut ward = battle.clone();
    ward.grant_ward(VICTIM).unwrap();
    cast(&mut ward, side, CorpseThrow, &[51]);
    assert!(!ward.has_ward(VICTIM));
    assert_eq!(ward.status(ACTOR).corpse_bags, 1);
    assert!(ward.plague_cells().is_empty());
    assert_eq!(ward.status(VICTIM).pest, 0);
    assert!(!ward.status(VICTIM).ingredient);
    cast(&mut ward, side, CorpseThrow, &[51]);
    assert_eq!(ward.status(VICTIM).pest, 3);
    let mut corpse = battle.clone();
    cast(&mut corpse, side, CorpseThrow, &[29]);
    assert_eq!(corpse.status(16).pest, 0);
    assert!(!corpse.status(16).ingredient);
    let mut ally = battle.clone();
    cast(&mut ally, side, CorpseThrow, &[25]);
    assert!(ally.status(17).ingredient);
    assert_eq!(ally.status(17).pest, 3);
    let mut empty = battle.clone();
    cast(&mut empty, side, CorpseThrow, &[43]);
    assert_eq!(empty.status(VICTIM).pest, 0);
    end(&mut empty);
    play(&mut empty, VICTIM, pos(side, 43));
    assert!(empty.status(VICTIM).ingredient);
    assert_eq!(empty.status(VICTIM).pest, 3);
    cast(&mut battle, side, CorpseThrow, &[51]);
    assert_eq!(at(&battle, ACTOR), pos(side, 27));
    assert_eq!(battle.status(ACTOR).corpse_bags, 0);
    reject(&mut battle, side, CorpseThrow, &[51]);
    assert_eq!(
        battle.plague_cells(),
        [(pos(side, 51), 2 + u32::from(side == ENEMY))]
    );
    assert!(battle.status(VICTIM).ingredient);
    assert_eq!(battle.status(VICTIM).pest, 3);
    assert!(
        matches!(battle.combat_events().last(),Some(CombatEvent::ActionResolved{
        effect_id:"plague",from,destination:Some(dest),path,area,..
    }) if from==dest && path==&[*from,pos(side,51)] && area==&[pos(side,51)])
    );
    let mut isolated = battle.clone();
    isolated.force_remove(&[OTHER]).unwrap();
    end(&mut battle);
    assert_eq!(battle.status(VICTIM).pest, 2);
    assert_eq!(battle.status(OTHER).pest, 3);
    for expected in [2, 1, 0] {
        end(&mut isolated);
        assert_eq!(isolated.status(VICTIM).pest, expected);
    }
    assert!(isolated.piece_position(VICTIM).is_none());
    assert_eq!(isolated.plague_cells(), [(pos(side, 51), 1)]);
    if side == ENEMY {
        end(&mut isolated);
    }
    end(&mut isolated);
    assert!(isolated.plague_cells().is_empty());
}

fn cart(side: PlayerId, kind: PieceType) {
    let mut battle = setup(
        side,
        kind,
        19,
        &[
            (EXTRA, p::CORPSE, false, 27),
            (OTHER, p::ETERNAL_GUEST, true, 28),
        ],
    );
    if kind == p::FEAST_CART {
        reject(&mut battle, side, Feast, &[19]);
    }
    play(&mut battle, ACTOR, pos(side, 27));
    assert!(battle.piece_position(EXTRA).is_none());
    assert_eq!(
        battle.take_resource_effects(),
        if side == PLAYER { 3 } else { 0 }
    );
    if kind == p::FEAST_CART {
        assert_eq!(battle.status(ACTOR).corpse_bags, 1);
        next(&mut battle, side);
        cast(&mut battle, side, Feast, &[27]);
        assert_eq!(battle.status(ACTOR).corpse_bags, 0);
        assert_eq!(battle.stats(OTHER).move_rights, 1);
    }
    end(&mut battle);
}

fn banquet(side: PlayerId, kind: PieceType) {
    let mut battle = setup(
        side,
        kind,
        18,
        &[
            (OTHER, ROOK, true, 19),
            (EXTRA, p::CORPSE, false, 27),
            (16, p::CORPSE, false, 35),
            (VICTIM, PAWN, false, 45),
        ],
    );
    for id in [ACTOR, OTHER, VICTIM] {
        assert!(battle.status(id).ingredient);
    }
    assert_eq!(battle.status(OTHER).blessing, kind == p::ETERNAL_GUEST);
    assert!(!battle.status(VICTIM).blessing);
    for (i, to) in [27, 35].into_iter().enumerate() {
        if battle.turn != side {
            end(&mut battle);
        }
        play(&mut battle, OTHER, pos(side, to));
        let reward = match kind {
            p::ECSTATIC_LORD if i == 0 => 1,
            p::ETERNAL_GUEST => 2,
            _ => 0,
        };
        assert_eq!(
            battle.take_resource_effects(),
            if side == PLAYER { reward } else { 0 }
        );
        if side == ENEMY && kind == p::ETERNAL_GUEST {
            assert_eq!(
                battle
                    .export_state()
                    .state
                    .mechanics
                    .pending_enemy_guest_moves,
                1
            );
        }
    }
    end(&mut battle);
}

fn sacrifice(side: PlayerId, kind: PieceType) {
    let mut battle = setup(
        side,
        kind,
        27,
        &[
            (VICTIM, PAWN, false, 35),
            (OTHER, PAWN, true, 28),
            (EXTRA, ROOK, true, 26),
        ],
    );
    reject(&mut battle, side, Sacrifice, &[19]);
    if kind == p::MASKED_LADY {
        reject(&mut battle, side, Sacrifice, &[26]);
    }
    cast(&mut battle, side, Sacrifice, &[28]);
    assert_eq!(occupant(&battle, side, 28).kind, p::CORPSE);
    if kind == p::INVITING_LADY {
        choose(&mut battle, VICTIM);
        assert_eq!(battle.status(VICTIM).hunger, 1);
    }
    reject(&mut battle, side, Sacrifice, &[35]);
    next(&mut battle, side);
    cast(&mut battle, side, Sacrifice, &[35]);
    assert_eq!(occupant(&battle, side, 35).kind, p::CORPSE);
}

fn meal(side: PlayerId, kind: PieceType) {
    let priest = matches!(
        kind,
        p::INTOXICATED_PRIEST | p::FEAST_PRIEST | p::LOCUST_HIGH_PRIEST | p::HUNGER_PRIEST
    );
    let to = if priest { 36 } else { 35 };
    let mut battle = setup(
        side,
        kind,
        27,
        &[
            (EXTRA, p::CORPSE, false, to),
            (OTHER, ROOK, true, 26),
            (VICTIM, PAWN, false, 37),
        ],
    );
    if kind == p::HUNGER_PRIEST {
        let mut save = battle.export_state();
        let mut status = save.state.mechanics.statuses[&battle.player_pieces()[0].id].clone();
        status.hunger = 1;
        save.state.mechanics.statuses.insert(VICTIM, status);
        battle = Battle::restore_state(save).unwrap();
        assert_eq!(battle.status(VICTIM).hunger, 1);
    }
    if side == PLAYER && battle.uses_mana_movement() {
        let mut poor = battle.clone();
        poor.set_mana(0).unwrap();
        let capture = battle
            .battle_actions(at(&battle, ACTOR))
            .unwrap()
            .into_iter()
            .find(|a| a.destination() == pos(side, to))
            .unwrap();
        assert!(poor.apply_battle_action(&capture).is_err());
        assert_eq!(poor.mana(), Some(0));
        assert!(poor.piece_position(EXTRA).is_some());
    }
    play(&mut battle, ACTOR, pos(side, to));
    if side == PLAYER && battle.uses_mana_movement() {
        assert_eq!(
            battle.mana(),
            Some(if kind == p::INTOXICATED_PRIEST { 2 } else { 1 })
        );
    }
    assert!(battle.piece_position(EXTRA).is_none());
    assert_eq!(
        (battle.status(ACTOR).madness, battle.status(ACTOR).guilt),
        (0, 0)
    );
    match kind {
        p::TEMPTING_DANCER => {
            choose(&mut battle, VICTIM);
            assert_eq!(battle.status(VICTIM).madness, 2);
        }
        p::INTOXICATED_PRIEST => assert_eq!(
            [ACTOR, OTHER, 11]
                .map(|id| battle.stats(id).free_moves)
                .iter()
                .sum::<u8>(),
            1
        ),
        p::FRENZIED_DANCER => assert_eq!(battle.stats(ACTOR).free_moves, 0),
        _ => {
            let id = if priest { OTHER } else { ACTOR };
            choose(&mut battle, id);
            if side == PLAYER || !priest {
                assert!(battle.stats(id).free_moves > 0);
            }
            if kind == p::HUNGER_PRIEST {
                choose(&mut battle, VICTIM);
                assert_eq!(battle.status(VICTIM).hunger, 0);
            }
            assert_eq!(
                [ACTOR, OTHER, 11]
                    .map(|i| battle.stats(i).free_moves)
                    .iter()
                    .sum::<u8>(),
                if matches!(kind, p::LOCUST_HIGH_PRIEST | p::ECSTATIC_DANCER) {
                    2
                } else {
                    1
                }
            );
        }
    }
    end(&mut battle);
    for id in [ACTOR, OTHER, 11] {
        assert_eq!(battle.stats(id).free_moves, 0);
    }
}

fn follower(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 51, &[(VICTIM, ROOK, false, 36)]);
    play(&mut battle, ACTOR, pos(side, 59));
    choose(&mut battle, VICTIM);
    assert!(battle.piece_position(VICTIM).is_none());
    assert_eq!(occupant(&battle, side, 59).kind, kind);
    if kind != p::PROCESSION_FOLLOWER {
        let mut battle = setup(
            side,
            kind,
            27,
            &[
                (EXTRA, p::CORPSE, false, 35),
                (16, p::CORPSE, false, 43),
                (VICTIM, PAWN, false, 44),
            ],
        );
        for to in [35, 43] {
            if battle.turn != side {
                end(&mut battle);
            }
            play(&mut battle, ACTOR, pos(side, to));
            choose(&mut battle, VICTIM);
            assert_eq!(
                battle.status(VICTIM).hunger,
                u8::from(kind == p::INVITING_FOLLOWER)
            );
            if kind == p::GLUTTON_FOLLOWER {
                assert!(battle.stats(ACTOR).free_moves > 0);
            }
        }
    }
}

fn ranged(side: PlayerId, kind: PieceType) {
    let target = match kind {
        p::MORTAR => 51,
        p::DOUBLE_BARREL => 44,
        p::HE_TANK | p::GRENADE_LAUNCHER_DRONE | p::FRAGMENT_TANK => 43,
        _ => 35,
    };
    let mut battle = setup(
        side,
        kind,
        27,
        &[
            (VICTIM, PAWN, false, target),
            (
                OTHER,
                ROOK,
                false,
                if kind == p::DOUBLE_BARREL {
                    52
                } else if target == 43 {
                    51
                } else {
                    43
                },
            ),
        ],
    );

    assert_eq!(
        battle.has_ward(ACTOR),
        matches!(kind, p::SPECIAL_COMMANDER | p::SHADOW_COMMANDER)
    );
    reject(&mut battle, side, Shoot, &[28]);
    cast(&mut battle, side, Shoot, &[target]);
    assert!(battle.piece_position(VICTIM).is_none());
    if matches!(
        kind,
        p::AP_TANK | p::FRAGMENT_TANK | p::HE_TANK | p::GRENADE_LAUNCHER_DRONE | p::DOUBLE_BARREL
    ) {
        assert!(battle.piece_position(OTHER).is_none());
    }
    let cooldown = match kind {
        p::MORTAR => 3,
        p::TANK | p::HE_TANK | p::AP_TANK | p::DOUBLE_BARREL | p::FRAGMENT_TANK => 2,
        _ => 1,
    };
    assert_eq!(battle.ability_cooldown(ACTOR, Shoot), cooldown);
    // Re-use the cooled weapon on a second target.
    if kind == p::MARKSMAN {
        next(&mut battle, side);
        assert_eq!(battle.ability_cooldown(ACTOR, Shoot), 0);
        cast(&mut battle, side, Shoot, &[43]);
        assert!(battle.piece_position(OTHER).is_none());
    }
    for left in (0..cooldown).rev() {
        next(&mut battle, side);
        assert_eq!(battle.ability_cooldown(ACTOR, Shoot), left);
        if left > 0 && battle.piece_position(OTHER).is_some() {
            reject(&mut battle, side, Shoot, &[43]);
        }
    }
}

fn detonate(side: PlayerId, kind: PieceType) {
    if matches!(kind, p::MACHINE_GUN_DRONE | p::GRENADE_LAUNCHER_DRONE) {
        ranged(side, kind);
    }
    let mut battle = setup(
        side,
        kind,
        27,
        &[
            (VICTIM, PAWN, false, 35),
            (OTHER, PAWN, true, 36),
            (EXTRA, PAWN, false, 44),
        ],
    );
    cast(&mut battle, side, SelfDestruct, &[27]);
    assert!(battle.piece_position(ACTOR).is_none() && battle.piece_position(VICTIM).is_none());
    assert_eq!(
        battle.piece_position(OTHER).is_none(),
        matches!(kind, p::C4_DRONE | p::TACTICAL_NUKE_DRONE)
    );
    assert_eq!(
        battle.piece_position(EXTRA).is_none(),
        kind == p::TACTICAL_NUKE_DRONE
    );
    if kind == p::TACTICAL_NUKE_DRONE {
        if battle.turn == ENEMY && side == ENEMY {
            end(&mut battle);
        }
        assert_eq!(battle.fallout_remaining(pos(side, 27)), 2);
        for expected in [1, 0] {
            if battle.turn == PLAYER {
                end(&mut battle);
            }
            end(&mut battle);
            assert_eq!(battle.fallout_remaining(pos(side, 27)), expected);
        }
    }
    assert!(battle.fallout_cells().is_empty());
}

fn goal(side: PlayerId, kind: PieceType) {
    let (from, to, reason) = if kind == p::HILL_KING {
        (19, 27, ResultReason::HillGoal)
    } else {
        (51, 59, ResultReason::RacingGoal)
    };
    let mut battle = setup(side, kind, from, &[]);
    if kind == p::JOCKEY {
        assert!(battle.gambler_die(ACTOR).is_some());
    }
    play(&mut battle, ACTOR, pos(side, to));
    assert_eq!(
        battle.result(),
        GameResult::Win {
            winner: side,
            reason
        }
    );
}

fn dice(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 27, &[]);
    for _ in 0..2 {
        let die = battle.gambler_die(ACTOR).unwrap();
        let to = match die {
            1 | 4 | 5 | 6 => 35,
            2 => 44,
            3 => 36,
            _ => panic!(),
        };
        let here = at(&battle, ACTOR);
        let dest = Position::new(
            here.file + pos(side, to).file - pos(side, 27).file,
            here.rank + pos(side, to).rank - pos(side, 27).rank,
        );
        play(&mut battle, ACTOR, dest);
        assert_eq!(at(&battle, ACTOR), dest);
        next(&mut battle, side);
    }
}

fn swap(side: PlayerId, kind: PieceType) {
    let mut battle = setup(
        side,
        kind,
        27,
        &[
            (VICTIM, p::TEMPEST_PAWN, false, 35),
            (OTHER, ROOK, false, 45),
        ],
    );
    match kind {
        p::TYPHOON_PAWN | p::TELEPORTER => {
            let id = if kind == p::TELEPORTER {
                PositionShift
            } else {
                TyphoonShift
            };
            reject(&mut battle, side, id, &[28]);
            cast(&mut battle, side, id, &[35]);
            assert_eq!(at(&battle, ACTOR), pos(side, 35));
            assert_eq!(at(&battle, VICTIM), pos(side, 27));
        }
        _ => {
            reject(&mut battle, side, KingReposition, &[35]);
            cast(&mut battle, side, KingReposition, &[35, 45]);
            let cells = [at(&battle, VICTIM), at(&battle, OTHER)];
            assert!(cells.contains(&pos(side, 35)) && cells.contains(&pos(side, 45)));
            assert_eq!(cells[0], pos(side, 45));
        }
    }
    end(&mut battle);
}

fn absorb(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 27, &[(VICTIM, ROOK, false, 35)]);
    assert_eq!(battle.initiative_turns_left() > 0, side == PLAYER);
    assert_eq!(battle.enemy_initiative_turns_left() > 0, side == ENEMY);
    play(&mut battle, ACTOR, pos(side, 35));
    assert_eq!(battle.absorbed_kinds(ACTOR), [ROOK]);
    play(&mut battle, ACTOR, pos(side, 51));
}

fn twice(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 27, &[]);
    assert_eq!(battle.actions_left(), 2);
    play(&mut battle, ACTOR, pos(side, 35));
    assert_eq!(battle.actions_left(), 1);
    play(&mut battle, ACTOR, pos(side, 27));
    assert_ne!(battle.turn, side);
}

fn stationary(side: PlayerId, kind: PieceType) {
    let mut battle = setup(
        side,
        kind,
        27,
        &[(VICTIM, ROOK, false, 43), (OTHER, PAWN, true, 28)],
    );
    assert!(!battle.can_act(occupant(&battle, side, 27)));
    end(&mut battle);
    if kind == p::BARRIER {
        assert!(!battle
            .battle_actions(pos(side, 43))
            .unwrap()
            .iter()
            .any(|a| a.destination() == pos(side, 27)));
        replay(&mut battle, |battle| {
            assert_eq!(battle.force_remove(&[ACTOR]).unwrap(), 0)
        });
        assert_eq!(at(&battle, ACTOR), pos(side, 27));
        return;
    }
    play(&mut battle, VICTIM, pos(side, 27));
    assert!(battle.piece_position(ACTOR).is_none());
    assert_eq!(battle.piece_position(OTHER).is_none(), kind == p::WAREHOUSE);
    if kind == p::CORPSE {
        assert_eq!(
            battle.status(VICTIM).madness + battle.status(VICTIM).guilt,
            1
        );
    }
}

fn guard(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 27, &[(VICTIM, ROOK, false, 43)]);
    assert!(battle.has_ward(ACTOR));
    end(&mut battle);
    let attack = battle
        .battle_actions(pos(side, 43))
        .unwrap()
        .into_iter()
        .find(|a| a.target() == pos(side, 27))
        .unwrap();
    replay(&mut battle, |battle| {
        battle.apply_battle_action(&attack).unwrap()
    });
    assert!(!battle.has_ward(ACTOR));
    assert_eq!(at(&battle, ACTOR), pos(side, 27));
}

fn conceal(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 27, &[(VICTIM, ROOK, false, 51)]);
    let to = if kind == p::PHANTOM_SCOUT { 37 } else { 36 };
    play(&mut battle, ACTOR, pos(side, to));
    assert_eq!(at(&battle, ACTOR), pos(side, to));
    if side == ENEMY {
        let mut game = game::Game::new(1).unwrap();
        game.phase = game::RunPhase::Combat;
        game.battle = battle;
        assert!(game
            .snapshot()
            .concealed_enemies
            .iter()
            .any(|e| e.id == ACTOR));
        end(&mut game.battle);
        play(&mut game.battle, VICTIM, pos(side, 48 + to % 8));
        assert!(game.snapshot().pieces.iter().any(|e| e.id == ACTOR));
    }
}

fn magazine(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 27, &[(VICTIM, ROOK, false, 35)]);
    reject(&mut battle, side, BossReload, &[27]);
    for ammo in [1, 0] {
        cast(&mut battle, side, BossShot, &[35]);
        assert_eq!(battle.export_state().state.bosses[&ACTOR].ammo, ammo);
        assert_eq!(battle.stats(ACTOR).health, 6);
        assert_eq!(battle.absorbed_kinds(ACTOR), [ROOK]);
        reject(&mut battle, side, BossShot, &[35]);
        next(&mut battle, side);
    }
    reject(&mut battle, side, BossShot, &[35]);
    cast(&mut battle, side, BossReload, &[27]);
    assert_eq!(battle.export_state().state.bosses[&ACTOR].ammo, 2);
}

fn explosives(side: PlayerId, kind: PieceType) {
    let mut battle = setup(
        side,
        kind,
        27,
        &[(VICTIM, PAWN, false, 35), (OTHER, ROOK, false, 43)],
    );
    battle.set_health(ACTOR, 6, 6);
    reject(&mut battle, side, IgniteExplosives, &[27]);
    reject(&mut battle, side, PlantExplosive, &[28]);
    cast(&mut battle, side, PlantExplosive, &[35]);
    assert!(battle.status(VICTIM).explosive);
    next(&mut battle, side);
    cast(&mut battle, side, IgniteExplosives, &[27]);
    assert!(battle.piece_position(VICTIM).is_none() && battle.piece_position(OTHER).is_none());
    assert_eq!(battle.stats(ACTOR).health, 2);
}

fn exchange(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 27, &[(VICTIM, PAWN, false, 43)]);
    reject(&mut battle, side, UnequalExchange, &[]);
    play(&mut battle, ACTOR, pos(side, 35));
    let corpse = occupant(&battle, side, 27);
    assert_eq!(corpse.kind, p::CORPSE);
    next(&mut battle, side);
    cast(&mut battle, side, UnequalExchange, &[]);
    assert!(battle.piece_position(corpse.id).is_none() && battle.piece_position(VICTIM).is_none());
}

fn drain(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 27, &[(VICTIM, p::SLIME, false, 44)]);
    reject(&mut battle, side, Vampirism, &[35]);
    cast(&mut battle, side, Vampirism, &[44]);
    assert_eq!(
        (battle.stats(ACTOR).health, battle.stats(VICTIM).health),
        (5, 6)
    );
    end(&mut battle);
}

fn pull(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 27, &[(VICTIM, p::SLIME, false, 51)]);
    reject(&mut battle, side, Annihilation, &[]);
    cast(&mut battle, side, SpaceErasure, &[51, 35]);
    assert_eq!(at(&battle, VICTIM), pos(side, 35));
    next(&mut battle, side);
    cast(&mut battle, side, Annihilation, &[]);
    assert!(battle.piece_position(VICTIM).is_none());
}

fn freeze(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 27, &[]);
    cast(&mut battle, side, TimeStop, &[]);
    for n in (1..=3).rev() {
        assert_eq!(battle.time_stop().unwrap().remaining, n);
        assert!(battle.is_time_stopped(1 - side));
        end(&mut battle);
        reject(&mut battle, side, TimeStop, &[]);
        end(&mut battle);
    }
    assert!(battle.time_stop().is_none());
    end(&mut battle);
    cast(&mut battle, side, TimeStop, &[]);
}

fn expand(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 4, &[]);
    cast(&mut battle, side, SpaceExpansion, &[]);
    for (n, x) in [(2, 3), (1, 4)] {
        assert_eq!(battle.subspace().unwrap().remaining, n);
        next(&mut battle, side);
        play(
            &mut battle,
            ACTOR,
            if side == ENEMY {
                Position::new(x, -1)
            } else {
                Position::new(7 - x, 8)
            },
        );
    }
    assert!(battle.subspace().is_none());
    assert_eq!(at(&battle, ACTOR), pos(side, 3));
}

fn build(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 27, &[(VICTIM, ROOK, false, 35)]);
    reject(&mut battle, side, BuildBarrier, &[35]);
    cast(&mut battle, side, BuildBarrier, &[28]);
    assert_ne!(battle.turn, side);
    assert_eq!(occupant(&battle, side, 28).kind, p::BARRIER);
    end(&mut battle);
}

fn split(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 27, &[(VICTIM, ROOK, false, 43)]);
    end(&mut battle);
    let attack = battle
        .battle_actions(pos(side, 43))
        .unwrap()
        .into_iter()
        .find(|a| a.target() == pos(side, 27))
        .unwrap();
    replay(&mut battle, |battle| {
        battle.apply_battle_action(&attack).unwrap()
    });
    assert_eq!(battle.stats(ACTOR).health, 7);
    end(&mut battle);
    let slimes: Vec<_> = battle
        .board
        .cells()
        .iter()
        .flatten()
        .filter(|p| p.kind == kind)
        .collect();
    assert_eq!(slimes.len(), 2);
    for p in slimes {
        assert_eq!((p.owner, battle.stats(p.id).health), (side, 7));
    }
}

fn shock(side: PlayerId, kind: PieceType) {
    let mut battle = setup(
        side,
        kind,
        17,
        &[
            (VICTIM, PAWN, false, 27),
            (OTHER, PAWN, true, 18),
            (EXTRA, PAWN, false, 19),
        ],
    );
    for id in [OTHER, EXTRA] {
        battle.set_health(id, 2, 2);
    }
    play(&mut battle, ACTOR, pos(side, 27));
    assert!(battle.piece_position(VICTIM).is_none());
    assert_eq!(
        (battle.stats(OTHER).health, battle.stats(EXTRA).health),
        (1, 1)
    );
}

fn hatch(side: PlayerId, kind: PieceType) {
    let mut battle = setup(
        side,
        kind,
        27,
        &[(VICTIM, ROOK, false, 43), (OTHER, PAWN, false, 28)],
    );
    battle.set_health(ACTOR, 1, 4);
    end(&mut battle);
    let attack = battle
        .battle_actions(pos(side, 43))
        .unwrap()
        .into_iter()
        .find(|a| a.target() == pos(side, 27))
        .unwrap();
    replay(&mut battle, |battle| {
        battle.apply_battle_action(&attack).unwrap()
    });
    let actor = occupant(&battle, side, 27);
    for n in [2, 1] {
        assert_eq!(battle.hatch_turns_remaining(actor), Some(n));
        next(&mut battle, side);
        end(&mut battle);
    }
    assert_eq!(battle.active_layer(actor), p::NOVA_PHOENIX_BODY_LAYER);
    assert_eq!(battle.stats(ACTOR).health, 2);
    assert!(battle.piece_position(OTHER).is_none());
}

fn reflection(side: PlayerId, kind: PieceType) {
    let mut battle = setup(side, kind, 36, &[(OTHER, p::BOUNCING_ROOK, true, 28)]);
    let free = kind == p::ELASTIC_BODY;
    if side == PLAYER && free {
        battle.set_mana(0).unwrap();
    }
    let action = battle
        .battle_actions(pos(side, 28))
        .unwrap()
        .into_iter()
        .find(|a| a.destination() == pos(side, 27))
        .unwrap();
    assert!(matches!(&action,BattleAction::Move(m) if m.free_move==free));
    replay(&mut battle, |battle| {
        battle.apply_battle_action(&action).unwrap()
    });
    assert_eq!(at(&battle, OTHER), pos(side, 27));
    assert_eq!(at(&battle, ACTOR), pos(side, 36));
    if side == PLAYER {
        assert_eq!(battle.mana(), Some(if free { 0 } else { 1 }));
    }
}

#[test]
fn hidden_plague_occupant_stays_out_of_the_log() {
    let mut battle = setup(
        ENEMY,
        p::SLAUGHTER_CART,
        19,
        &[
            (EXTRA, p::CORPSE, false, 27),
            (OTHER, p::STEALTH_BISHOP, true, 43),
        ],
    );
    play(&mut battle, ACTOR, pos(ENEMY, 27));
    next(&mut battle, ENEMY);
    let start = battle.events().len();
    cast(&mut battle, ENEMY, CorpseThrow, &[43]);
    assert!(battle.status(OTHER).ingredient);
    assert_eq!(battle.status(OTHER).pest, 3);
    assert_eq!(
        &battle.events()[start..],
        ["시체 투척: 시야 밖에 역병 생성."]
    );
}
