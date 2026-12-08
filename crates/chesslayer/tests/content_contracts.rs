use chesslayer::content::{encounters::StartRule, pieces};
use chesslayer::{modes::MODES, PieceType};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

#[test]
fn global_piece_registry_has_unique_ids_and_keys() {
    let catalog = pieces::registry();
    let mut kinds = HashSet::new();
    let mut keys = HashSet::new();
    for piece in catalog.battle_definitions() {
        assert!(
            kinds.insert(piece.kind),
            "duplicate piece kind {}",
            piece.kind
        );
        assert!(keys.insert(piece.key), "duplicate piece key {}", piece.key);
    }
    for mode in MODES {
        assert!(
            std::ptr::eq(mode.piece_catalog(), catalog),
            "{} uses a different piece registry",
            mode.character.id
        );
    }
}

#[test]
fn registered_mode_tech_trees_have_known_pieces_and_acyclic_connected_paths() {
    let catalog = pieces::registry();
    for mode in MODES {
        let squad = mode.character.id;
        let starting_roster = mode.starting_roster();
        let mut pending: Vec<_> = starting_roster.iter().map(|piece| piece.kind).collect();
        for &kind in &pending {
            assert!(
                catalog.definition(kind).is_some(),
                "{squad}: unregistered roster kind {kind}"
            );
        }
        if squad == "hero" {
            let occupied: Vec<_> = starting_roster
                .iter()
                .filter_map(|piece| piece.position)
                .collect();
            pending.extend(
                mode.campaign_encounters()
                    .filter(|encounter| {
                        encounter.floor <= mode.campaign_floors()
                            && !encounter.has_start_rule(StartRule::FinalBoss)
                    })
                    .flat_map(|definition| {
                        let mut encounter = definition.encounter();
                        mode.deploy_encounter_preview(definition, &mut encounter, &occupied);
                        encounter.enemies
                    })
                    .map(|enemy| enemy.kind)
                    .filter(|&kind| kind != pieces::CORPSE),
            );
        }
        let mut seen = HashSet::new();
        for edge in mode.upgrades().edges() {
            for kind in [edge.from, edge.to]
                .into_iter()
                .chain(edge.required_owned.iter().copied())
            {
                assert!(
                    catalog.definition(kind).is_some(),
                    "{squad}/{}: unregistered kind {kind}",
                    edge.key
                );
            }
            assert!(
                seen.insert((edge.from, edge.to)),
                "{squad}: duplicate upgrade {} -> {}",
                edge.from,
                edge.to
            );
            assert!(
                !edge.key.is_empty(),
                "{squad}: missing save key for {} -> {}",
                edge.from,
                edge.to
            );
        }
        let mut incoming = BTreeMap::<PieceType, usize>::new();
        let mut successors = BTreeMap::<PieceType, Vec<PieceType>>::new();
        for edge in mode.tech_tree {
            successors.entry(edge.from).or_default().push(edge.to);
            incoming.entry(edge.from).or_default();
            *incoming.entry(edge.to).or_default() += 1;
        }
        let mut roots: Vec<_> = incoming
            .iter()
            .filter_map(|(&kind, &count)| (count == 0).then_some(kind))
            .collect();
        while let Some(kind) = roots.pop() {
            for target in successors.get(&kind).into_iter().flatten() {
                let count = incoming.get_mut(target).unwrap();
                *count -= 1;
                if *count == 0 {
                    roots.push(*target);
                }
            }
        }
        let unresolved: Vec<_> = incoming
            .iter()
            .filter(|&(_, &count)| count > 0)
            .map(|(&kind, _)| catalog.piece_name(kind))
            .collect();
        assert!(
            unresolved.is_empty(),
            "{squad}: cycle blocks upgrades for {unresolved:?}"
        );

        let mut reachable = HashSet::new();
        while let Some(kind) = pending.pop() {
            if reachable.insert(kind) {
                pending.extend(successors.get(&kind).into_iter().flatten().copied());
            }
        }
        for kind in incoming.keys() {
            assert!(
                reachable.contains(kind),
                "{squad}/{}: no upgrade path from the starting roster or recruitable enemies",
                catalog.piece_name(*kind)
            );
        }
    }
}

#[test]
fn registered_campaigns_have_all_tiers_and_catalogued_enemies() {
    for mode in MODES {
        let squad = mode.character.id;
        let catalog = mode.piece_catalog();
        assert!(mode.campaign_floors() > 0, "{squad}: no campaign floors");
        for floor in 1..=mode.campaign_floors() {
            let pool = mode.campaign_pool(floor);
            assert!(
                !pool.normals.is_empty(),
                "{squad} floor {floor}: no normal encounters"
            );
            assert!(
                !pool.elites.is_empty(),
                "{squad} floor {floor}: no elite encounters"
            );
            assert!(
                !pool.bosses.is_empty(),
                "{squad} floor {floor}: no boss encounters"
            );
        }
        let mut indices = HashSet::new();
        let mut ids = HashSet::new();
        for encounter in mode.encounters() {
            assert!(
                indices.insert(encounter.index),
                "{squad}: duplicate encounter index {}",
                encounter.index
            );
            assert!(
                ids.insert(encounter.id),
                "{squad}: duplicate encounter ID {}",
                encounter.id
            );
            for enemy in encounter.placements {
                assert!(
                    catalog.definition(enemy.kind).is_some(),
                    "{squad}/{}: unregistered enemy kind {}",
                    encounter.id,
                    enemy.kind
                );
            }
        }
    }
}

#[test]
fn global_piece_and_layer_images_have_svgs() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/src/assets/pieces");
    for piece in pieces::registry().battle_definitions() {
        let keys = std::iter::once(piece.key)
            .chain(piece.layers.iter().map(|layer| piece.image_key(layer.id)));
        for key in keys {
            let names = if key == "corpse" {
                vec!["corpse.svg".to_string()]
            } else {
                vec![format!("{key}-white.svg"), format!("{key}-black.svg")]
            };
            for name in names {
                assert!(
                    assets.join(&name).is_file(),
                    "{}: missing {name}",
                    piece.key
                );
            }
        }
    }
}
