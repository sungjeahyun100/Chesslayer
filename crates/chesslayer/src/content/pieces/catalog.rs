use super::{PassiveAbility, PieceDefinition};
use crate::{PieceType, ShotProfile};
use std::collections::BTreeSet;

/// The global piece IDs and action definitions.
pub struct PieceCatalog {
    all: &'static [PieceDefinition],
    monopieces: &'static [PieceDefinition],
    by_kind: Vec<Option<&'static PieceDefinition>>,
    has_ability_mana_cost: bool,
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
        let mut has_ability_mana_cost = false;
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
            has_ability_mana_cost |= definition.active_abilities.iter()
                .chain(definition.layers.iter().flat_map(|layer| layer.active_abilities.unwrap_or_default()))
                .any(|ability| ability.mana_cost() > 0);
            *entry = Some(definition);
        }
        Self {
            all,
            monopieces,
            by_kind,
            has_ability_mana_cost,
        }
    }

    pub(crate) fn has_ability_mana_cost(&self) -> bool {
        self.has_ability_mana_cost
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
        self.definition(kind).is_some_and(|piece| {
            piece
                .passive_abilities_on_layer(piece.initial_layer)
                .contains(&ability)
        })
    }

    pub(crate) fn shot_profile(&self, kind: PieceType) -> Option<ShotProfile> {
        let piece = self.definition(kind)?;
        piece
            .active_abilities_on_layer(piece.initial_layer)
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

    pub fn is_infantry(&self, kind: PieceType) -> bool {
        self.definition(kind).is_some_and(|piece| piece.infantry)
    }
}
