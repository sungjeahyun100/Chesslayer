//! Rules for the first-floor beta's piece-specific active effects.
use crate::battle::*;
use crate::content::pieces::movement::{ALL_DIRECTIONS, KNIGHT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::battle) enum FloorOneAbility {
    PositionShift,
    UnequalExchange,
    Vampirism,
    Whirlwind,
    Escort,
    SpaceExpansion,
    TimeStop,
    SpaceErasure,
    Annihilation,
    BuildBarrier,
}

impl FloorOneAbility {
    pub(in crate::battle) const fn id(self) -> ActiveAbilityId {
        match self {
            Self::PositionShift => ActiveAbilityId::PositionShift,
            Self::UnequalExchange => ActiveAbilityId::UnequalExchange,
            Self::Vampirism => ActiveAbilityId::Vampirism,
            Self::Whirlwind => ActiveAbilityId::Whirlwind,
            Self::Escort => ActiveAbilityId::Escort,
            Self::SpaceExpansion => ActiveAbilityId::SpaceExpansion,
            Self::TimeStop => ActiveAbilityId::TimeStop,
            Self::SpaceErasure => ActiveAbilityId::SpaceErasure,
            Self::Annihilation => ActiveAbilityId::Annihilation,
            Self::BuildBarrier => ActiveAbilityId::BuildBarrier,
        }
    }

    pub(in crate::battle) fn from_id(id: ActiveAbilityId) -> Option<Self> {
        Some(match id {
            ActiveAbilityId::PositionShift => Self::PositionShift,
            ActiveAbilityId::UnequalExchange => Self::UnequalExchange,
            ActiveAbilityId::Vampirism => Self::Vampirism,
            ActiveAbilityId::Whirlwind => Self::Whirlwind,
            ActiveAbilityId::Escort => Self::Escort,
            ActiveAbilityId::SpaceExpansion => Self::SpaceExpansion,
            ActiveAbilityId::TimeStop => Self::TimeStop,
            ActiveAbilityId::SpaceErasure => Self::SpaceErasure,
            ActiveAbilityId::Annihilation => Self::Annihilation,
            ActiveAbilityId::BuildBarrier => Self::BuildBarrier,
            _ => return None,
        })
    }

    pub(in crate::battle) const fn effect_id(self) -> &'static str {
        match self {
            Self::PositionShift => "position_shift",
            Self::UnequalExchange => "unequal_exchange",
            Self::Vampirism => "vampirism",
            Self::Whirlwind => "whirlwind",
            Self::Escort => "escort",
            Self::SpaceExpansion => "space_expansion",
            Self::TimeStop => "time_stop",
            Self::SpaceErasure => "space_erasure",
            Self::Annihilation => "annihilation",
            Self::BuildBarrier => "build_barrier",
        }
    }
}

impl Battle {
    pub(in crate::battle) fn floor_one_selections(
        &self,
        actor: Piece,
        from: Position,
        ability: FloorOneAbility,
    ) -> Vec<Vec<Position>> {
        use FloorOneAbility::*;

        let single_targets = match ability {
            BuildBarrier => self.adjacent_empty_cells(from),
            PositionShift | SpaceErasure => self.occupied_floor_cells(|p| p.id != actor.id),
            Vampirism => ALL_DIRECTIONS
                .iter()
                .chain(KNIGHT)
                .map(|&(dx, dy)| Position::new(from.file + dx, from.rank + dy))
                .filter(|&at| {
                    timed_effects::base_cell(at)
                        && self.board.piece_at(at).ok().flatten().is_some_and(|p| p.kind != pieces::BARRIER)
                })
                .collect(),
            Escort => self.exchange_victims(actor),
            targetless => {
                let available = match targetless {
                    UnequalExchange => !self.corpse_cells().is_empty(),
                    Whirlwind => self.whirlwind_cells(actor).len() >= 2,
                    SpaceExpansion => self.can_open_subspace(actor),
                    TimeStop => self.can_stop_time(actor),
                    Annihilation => self
                        .adjacent_floor_cells(from)
                        .any(|at| self.board.piece_at(at).ok().flatten().is_some_and(|p| p.kind != pieces::BARRIER)),
                    _ => unreachable!(),
                };
                return if available { vec![vec![]] } else { vec![] };
            }
        };

        if matches!(ability, Escort | SpaceErasure) {
            let destinations = self.adjacent_empty_cells(from);
            return single_targets
                .into_iter()
                .flat_map(|target| destinations.iter().map(move |&to| vec![target, to]))
                .collect();
        }
        single_targets.into_iter().map(|at| vec![at]).collect()
    }

