use super::{services, HeroCategory};
use crate::game::{EventPiece, EventPieceKind, EventStage, Game, RecruitPlacement};
use crate::PieceId;
use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct HeroEventView {
    pub category: HeroCategory,
    pub revision: u32,
    #[serde(flatten)]
    pub service: HeroService,
}

#[derive(Clone, Serialize)]
#[serde(tag = "service", rename_all = "snake_case")]
pub enum HeroService {
    Recruit {
        offers: Vec<EventPieceKind>,
        placements: Vec<RecruitPlacement>,
        recruited_id: Option<PieceId>,
    },
    Enhance {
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

pub(super) fn revive_targets(game: &Game) -> Vec<PieceId> {
    let roster = game.battle.player_pieces();
    roster
        .iter()
        .filter(|p| services::revivable(roster, p, game.battle.king_id))
        .map(|p| p.id)
        .collect()
}

impl HeroEventView {
    // Project current legal targets. Debug roster edits never reroll entry draws.
    pub(crate) fn refresh(&mut self, game: &Game, stage: EventStage) {
        if stage != EventStage::Choosing {
            return;
        }
        match &mut self.service {
            HeroService::Recruit { placements, .. } => {
                *placements = super::super::rewards::placements(game)
            }
            HeroService::Enhance { targets, .. } => {
                let tree = game.mode_definition().upgrades();
                let roster = game.battle.player_pieces();
                *targets = roster
                    .iter()
                    .filter(|piece| {
                        piece.position.is_some()
                            && tree.permanent_from(piece.kind).any(|edge| {
                                tree.has_requirements(game.battle.piece_catalog(), roster, edge)
                            })
                    })
                    .map(|piece| piece.id)
                    .collect();
            }
            HeroService::Revive { targets, .. } => *targets = revive_targets(game),
            HeroService::Sacrifice { targets, .. } => *targets = game.event_nonroyals(),
            _ => {}
        }
    }
}
