use super::*;
use crate::{ActionStep, Effect};

impl Battle {
    pub(crate) fn finish_legacy_divinity_replay(&mut self, at_rest: bool) -> Result<(), Error> {
        let Some(originals) = self
            .legacy_divinity
            .take()
            .filter(|originals| !originals.is_empty())
        else {
            return Ok(());
        };
        for player in &mut self.players {
            if let Some(&(kind, path_len)) = originals.get(&player.id) {
                player.kind = kind;
                player.upgrades.truncate(path_len);
                if !at_rest {
                    self.temporary_upgrades.insert(player.id, kind);
                }
            }
        }
        if at_rest {
            self.replace_roster_at_rest(self.outcome())?;
        }
        Ok(())
    }

    pub(crate) fn apply_divinity_upgrades(
        &mut self,
        choices: &[(PieceId, PieceType)],
    ) -> Result<(), Error> {
        if choices.is_empty() {
            return Ok(());
        }
        self.execute_effect(
            EffectSource::Card(CardKind::Divinity),
            EffectCommand::TemporaryUpgrades { choices },
        )?;
        let Some(mut originals) = self.legacy_divinity.take() else {
            return Ok(());
        };
        for &(id, target) in choices {
            if let Some(player) = self.players.iter().find(|p| p.id == id) {
                originals
                    .entry(id)
                    .or_insert((player.kind, player.upgrades.len()));
                let mut path = player.upgrades.clone();
                if let Some(edge) = pieces::definition(player.kind)
                    .and_then(|d| d.upgrades.iter().find(|u| u.target == target))
                {
                    path.push(edge.key.into());
                }
                self.set_permanent_upgrade(id, target, path, true)?;
            }
        }
        self.legacy_divinity = Some(originals);
        Ok(())
    }

