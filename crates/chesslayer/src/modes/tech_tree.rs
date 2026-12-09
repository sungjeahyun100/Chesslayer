use crate::{content::pieces::PieceCatalog, PieceType, PlayerPiece};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpgradeEdge {
    pub from: PieceType,
    pub to: PieceType,
    pub key: &'static str,
    pub effect: &'static str,
    pub requirement: &'static str,
    pub required_owned: &'static [PieceType],
}

/// A mode's permanent paths and any additional edges used in combat.
#[derive(Clone, Copy)]
pub struct UpgradeTree {
    permanent: &'static [UpgradeEdge],
    combat_only: &'static [UpgradeEdge],
}

impl UpgradeTree {
    pub const EMPTY: Self = Self::new(&[], &[]);

    pub(crate) const fn new(
        permanent: &'static [UpgradeEdge],
        combat_only: &'static [UpgradeEdge],
    ) -> Self {
        Self {
            permanent,
            combat_only,
        }
    }

    pub fn edges(self) -> impl Iterator<Item = &'static UpgradeEdge> {
        self.permanent.iter().chain(self.combat_only)
    }

    pub fn edges_from(self, from: PieceType) -> impl Iterator<Item = &'static UpgradeEdge> {
        self.edges().filter(move |edge| edge.from == from)
    }

    pub fn permanent_from(self, from: PieceType) -> impl Iterator<Item = &'static UpgradeEdge> {
        self.permanent.iter().filter(move |edge| edge.from == from)
    }

    pub fn has_permanent_path(self, kind: PieceType) -> bool {
        self.permanent
            .iter()
            .any(|edge| edge.from == kind || edge.to == kind)
    }

    /// Older save commands also used the destination's catalog key as an upgrade key.
    pub(crate) fn recorded_edge(
        self,
        catalog: &PieceCatalog,
        to: PieceType,
        key: &str,
    ) -> Option<&'static UpgradeEdge> {
        let destination_key = catalog.definition(to).map(|piece| piece.key);
        self.edges()
            .find(|edge| edge.to == to && (edge.key == key || destination_key == Some(key)))
    }

    /// Follow the recorded branches from newest to oldest, stopping at an unknown legacy edge.
    pub fn upgrade_lineage(
        self,
        catalog: &PieceCatalog,
        kind: PieceType,
        keys: &[String],
    ) -> Vec<PieceType> {
        let mut lineage = vec![kind];
        let mut current = kind;
        for key in keys.iter().rev() {
            let Some(edge) = self.recorded_edge(catalog, current, key) else {
                break;
            };
            current = edge.from;
            lineage.push(current);
        }
        lineage
    }

    pub fn previous_upgrade(self, kind: PieceType) -> Option<PieceType> {
        self.edges()
            .find(|edge| edge.to == kind && edge.from != kind)
            .map(|edge| edge.from)
    }

    pub(crate) fn previous_permanent_upgrade(self, kind: PieceType) -> Option<PieceType> {
        self.permanent
            .iter()
            .find(|edge| edge.to == kind && edge.from != kind)
            .map(|edge| edge.from)
    }

    pub fn owned_matches_kind(
        self,
        catalog: &PieceCatalog,
        piece: &PlayerPiece,
        kind: PieceType,
    ) -> bool {
        self.upgrade_lineage(catalog, piece.kind, &piece.upgrades)
            .contains(&kind)
    }

    pub(crate) fn has_requirements(
        self,
        catalog: &PieceCatalog,
        roster: &[PlayerPiece],
        edge: &UpgradeEdge,
    ) -> bool {
        edge.required_owned.iter().all(|&kind| {
            roster
                .iter()
                .any(|piece| self.owned_matches_kind(catalog, piece, kind))
        })
    }
}
