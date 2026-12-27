//! Movement-triggered relics share the normal capture and mana resolution.
use super::*;

impl Battle {
    pub(super) fn configure_frenzy(&mut self, added: &[Relic]) {
        if !added.contains(&Relic::VanguardFrenzy) {
            return;
        }
        let mut pawns: Vec<_> = self
            .living(PLAYER)
            .into_iter()
            .filter(|(_, piece)| self.relic_pawn(piece.kind))
            .map(|(_, piece)| piece.id)
            .collect();
        if pawns.len() > 3 {
            self.mechanics.rng.shuffle(&mut pawns);
        }
        self.mechanics.relic_state.frenzy = pawns.into_iter().take(3).map(|id| (id, 0)).collect();
    }

    pub(in crate::battle) fn record_ambush_path(
        &mut self,
        enemy: Piece,
        action: &DefaultAction,
        to: Position,
    ) {
        if !self.mechanics.relics.contains(&Relic::IrregularAmbush) {
            return;
        }
        let from = action.first.from;
        if from == to {
            return;
        }
        let (dx, dy) = (to.file - from.file, to.rank - from.rank);
        let length = dx.abs() + dy.abs();
        if length < 2
            || (dx != 0 && dy != 0)
            || action.first.effect == Effect::Shift
            || !action.continuation.is_empty()
            || !self
                .board
                .piece_at(to)
                .is_ok_and(|p| p.is_some_and(|p| p.id == enemy.id))
        {
            return;
        }
        // A reflected route can have aligned endpoints despite turning along the way.
        let mut previous = from;
        for &point in action.route.iter().flatten() {
            let x = (point.file - previous.file).signum();
            let y = (point.rank - previous.rank).signum();
            if (x != 0 && x != dx.signum()) || (y != 0 && y != dy.signum()) {
                return;
            }
            previous = point;
        }
        if !self
            .living(PLAYER)
            .iter()
            .any(|(at, _)| (at.file - to.file).abs() + (at.rank - to.rank).abs() == 1)
        {
            return;
        }
        let path = (1..length)
            .map(|i| {
                battle_cell(Position::new(
                    from.file + i * dx.signum(),
                    from.rank + i * dy.signum(),
                )) as u8
            })
            .collect();
        self.mechanics
            .relic_state
            .ambush_paths
            .insert(enemy.id, path);
    }

    /// A quiet landing stays available. Its capture variant goes through the same
    /// initiative, disarm, hunger, cost and action validation as a native capture.
    pub(in crate::battle) fn add_ambush_actions(
        &self,
        piece: Piece,
        actions: &mut Vec<DefaultAction>,
    ) {
        let paths = &self.mechanics.relic_state.ambush_paths;
        if paths.is_empty()
            || self.turn != PLAYER
            || piece.owner != PLAYER
            || self.relic_pawn(piece.kind)
        {
            return;
        }
        let ordinary = actions.len();
        for (&id, path) in paths {
            let Some((at, victim)) = self.piece_position(id) else {
                continue;
            };
            if victim.owner != ENEMY {
                continue;
            }
            for i in 0..ordinary {
                let landing = actions[i].steps().last().unwrap();
                if !matches!(landing.effect, Effect::Move | Effect::TakeMove)
                    || !path.contains(&(battle_cell(landing.move_to) as u8))
                    || !self
                        .board
                        .piece_at(landing.move_to)
                        .is_ok_and(|p| p.is_none())
                {
                    continue;
                }
                let mut variant = actions[i].clone();
                let last = variant
                    .continuation
                    .last_mut()
                    .unwrap_or(&mut variant.first);
                last.effect = Effect::TakeJump;
                last.take = at;
                let action = BattleAction::Move(variant);
                let mut projected = self.clone();
                if projected.apply_battle_action_unchecked(&action).is_ok()
                    && projected.relic_royal_safe()
                {
                    let BattleAction::Move(variant) = action else {
                        unreachable!()
                    };
                    actions.push(variant);
                }
            }
        }
    }

    pub(crate) fn ambush_victim(&self, action: &DefaultAction) -> Option<Position> {
        let paths = &self.mechanics.relic_state.ambush_paths;
        if paths.is_empty() || self.turn != PLAYER {
            return None;
        }
        let step = action.steps().last()?;
        if step.effect != Effect::TakeJump {
            return None;
        }
        let actor = self.board.piece_at(action.first.from).ok()??;
        let target = self.board.piece_at(step.take).ok()??;
        (actor.owner == PLAYER
            && !self.relic_pawn(actor.kind)
            && target.owner == ENEMY
            && paths
                .get(&target.id)?
                .contains(&(battle_cell(step.move_to) as u8)))
        .then_some(step.take)
    }

