//! shooting rules. The call sites retain their original ordering.
use super::*;

impl Battle {
    pub fn volley_shot_count(&self) -> usize {
        self.volley_shots().len()
    }
    pub(in crate::battle) fn volley_shots(&self) -> Vec<(Position, Piece, Position, Piece, u8)> {
        let mut shots = Vec::new();
        for (from, shooter) in self.living(PLAYER) {
            if !self.piece_catalog.is_infantry(shooter.kind) || !self.can_act(shooter) {
                continue;
            }
            for (to, target) in self.living(ENEMY) {
                if let Some(chance) = self.hit_chance(from, to) {
                    shots.push((from, shooter, to, target, chance));
                }
            }
        }
        shots
    }
    pub(in crate::battle) fn roll_shot(&mut self, chance: u8) -> bool {
        let roll = self.mechanics.rng.index(100);
        self.mechanics
            .search_shot_outcome
            .take()
            .unwrap_or(roll < usize::from(chance))
    }
    pub(crate) fn blast_cells(&self, at: Position, shape: BlastShape) -> Vec<Position> {
        let mut offsets = vec![(0, 0)];
        offsets.extend([(1, 0), (-1, 0), (0, 1), (0, -1)]);
        if matches!(shape, BlastShape::King | BlastShape::Nuclear) {
            offsets.extend([(1, 1), (1, -1), (-1, 1), (-1, -1)]);
        }
        if matches!(shape, BlastShape::Nuclear) {
            offsets.extend([
                (1, 2),
                (2, 1),
                (2, -1),
                (1, -2),
                (-1, -2),
                (-2, -1),
                (-2, 1),
                (-1, 2),
            ]);
        }
        offsets
            .into_iter()
            .map(|(dx, dy)| Position::new(at.file + dx, at.rank + dy))
            .filter(|&pos| self.board.contains_base(pos))
            .collect()
    }
    pub fn blast_preview(&self, kind: PieceType, center: Position) -> Vec<Position> {
        use crate::battle::active_abilities::ActiveAbilityEffect;
        let shape = self
            .piece_definition(kind)
            .and_then(|piece| {
                piece
                    .active_abilities_on_layer(piece.initial_layer)
                    .iter()
                    .find_map(|ability| match ability.effect {
                        ActiveAbilityEffect::SelfDestruct { shape, .. } => Some(shape),
                        _ => None,
                    })
            })
            .unwrap_or(BlastShape::Cross);
        self.blast_cells(center, shape)
    }
    pub fn shot_effect_preview(
        &self,
        kind: PieceType,
        from: Position,
        to: Position,
    ) -> (Vec<Position>, Vec<Vec<Position>>) {
        let actor = self
            .board
            .piece_at(from)
            .ok()
            .flatten()
            .filter(|p| p.kind == kind);
        actor
            .map_or_else(
                || self.piece_catalog.shot_profile(kind),
                |p| self.piece_shot_profile(p),
            )
            .map(|profile| self.shot_profile_effect_preview(profile, from, to))
            .unwrap_or_default()
    }
    pub(in crate::battle) fn shot_profile_effect_preview(
        &self,
        profile: ShotProfile,
        from: Position,
        to: Position,
    ) -> (Vec<Position>, Vec<Vec<Position>>) {
        match profile.impact {
            ShotImpact::Direct => (vec![], vec![]),
            ShotImpact::Blast(shape) => (self.blast_cells(to, shape), vec![]),
            ShotImpact::Penetration { offsets, .. } => {
                let paths = penetration_directions(from, to, offsets)
                    .into_iter()
                    .map(|(dx, dy)| {
                        (1..)
                            .map(|step| Position::new(to.file + dx * step, to.rank + dy * step))
                            .take_while(|&pos| self.board.contains_base(pos))
                            .collect()
                    })
                    .collect();
                (vec![], paths)
            }
        }
    }
    pub(in crate::battle) fn explode(
        &mut self,
        at: Position,
        shape: BlastShape,
        attacker: Piece,
        cell_effect: Option<(CellEffectId, &'static str)>,
        show_center: bool,
    ) -> Result<Vec<Position>, Error> {
        let cells = self.blast_cells(at, shape);
        for &pos in &cells {
            if let Some(piece) = self.board.piece_at(pos)? {
                if piece.owner == ENEMY && self.turn == PLAYER {
                    self.mechanics.killed_this_turn = true;
                }
                let cause = if self.capture_origin_or(CaptureCause::FollowUp).cause == CaptureCause::SelfDestruct {
                    CaptureCause::SelfDestruct
                } else {
                    CaptureCause::FollowUp
                };
                self.kill_at_by(pos, false, Some(attacker.id), CaptureOrigin::from_piece(cause, attacker))?;
            }
        }
        if let Some((id, _)) = cell_effect {
            let source = attacker.into();
            for &at in &cells {
                self.execute_effect(EffectCommand::ApplyCellEffect { at, id, source })?;
            }
        }
        let center = if show_center { square(at) } else { "시야 밖".into() };
        self.events.push(format!(
            "{} 폭발: {}칸 처리{}.",
            center,
            cells.len(),
            cell_effect.map_or("", |(_, description)| description)
        ));
        Ok(cells)
    }
    /// A reusable penetration path; empty cells do not consume probability.
    pub(in crate::battle) fn penetrate_paths(
        &mut self,
        start: Position,
        directions: &[(i32, i32)],
        initial: u8,
        decay: u8,
        target_owner: Option<PlayerId>,
        shooter: Piece,
    ) -> Result<Vec<Position>, Error> {
        let mut cells = Vec::new();
        for &direction in directions {
            cells.extend(self.penetrate(
                start,
                direction,
                initial,
                decay,
                target_owner,
                shooter,
            )?);
        }
        Ok(cells)
    }
    pub(in crate::battle) fn penetrate(
        &mut self,
        start: Position,
        direction: (i32, i32),
        initial: u8,
        decay: u8,
        target_owner: Option<PlayerId>,
        shooter: Piece,
    ) -> Result<Vec<Position>, Error> {
        let mut cells = Vec::new();
        let mut at = start;
        let mut successes = 0;
        loop {
            at = Position::new(at.file + direction.0, at.rank + direction.1);
            let chance = penetration_chance(initial, decay, successes);
            if !self.board.contains_base(at) || chance == 0 {
                break;
            }
            cells.push(at);
            let Some(victim) = self.board.piece_at(at)? else {
                continue;
            };
            if target_owner.is_some_and(|owner| owner != victim.owner) {
                continue;
            }
            let roll = self.mechanics.rng.index(100);
            let hit = self
                .mechanics
                .search_shot_outcome
                .take()
                .unwrap_or(roll < usize::from(chance));
            let hidden = self.record_action_events
                && self.is_stealth_enemy(victim)
                && self.fog_of_war().hides_piece(victim.id);
            let target = if hidden { "시야 밖".into() } else { square(at) };
            self.events.push(format!(
                "관통경로 {}: {}% {}.",
                target,
                chance,
                if hit { "명중" } else { "빗나감" }
            ));
            if !hit {
                break;
            }
            let origin = CaptureOrigin::from_piece(CaptureCause::FollowUp, shooter);
            if self.kill_at_by(at, false, Some(shooter.id), origin)? {
                self.record_kill(shooter, victim)?;
            }
            successes += 1;
        }
        Ok(cells)
    }
    pub fn use_drone_ability(&mut self, from: Position) -> Result<(), Error> {
        self.apply_battle_action(&BattleAction::Ability(AbilityAction {
            from,
            id: ActiveAbilityId::SelfDestruct,
            targets: vec![from],
            copied_kind: None,
        }))
    }

    pub fn hit_chance(&self, from: Position, to: Position) -> Option<u8> {
        let p = self.board.piece_at(from).ok().flatten()?;
        self.shot_hit_chance(from, to, self.piece_shot_profile(p)?)
    }
    pub(in crate::battle) fn shot_hit_chance(
        &self,
        from: Position,
        to: Position,
        profile: ShotProfile,
    ) -> Option<u8> {
        if !self.board.contains_base(from) || !self.board.contains_base(to) {
            return None;
        }
        let p = self.board.piece_at(from).ok().flatten()?;
        let entrenched = self.mechanics.entrenched_ready.contains(&p.id);
        let base_chance = profile.base_chance(
            &self.board,
            p,
            from,
            to,
            profile
                .movement_kind()
                .and_then(|kind| self.programs.get(&(kind, None))),
            p.owner == PLAYER && entrenched,
        )?;
        let bonus = self.relic_shot_bonus(p)
            + i32::from(*self.mechanics.aimed.get(&p.id).unwrap_or(&0))
            + if entrenched { 15 } else { 0 }
            + if self.mechanics.fire_data_sharing
                && self.mechanics.shared_target
                    == self.board.piece_at(to).ok().flatten().map(|p| p.id)
            {
                15
            } else {
                0
            };
        Some((i32::from(base_chance) + bonus).clamp(0, 100) as u8)
    }

    pub(in crate::battle) fn execute_shot(
        &mut self,
        actor: Piece,
        from: Position,
        to: Position,
        profile: ShotProfile,
    ) -> Result<ActionImpact, Error> {
        let victim = self
            .board
            .piece_at(to)?
            .filter(|target| target.owner != actor.owner && target.owner < 2)
            .ok_or(Error::IllegalAction)?;
        let chance = self
            .shot_hit_chance(from, to, profile)
            .ok_or(Error::IllegalAction)?;
        let mut penetration_bonus = 0;
        if actor.owner == PLAYER {
            let cost = profile.ammo_cost;
            if self.mechanics.ammo < cost {
                return Err(Error::IllegalAction);
            }
            self.mechanics.ammo -= cost;
            self.mechanics.pending_ammo -= cost as i32;
            *self.mechanics.shot_counts.entry(actor.id).or_default() += 1;
            self.mechanics.aimed.remove(&actor.id);
            penetration_bonus = self.mechanics.propellant.remove(&actor.id).unwrap_or(0);
            if self.mechanics.fire_data_sharing && self.mechanics.shared_target == Some(victim.id) {
                self.mechanics.shared_target = None;
            }
        }
        let impact = if self.roll_shot(chance) {
            self.events.push(format!(
                "{} 사격 명중 ({}%).",
                self.piece_name(actor.kind),
                chance
            ));
            self.resolve_shot_hit(actor, victim, from, to, profile.impact, penetration_bonus)?
        } else {
            self.events.push(format!(
                "{} 사격 빗나감 (명중률 {}%).",
                self.piece_name(actor.kind),
                chance
            ));
            ActionImpact::new(ActionResult::Miss)
        };
        self.sync_players();
        self.update_result(ResultReason::RoyalCaptured);
        Ok(impact)
    }

    fn resolve_shot_hit(
        &mut self,
        actor: Piece,
        victim: Piece,
        from: Position,
        to: Position,
        impact: ShotImpact,
        penetration_bonus: u8,
    ) -> Result<ActionImpact, Error> {
        if actor.owner == PLAYER {
            if self.mechanics.fire_data_sharing {
                self.mechanics.shared_target = Some(victim.id);
            }
            self.mechanics.shot_hits_this_turn =
                self.mechanics.shot_hits_this_turn.saturating_add(1);
            self.resolve_relic_event(RelicEvent::AlliedShotHit {
                count: self.mechanics.shot_hits_this_turn,
                shooter: actor.id,
            })?;
        }
        if self.consume_hit_ward(victim.id)? {
            self.combat_events.push(CombatEvent::StatusTriggered {
                piece_id: victim.id,
                at: to,
                status: StatusId::Ward,
            });
            self.events.push(format!(
                "가호: {}에게 명중한 사격을 한 번 막았습니다.",
                self.piece_name(victim.kind)
            ));
            return Ok(ActionImpact::new(ActionResult::Ward));
        }
        if actor.owner == PLAYER {
            self.resolve_relic_event(RelicEvent::UnblockedAlliedShotHit {
                shooter: actor.id,
                at: from,
            })?;
        }
        let cause = self.capture_origin_or(CaptureCause::Ability).cause;
        let origin = CaptureOrigin::from_piece(cause, actor);
        let mut health_after = 0;
        if !self.piece_catalog.has_boss_rules(victim.kind) {
            let damage = self.stats(actor.id).attack.max(0);
            let stats = self.stats_mut(victim.id);
            let before = stats.health;
            stats.health = before.saturating_sub(damage);
            health_after = self.resolve_piece_damage(victim, to, before, origin.id)?;
        }
        let leaves_corpse = impact == ShotImpact::Direct
            && self.status(victim.id).ingredient
            && !self.is_royal_piece(victim.id);
        if !self.boss_hit(victim, to, Some(actor.id), origin)?
            || self.board.piece_at(to)? != Some(victim)
            || !self.can_resolve_capture(to, victim, health_after, leaves_corpse && health_after <= 0, origin)?
        {
            return Ok(ActionImpact::new(ActionResult::Hit));
        }
        if leaves_corpse {
            self.make_corpse(to)?;
            self.record_capture(victim, to, origin)?;
            self.record_kill(actor, victim)?;
            if victim.owner == PLAYER && self.self_defense_target == Some(victim.id) {
                self.resolve_capture_retaliation(actor.id, victim)?;
            }
            return Ok(ActionImpact::new(ActionResult::Corpse));
        }

        let hide_blast_center = matches!(impact, ShotImpact::Blast(_))
            && self.record_action_events
            && self.is_stealth_enemy(victim)
            && self.fog_of_war().hides_piece(victim.id);
        self.board.set_piece(to, None)?;
        self.record_capture(victim, to, origin)?;
        self.boss_on_death(victim, to);
        self.record_kill(actor, victim)?;
        let area = match impact {
            ShotImpact::Direct => vec![],
            ShotImpact::Blast(shape) => self.explode(to, shape, actor, None, !hide_blast_center)?,
            ShotImpact::Penetration {
                initial,
                decay,
                offsets,
            } => self.penetrate_paths(
                to,
                &penetration_directions(from, to, offsets),
                initial.saturating_add(penetration_bonus).min(100),
                decay,
                None,
                actor,
            )?,
        };
        self.resolve_defeat_reaction(victim, to)?;
        if victim.owner == PLAYER && self.self_defense_target == Some(victim.id) {
            self.resolve_capture_retaliation(actor.id, victim)?;
        }
        Ok(ActionImpact {
            area,
            ..ActionImpact::new(ActionResult::Hit)
        })
    }
}

fn penetration_directions(from: Position, to: Position, offsets: &[i32]) -> Vec<(i32, i32)> {
    let direction = (
        (to.file - from.file).signum(),
        (to.rank - from.rank).signum(),
    );
    if direction == (0, 0) {
        return vec![];
    }
    offsets
        .iter()
        .map(|&offset| rotate45(direction, offset))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mortar_preview_and_resolved_attempt_share_the_profile() {
        let mut battle = Battle::sandbox().unwrap();
        let from = Position::new(3, 5);
        let target = Position::new(3, 2);
        battle
            .sandbox_place(1, pieces::MORTAR, PLAYER, from)
            .unwrap();
        battle
            .sandbox_place(2, pieces::PAWN, PLAYER, Position::new(3, 4))
            .unwrap();
        battle
            .sandbox_place(3, pieces::PAWN, ENEMY, target)
            .unwrap();
        battle.set_ammunition(2);
        battle.mechanics.aimed.insert(1, 7);

        let action = battle
            .ability_candidates(from)
            .unwrap()
            .into_iter()
            .find(|candidate| {
                candidate.id == ActiveAbilityId::Shoot && candidate.targets.contains(&target)
            })
            .unwrap()
            .action(vec![target]);
        let (chance, _, _) = battle.ability_preview(&action);
        assert_eq!(chance, Some(87));
        battle.force_search_shot(false);
        battle
            .apply_battle_action(&BattleAction::Ability(action))
            .unwrap();

        assert!(battle
            .events
            .iter()
            .any(|event| event.contains("사격 빗나감 (명중률 87%)")));
        assert!(matches!(
            battle.combat_events.last(),
            Some(CombatEvent::ActionResolved {
                action_id: ActionId::Ability(ActiveAbilityId::Shoot),
                actor_id: 1,
                targets,
                destination: Some(landed),
                result: ActionResult::Miss,
                area,
                ..
            }) if targets == &[(target, Some(3))] && *landed == from && area.is_empty()
        ));
        assert_eq!(battle.take_resource_effects().2, -2);
        assert_eq!(battle.piece_position(3).unwrap().0, target);
    }

    #[test]
    fn enemy_fallout_and_plague_keep_their_entry_and_turn_end_timing() {
        let mut battle = Battle::sandbox().unwrap();
        let center = Position::new(3, 3);
        let cart = Position::new(3, 7);
        let pawn = Position::new(3, 2);
        battle
            .sandbox_place(1, pieces::TACTICAL_NUKE_DRONE, ENEMY, center)
            .unwrap();
        battle.sandbox_drone_ability(center).unwrap();
        battle
            .sandbox_place(2, pieces::SLAUGHTER_CART, ENEMY, cart)
            .unwrap();
        battle.mechanics.statuses.entry(2).or_default().corpse_bags = 1;
        let throw = battle
            .sandbox_actions(cart)
            .unwrap()
            .into_iter()
            .find(|action| action.first.effect == Effect::Catch && action.first.take == center)
            .unwrap();
        battle.sandbox_apply_action(&throw).unwrap();

        assert_eq!(battle.fallout_remaining(center), 3);
        assert_eq!(battle.plague_cells(), vec![(center, 3)]);

        battle.sandbox_place(3, pieces::PAWN, ENEMY, pawn).unwrap();
        assert_eq!(battle.status(3).pest, 0);
        let enter = battle
            .sandbox_actions(pawn)
            .unwrap()
            .into_iter()
            .find(|action| action.first.move_to == center)
            .unwrap();
        battle.sandbox_apply_action(&enter).unwrap();
        assert!(battle.status(3).ingredient);
        assert_eq!(battle.status(3).pest, 3);

        battle.end_turn().unwrap();
        assert_eq!(battle.piece_position(3).unwrap().0, center);
        assert_eq!(battle.fallout_remaining(center), 3);
        assert_eq!(battle.plague_cells(), vec![(center, 3)]);
        battle.end_turn().unwrap();
        assert!(battle.piece_position(3).is_none());
        assert_eq!(battle.fallout_remaining(center), 2);
        assert_eq!(battle.plague_cells(), vec![(center, 2)]);

        battle.sandbox_progress_effects().unwrap();
        assert_eq!(battle.fallout_remaining(center), 1);
        assert_eq!(battle.plague_cells(), vec![(center, 1)]);
        battle.sandbox_progress_effects().unwrap();
        assert!(battle.fallout_cells().is_empty());
        assert!(battle.plague_cells().is_empty());
    }
}