    pub(in crate::battle) fn floor_one_target_chances(
        &self,
        action: &AbilityAction,
        ability: FloorOneAbility,
    ) -> Vec<(Position, Option<u8>)> {
        let Ok(Some(actor)) = self.board.piece_at(action.from) else {
            return vec![];
        };
        match ability {
            FloorOneAbility::Vampirism => action.targets.iter().map(|&at| (at, None)).collect(),
            FloorOneAbility::Annihilation => self
                .adjacent_floor_cells(action.from)
                .map(|at| (at, None))
                .collect(),
            FloorOneAbility::UnequalExchange => {
                let targets = self.exchange_victims(actor);
                let count = self.corpse_cells().len().min(targets.len());
                if count == 0 {
                    return vec![];
                }
                let chance = (100 * count / targets.len()) as u8;
                targets.into_iter().map(|at| (at, Some(chance))).collect()
            }
            _ => vec![],
        }
    }

    pub(in crate::battle) fn floor_one_preview(
        &self,
        actor: Piece,
        action: &AbilityAction,
        ability: FloorOneAbility,
    ) -> Vec<Position> {
        match ability {
            FloorOneAbility::UnequalExchange => self.corpse_cells(),
            FloorOneAbility::Whirlwind => self.whirlwind_cells(actor),
            FloorOneAbility::Escort | FloorOneAbility::SpaceErasure => {
                self.adjacent_empty_cells(action.from)
            }
            FloorOneAbility::Annihilation => self.adjacent_floor_cells(action.from).collect(),
            FloorOneAbility::SpaceExpansion => SUBSPACE_CELLS.to_vec(),
            _ => vec![],
        }
    }

    pub(in crate::battle) fn resolve_floor_one_ability(
        &mut self,
        actor: Piece,
        action: &AbilityAction,
        ability: FloorOneAbility,
    ) -> Result<ActionImpact, Error> {
        use FloorOneAbility::*;
        let from = action.from;
        let mut impact = ActionImpact::new(ActionResult::None);
        match ability {
            BuildBarrier => {
                // Like other stationary effects, the action boundary handles cell entry.
                self.place_temporary_piece(2, pieces::BARRIER, action.targets[0])?;
            }
            PositionShift => {
                let at = action.targets[0];
                self.floor_one_relocate(&[(from, at), (at, from)], &mut impact)?;
            }
            UnequalExchange => self.unequal_exchange(actor, &mut impact)?,
            Vampirism => {
                self.floor_one_damage(&action.targets, 2, &mut impact)?;
                let stats = self.stats(actor.id);
                let health = stats.health.saturating_add(2);
                self.execute_effect_follow_up(EffectCommand::SetHealth {
                    target: actor.id,
                    health,
                    max_health: stats.max_health,
                })?;
                if self.record_action_events {
                    impact.hits.push(EffectHit {
                        at: from,
                        piece_id: actor.id,
                        hp_before: stats.health,
                        hp_after: health,
                    });
                }
            }
            Whirlwind => {
                let mut cells = self.whirlwind_cells(actor);
                if self.board.direction(actor.owner)? > 0 {
                    cells.reverse();
                }
                let mut sources = cells.clone();
                let arity = if cells.len() == 2 { 1 } else { 4 };
                let mut projected_rng = self.mechanics.floor_one_sample(arity).map(|sample| {
                    Rng::new(0x65e6_159d ^ (sample as u32).wrapping_mul(0x9e37_79b9))
                });
                let rng = projected_rng.as_mut().unwrap_or(&mut self.mechanics.rng);
                while sources == cells {
                    rng.shuffle(&mut sources);
                }
                let moves: Vec<_> = sources.into_iter().zip(cells.iter().copied()).collect();
                self.floor_one_relocate(&moves, &mut impact)?;
                impact.area = cells;
            }
            Escort | SpaceErasure => {
                self.floor_one_relocate(&[(action.targets[0], action.targets[1])], &mut impact)?;
            }
            SpaceExpansion => {
                self.open_subspace(actor)?;
                impact.area = SUBSPACE_CELLS.to_vec();
            }
            TimeStop => self.stop_time(actor)?,
            Annihilation => {
                impact.area = self.adjacent_floor_cells(from).collect();
                let targets: Vec<_> = self
                    .floor_one_occupants(&impact.area)
                    .into_iter()
                    .map(|(_, piece)| piece.id)
                    .collect();
                let before = if self.record_action_events {
                    self.floor_one_occupants(&self.occupied_floor_cells(|_| true))
                } else {
                    vec![]
                };
                self.execute_effect(EffectCommand::ForceRemoveWithDefeatReactions {
                    targets: &targets,
                })?;
                if self.record_action_events {
                    self.report_floor_one_removals(&before, &mut impact);
                }
                impact.result = ActionResult::Hit;
            }
        }
        self.sync_players();
        self.update_result(ResultReason::RoyalCaptured);
        Ok(impact)
    }

