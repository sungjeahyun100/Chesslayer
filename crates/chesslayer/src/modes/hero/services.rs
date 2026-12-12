//! Between-battle services shared by rest, events and recruitment rewards.
use super::rewards::placements;
use crate::content::pieces::{PieceCatalog, BISHOP, KING, KNIGHT, PAWN, QUEEN, ROOK};
use crate::content::Rng;
use crate::game::economy::{get_piece_price, get_revive_cost};
use crate::game::{engine_error, Game};
use crate::{square, Phase, PieceId, PieceType, PlayerPiece};

pub(crate) const REST_STARTER_POOL: &[PieceType] = &[PAWN, KNIGHT, BISHOP, ROOK, QUEEN, KING];
pub(crate) const REST_RECRUIT_OFFERS: usize = 3;

pub(crate) fn starter_pool(catalog: &PieceCatalog) -> Vec<PieceType> {
    REST_STARTER_POOL
        .iter()
        .copied()
        .filter(|&kind| {
            catalog.definition(kind).is_some()
                && !catalog.is_monster_only(kind)
                && !catalog.has_boss_rules(kind)
        })
        .collect()
}

pub(super) fn draw_recruit_offers(game: &Game) -> Vec<PieceType> {
    let mut pool = starter_pool(game.mode_definition().piece_catalog());
    let base_seed = game.rng.clone().index(u32::MAX as usize) as u32;
    let node = game.current_node.unwrap_or(0) as u32;
    let visit = game.path.len() as u32;
    let seed = base_seed
        ^ game.floor.wrapping_mul(0x9e37_79b9)
        ^ visit.wrapping_mul(0x85eb_ca6b)
        ^ node.wrapping_mul(0xc2b2_ae35);
    Rng::new(seed).shuffle(&mut pool);
    pool.truncate(REST_RECRUIT_OFFERS);
    pool
}

pub(crate) fn piece_shop_and_revive_cost(game: &Game, kind: PieceType) -> Option<(u32, u32)> {
    let pricing = game.piece_pricing(kind)?;
    Some((get_piece_price(pricing), get_revive_cost(pricing)))
}

pub(super) fn place_recruit(
    game: &mut Game,
    kind: PieceType,
    cell: usize,
    replace_id: Option<PieceId>,
) -> Result<PieceId, String> {
    let origin = crate::battle_position(cell).ok_or("보드 밖의 칸입니다.")?;
    if !placements(game)
        .iter()
        .any(|placement| placement.cell == cell && placement.replace_id == replace_id)
    {
        return Err("영입 기물을 둘 수 없는 칸입니다.".into());
    }
    game.battle.combat_events.clear();
    game.recruit_piece(kind, origin, replace_id)
}

pub(super) fn revivable(roster: &[PlayerPiece], piece: &PlayerPiece, king_id: PieceId) -> bool {
    piece.position.is_none()
        && piece.id != king_id
        && !roster
            .iter()
            .any(|other| other.position == Some(piece.origin))
}

/// Callers authorize the service and choose either the ordinary price or a fixed fee.
pub(super) fn revive(game: &mut Game, id: PieceId, fee: Option<u32>) -> Result<(), String> {
    if game.battle.phase != Phase::Finished {
        return Err("전투 중에는 부활할 수 없습니다.".into());
    }
    let mut roster = game.battle.outcome();
    let index = roster
        .iter()
        .position(|piece| piece.id == id && revivable(&roster, piece, game.battle.king_id))
        .ok_or("원래 위치가 비어 있는 사망 기물을 선택하세요.")?;
    let piece = &mut roster[index];
    let cost = match fee {
        Some(fee) => fee,
        None => {
            piece_shop_and_revive_cost(game, piece.kind)
                .ok_or("등록되지 않은 기물입니다.")?
                .1
        }
    };
    if game.gold < cost {
        return Err(format!("금화가 부족합니다. (필요: {cost}G)"));
    }
    let origin = piece.origin;
    piece.position = Some(origin);
    piece.moved = false;
    let name = game.battle.piece_name(piece.kind);
    game.battle
        .replace_roster_at_rest(roster)
        .map_err(engine_error)?;
    game.gold -= cost;
    game.log(format!("부활 · {name} ({}) · 금화 {cost}", square(origin)));
    Ok(())
}