    fn movement_kills(&self, id: PieceId, before: usize) -> impl Iterator<Item = PieceId> + '_ {
        self.capture_records[before..]
            .iter()
            .filter(move |capture| {
                capture.captor_id == Some(id)
                    && capture.victim_owner == ENEMY
                    && capture.cause == CaptureCause::Movement
            })
            .map(|capture| capture.victim_id)
    }

    pub(in crate::battle) fn refund_ambush(
        &mut self,
        actor: PieceId,
        target: PieceId,
        before: usize,
        spent: u32,
    ) {
        if self.movement_kills(actor, before).any(|id| id == target) {
            self.recover_mana(ManaRecovery::Add(spent.div_ceil(2)));
        }
    }

    pub(in crate::battle) fn resolve_frenzy_move(&mut self, id: PieceId, before: usize) {
        let Some(used) = self.mechanics.relic_state.frenzy.remove(&id) else {
            return;
        };
        let kills = self.movement_kills(id, before).count();
        if kills == 0 {
            return;
        }
        let state = &mut self.mechanics.relic_state;
        if used > 0 || kills >= 2 {
            state.frenzy_awarded.insert(id);
        }
        if used < 2 {
            state.frenzy.insert(id, used + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(battle: &mut Battle, id: PieceId, x: i32, y: i32) {
        let from = battle.piece_position(id).unwrap().0;
        let action = battle
            .legal_actions(from)
            .unwrap()
            .into_iter()
            .find(|a| a.first.move_to == Position::new(x, y) && battle.ambush_victim(a).is_none())
            .unwrap();
        battle.apply_piece_action(&action).unwrap();
    }

    #[test]
    fn ambush_preserves_the_quiet_move_and_refunds_only_a_confirmed_kill() {
        let mut battle = expedition(
            &[(KING, 7, 7), (ROOK, 2, 6), (PAWN, 3, 4), (PAWN, 5, 3)],
            &[(KING, 0, 0), (ROOK, 0, 3)],
            &[Relic::IrregularAmbush],
        );
        battle.end_turn().unwrap();
        play(&mut battle, 101, 4, 3);
        assert_eq!(
            battle.mechanics.relic_state.ambush_paths[&101],
            [25, 26, 27]
        );
        let moves = battle.legal_actions(Position::new(2, 6)).unwrap();
        let capture = moves
            .iter()
            .find(|a| battle.ambush_victim(a).is_some())
            .unwrap();
        assert_eq!(capture.first.move_to, Position::new(2, 3));
        assert!(
            moves
                .iter()
                .any(|a| a.first.move_to == capture.first.move_to
                    && battle.ambush_victim(a).is_none())
        );
        assert!(battle
            .legal_actions(Position::new(3, 4))
            .unwrap()
            .iter()
            .all(|a| a.first.effect != Effect::TakeJump));

        let mut failed = battle.clone();
        failed.wards.insert(101);
        failed.apply_piece_action(capture).unwrap();
        assert!(failed.piece_position(101).is_some());
        assert_eq!(failed.mana(), Some(1));
        failed.end_turn().unwrap();
        assert!(failed.mechanics.relic_state.ambush_paths.is_empty());

        let mut restored = round_trip(&battle);
        battle.apply_piece_action(capture).unwrap();
        restored.apply_piece_action(capture).unwrap();
        assert_eq!(battle.export_state(), restored.export_state());
        assert!(battle.piece_position(101).is_none());
        assert_eq!(battle.piece_position(2).unwrap().0, Position::new(2, 3));
        assert_eq!(battle.mana(), Some(3));
    }

    #[test]
    fn crossing_paths_offer_both_victims_until_they_are_relocated() {
        let mut battle = expedition(
            &[(KING, 7, 7), (KNIGHT, 4, 5), (PAWN, 6, 3), (PAWN, 3, 6)],
            &[(KING, 0, 0), (ROOK, 0, 3), (ROOK, 3, 0)],
            &[Relic::IrregularAmbush],
        );
        battle.mechanics.enemy_actions = 2;
        battle.end_turn().unwrap();
        play(&mut battle, 101, 5, 3);
        play(&mut battle, 102, 3, 5);
        let victims = |battle: &Battle| {
            battle
                .legal_actions(Position::new(4, 5))
                .unwrap()
                .iter()
                .filter(|a| a.first.move_to == Position::new(3, 3))
                .filter_map(|a| battle.ambush_victim(a))
                .collect::<Vec<_>>()
        };
        assert_eq!(victims(&battle), [Position::new(5, 3), Position::new(3, 5)]);
        battle
            .relocate_for_effect(101, Position::new(5, 4))
            .unwrap();
        assert_eq!(victims(&battle), [Position::new(3, 5)]);
    }

    #[test]
    fn ambush_cannot_uncover_an_attack_on_the_royal() {
        let mut battle = expedition(
            &[(KING, 7, 7), (ROOK, 5, 7), (PAWN, 6, 3)],
            &[(KING, 0, 0), (ROOK, 2, 2), (ROOK, 0, 7)],
            &[Relic::IrregularAmbush],
        );
        battle.end_turn().unwrap();
        play(&mut battle, 101, 6, 2);
        assert!(battle.mechanics.relic_state.ambush_paths.contains_key(&101));
        let moves = battle.legal_actions(Position::new(5, 7)).unwrap();
        assert!(moves.iter().any(|a| a.first.move_to == Position::new(5, 2)));
        assert!(moves.iter().all(|a| a.first.effect != Effect::TakeJump));
    }

    #[test]
    fn frenzy_grants_two_free_moves_and_pays_once_per_chain_across_saves() {
        let mut battle = expedition(
            &[(KING, 7, 7), (PAWN, 2, 6), (PAWN, 6, 6)],
            &[
                (KING, 0, 0),
                (PAWN, 3, 5),
                (PAWN, 4, 4),
                (PAWN, 5, 3),
                (PAWN, 5, 5),
                (PAWN, 6, 4),
            ],
            &[Relic::VanguardFrenzy],
        );
        battle.set_mana(1).unwrap();
        play(&mut battle, 2, 3, 5);
        assert_eq!(battle.mana(), Some(0));
        assert_eq!(battle.relic_victory_gold(10), 10);
        let mut restored = round_trip(&battle);
        play(&mut battle, 2, 4, 4);
        play(&mut restored, 2, 4, 4);
        assert_eq!(battle.export_state(), restored.export_state());
        assert_eq!(battle.relic_victory_gold(10), 15);
        let mut restored = round_trip(&battle);
        play(&mut battle, 2, 5, 3);
        play(&mut restored, 2, 5, 3);
        assert_eq!(battle.export_state(), restored.export_state());
        assert_eq!(battle.mana(), Some(0));
        assert_eq!(battle.relic_victory_gold(10), 15);
        assert!(!battle.mechanics.relic_state.frenzy.contains_key(&2));
        assert!(battle
            .legal_actions(Position::new(5, 3))
            .unwrap()
            .is_empty());
        battle.set_mana(1).unwrap();
        play(&mut battle, 3, 5, 5);
        play(&mut battle, 3, 6, 4);
        assert_eq!(battle.relic_victory_gold(10), 20);
    }

    #[test]
    fn frenzy_draw_is_seeded_and_expires_on_quiet_move_or_end_of_chain_turn() {
        let draw = || {
            expedition(
                &[
                    (KING, 7, 7),
                    (PAWN, 0, 6),
                    (PAWN, 1, 6),
                    (PAWN, 2, 6),
                    (PAWN, 3, 6),
                ],
                &[(KING, 0, 0)],
                &[Relic::VanguardFrenzy],
            )
            .mechanics
            .relic_state
            .frenzy
        };
        let marks = draw();
        assert_eq!(marks.len(), 3);
        assert_eq!(marks, draw());
        let mut battle = expedition(
            &[(KING, 7, 7), (PAWN, 2, 6), (PAWN, 6, 6), (PAWN, 0, 6)],
            &[(KING, 0, 0), (PAWN, 3, 5)],
            &[Relic::VanguardFrenzy],
        );
        play(&mut battle, 2, 3, 5);
        play(&mut battle, 3, 6, 5);
        assert!(!battle.mechanics.relic_state.frenzy.contains_key(&3));
        battle.end_turn().unwrap();
        assert_eq!(battle.mechanics.relic_state.frenzy, [(4, 0)].into());
    }
}
