use super::{finish, view, EventService};
use crate::game::{growth, roster, EventPiece, EventStage, Game, ItemTarget, RunPhase};
use crate::{PieceId, PieceType};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum EventAction {
    Recruit {
        offer_index: usize,
        cell: usize,
        replace_id: Option<PieceId>,
    },
    Revive {
        piece_id: PieceId,
    },
    Evolve {
        piece_id: PieceId,
        target: PieceType,
        stone: growth::EvolutionStoneKind,
        count: u32,
    },
    UseItem {
        id: String,
        target: ItemTarget,
    },
    Sacrifice {
        piece_ids: Vec<PieceId>,
    },
}

pub(super) fn dispatch(
    game: &mut Game,
    instance_id: u32,
    revision: u32,
    action: EventAction,
) -> Result<(), String> {
    let event = game
        .event_state()
        .active
        .as_ref()
        .filter(|event| {
            game.phase == RunPhase::Event
                && event.stage == EventStage::Choosing
                && event.instance_id == instance_id
                && event.revision == revision
        })
        .ok_or("현재 이벤트의 최신 선택 정보가 필요합니다.")?;
    let mut service = event.service.clone();
    // Game::dispatch commits the entire operation, including the revision, or none of it.
    match (&mut service, action) {
        (
            EventService::Recruit {
                offers,
                recruited_id,
                ..
            },
            EventAction::Recruit {
                offer_index,
                cell,
                replace_id,
            },
        ) => {
            let kind = offers
                .get(offer_index)
                .ok_or("유효한 영입 후보를 선택하세요.")?
                .kind;
            *recruited_id = Some(roster::place_recruit(
                game,
                kind,
                cell,
                replace_id,
                crate::profile::RecruitmentSource::Event,
            )?);
            finish(game, Some("recruit"), "구조한 기물을 영입했습니다.", vec![]);
        }
        (
            EventService::Revive {
                cost,
                remaining,
                revived,
                ..
            },
            EventAction::Revive { piece_id },
        ) if *remaining > 0 => {
            roster::revive(game, piece_id, Some(*cost))?;
            revived.push(piece_id);
            *remaining -= 1;
            if *remaining == 0 || view::revive_targets(game).is_empty() {
                finish(game, Some("revive"), "아군 기물이 부활했습니다.", vec![]);
            }
        }
        (
            EventService::Enhance { remaining, .. },
            EventAction::Evolve {
                piece_id,
                target,
                stone,
                count,
            },
        ) => {
            if *remaining == 0 {
                return Err("이번 방문의 기물 강화 기회를 모두 사용했습니다.".into());
            }
            growth::evolve(game, piece_id, target, stone, count)?;
            *remaining -= 1;
        }
        (EventService::Enhance { .. }, EventAction::UseItem { id, target }) => {
            game.use_item(&id, target)?
        }
        (
            EventService::Sacrifice {
                stones_per_piece,
                sacrificed,
                count,
                stones_gained,
                ..
            },
            EventAction::Sacrifice { piece_ids },
        ) => {
            *sacrificed = sacrifice(game, &piece_ids)?;
            *count = sacrificed.len() as u32;
            *stones_gained = *count * *stones_per_piece;
            if *stones_gained > 0 {
                game.grant_item(crate::game::economy::PERFECT_EVOLUTION, *stones_gained)?;
            }
            finish(
                game,
                Some("sacrifice"),
                &format!("제물 {count}기 · 완전한 진화석 {stones_gained}개 획득"),
                vec![],
            );
        }
        _ => return Err("이번 이벤트에서 제공하지 않는 행동입니다.".into()),
    }
    let event = game.active_event_mut();
    event.service = service;
    event.revision += 1;
    Ok(())
}

fn sacrifice(game: &mut Game, ids: &[PieceId]) -> Result<Vec<EventPiece>, String> {
    let mut valid: HashSet<_> = game.event_nonroyals().into_iter().collect();
    if !ids.iter().all(|id| valid.remove(id)) {
        return Err("서로 다른 생존 비로얄 아군만 제물로 선택할 수 있습니다.".into());
    }
    ids.iter()
        .map(|&id| game.remove_roster_piece(id).map(|p| EventPiece::from(&p)))
        .collect()
}
