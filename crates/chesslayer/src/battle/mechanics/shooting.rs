//! shooting rules. The call sites retain their original ordering.
use super::*;

impl Battle {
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
            if self.board.piece_at(pos)?.is_some() {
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
    ) -> Result<(Vec<Position>, Vec<PenetrationRay>), Error> {
        let mut cells = Vec::new();
        let mut rays = Vec::new();
        for &direction in directions {
            let ray = self.penetrate(
                start,
                direction,
                initial,
                decay,
                target_owner,
                shooter,
            )?;
            cells.extend(ray.cells.iter().copied());
            rays.push(ray);
        }
        Ok((cells, rays))
    }
    pub(in crate::battle) fn penetrate(
        &mut self,
        start: Position,
        direction: (i32, i32),
        initial: u8,
        decay: u8,
        target_owner: Option<PlayerId>,
        shooter: Piece,
    ) -> Result<PenetrationRay, Error> {
        let mut cells = Vec::new();
        let mut contacts = Vec::new();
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
                contacts.push(PenetrationContact {
                    at,
                    piece_id: victim.id,
                    result: ActionResult::Miss,
                    removed: false,
                });
                break;
            }
            let had_ward = self.has_ward(victim.id);
            let origin = CaptureOrigin::from_piece(CaptureCause::FollowUp, shooter);
            let killed = self.kill_at_by(at, false, Some(shooter.id), origin)?;
            if killed {
                self.record_kill(shooter, victim)?;
            }
            let removed = self.piece_position(victim.id).is_none();
            let result = if !killed && had_ward && !self.has_ward(victim.id) {
                ActionResult::Ward
            } else {
                ActionResult::Hit
            };
            contacts.push(PenetrationContact {
                at,
                piece_id: victim.id,
                result,
                removed,
            });
            successes += 1;
        }
        Ok(PenetrationRay {
            direction,
            cells,
            contacts,
        })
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
        let base_chance = profile.base_chance(
            &self.board,
            p,
            from,
            to,
            profile
                .movement_kind()
                .and_then(|kind| self.programs.get(&(kind, None))),
            false,
        )?;
        let bonus = self.relic_shot_bonus(p);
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
        if actor.owner == PLAYER {
            *self.mechanics.shot_counts.entry(actor.id).or_default() += 1;
        }
        let impact = if self.roll_shot(chance) {
            self.events.push(format!(
                "{} 사격 명중 ({}%).",
                self.piece_name(actor.kind),
                chance
            ));
            self.resolve_shot_hit(actor, victim, from, to, profile.impact)?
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
    ) -> Result<ActionImpact, Error> {
        if actor.owner == PLAYER {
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
        let (area, penetration_rays) = match impact {
            ShotImpact::Direct => (vec![], vec![]),
            ShotImpact::Blast(shape) => (
                self.explode(to, shape, actor, None, !hide_blast_center)?,
                vec![],
            ),
            ShotImpact::Penetration {
                initial,
                decay,
                offsets,
            } => self.penetrate_paths(
                to,
                &penetration_directions(from, to, offsets),
                initial,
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
            penetration_rays,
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
        assert_eq!(chance, Some(80));
        battle.force_search_shot(false);
        battle
            .apply_battle_action(&BattleAction::Ability(action))
            .unwrap();

        assert!(battle
            .events
            .iter()
            .any(|event| event.contains("사격 빗나감 (명중률 80%)")));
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
        assert_eq!(battle.take_resource_effects(), 0);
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

    fn seed_for_shot_sequence(outcomes: &[(u8, bool)]) -> u32 {
        (0u32..100_000)
            .find(|&seed| {
                let mut rng = Rng::new(seed);
                outcomes
                    .iter()
                    .all(|&(chance, want)| (rng.index(100) < usize::from(chance)) == want)
            })
            .expect("find seed matching requested hit/miss sequence")
    }

    #[test]
    fn ap_tank_records_single_ray_chain_hits_and_miss_stop() {
        let mut battle = Battle::sandbox().unwrap();
        let from = Position::new(3, 6);
        let primary = Position::new(3, 4);
        let rear1 = Position::new(3, 3);
        let rear2 = Position::new(3, 2);
        let rear3 = Position::new(3, 1);
        battle
            .sandbox_place(1, pieces::AP_TANK, PLAYER, from)
            .unwrap();
        battle
            .sandbox_place(2, pieces::PAWN, ENEMY, primary)
            .unwrap();
        battle
            .sandbox_place(3, pieces::PAWN, ENEMY, rear1)
            .unwrap();
        battle
            .sandbox_place(4, pieces::PAWN, ENEMY, rear2)
            .unwrap();
        battle
            .sandbox_place(5, pieces::PAWN, ENEMY, rear3)
            .unwrap();

        // Primary 90% hit, 1st pen 80% hit, 2nd pen 60% hit, 3rd pen 40% miss.
        let seed = seed_for_shot_sequence(&[(90, true), (80, true), (60, true), (40, false)]);
        battle.mechanics.rng = Rng::new(seed);

        let action = battle
            .ability_candidates(from)
            .unwrap()
            .into_iter()
            .find(|c| c.id == ActiveAbilityId::Shoot && c.targets.contains(&primary))
            .unwrap()
            .action(vec![primary]);
        battle
            .apply_battle_action(&BattleAction::Ability(action))
            .unwrap();

        match battle.combat_events.last() {
            Some(CombatEvent::ActionResolved {
                action_id: ActionId::Ability(ActiveAbilityId::Shoot),
                effect_id,
                result,
                penetration_rays,
                ..
            }) => {
                assert_eq!(*effect_id, "penetrating_shot");
                assert_eq!(*result, ActionResult::Hit);
                assert_eq!(penetration_rays.len(), 1);
                let ray = &penetration_rays[0];
                assert_eq!(ray.direction, (0, -1));
                assert_eq!(ray.cells, vec![rear1, rear2, rear3]);
                assert_eq!(
                    ray.contacts,
                    vec![
                        PenetrationContact {
                            at: rear1,
                            piece_id: 3,
                            result: ActionResult::Hit,
                            removed: true,
                        },
                        PenetrationContact {
                            at: rear2,
                            piece_id: 4,
                            result: ActionResult::Hit,
                            removed: true,
                        },
                        PenetrationContact {
                            at: rear3,
                            piece_id: 5,
                            result: ActionResult::Miss,
                            removed: false,
                        },
                    ]
                );
            }
            other => panic!("expected ActionResolved, got {other:?}"),
        }
        assert!(battle.piece_position(2).is_none());
        assert!(battle.piece_position(3).is_none());
        assert!(battle.piece_position(4).is_none());
        assert_eq!(battle.piece_position(5).unwrap().0, rear3);
    }

    #[test]
    fn fragment_tank_records_three_independent_rays_and_contacts() {
        let mut battle = Battle::sandbox().unwrap();
        let from = Position::new(3, 6);
        let primary = Position::new(3, 4);
        // Straight (0, -1): hit at (3, 3), empty at (3, 2), hit at (3, 1)
        let s1 = Position::new(3, 3);
        let s_empty = Position::new(3, 2);
        let s2 = Position::new(3, 1);
        // Left 45° (-1, -1): hit at (2, 3), then (1, 2) empty, (0, 1) edge
        let l1 = Position::new(2, 3);
        // Right 45° (1, -1): miss stop at (4, 3); (5, 2) must stay untouched
        let r1 = Position::new(4, 3);
        let r2 = Position::new(5, 2);

        battle
            .sandbox_place(1, pieces::FRAGMENT_TANK, PLAYER, from)
            .unwrap();
        for (id, pos) in [
            (2, primary),
            (3, s1),
            (4, s2),
            (5, l1),
            (6, r1),
            (7, r2),
        ] {
            battle.sandbox_place(id, pieces::PAWN, ENEMY, pos).unwrap();
        }

        // Order: primary(90, true), straight s1(75, true), straight s2(50, true),
        //        left l1(75, true), right r1(75, false).
        let seed = seed_for_shot_sequence(&[
            (90, true),
            (75, true),
            (50, true),
            (75, true),
            (75, false),
        ]);
        battle.mechanics.rng = Rng::new(seed);

        let action = battle
            .ability_candidates(from)
            .unwrap()
            .into_iter()
            .find(|c| c.id == ActiveAbilityId::Shoot && c.targets.contains(&primary))
            .unwrap()
            .action(vec![primary]);
        battle
            .apply_battle_action(&BattleAction::Ability(action))
            .unwrap();

        match battle.combat_events.last() {
            Some(CombatEvent::ActionResolved {
                effect_id,
                penetration_rays,
                ..
            }) => {
                assert_eq!(*effect_id, "penetrating_shot");
                assert_eq!(penetration_rays.len(), 3);

                assert_eq!(penetration_rays[0].direction, (0, -1));
                assert_eq!(
                    penetration_rays[0].cells,
                    vec![s1, s_empty, s2, Position::new(3, 0)]
                );
                assert_eq!(
                    penetration_rays[0].contacts,
                    vec![
                        PenetrationContact {
                            at: s1,
                            piece_id: 3,
                            result: ActionResult::Hit,
                            removed: true,
                        },
                        PenetrationContact {
                            at: s2,
                            piece_id: 4,
                            result: ActionResult::Hit,
                            removed: true,
                        },
                    ]
                );

                assert_eq!(penetration_rays[1].direction, (-1, -1));
                assert_eq!(
                    penetration_rays[1].cells,
                    vec![l1, Position::new(1, 2), Position::new(0, 1)]
                );
                assert_eq!(
                    penetration_rays[1].contacts,
                    vec![PenetrationContact {
                        at: l1,
                        piece_id: 5,
                        result: ActionResult::Hit,
                        removed: true,
                    }]
                );

                assert_eq!(penetration_rays[2].direction, (1, -1));
                assert_eq!(penetration_rays[2].cells, vec![r1]);
                assert_eq!(
                    penetration_rays[2].contacts,
                    vec![PenetrationContact {
                        at: r1,
                        piece_id: 6,
                        result: ActionResult::Miss,
                        removed: false,
                    }]
                );
            }
            other => panic!("expected ActionResolved, got {other:?}"),
        }
        assert_eq!(battle.piece_position(6).unwrap().0, r1);
        assert_eq!(battle.piece_position(7).unwrap().0, r2);
    }

    #[test]
    fn penetrating_shot_primary_miss_or_ward_produces_no_rays() {
        for warded in [false, true] {
            let mut battle = Battle::sandbox().unwrap();
            let from = Position::new(3, 6);
            let primary = Position::new(3, 4);
            let rear = Position::new(3, 3);
            battle
                .sandbox_place(1, pieces::AP_TANK, PLAYER, from)
                .unwrap();
            battle
                .sandbox_place(2, pieces::PAWN, ENEMY, primary)
                .unwrap();
            battle
                .sandbox_place(3, pieces::PAWN, ENEMY, rear)
                .unwrap();
            if warded {
                battle.grant_setup_status(2, StatusId::Ward, 1);
            }
            battle.force_search_shot(warded);
            let action = battle
                .ability_candidates(from)
                .unwrap()
                .into_iter()
                .find(|c| c.id == ActiveAbilityId::Shoot && c.targets.contains(&primary))
                .unwrap()
                .action(vec![primary]);
            battle
                .apply_battle_action(&BattleAction::Ability(action))
                .unwrap();
            match battle.combat_events.last() {
                Some(CombatEvent::ActionResolved {
                    result,
                    penetration_rays,
                    ..
                }) => {
                    assert_eq!(
                        *result,
                        if warded {
                            ActionResult::Ward
                        } else {
                            ActionResult::Miss
                        }
                    );
                    assert!(penetration_rays.is_empty());
                }
                other => panic!("expected ActionResolved, got {other:?}"),
            }
        }
    }
}
