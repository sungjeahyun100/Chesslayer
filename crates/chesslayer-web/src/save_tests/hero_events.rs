use super::*;
use chesslayer::game::{EventStage, RunPhase};
use serde_json::{json, Value};

fn roundtrip(game: &mut WebGame) {
    let mut snapshot: Value = serde_json::from_str(&game.snapshot()).unwrap();
    snapshot["combat_events"] = json!([]);
    let state = game.export_state();
    *game = WebGame::restore_state(&state).unwrap();
    assert_eq!(snapshot, serde_json::from_str::<Value>(&game.snapshot()).unwrap());
}

#[test]
fn debugger_catalog_events_restore_during_selection_combat_shop_and_after_completion() {
    let catalog: Value =
        serde_json::from_str(&expedition_debug_mode_catalog("hero").unwrap()).unwrap();
    for entry in catalog["events"].as_array().unwrap() {
        let kind = entry["id"].as_str().unwrap();
        let setup = json!({
            "squad":"hero","seed":22,"floor":1,"gold":500,
            "dead": if kind == "hero_prayer" {vec![4]} else {vec![]},
            "map":{"nodes":[
                {"id":0,"row":0,"lane":1,"kind":"event","next":[1],"spec":{"type":"event","kind":kind}},
                {"id":1,"row":1,"lane":2,"kind":"rest","next":[]}
            ]}
        });
        let mut game = WebGame::start_expedition_debugger(&setup.to_string()).unwrap();
        let entered = game.dispatch(r#"{"type":"select_node","id":0}"#).unwrap();
        let event = &serde_json::from_str::<Value>(&entered).unwrap()["event"];
        assert_eq!(event["kind"], kind);
        roundtrip(&mut game);

        let action = match kind {
            "hero_rescue" => {
                Some(json!({"type":"recruit","offer_index":1,"cell":59,"replace_id":4}))
            }
            "hero_prayer" => Some(json!({"type":"revive","piece_id":4})),
            "hero_enhancement" => Some(json!({"type":"evolve","piece_id":4,
                "target":chesslayer::content::pieces::TEMPEST_QUEEN,"stone":"perfect","count":1})),
            "hero_sacrifice" => Some(json!({"type":"sacrifice","piece_ids":[4]})),
            "hero_ambush" => {
                game.dispatch(r#"{"type":"move","from":52,"to":51}"#).unwrap();
                game.dispatch(r#"{"type":"end_turn"}"#).unwrap();
                roundtrip(&mut game);
                let selected = game.recommend_enemy_battle().unwrap();
                game.dispatch(&selected).unwrap();
                assert_eq!(game.game.phase, RunPhase::Event);
                None
            }
            "hero_shop" => {
                assert_eq!(game.game.phase, RunPhase::Shop);
                let price = game.game.shop_products()[0].offer.price;
                game.dispatch(r#"{"type":"shop_buy","index":0}"#).unwrap();
                roundtrip(&mut game);
                assert_eq!(game.game.gold, 500 - price);
                assert!(game.game.shop_products()[0].purchased);
                assert!(game.game.dispatch(Command::ShopBuy { index: 0 }).is_err());
                game.dispatch(r#"{"type":"shop_leave"}"#).unwrap();
                None
            }
            "hero_minefield" | "hero_blacksmith" => None,
            _ => panic!("missing restore case {kind}"),
        };
        if let Some(action) = action {
            game.dispatch(&json!({"type":"mode","game_mode":"hero","command":{
                "type":"event","instance_id":event["instance_id"],"revision":event["hero"]["revision"],"action": action
            }}).to_string()).unwrap();
        }
        roundtrip(&mut game);
        if game.game.phase == RunPhase::Event {
            let event = game.game.snapshot().event.unwrap();
            game.dispatch(
                &json!({"type":"event_choice","instance_id":event.instance_id,
                "choice":event.choices[0].id})
                .to_string(),
            )
            .unwrap();
        }
        assert_eq!(game.game.phase, RunPhase::Map);
        assert_eq!(
            game.game.snapshot().event.unwrap().stage,
            EventStage::Completed
        );
        assert_eq!(game.game.available_nodes(), vec![1]);
        roundtrip(&mut game);
    }
}

#[test]
fn prayer_without_revivable_targets_roundtrips_and_leaves_without_reward() {
    let setup = json!({
        "squad": "hero", "seed": 22, "floor": 1, "gold": 150,
        "dead": [],
        "map": { "nodes": [
            {"id":0,"row":0,"lane":1,"kind":"event","next":[1],"spec":{"type":"event","kind":"hero_prayer"}},
            {"id":1,"row":1,"lane":2,"kind":"rest","next":[]}
        ]}
    });
    let mut game = WebGame::start_expedition_debugger(&setup.to_string()).unwrap();
    let entered: Value = serde_json::from_str(&game.dispatch(r#"{"type":"select_node","id":0}"#).unwrap()).unwrap();
    assert_eq!(entered["event"]["kind"], "hero_prayer");
    assert_eq!(entered["event"]["hero"]["targets"], json!([]));

    let saved = game.export_state();
    let mut restored = WebGame::restore_state(&saved).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&game.snapshot()).unwrap(),
        serde_json::from_str::<Value>(&restored.snapshot()).unwrap()
    );

    let event = game.game.snapshot().event.unwrap();
    let leave_cmd = json!({"type":"event_choice","instance_id":event.instance_id,"choice":event.choices[0].id}).to_string();
    let g_after: Value = serde_json::from_str(&game.dispatch(&leave_cmd).unwrap()).unwrap();
    let r_after: Value = serde_json::from_str(&restored.dispatch(&leave_cmd).unwrap()).unwrap();
    assert_eq!(g_after, r_after);
    assert_eq!(g_after["phase"], "map");
    assert_eq!(g_after["gold"], 150);
    assert_eq!(g_after["inventory"], entered["inventory"]);
}
