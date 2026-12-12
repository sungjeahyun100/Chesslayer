use super::*;

pub fn expedition_debug_piece_catalog() -> serde_json::Value {
    let catalog = pieces::registry();
    serde_json::Value::Array(
        catalog
            .battle_definitions()
            .map(|piece| {
                serde_json::json!({
                    "kind": piece.kind,
                    "key": piece.key,
                    "name": piece.name,
                    "royal": catalog.is_royal(piece.kind) || piece.kind == pieces::WAREHOUSE,
                    "description": piece.description,
                    "monster_only": catalog.is_monster_only(piece.kind),
                    "monopiece": catalog.is_monopiece(piece.kind),
                })
            })
            .collect(),
    )
}

pub fn expedition_debug_status_catalog() -> serde_json::Value {
    use content::statuses::{Carry, Stacking, DEFINITIONS};
    serde_json::Value::Array(
        DEFINITIONS
            .iter()
            .map(|definition| {
                let scope = match definition.carry {
                    Carry::BattleOnly => "battle_only",
                    Carry::Floor(_) => "floor",
                    Carry::Expedition(_) => "expedition",
                };
                let stacking = match definition.stacking {
                    Stacking::Unique => serde_json::json!({ "type": "unique", "cap": 1 }),
                    Stacking::Add(cap) => serde_json::json!({ "type": "add", "cap": cap }),
                    Stacking::Refresh(cap) => serde_json::json!({ "type": "refresh", "cap": cap }),
                };
                serde_json::json!({ "id": definition.id, "scope": scope, "stacking": stacking })
            })
            .collect(),
    )
}

pub fn expedition_debug_mode_catalog(mode: &ModeDefinition) -> serde_json::Value {
    let events: Vec<_> = mode
        .route
        .event
        .iter()
        .flat_map(|definition| (definition.kinds)())
        .map(|kind| {
            let (name, description) = kind.metadata();
            serde_json::json!({ "id": kind, "name": name, "description": description })
        })
        .collect();
    let cards: std::collections::BTreeSet<_> = mode
        .starting_deck()
        .iter()
        .chain(mode.card_reward_pool())
        .copied()
        .collect();
    let relics = mode
        .character
        .relic
        .into_iter()
        .chain(mode.relic_reward_pool().iter().copied())
        .fold(Vec::new(), |mut relics, relic| {
            if !relics.contains(&relic) {
                relics.push(relic);
            }
            relics
        });
    serde_json::json!({
        "mode": mode.character.id,
        "nodes": mode.nodes.supported(),
        "events": events,
        "items": mode.items().iter().map(|item| serde_json::json!({
            "id": item.id, "name": item.name, "description": item.description, "image": item.image,
        })).collect::<Vec<_>>(),
        "cards": cards.into_iter().map(CardKind::definition).collect::<Vec<_>>(),
        "relics": relics.into_iter().map(|relic| serde_json::json!({
            "kind": relic, "name": relic.name(), "description": relic.description(),
        })).collect::<Vec<_>>(),
    })
}
