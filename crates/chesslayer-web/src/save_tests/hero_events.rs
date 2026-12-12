use super::*;
use chesslayer::game::{EventStage, RunPhase};
use serde_json::{json, Value};

fn roundtrip(game: &mut WebGame) {
    let snapshot = game.snapshot();
    *game = WebGame::restore(&game.save()).unwrap();
    assert_eq!(snapshot, game.snapshot());
}

#[test]
fn debugger_catalog_events_replay_during_selection_combat_shop_and_after_completion() {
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
            _ => panic!("missing replay case {kind}"),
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
fn pre_event_history_skips_the_old_node_and_only_draws_for_new_visits() {
    let mut old =
        WebGame::start_expedition_debugger(r#"{"squad":"hero","floor":1,"seed":23}"#).unwrap();
    old.debug_enter_node("event", None).unwrap();
    let mut save: Value = serde_json::from_str(&old.save()).unwrap();
    for revision in [1, 2] {
        save["mode_revision"] = json!(revision);
        let mut migrated = WebGame::restore(&save.to_string()).unwrap();
        assert_eq!(migrated.game.phase, RunPhase::Map);
        assert!(migrated.game.snapshot().event.is_none());
        migrated.debug_enter_node("event", None).unwrap();
        assert_eq!(migrated.game.snapshot().event.unwrap().instance_id, 1);
        roundtrip(&mut migrated);
    }
}
