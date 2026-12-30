//! Stages, services, and committed effects exposed through Snapshot::event.
use super::*;
use crate::content::{pieces::PieceCatalog, upgrades};
use crate::game::roster::{self, RecruitPlacement};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Rescue,
    Enhancement,
    Prayer,
    Shop,
    Sacrifice,
    Blacksmith,
    Ambush,
    Minefield,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventCategory {
    Positive,
    Neutral,
    Negative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventStage {
    Choosing,
    Resolved,
    Completed,
}

#[derive(Clone, Serialize)]
pub struct EventView {
    pub instance_id: u32,
    pub kind: EventKind,
    pub category: EventCategory,
    pub stage: EventStage,
    pub title: String,
    pub description: String,
    pub grade: &'static str,
    pub revision: u32,
    pub choices: Vec<EventChoiceView>,
    #[serde(flatten)]
    pub service: EventService,
    pub result: Option<EventResult>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "service", rename_all = "snake_case")]
pub enum EventService {
    Recruit {
        offers: Vec<EventPieceKind>,
        placements: Vec<RecruitPlacement>,
        recruited_id: Option<PieceId>,
    },
    Enhance {
        remaining: u32,
        stones_gained: u32,
        targets: Vec<PieceId>,
    },
    Revive {
        remaining: u32,
        cost: u32,
        targets: Vec<PieceId>,
        revived: Vec<PieceId>,
    },
    Shop,
    Sacrifice {
        stones_per_piece: u32,
        targets: Vec<PieceId>,
        sacrificed: Vec<EventPiece>,
        count: u32,
        stones_gained: u32,
    },
    Duel {
        participant: EventPiece,
        start_cell: usize,
        enemy: EventPiece,
        won: Option<bool>,
    },
    Minefield {
        target: EventPiece,
    },
}

#[derive(Clone, Serialize)]
pub struct EventChoiceView {
    pub id: String,
    pub label: String,
    pub disabled: bool,
}

#[derive(Clone, Serialize)]
pub struct EventPieceKind {
    pub kind: PieceType,
    pub key: &'static str,
    pub name: &'static str,
}

impl From<PieceType> for EventPieceKind {
    fn from(kind: PieceType) -> Self {
        Self::with_catalog(kind, content::pieces::registry())
    }
}

impl EventPieceKind {
    pub(crate) fn with_catalog(kind: PieceType, catalog: &PieceCatalog) -> Self {
        let definition = catalog
            .definition(kind)
            .expect("event piece has a definition");
        Self {
            kind,
            key: definition.key,
            name: definition.name,
        }
    }
}

#[derive(Clone, Serialize)]
pub struct EventPiece {
    pub id: PieceId,
    #[serde(flatten)]
    pub definition: EventPieceKind,
    pub cell: Option<usize>,
}

impl From<&PlayerPiece> for EventPiece {
    fn from(piece: &PlayerPiece) -> Self {
        Self::with_catalog(piece, content::pieces::registry())
    }
}

impl EventPiece {
    pub(crate) fn with_catalog(piece: &PlayerPiece, catalog: &PieceCatalog) -> Self {
        Self {
            id: piece.id,
            definition: EventPieceKind::with_catalog(piece.kind, catalog),
            cell: piece.position.map(cell),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct EventResult {
    pub choice_id: Option<String>,
    pub message: String,
    pub effects: Vec<EventEffect>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventEffect {
    PieceLoss {
        before: EventPiece,
        after: EventPiece,
    },
}

pub(super) fn revive_targets(game: &Game) -> Vec<PieceId> {
    let roster = game.battle.player_pieces();
    roster
        .iter()
        .filter(|p| roster::revivable(roster, p, game.battle.king_id))
        .map(|p| p.id)
        .collect()
}

impl EventView {
    pub(crate) fn refresh(&mut self, game: &Game) {
        if self.stage != EventStage::Choosing {
            return;
        }
        match &mut self.service {
            EventService::Recruit { placements, .. } => {
                *placements = roster::recruit_placements(game)
            }
            EventService::Enhance {
                remaining,
                targets,
                ..
            } => {
                if *remaining == 0 {
                    targets.clear();
                    return;
                }
                let tree = upgrades::upgrade_tree();
                let catalog = content::pieces::registry();
                let roster = game.battle.player_pieces();
                *targets = roster
                    .iter()
                    .filter(|piece| {
                        piece.position.is_some()
                            && tree
                                .permanent_from(piece.kind)
                                .any(|edge| tree.has_requirements(catalog, roster, edge))
                    })
                    .map(|piece| piece.id)
                    .collect();
            }
            EventService::Revive { targets, .. } => *targets = revive_targets(game),
            EventService::Sacrifice { targets, .. } => *targets = game.event_nonroyals(),
            _ => {}
        }
    }
}
