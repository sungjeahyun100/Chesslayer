use super::{PassiveAbility, PieceDefinition};
use crate::{PieceType, PlayerPiece, ShotProfile};
use std::collections::BTreeSet;

/// The piece IDs, action definitions and upgrade graph of a single game mode.
pub struct PieceCatalog {
    all: &'static [PieceDefinition],
    monopieces: &'static [PieceDefinition],
    by_kind: Vec<Option<&'static PieceDefinition>>,
}

impl PieceCatalog {
    /// Builds a catalog from authored definitions. ID zero and empty keys are reserved.
    /// Duplicate IDs and Chesssembly keys within a catalog are configuration errors.
    pub fn new(all: &'static [PieceDefinition], monopieces: &'static [PieceDefinition]) -> Self {
        let definitions = all.iter().chain(monopieces);
        let max = definitions
            .clone()
            .map(|piece| piece.kind)
            .max()
            .unwrap_or(0);
        let mut by_kind = vec![None; usize::from(max) + 1];
        let mut keys = BTreeSet::new();
        for definition in definitions {
            assert_ne!(definition.kind, 0, "piece kind zero is reserved");
            let entry = &mut by_kind[usize::from(definition.kind)];
            assert!(entry.is_none(), "duplicate piece kind {}", definition.kind);
            assert!(!definition.key.is_empty(), "empty piece key");
            assert!(
                keys.insert(definition.key),
                "duplicate piece key {}",
                definition.key
            );
            assert!(
                definition.has_layer(definition.initial_layer),
                "unknown initial layer {} for {}",
                definition.initial_layer,
                definition.key,
            );
            for (index, layer) in definition.layers.iter().enumerate() {
                assert!(
                    definition.layers[..index]
                        .iter()
                        .all(|other| other.id != layer.id),
                    "duplicate layer {} for {}",
                    layer.id,
                    definition.key,
                );
            }
            *entry = Some(definition);
        }
        Self {
            all,
            monopieces,
            by_kind,
        }
    }

    pub fn all(&self) -> &'static [PieceDefinition] {
        self.all
    }

    pub fn battle_definitions(&self) -> impl Iterator<Item = &'static PieceDefinition> {
        self.all.iter().chain(self.monopieces)
    }

    pub fn definition(&self, kind: PieceType) -> Option<&'static PieceDefinition> {
        self.by_kind.get(usize::from(kind)).copied().flatten()
    }

    pub fn definition_for_key(&self, key: &str) -> Option<&'static PieceDefinition> {
        self.battle_definitions().find(|piece| piece.key == key)
    }

    /// Board and Chesssembly index keys by numeric kind.
    pub fn catalog(&self) -> Vec<String> {
        self.by_kind
            .iter()
            .map(|entry| entry.map_or("", |piece| piece.key).into())
            .collect()
    }

    pub fn piece_name(&self, kind: PieceType) -> &'static str {
        self.definition(kind).map_or("기물", |piece| piece.name)
    }

    pub(crate) fn has_boss_rules(&self, kind: PieceType) -> bool {
        self.definition(kind)
            .is_some_and(|piece| piece.boss.is_some())
    }

    pub fn has_passive(&self, kind: PieceType, ability: PassiveAbility) -> bool {
        self.definition(kind)
            .is_some_and(|piece| piece.passive_abilities.contains(&ability))
    }

    pub(crate) fn shot_profile(&self, kind: PieceType) -> Option<ShotProfile> {
        self.definition(kind)?
            .active_abilities
            .iter()
            .find_map(crate::ActiveAbilityDefinition::shot_profile)
    }

    pub fn is_royal(&self, kind: PieceType) -> bool {
        self.definition(kind).is_some_and(|piece| piece.royal)
    }

    pub fn is_pawn(&self, kind: PieceType) -> bool {
        self.definition(kind).is_some_and(|piece| piece.pawn)
    }

    pub fn is_monster_only(&self, kind: PieceType) -> bool {
        self.definition(kind)
            .is_some_and(|piece| piece.monster_only)
            || self.is_monopiece(kind)
    }

    pub fn is_monopiece(&self, kind: PieceType) -> bool {
        self.monopieces.iter().any(|piece| piece.kind == kind)
    }

    /// Permanent-roster prerequisites. The source piece still has to be alive at rest.
    pub fn required_owned(&self, target: PieceType) -> &'static [PieceType] {
        self.definition(target)
            .map_or(&[], |piece| piece.required_owned)
    }

    /// The exact upgrade path recorded on a permanent player piece, newest first.
    /// Invalid legacy paths stop at the last verifiable edge.
    pub fn upgrade_lineage(&self, kind: PieceType, upgrades: &[String]) -> Vec<PieceType> {
        let mut lineage = vec![kind];
        let mut current = kind;
        for key in upgrades.iter().rev() {
            let current_key = self.definition(current).map(|piece| piece.key);
            let Some(parent) = self.all.iter().find(|definition| {
                definition.upgrades.iter().any(|edge| {
                    edge.target == current && (edge.key == key || current_key == Some(key.as_str()))
                })
            }) else {
                break;
            };
            current = parent.kind;
            lineage.push(current);
        }
        lineage
    }

    pub fn owned_matches_kind(&self, piece: &PlayerPiece, kind: PieceType) -> bool {
        self.upgrade_lineage(piece.kind, &piece.upgrades)
            .contains(&kind)
    }

    /// One permanent step down for shared weakening. Branches return to their parent.
    pub fn previous_upgrade(&self, kind: PieceType) -> Option<PieceType> {
        self.all
            .iter()
            .find(|definition| {
                definition.kind != kind
                    && definition
                        .upgrades
                        .iter()
                        .any(|upgrade| upgrade.target == kind)
            })
            .map(|definition| definition.kind)
    }

    pub fn is_infantry(&self, kind: PieceType) -> bool {
        let mut current = kind;
        // Keep the walk bounded even if a custom upgrade graph has a cycle.
        for _ in 0..=self.all.len() {
            if self
                .definition(current)
                .is_some_and(|piece| piece.infantry_root)
            {
                return true;
            }
            let Some(parent) = self.previous_upgrade(current) else {
                break;
            };
            current = parent;
        }
        false
    }
}
