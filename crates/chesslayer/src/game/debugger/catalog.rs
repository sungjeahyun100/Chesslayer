use super::*;

pub fn expedition_debug_piece_catalog() -> serde_json::Value {
    let catalog = pieces::registry();
    let starters = roster::starting_roster();
    let tree = content::upgrades::upgrade_tree();
    serde_json::Value::Array(
        catalog
            .battle_definitions()
            .map(|piece| {
                serde_json::json!({
                    "kind": piece.kind,
                    "key": piece.key,
                    "name": piece.name,
                    "description": piece.description,
                    "monster_only": catalog.is_monster_only(piece.kind)
                        && !starters.iter().any(|starter| starter.kind == piece.kind)
                        && !tree.has_permanent_path(piece.kind),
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

pub fn expedition_debug_catalog() -> serde_json::Value {
    let events: Vec<_> = EventKind::ALL.iter().copied()
        .map(|kind| {
            let (name, description) = kind.metadata();
            serde_json::json!({ "id": kind, "name": name, "description": description })
        })
        .collect();
    serde_json::json!({
        "nodes": [NodeKind::Combat, NodeKind::Elite, NodeKind::Boss, NodeKind::Rest, NodeKind::Treasure, NodeKind::Event, NodeKind::Shop],
        "events": events,
        "ascension_entries": (0..=MAX_ASCENSION).map(AscensionRules::for_level).collect::<Vec<_>>(),
        "max_random_abilities_per_piece": MAX_RANDOM_ABILITIES_PER_PIECE,
        "random_abilities": random_abilities::ALL.iter().map(|entry| entry.id.view()).collect::<Vec<_>>(),
        "items": growth::ITEMS.iter().map(|item| serde_json::json!({
            "id": item.id, "name": item.name, "description": item.description, "image": item.image,
        })).collect::<Vec<_>>(),
        "relics": content::relics::CATALOG_RELICS.iter().map(|relic| serde_json::json!({
            "kind": relic, "name": relic.name(), "description": relic.description(),
        })).collect::<Vec<_>>(),
    })
}