    fn occupied_floor_cells(&self, mut matches: impl FnMut(Piece) -> bool) -> Vec<Position> {
        self.board
            .cells()
            .iter()
            .enumerate()
            .filter_map(|(index, piece)| {
                piece.filter(|&piece| piece.kind != pieces::BARRIER && matches(piece))?;
                self.board
                    .position(index)
                    .filter(|&at| timed_effects::base_cell(at))
            })
            .collect()
    }

    fn adjacent_floor_cells(&self, from: Position) -> impl Iterator<Item = Position> + '_ {
        ALL_DIRECTIONS
            .iter()
            .map(move |&(dx, dy)| Position::new(from.file + dx, from.rank + dy))
            .filter(|&at| timed_effects::base_cell(at) && self.board.contains(at))
    }

    fn adjacent_empty_cells(&self, from: Position) -> Vec<Position> {
        self.adjacent_floor_cells(from)
            .filter(|&at| self.board.piece_at(at).is_ok_and(|piece| piece.is_none()))
            .collect()
    }

    fn exchange_victims(&self, actor: Piece) -> Vec<Position> {
        self.occupied_floor_cells(|piece| {
            piece.owner == 1 - actor.owner && !self.is_royal_piece(piece.id)
        })
    }

    fn whirlwind_cells(&self, actor: Piece) -> Vec<Position> {
        self.occupied_floor_cells(|piece| {
            piece.id != actor.id && !(piece.owner != actor.owner && self.is_royal_piece(piece.id))
        })
    }

    fn corpse_cells(&self) -> Vec<Position> {
        self.occupied_floor_cells(|piece| piece.kind == pieces::CORPSE)
    }

    fn floor_one_occupants(&self, cells: &[Position]) -> Vec<(Position, Piece)> {
        cells
            .iter()
            .filter_map(|&at| {
                self.board
                    .piece_at(at)
                    .ok()
                    .flatten()
                    .map(|piece| (at, piece))
            })
            .collect()
    }

    fn floor_one_relocate(
        &mut self,
        moves: &[(Position, Position)],
        impact: &mut ActionImpact,
    ) -> Result<(), Error> {
        if self.record_action_events {
            for &(from, to) in moves {
                if from != to {
                    let piece = self.board.piece_at(from)?.ok_or(Error::IllegalAction)?;
                    impact.relocations.push(PieceRelocation {
                        piece_id: piece.id,
                        from,
                        to,
                    });
                }
            }
        }
        // The active-effect checkpoint resolves all cell exits and entries after this write.
        self.relocate_pieces_atomically(moves)
    }

    fn floor_one_damage(
        &mut self,
        cells: &[Position],
        amount: i32,
        impact: &mut ActionImpact,
    ) -> Result<(), Error> {
        let original = if self.record_action_events {
            self.floor_one_occupants(cells)
        } else {
            vec![]
        };
        impact.hits = self.damage_area(cells, amount)?;
        self.report_floor_one_removals(&original, impact);
        if !cells.is_empty() {
            impact.result = ActionResult::Hit;
        }
        Ok(())
    }

    fn report_floor_one_removals(
        &self,
        occupants: &[(Position, Piece)],
        impact: &mut ActionImpact,
    ) {
        for &(at, piece) in occupants {
            if self.piece_position(piece.id).is_none() {
                impact.removals.push(PieceRemoval {
                    at,
                    piece_id: piece.id,
                });
            }
        }
    }

    fn unequal_exchange(&mut self, actor: Piece, impact: &mut ActionImpact) -> Result<(), Error> {
        let corpses = self.corpse_cells();
        let mut victims = self.exchange_victims(actor);
        if self.board.direction(actor.owner)? > 0 {
            victims.reverse();
        }
        let count = corpses.len().min(victims.len());
        let occupants = self.floor_one_occupants(&corpses);
        let ids: Vec<_> = occupants.iter().map(|&(_, piece)| piece.id).collect();
        self.execute_effect(EffectCommand::ForceRemove { targets: &ids })?;
        if self.record_action_events {
            impact
                .corpse_changes
                .extend(occupants.iter().map(|&(at, piece)| CorpseChange {
                    at,
                    piece_id: piece.id,
                    change: CorpseChangeKind::Consumed,
                }));
        }
        impact.area = corpses;

        if count > 0 && count < victims.len() {
            // Exact branches when up to three subsets exist, otherwise sample subsets
            // without using the live battle's hidden shuffle result in search.
            let exact = victims.len() <= 3;
            let arity = if exact { victims.len() } else { 4 };
            match self.mechanics.floor_one_sample(arity) {
                Some(index) if exact && count == 1 => victims.swap(0, index),
                Some(index) if exact => {
                    let last = victims.len() - 1;
                    victims.swap(index, last);
                }
                sample => {
                    let mut projected_rng = sample.map(|index| {
                        Rng::new(0xbaca_b7e1 ^ (index as u32).wrapping_mul(0x9e37_79b9))
                    });
                    let rng = projected_rng.as_mut().unwrap_or(&mut self.mechanics.rng);
                    for index in 0..count {
                        let selected = index + rng.index(victims.len() - index);
                        victims.swap(index, selected);
                    }
                }
            }
        }
        self.floor_one_damage(&victims[..count], 1, impact)
    }

    pub(in crate::battle) fn leave_movement_corpse(
        &mut self,
        at: Position,
    ) -> Result<Option<CorpseChange>, Error> {
        if self.board.piece_at(at)?.is_some() {
            return Ok(None);
        }
        // Separate spawned IDs from encounter and roster identities, including corpses
        // already consumed this battle whose ID-keyed state can still be present.
        let piece_id = (2_000_000..)
            .find(|id| {
                !self.mechanics.statuses.contains_key(id)
                    && !self.combat_stats.contains_key(id)
                    && !self.players.iter().any(|piece| piece.id == *id)
                    && self.piece_position(*id).is_none()
            })
            .ok_or(Error::InvalidSetup)?;
        self.place_new_piece(
            at,
            Piece { id: piece_id, kind: pieces::CORPSE, owner: 2 },
        )?;
        self.mechanics.statuses.entry(piece_id).or_default();
        Ok(Some(CorpseChange {
            at,
            piece_id,
            change: CorpseChangeKind::Created,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: Position = Position::new(4, 0);
    const ROYAL: Position = Position::new(4, 7);

    fn battle(kind: PieceType, start: Position, pawns: &[Position]) -> Battle {
        let players = std::iter::once((KING, ROYAL))
            .chain(pawns.iter().copied().map(|at| (PAWN, at)))
            .enumerate()
            .map(|(index, (kind, at))| PlayerPiece {
                id: index as PieceId + 1,
                kind,
                origin: at,
                position: Some(at),
                moved: false,
                upgrades: vec![],
                persistent: Default::default(),
                random_abilities: vec![],
            })
            .collect();
        let mut battle = Battle::with_options(
            BattleStart {
                players,
                encounter: Encounter {
                    enemies: vec![EnemyPiece {
                        id: 100,
                        kind,
                        position: start,
                    }],
                    royal_id: 100,
                    additional_royal_ids: vec![],
                },
            },
            BattleOptions::default(),
            &mut Rng::new(17),
        )
        .unwrap();
        battle.end_turn().unwrap();
        battle
    }

    fn ability(from: Position, id: ActiveAbilityId, targets: &[Position]) -> BattleAction {
        BattleAction::Ability(AbilityAction {
            from,
            id,
            targets: targets.to_vec(),
            copied_kind: None,
        })
    }

    #[test]
    fn swap_relocates_both_royals_and_preserves_piece_state() {
        let mut battle = battle(pieces::TELEPORTER, ORIGIN, &[]);
        battle.set_health(1, 5, 7);
        battle.set_health(100, 2, 4);
        battle
            .apply_battle_action(&ability(ORIGIN, ActiveAbilityId::PositionShift, &[ROYAL]))
            .unwrap();
        assert_eq!(battle.turn, PLAYER);
        assert_eq!(battle.piece_position(1).unwrap().0, ORIGIN);
        assert_eq!(battle.piece_position(100).unwrap().0, ROYAL);
        assert!(battle.is_royal_piece(1) && battle.is_royal_piece(100));
        assert_eq!(battle.stats(1).health, 5);
        assert_eq!(battle.stats(100).health, 2);
        assert!(
            matches!(battle.combat_events.last(), Some(CombatEvent::ActionResolved {
                relocations, ..
            }) if relocations == &[
                PieceRelocation { piece_id: 100, from: ORIGIN, to: ROYAL },
                PieceRelocation { piece_id: 1, from: ROYAL, to: ORIGIN }
            ])
        );
    }

    #[test]
    fn ghost_leaves_one_corpse_and_exchange_samples_without_replacement() {
        let pawns = [
            Position::new(0, 6),
            Position::new(2, 6),
            Position::new(4, 6),
        ];
        let mut battle = battle(pieces::PREGNANT_GHOST, ORIGIN, &pawns);
        let to = Position::new(4, 2);
        let movement = battle
            .battle_actions(ORIGIN)
            .unwrap()
            .into_iter()
            .find(|action| matches!(action, BattleAction::Move(_)) && action.destination() == to)
            .unwrap();
        battle.apply_battle_action(&movement).unwrap();
        assert_eq!(battle.corpse_cells(), [ORIGIN]);
        assert!(
            matches!(battle.combat_events.last(), Some(CombatEvent::ActionResolved {
            corpse_changes, ..
        }) if corpse_changes.len() == 1 && corpse_changes[0].change == CorpseChangeKind::Created)
        );
        battle.end_turn().unwrap();
        let action = ability(to, ActiveAbilityId::UnequalExchange, &[]);
        let candidate = battle
            .generated_battle_actions(to)
            .unwrap()
            .into_iter()
            .find(|candidate| candidate.action() == &action)
            .unwrap();
        for index in 0..3 {
            let mut next = candidate.project(None, None, index).unwrap();
            assert_eq!(next.take_search_random_arity(), Some(3));
            assert!(next.piece_position(2 + index as PieceId).is_none());
            assert!(next.corpse_cells().is_empty());
        }
        let mut replayed = battle.clone();
        battle.apply_battle_action(&action).unwrap();
        replayed.apply_battle_action(&action).unwrap();
        assert_eq!(battle.board.cells(), replayed.board.cells());
        assert_eq!(battle.combat_events, replayed.combat_events);
        assert!(battle.piece_position(1).is_some());
        assert!(
            matches!(battle.combat_events.last(), Some(CombatEvent::ActionResolved {
            targets, hits, corpse_changes, ..
        }) if targets.is_empty() && hits.len() == 1 && corpse_changes.len() == 1
            && corpse_changes[0].change == CorpseChangeKind::Consumed)
        );
    }

    #[test]
    fn vampire_uses_knight_reach_and_can_gain_health_above_its_starting_maximum() {
        let target = Position::new(5, 2);
        let mut battle = battle(pieces::VAMPIRE, ORIGIN, &[target]);
        battle.set_health(2, 3, 3);
        let action = ability(ORIGIN, ActiveAbilityId::Vampirism, &[target]);
        assert!(battle.battle_actions(ORIGIN).unwrap().contains(&action));
        battle.apply_battle_action(&action).unwrap();
        assert_eq!(battle.turn, PLAYER);
        assert_eq!(battle.stats(2).health, 1);
        assert_eq!(battle.stats(100).health, 5);
        assert_eq!(battle.stats(100).max_health, 5);
        assert!(
            matches!(battle.combat_events.last(), Some(CombatEvent::ActionResolved { hits, .. })
            if hits.iter().map(|hit| (hit.piece_id, hit.hp_before, hit.hp_after)).collect::<Vec<_>>()
                == [(2, 3, 1), (100, 3, 5)])
        );
    }

    #[test]
    fn whirlwind_preserves_the_royals_and_escort_requires_a_complete_ordered_pair() {
        let pawns = [
            Position::new(0, 6),
            Position::new(2, 6),
            Position::new(4, 6),
        ];
        let mut battle = battle(pieces::TYPHOON, ORIGIN, &pawns);
        let mut replayed = battle.clone();
        let action = ability(ORIGIN, ActiveAbilityId::Whirlwind, &[]);
        battle.apply_battle_action(&action).unwrap();
        replayed.apply_battle_action(&action).unwrap();
        assert_eq!(battle.board.cells(), replayed.board.cells());
        assert_eq!(battle.piece_position(100).unwrap().0, ORIGIN);
        assert_eq!(battle.piece_position(1).unwrap().0, ROYAL);
        assert!(pawns.iter().enumerate().any(|(i, at)| battle
            .piece_position(2 + i as PieceId)
            .unwrap()
            .0
            != *at));
        battle.end_turn().unwrap();
        let target = battle.piece_position(2).unwrap().0;
        let to = Position::new(3, 1);
        let before = battle.board.cells().to_vec();
        for invalid in [&[to, target][..], &[ROYAL, to][..], &[target][..]] {
            assert!(battle
                .apply_battle_action(&ability(ORIGIN, ActiveAbilityId::Escort, invalid))
                .is_err());
            assert_eq!(battle.board.cells(), &before);
        }
        battle
            .apply_battle_action(&ability(ORIGIN, ActiveAbilityId::Escort, &[target, to]))
            .unwrap();
        assert_eq!(battle.piece_position(2).unwrap().0, to);
    }

    #[test]
    fn the_hand_can_pull_and_force_remove_a_royal_and_ai_selects_it() {
        let mut battle = battle(pieces::THE_HAND, ORIGIN, &[]);
        battle.set_health(1, 20, 20);
        let to = Position::new(3, 1);
        battle
            .apply_battle_action(&ability(
                ORIGIN,
                ActiveAbilityId::SpaceErasure,
                &[ROYAL, to],
            ))
            .unwrap();
        assert_eq!(battle.piece_position(1).unwrap().0, to);
        battle.end_turn().unwrap();
        let selected = crate::ai::StandardTier::Elite
            .choose(&battle)
            .unwrap()
            .unwrap();
        assert_eq!(
            selected,
            ability(ORIGIN, ActiveAbilityId::Annihilation, &[])
        );
        battle.apply_battle_action(&selected).unwrap();
        assert!(matches!(
            battle.result,
            GameResult::Win { winner: ENEMY, .. }
        ));
        assert!(battle.piece_position(1).is_none());
        assert!(
            matches!(battle.combat_events.last(), Some(CombatEvent::ActionResolved {
            targets, removals, ..
        }) if targets.is_empty() && removals == &[PieceRemoval { at: to, piece_id: 1 }])
        );
    }
    #[test]
    fn annihilation_runs_defeat_reactions_after_the_batch() {
        let warehouse = Position::new(3, 1);
        let outside = Position::new(3, 2);
        let mut battle = battle(pieces::THE_HAND, ORIGIN, &[warehouse, outside]);
        let piece = battle.board.piece_at(warehouse).unwrap().unwrap();
        battle
            .board
            .set_piece(
                warehouse,
                Some(Piece {
                    kind: pieces::WAREHOUSE,
                    ..piece
                }),
            )
            .unwrap();
        battle
            .apply_battle_action(&ability(ORIGIN, ActiveAbilityId::Annihilation, &[]))
            .unwrap();
        assert!(battle.piece_position(2).is_none());
        assert!(battle.piece_position(3).is_none());
        assert!(
            matches!(battle.combat_events.last(), Some(CombatEvent::ActionResolved { removals, .. })
            if removals == &[PieceRemoval { at: warehouse, piece_id: 2 }, PieceRemoval { at: outside, piece_id: 3 }])
        );
    }
}
