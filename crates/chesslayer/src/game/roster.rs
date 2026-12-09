use super::*;

// Keep permanent hires clear of encounter IDs and both combat summoning ranges.
pub(super) const FIRST_RECRUIT_ID: PieceId = 3_000_000;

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
    /// owns its home until explicitly replaced. Mode policies select eligible kinds.
    pub fn recruit_piece(
        &mut self,
        kind: PieceType,
        origin: Position,
        replace_id: Option<PieceId>,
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
            return Err("이 부대에 등록되지 않은 기물입니다.".into());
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
        if self.ppongtta_piece == Some(id) {
            self.ppongtta_piece = None;
        }
    }
}