    pub(crate) fn avenger_card_requirement(&self, kind: CardKind) -> Result<(), &'static str> {
        if !self.legacy_card_balance && self.limited_cards_played_this_turn.contains(&kind) {
            return Err("이번 턴에 이미 발동한 카드입니다.");
        }
        let (class, reason) = match kind {
            CardKind::Anarchist => (PieceClass::Pawn, "보드에 아군 폰이 없어야 합니다."),
            CardKind::Elitist => (
                PieceClass::Minor,
                "보드에 아군 마이너 기물이 없어야 합니다.",
            ),
            CardKind::StandInHeaven => (
                PieceClass::Major,
                "보드에 아군 메이져 기물이 없어야 합니다.",
            ),
            _ => return Ok(()),
        };
        if self
            .board
            .cells()
            .iter()
            .flatten()
            .any(|piece| piece.owner == PLAYER && classification(piece.kind).0 == class)
        {
            return Err(reason);
        }
        Ok(())
    }

    pub fn avenger_targets(&self, kind: CardKind) -> Vec<PieceId> {
        use CardKind::*;
        if self.avenger_card_requirement(kind).is_err() {
            return vec![];
        }
        if matches!(kind, MakeBaby | BabyRank) {
            if self.family_formations(PLAYER).is_empty() {
                return vec![];
            }
            return (8..64)
                .filter(|&i| {
                    self.board.cells()[i].is_none()
                        && (kind != BabyRank
                            || self.board.cells()[i / 8 * 8..i / 8 * 8 + 8]
                                .iter()
                                .all(Option::is_none))
                })
                .map(|i| 10_000 + i as u32)
                .collect();
        }
        if matches!(kind, AlekhineGun | GunBarrage) {
            return self.gun_formations(PLAYER).iter().map(|f| f[0]).collect();
        }
        self.board
            .cells()
            .iter()
            .flatten()
            .filter(|p| kind == AbsoluteAuthority || p.owner < 2)
            .filter(|&&p| match kind {
                AbsoluteAuthority => true,
                AuthoritarianOrder => {
                    p.owner == PLAYER
                        && self.piece_class(p.id) != PieceClass::Major
                        && !self.is_royal_piece(p.id)
                }
                PawnOrder => {
                    p.owner == PLAYER
                        && (self.piece_class(p.id) == PieceClass::Pawn
                            || self.matches_kind(p, PAWN))
                }
                MinorOrder => p.owner == PLAYER && self.piece_class(p.id) == PieceClass::Minor,
                MajorOrder => {
                    p.owner == PLAYER
                        && (self.piece_class(p.id) == PieceClass::Major
                            || (!self.legacy_card_balance && self.matches_kind(p, KING)))
                }
                MindControl => p.owner == ENEMY,
                Interference => p.owner == ENEMY && !self.is_enemy_royal(p.id),
                RoyalRevolution => p.owner == PLAYER && !self.is_royal_piece(p.id),
                BloodOffering | WealthOffering => p.owner == PLAYER && !self.is_royal_piece(p.id),
                Overestimate | Bounty | TacticalMove | Rename | Anarchist => p.owner == PLAYER,
                Castling => self.castle_positions(p.id).is_some(),
                EnPassant => self.en_passant_action(p.id).is_some(),
                ComeHere => self.king_adjacent_empty().is_some_and(|v| !v.is_empty()),
                _ => true,
            })
            .map(|p| p.id)
            .collect()
    }
    fn castle_positions(&self, major: PieceId) -> Option<(Position, Position, Position, Position)> {
        let (from, p) = self.piece_position(major)?;
        let (king, k) = self.piece_position(self.king_id)?;
        if p.owner != PLAYER
            || k.owner != PLAYER
            || major == self.king_id
            || self.piece_class(major) != PieceClass::Major
        {
            return None;
        }
        let dx = from.file - king.file;
        let dy = from.rank - king.rank;
        let distance = dx.abs().max(dy.abs());
        if (dx != 0 && dy != 0) || distance < 3 {
            return None;
        }
        if (1..distance).any(|n| {
            self.board
                .piece_at(Position::new(
                    king.file + dx.signum() * n,
                    king.rank + dy.signum() * n,
                ))
                .ok()
                .flatten()
                .is_some()
        }) {
            return None;
        }
        Some((
            king,
            from,
            Position::new(king.file + dx.signum() * 2, king.rank + dy.signum() * 2),
            Position::new(king.file + dx.signum(), king.rank + dy.signum()),
        ))
    }
    pub(super) fn en_passant_action(&self, id: PieceId) -> Option<DefaultAction> {
        let (victim, land) = self.en_passant?;
        let (from, p) = self.piece_position(id)?;
        let (at, q) = self.piece_position(victim)?;
        if p.owner != PLAYER
            || q.owner != ENEMY
            || !self.matches_kind(p, PAWN)
            || self.stats(id).disarmed
            || from.rank != at.rank
            || (from.file - at.file).abs() != 1
            || land.rank != from.rank - 1
            || self.board.piece_at(land).ok().flatten().is_some()
        {
            return None;
        }
        Some(DefaultAction::one(ActionStep::new(
            from,
            at,
            land,
            Effect::TakeJump,
        )))
    }
    fn king_adjacent_empty(&self) -> Option<Vec<Position>> {
        let (at, _) = self
            .board
            .cells()
            .iter()
            .flatten()
            .filter(|p| p.owner == PLAYER && self.matches_kind(**p, KING))
            .find_map(|p| self.piece_position(p.id))?;
        Some(
            (-1..=1)
                .flat_map(|dy| (-1..=1).map(move |dx| Position::new(at.file + dx, at.rank + dy)))
                .filter(|&p| {
                    self.board.contains(p) && self.board.piece_at(p).ok().flatten().is_none()
                })
                .collect(),
        )
    }
    pub fn spawn_pawn(&mut self, at: Position) -> Result<PieceId, Error> {
        if !self.board.contains(at) || at.rank == 0 || self.board.piece_at(at)?.is_some() {
            return Err(Error::IllegalAction);
        }
        // A created pawn is a permanent ally. Give it a distinct home before
        // changing the board so run-boundary roster rebuilding keeps it.
        let origin = (0..8)
            .rev()
            .flat_map(|rank| (0..8).map(move |file| Position::new(file, rank)))
            .find(|pos| !self.players.iter().any(|p| p.origin == *pos))
            .ok_or(Error::InvalidSetup)?;
        let id = (1_000_000..=1_000_064)
            .find(|id| {
                !self.board.cells().iter().flatten().any(|p| p.id == *id)
                    && !self.players.iter().any(|p| p.id == *id)
            })
            .ok_or(Error::InvalidSetup)?;
        self.place_summoned_pawn(id, at)?;
        self.players.push(PlayerPiece {
            id,
            kind: PAWN,
            origin,
            position: Some(at),
            moved: false,
            upgrades: vec![],
            persistent: BTreeMap::new(),
        });
        Ok(id)
    }
    /// Board effects; resources and payment are staged by the run's card transaction.
    pub fn avenger_effect(
        &mut self,
        kind: CardKind,
        target: Option<PieceId>,
        name: Option<&str>,
    ) -> Result<(), Error> {
        use CardKind::*;
        self.avenger_card_requirement(kind)
            .map_err(|_| Error::IllegalAction)?;
        let id = target.unwrap_or(0);
        if kind.definition().targeted && !self.avenger_targets(kind).contains(&id) {
            return Err(Error::IllegalAction);
        }
        if id == self.boss_id && self.boss.is_some() {
            self.combat_stats.insert(id, self.stats(id));
        }
        let source = EffectSource::Card(kind);
        match kind {
            PawnOrder | MinorOrder | MajorOrder | MindControl | TacticalMove
            | AbsoluteAuthority | AuthoritarianOrder | Anarchist => {
                self.execute_effect(
                    source,
                    EffectCommand::GrantMoveRights {
                        target: id,
                        count: 1,
                    },
                )?;
                if kind == TacticalMove {
                    self.execute_effect(
                        source,
                        EffectCommand::ChangeStatus {
                            target: id,
                            change: StatusChange::Disarm,
                        },
                    )?;
                }
            }
            Castling => {
                let (a, b, c, d) = self.castle_positions(id).ok_or(Error::IllegalAction)?;
                let k = self.board.piece_at(a)?;
                let p = self.board.piece_at(b)?;
                self.board.set_piece(a, None)?;
                self.board.set_piece(b, None)?;
                self.board.set_piece(c, k)?;
                self.board.set_piece(d, p)?;
                self.apply_plague_on_entry(self.king_id);
                self.apply_plague_on_entry(id);
                self.moved_ids.insert(id);
                self.moved_ids.insert(self.king_id);
                self.sync_players();
                self.update_result(ResultReason::RoyalCaptured);
            }
            EnPassant => {
                let action = self.en_passant_action(id).ok_or(Error::IllegalAction)?;
                if let Some(victim) = self.warded_victim(&action, PLAYER)? {
                    self.execute_effect(
                        source,
                        EffectCommand::ChangeStatus {
                            target: victim.id,
                            change: StatusChange::ConsumeWard,
                        },
                    )?;
                } else {
                    self.apply_effect(&action, ActionSource::PieceMove)?;
                }
                self.moved_ids.insert(id);
                self.en_passant = None;
            }
            Exile | Revolution => {
                let ids: Vec<_> = self
                    .board
                    .cells()
                    .iter()
                    .flatten()
                    .filter(|p| self.legacy_card_balance || !self.is_royal_piece(p.id))
                    .filter(|p| {
                        if kind == Exile {
                            matches!(self.piece_class(p.id), PieceClass::Pawn | PieceClass::Minor)
                        } else {
                            self.piece_class(p.id) == PieceClass::Major
                        }
                    })
                    .map(|p| p.id)
                    .collect();
                self.execute_effect(source, EffectCommand::ForceRemove { targets: &ids })?;
            }
            RoyalRevolution => self.change_player_royal(id)?,
            Interference => self.change_enemy_royal(id)?,
            Aerobics | FullArmor | Gambeson => {
                let stats = self.stats(id);
                let health = match kind {
                    FullArmor => stats.health.saturating_add(3),
                    Gambeson => stats.health.saturating_mul(2),
                    _ => stats.health.saturating_add(1),
                };
                self.execute_effect(
                    source,
                    EffectCommand::SetHealth {
                        target: id,
                        health,
                        max_health: stats.max_health,
                    },
                )?;
            }
            Anaerobics | Steroids => {
                let previous = self.stats(id).attack;
                let bonus = if kind == Steroids { previous } else { 1 };
                let attack = previous.saturating_add(bonus);
                self.execute_effect(source, EffectCommand::SetAttack { target: id, attack })?;
                if kind == Steroids {
                    let stats = self.stats_mut(id);
                    stats.temporary_attack =
                        stats.temporary_attack.saturating_add(attack - previous);
                }
            }
            SwapStats => {
                let stats = self.stats(id);
                self.set_attack(id, stats.health);
                self.set_health(id, stats.attack, stats.max_health);
            }
            NerveSeverance => {
                self.set_attack(id, 0);
                self.stats_mut(id).temporary_attack = 0;
            }
            Adrenaline => {
                self.execute_effect(
                    source,
                    EffectCommand::ChangeStatus {
                        target: id,
                        change: StatusChange::Excite,
                    },
                )?;
            }
            StandInHeaven => self.movement_god_this_turn = true,
            Overestimate => {
                let s = self.stats_mut(id);
                s.score_multiplier = s.score_multiplier.saturating_mul(2);
            }
            Rename => {
                let name = name
                    .filter(|n| pieces::ALL.iter().any(|d| d.name == *n))
                    .ok_or(Error::IllegalAction)?;
                self.stats_mut(id).name = Some(name.into());
            }
            AvengerLimiter => {
                self.grant_death_threshold(id)?;
                self.grant_move_rights(id, 3)?;
                self.stats_mut(id).dies_next_turn = true;
            }
            Scp500 => {
                self.execute_effect(source, EffectCommand::ClearStatuses { target: id })?;
            }
            AllCharge => {
                let ids: Vec<_> = self
                    .board
                    .cells()
                    .iter()
                    .flatten()
                    .filter(|p| p.owner == PLAYER)
                    .map(|p| p.id)
                    .collect();
                for id in ids {
                    self.grant_move_rights(id, 1)?;
                }
            }
            SpiritBomb => {
                let ids: Vec<_> = self
                    .board
                    .cells()
                    .iter()
                    .flatten()
                    .filter(|p| p.owner == PLAYER && p.kind != pieces::CORPSE)
                    .map(|p| p.id)
                    .collect();
                for id in ids {
                    self.execute_effect(
                        source,
                        EffectCommand::ChangeStatus {
                            target: id,
                            change: StatusChange::GrantSpiritBomb,
                        },
                    )?;
                }
            }
            AllArmed => {
                let ids: Vec<_> = self
                    .board
                    .cells()
                    .iter()
                    .flatten()
                    .filter(|p| p.owner == PLAYER && p.kind != pieces::CORPSE)
                    .map(|p| p.id)
                    .collect();
                for id in ids {
                    let stats = self.stats(id);
                    self.execute_effect(
                        source,
                        EffectCommand::SetAttack {
                            target: id,
                            attack: stats.attack.saturating_add(3),
                        },
                    )?;
                    self.execute_effect(
                        source,
                        EffectCommand::SetHealth {
                            target: id,
                            health: stats.health.saturating_add(3),
                            max_health: stats.max_health.saturating_add(3),
                        },
                    )?;
                }
            }
            DisarmAll => {
                let ids: Vec<_> = self
                    .board
                    .cells()
                    .iter()
                    .flatten()
                    .filter(|p| p.owner == ENEMY)
                    .map(|p| p.id)
                    .collect();
                for id in ids {
                    self.execute_effect(
                        source,
                        EffectCommand::ChangeStatus {
                            target: id,
                            change: StatusChange::Disarm,
                        },
                    )?;
                }
            }
            MakeBaby | BabyRank => {
                let cell = id - 10_000;
                let at = Position::new(cell as i32 % 8, cell as i32 / 8);
                if kind == MakeBaby {
                    self.execute_effect(source, EffectCommand::SummonPawn { at })?;
                } else {
                    for file in 0..8 {
                        self.execute_effect(
                            source,
                            EffectCommand::SummonPawn {
                                at: Position::new(file, at.rank),
                            },
                        )?;
                    }
                }
            }
            AlekhineGun | GunBarrage => {
                let formation = self
                    .gun_formations(PLAYER)
                    .into_iter()
                    .find(|f| f[0] == id)
                    .ok_or(Error::IllegalAction)?;
                let (front, _) = self.piece_position(id).ok_or(Error::IllegalAction)?;
                let ids: Vec<_> = self
                    .board
                    .cells()
                    .iter()
                    .enumerate()
                    .filter_map(|(i, p)| {
                        p.filter(|_| {
                            let rank = i as i32 / 8;
                            rank < front.rank
                                && if kind == AlekhineGun {
                                    (i as i32 % 8 - front.file).abs() <= 1
                                } else {
                                    rank >= front.rank - 4
                                }
                        })
                        .map(|p| p.id)
                    })
                    .collect();
                self.execute_effect(source, EffectCommand::ForceRemove { targets: &ids })?;
                if kind == GunBarrage {
                    for id in formation {
                        let status = self.mechanics.statuses.entry(id).or_default();
                        status.incapacitated = status.incapacitated.saturating_add(3);
                        status.incapacitated_fresh = true;
                    }
                }
            }
            ComeHere => {
                let empty = self.king_adjacent_empty().ok_or(Error::IllegalAction)?;
                let to = empty[self.mechanics.rng.index(empty.len())];
                self.execute_effect(source, EffectCommand::Relocate { target: id, to })?;
            }
            // Game resolves resource effects and rolls Divinity's paths with the run RNG.
            BadHand | PotOfGreed | Optimize | ClaudeOptimize | BloodOffering | WealthOffering
            | Bounty | Divinity | SupplySupport | Elitist => {}
        }
        if matches!(kind, Anarchist | Elitist) {
            self.limited_cards_played_this_turn.insert(kind);
        }
        Ok(())
    }
}
