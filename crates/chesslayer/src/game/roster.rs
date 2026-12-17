//! Expedition starting formation, recruitment placements, and between-battle roster services.
use super::economy::{get_piece_price, get_revive_cost};
use super::*;
use crate::content::pieces::{PieceCatalog, BISHOP, KING, KNIGHT, PAWN, QUEEN, ROOK};
use crate::content::Rng;

// Keep permanent hires clear of encounter IDs and both combat summoning ranges.
pub(super) const FIRST_RECRUIT_ID: PieceId = 3_000_000;
pub(crate) const REST_STARTER_POOL: &[PieceType] = &[PAWN, KNIGHT, BISHOP, ROOK, QUEEN, KING];
pub(crate) const REST_RECRUIT_OFFERS: usize = 3;

#[derive(Clone, Serialize)]
pub struct RecruitPlacement {
    pub cell: usize,
    pub replace_id: Option<PieceId>,
}

pub fn starting_roster() -> Vec<PlayerPiece> {
    [(4, QUEEN, 3, false), (5, KING, 4, true)]
        .into_iter()
        .map(|(id, kind, file, royal)| {
            let origin = Position::new(file, 7);
            PlayerPiece {
                id,
                kind,
                origin,
                position: Some(origin),
                moved: false,
                upgrades: vec![],
                persistent: [("royal".into(), i32::from(royal))].into(),
                random_abilities: vec![],
            }
        })
        .collect()
}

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

pub(crate) fn draw_recruit_offers(game: &Game) -> Vec<PieceType> {
    let mut pool = starter_pool(pieces::registry());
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

pub(crate) fn recruit_placements(game: &Game) -> Vec<RecruitPlacement> {
    let roster = game.battle.outcome();
    (48..64)
        .filter_map(|cell| {
            let origin = crate::battle_position(cell)?;
            let resident = roster.iter().find(|piece| piece.origin == origin);
            if resident.is_some_and(|piece| game.battle.is_royal_piece(piece.id))
                || roster
                    .iter()
                    .any(|piece| piece.position == Some(origin) && piece.origin != origin)
            {
                return None;
            }
            Some(RecruitPlacement {
                cell,
                replace_id: resident.map(|piece| piece.id),
            })
        })
        .collect()
}

pub(crate) fn place_recruit(
    game: &mut Game,
    kind: PieceType,
    cell: usize,
    replace_id: Option<PieceId>,
    source: RecruitmentSource,
) -> Result<PieceId, String> {
    let origin = crate::battle_position(cell).ok_or("보드 밖의 칸입니다.")?;
    if !recruit_placements(game)
        .iter()
        .any(|placement| placement.cell == cell && placement.replace_id == replace_id)
    {
        return Err("영입 기물을 둘 수 없는 칸입니다.".into());
    }
    game.battle.combat_events.clear();
    game.recruit_piece_with_source(kind, origin, replace_id, source)
}

pub(crate) fn revivable(roster: &[PlayerPiece], piece: &PlayerPiece, king_id: PieceId) -> bool {
    piece.position.is_none()
        && piece.id != king_id
        && !roster
            .iter()
            .any(|other| other.position == Some(piece.origin))
}

/// Callers authorize the service and choose either the ordinary price or a fixed fee.
pub(crate) fn revive(game: &mut Game, id: PieceId, fee: Option<u32>) -> Result<(), String> {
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

impl Game {
    pub(crate) fn free_recruit_origin(&self) -> Option<Position> {
        let roster = self.battle.player_pieces();
        (48..64).filter_map(crate::battle_position).find(|&origin| {
            self.battle.board.contains_base(origin)
                && roster
                    .iter()
                    .all(|piece| piece.origin != origin && piece.position != Some(origin))
        })
    }

    /// Add a fresh instance to the expedition between battles. A dead piece still
    /// owns its home until explicitly replaced.
    pub fn recruit_piece(
        &mut self,
        kind: PieceType,
        origin: Position,
        replace_id: Option<PieceId>,
    ) -> Result<PieceId, String> {
        self.recruit_piece_with_source(kind, origin, replace_id, RecruitmentSource::Direct)
    }

    pub fn recruit_piece_with_source(
        &mut self,
        kind: PieceType,
        origin: Position,
        replace_id: Option<PieceId>,
        source: RecruitmentSource,
    ) -> Result<PieceId, String> {
        if matches!(
            self.phase,
            RunPhase::Combat | RunPhase::Victory | RunPhase::Defeat
        ) || self.battle.phase != Phase::Finished
        {
            return Err("원정의 전투 사이에서만 영입할 수 있습니다.".into());
        }
        if !matches!(origin.rank, 6 | 7) || !self.battle.board.contains_base(origin) {
            return Err("영입 기물은 아군의 1~2랭크에 배치해야 합니다.".into());
        }
        if self.battle.piece_definition(kind).is_none() {
            return Err("등록되지 않은 기물입니다.".into());
        }
        let mut roster = self.battle.outcome();
        let replace_index = if let Some(id) = replace_id {
            if self.battle.is_royal_piece(id) {
                return Err("로얄 기물은 영입으로 교체할 수 없습니다.".into());
            }
            Some(
                roster
                    .iter()
                    .position(|piece| piece.id == id)
                    .ok_or("교체할 아군 기물이 없습니다.")?,
            )
        } else {
            None
        };
        if roster.iter().any(|piece| {
            Some(piece.id) != replace_id
                && (piece.origin == origin || piece.position == Some(origin))
        }) {
            return Err("이미 다른 기물에 배정된 칸입니다.".into());
        }
        let id = (self.next_recruit_id..PieceId::MAX)
            .find(|id| roster.iter().all(|piece| piece.id != *id))
            .ok_or("새 영입 기물 ID를 부여할 수 없습니다.")?;
        let recruited = PlayerPiece {
            id,
            kind,
            origin,
            position: Some(origin),
            moved: false,
            upgrades: vec![],
            // Recruitment keeps the existing player objective even for a royal kind.
            persistent: BTreeMap::from([("royal".into(), 0)]),
            random_abilities: vec![],
        };
        if let Some(index) = replace_index {
            roster[index] = recruited;
        } else {
            roster.push(recruited);
        }
        self.battle
            .replace_roster_at_rest(roster)
            .map_err(engine_error)?;
        self.next_recruit_id = id + 1;
        self.recruited_pieces.push(RecruitedPieceRecord {
            piece_id: id,
            kind,
            source,
        });
        if let Some(replaced) = replace_id {
            self.clear_roster_piece_resources(replaced);
        }
        Ok(id)
    }

    pub(crate) fn remove_roster_piece(&mut self, id: PieceId) -> Result<PlayerPiece, String> {
        if self.battle.is_royal_piece(id) {
            return Err("로얄 기물은 제거할 수 없습니다.".into());
        }
        let mut roster = self.battle.outcome();
        let index = roster
            .iter()
            .position(|piece| piece.id == id)
            .ok_or("제거할 기물이 없습니다.")?;
        let piece = roster.remove(index);
        self.battle
            .replace_roster_at_rest(roster)
            .map_err(engine_error)?;
        self.clear_roster_piece_resources(id);
        Ok(piece)
    }

    pub(super) fn clear_roster_piece_resources(&mut self, id: PieceId) {
        self.carried_health.remove(&id);
        self.carried_attack.remove(&id);
    }
}
