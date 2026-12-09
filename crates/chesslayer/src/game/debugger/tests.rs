use super::*;
use serde_json::{json, Value};

fn debug_game(config: Value) -> Result<Game, String> {
    Game::new_expedition_debugger(&serde_json::from_value(config).unwrap())
}

fn apply(game: &mut Game, op: Value) -> Result<(), String> {
    game.debug_apply(serde_json::from_value(op).unwrap())
}

#[test]
fn monster_only_allies_survive_deployment_and_project_a_single_royal() {
    let encounter = modes::definition("hero")
        .unwrap()
        .campaign_encounters()
        .find(|encounter| {
            encounter.floor == 3 && NodeKind::from(encounter.tier) == NodeKind::Combat
        })
        .unwrap();
    let enemy_home = encounter.placements[0];
    let mut game = debug_game(json!({
        "squad": "hero", "seed": 27, "floor": 1,
        "map": {"nodes": [
            {"id": 0, "row": 0, "lane": 2, "kind": "combat", "next": [],
             "spec": {"type": "battle", "encounter": encounter.index}}
        ]}
    }))
    .unwrap();
    let catalog = pieces::registry();
    assert!(catalog.is_monster_only(pieces::KILLER_QUEEN));
    assert!(catalog.is_monopiece(pieces::NOVA_PHOENIX));
    apply(&mut game, json!({
        "type": "edit_roster", "king_id": 50,
        "upsert": [
            {"id": 50, "kind": pieces::NOVA_PHOENIX,
             "position": {"file": enemy_home.file, "rank": enemy_home.rank}},
            {"id": 51, "kind": pieces::KILLER_QUEEN, "position": {"file": 0, "rank": 7}},
            {"id": roster::FIRST_RECRUIT_ID, "kind": PAWN, "position": null, "origin": {"file": 1, "rank": 7}}
        ]
    })).unwrap();

    let before = serde_json::to_value(game.snapshot()).unwrap();
    assert!(apply(
        &mut game,
        json!({"type": "edit_roster", "remove": [50, 5, 51]})
    )
    .is_err());
    assert_eq!(serde_json::to_value(game.snapshot()).unwrap(), before);
    assert!(apply(&mut game, json!({
        "type": "edit_roster", "upsert": [{"id": 100, "kind": PAWN, "position": {"file": 2, "rank": 7}}]
    })).is_err());
    game.dispatch(Command::SelectNode { id: 0 }).unwrap();
    assert_eq!(game.phase, RunPhase::Combat);
    let snapshot = game.snapshot();
    let allies: Vec<_> = snapshot
        .pieces
        .iter()
        .filter(|piece| piece.owner == PLAYER)
        .collect();
    assert!(allies
        .iter()
        .any(|piece| piece.id == 51 && piece.kind == pieces::KILLER_QUEEN));
    assert_eq!(
        allies
            .iter()
            .filter(|piece| piece.royal)
            .map(|piece| piece.id)
            .collect::<Vec<_>>(),
        [50]
    );
    assert!(allies.iter().any(|piece| piece.id == 50
        && piece.kind == pieces::NOVA_PHOENIX
        && piece.cell == cell(Position::new(enemy_home.file, enemy_home.rank))));
    assert!(game
        .battle
        .piece_position(roster::FIRST_RECRUIT_ID)
        .is_none());
    serde_json::to_value(snapshot).unwrap();

    game.debug_finish_battle(PLAYER).unwrap();
    let hired = game.recruit_piece(PAWN, Position::new(2, 7), None).unwrap();
    assert_eq!(hired, roster::FIRST_RECRUIT_ID + 1);
}

#[test]
fn custom_node_specs_use_registered_nodes_and_keep_the_map_after_boss() {
    use content::encounters::{StartRule, VANGUARD_BOSS};
    let floor_two_boss = modes::definition("avenger")
        .unwrap()
        .encounters()
        .iter()
        .find(|encounter| {
            encounter.floor == 2
                && NodeKind::from(encounter.tier) == NodeKind::Boss
                && encounter.has_start_rule(StartRule::Arbiter)
        })
        .unwrap()
        .index;
    for (policy, encounter, rules) in [
        ("victory", VANGUARD_BOSS, json!({"arbiter": true})),
        ("follow_edges", floor_two_boss, json!({"rules_floor": 2})),
    ] {
        let mut spec = rules;
        spec["type"] = json!("battle");
        spec["encounter"] = json!(encounter);
        spec["rewards"] = json!([{"type": "card", "kind": "minor_order"}]);
        let mut game = debug_game(json!({
            "squad": "avenger", "seed": 71, "floor": 1, "gold": 120,
            "map": { "boss_policy": policy, "nodes": [
                {"id": 0, "row": 0, "lane": 1, "kind": "event", "next": [1],
                 "spec": {"type": "event", "kind": "restaurant"}},
                {"id": 1, "row": 1, "lane": 1, "kind": "shop", "next": [2],
                 "spec": {"type": "shop", "offers": [{"product": {"type": "card", "kind": "pawn_order"}, "price": 12}]}},
                {"id": 2, "row": 2, "lane": 1, "kind": "boss", "next": [3],
                 "spec": spec},
                {"id": 3, "row": 3, "lane": 1, "kind": "rest", "next": []}
            ]}
        })).unwrap();
        let map = game.map.clone();
        game.dispatch(Command::SelectNode { id: 0 }).unwrap();
        let event = game.snapshot().event.unwrap();
        assert_eq!(event.kind, EventKind::Restaurant);
        for choice in ["eat", "continue"] {
            game.dispatch(Command::EventChoice {
                choice: choice.into(),
                instance_id: Some(event.instance_id),
            })
            .unwrap();
        }
        assert_eq!(game.snapshot().event.unwrap().stage, EventStage::Completed);

        game.dispatch(Command::SelectNode { id: 1 }).unwrap();
        assert!(game.snapshot().event.is_none());
        assert_eq!(game.shop_products().len(), 1);
        assert_eq!(game.shop_products()[0].offer.price, 12);
        game.dispatch(Command::ShopBuy { index: 0 }).unwrap();
        game.dispatch(Command::ShopLeave).unwrap();
        assert_eq!(game.gold, 108);

        game.dispatch(Command::SelectNode { id: 2 }).unwrap();
        assert!(game.battle.status(game.battle.king_id).arbiter);
        assert!(game.battle.status(game.battle.royal_id).arbiter);
        game.debug_finish_battle(PLAYER).unwrap();
        assert_eq!(
            game.reward_offers()[0].reward,
            Reward::Card(CardKind::MinorOrder)
        );
        assert_eq!(game.reward_offers().len(), 1);
        game.dispatch(Command::ContinueReward).unwrap();
        if policy == "follow_edges" {
            assert_eq!(game.available_nodes(), [3]);
            game.dispatch(Command::SelectNode { id: 3 }).unwrap();
            game.dispatch(Command::RestSkip).unwrap();
        }
        assert_eq!(game.phase, RunPhase::Victory);
        assert_eq!(game.map, map);
        assert_eq!(game.floor, 1);
    }
}

#[test]
fn custom_map_rejects_invalid_graph_and_mismatched_specs() {
    let original = json!({
        "squad": "avenger", "seed": 1, "floor": 1,
        "map": {"nodes": [
            {"id": 0, "row": 0, "lane": 0, "kind": "rest", "next": [1]},
            {"id": 1, "row": 1, "lane": 0, "kind": "shop", "next": []}
        ]}
    });
    for (path, invalid) in [
        ("/map/nodes/0/id", json!(2)),
        ("/map/nodes/0/row", json!(4)),
        ("/map/nodes/0/lane", json!(MAP_LANES)),
        ("/map/nodes/0/next", json!([2])),
        ("/map/nodes/1/next", json!([0])),
        (
            "/map/nodes/0",
            json!({"id": 0, "row": 0, "lane": 0, "kind": "rest", "next": [1],
                              "spec": {"type": "shop", "offers": []}}),
        ),
    ] {
        let mut bad = original.clone();
        *bad.pointer_mut(path).unwrap() = invalid;
        assert!(debug_game(bad).is_err(), "{path}");
    }
}
