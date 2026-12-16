use crate::battle::*;

#[derive(Clone, Debug, Hash)]
pub struct BossState {
    pub hp: i32,
    pub max_health: i32,
    pub ammo: u8,
    pub hook: Option<PieceId>,
    pub movement_used: bool,
    pub special_used: bool,
}

// The dictator definition owns its state factory and staged-board reactions.
use pieces::tribal_dictator::{death_near_boss, hit_boss};

impl Battle {
    pub fn boss(&self) -> Option<&BossState> {
        self.boss_state(self.boss_id)
    }

    pub(in crate::battle) fn initialize_boss_piece(&mut self, piece: Piece) {
        let initialize = self.piece_definition(piece.kind).and_then(|definition| definition.boss);
        if let Some(initialize) = initialize {
            if !self.bosses.contains_key(&piece.id) {
                let state = initialize();
                self.set_health(piece.id, state.hp, state.max_health);
                self.bosses.insert(piece.id, state);
            }
        } else if self.bosses.remove(&piece.id).is_some() {
            self.absorbed.remove(&piece.id);
        }
    }

    pub(crate) fn boss_state(&self, id: PieceId) -> Option<&BossState> {
        self.bosses.get(&id)
    }

    pub fn boss_battle_action_candidates(&self) -> Vec<BattleAction> {
        self.piece_position(self.boss_id)
            .filter(|(_, p)| self.piece_catalog.has_boss_rules(p.kind))
            .and_then(|(at, _)| self.battle_actions_from(at, false).ok())
            .unwrap_or_default()
    }

    /// Classify the intended move, so a ward or failed attack still consumes that slot.
    pub(crate) fn boss_battle_action_is_movement(action: &BattleAction) -> bool {
        match action {
            BattleAction::Move(action) => Self::boss_action_is_movement(action),
            BattleAction::Ability(action) => action.moves_on_board(),
        }
    }

    pub(crate) fn boss_action_is_movement(action: &DefaultAction) -> bool {
        action.steps().any(|step| step.move_to != step.from)
    }

    pub(in crate::battle) fn is_boss_actor(&self, piece: Piece) -> bool {
        self.bosses.contains_key(&piece.id) && self.piece_catalog.has_boss_rules(piece.kind)
    }

    pub(in crate::battle) fn boss_slot_available(&self, id: PieceId, movement: bool) -> bool {
        self.bosses.get(&id).is_some_and(|boss| {
            if movement {
                !boss.movement_used
            } else {
                !boss.special_used
            }
        })
    }

    pub(in crate::battle) fn spend_boss_slot(&mut self, id: PieceId, movement: bool) {
        if let Some(boss) = self.bosses.get_mut(&id) {
            if movement {
                boss.movement_used = true;
            } else {
                boss.special_used = true;
            }
        }
    }

    pub(in crate::battle) fn boss_actions_spent(&self, id: PieceId) -> bool {
        self.bosses.get(&id)
            .is_some_and(|boss| boss.movement_used && boss.special_used)
    }

    pub fn forfeit_boss_battle_action(&mut self, action: &BattleAction) -> Result<(), Error> {
        self.forfeit_enemy_action(Some(Self::boss_battle_action_is_movement(action)))
    }

    pub fn boss_copied_hit_chance(
        &self,
        kind: PieceType,
        from: Position,
        to: Position,
    ) -> Option<u8> {
        let mut proxy = self.clone();
        let piece = proxy.board.piece_at(from).ok().flatten()?;
        if !self.is_boss_actor(piece) {
            return None;
        }
        proxy
            .board
            .set_piece(from, Some(Piece { kind, ..piece }))
            .ok()?;
        proxy.hit_chance(from, to)
    }

    pub(in crate::battle) fn boss_copied_movement_actions(
        &self,
        kind: PieceType,
        from: Position,
    ) -> Result<Vec<DefaultAction>, Error> {
        let mut proxy = self.clone();
        let piece = proxy.board.piece_at(from)?.ok_or(Error::IllegalAction)?;
        proxy.board.set_piece(from, Some(Piece { kind, ..piece }))?;
        proxy.piece_actions(kind, from)
    }

    fn boss_shot_directions(at: Position, toward: Position) -> Option<[(i32, i32); 3]> {
        let directions = [
            (0, -1),
            (1, -1),
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
        ];
        let direction = (toward.file - at.file, toward.rank - at.rank);
        let center = directions.iter().position(|&v| v == direction)?;
        Some(
            [-1isize, 0, 1]
                .map(|offset| directions[(center as isize + offset).rem_euclid(8) as usize]),
        )
    }

    fn boss_shot_ray(&self, from: Position, direction: (i32, i32), range: i32) -> ShotgunRay {
        let mut cells = vec![];
        for distance in 1..=range {
            let at = Position::new(
                from.file + direction.0 * distance,
                from.rank + direction.1 * distance,
            );
            if !self.board.contains_base(at) {
                break;
            }
            cells.push(at);
            if self.board.piece_at(at).ok().flatten().is_some() {
                break;
            }
        }
        ShotgunRay { direction, cells }
    }

    pub fn boss_shot_area(&self, action: &DefaultAction) -> (Vec<Position>, Vec<Position>) {
        if action.first.transition.as_deref() != Some("boss_shot") {
            return (vec![], vec![]);
        }
        self.boss_shot_area_toward(action.first.from, action.first.take)
    }

    pub fn boss_battle_shot_area(&self, action: &BattleAction) -> (Vec<Position>, Vec<Position>) {
        if !matches!(action, BattleAction::Ability(action) if action.id == ActiveAbilityId::BossShot)
        {
            return (vec![], vec![]);
        }
        self.boss_shot_area_toward(action.from(), action.target())
    }

    fn boss_shot_area_toward(
        &self,
        from: Position,
        toward: Position,
    ) -> (Vec<Position>, Vec<Position>) {
        let profile = self
            .board.piece_at(from).ok().flatten()
            .and_then(|piece| self.piece_shot_profile(piece));
        let Some((directions, profile)) = Self::boss_shot_directions(from, toward).zip(profile)
        else {
            return (vec![], vec![]);
        };
        let mut area = vec![];
        let mut targets = vec![];
        for direction in directions {
            let ray = self.boss_shot_ray(from, direction, profile.max_range);
            if let Some(&at) = ray.cells.last() {
                if self.board.piece_at(at).ok().flatten().is_some() {
                    targets.push(at);
                }
            }
            area.extend(ray.cells);
        }
        (area, targets)
    }

    pub(in crate::battle) fn boss_hit(&mut self, victim: Piece, at: Position, attacker: Option<PieceId>, origin: CaptureOrigin) -> Result<bool, Error> {
        if !self.bosses.contains_key(&victim.id) {
            return Ok(true);
        }
        let damage = attacker.map(|id| self.stats(id).attack).unwrap_or(1);
        self.damage_boss(victim, at, attacker, damage, origin)
    }

    pub(in crate::battle) fn damage_boss(&mut self, victim: Piece, at: Position, attacker: Option<PieceId>, damage: i32, origin: CaptureOrigin) -> Result<bool, Error> {
        let before = self.stats(victim.id).health;
        let Some(state) = self.bosses.get_mut(&victim.id) else {
            return Ok(true);
        };
        hit_boss(state, &mut self.events, &self.board, victim, attacker, damage);
        Ok(self.resolve_piece_damage(victim, at, before, origin.id)? <= 0)
    }

    pub(in crate::battle) fn boss_on_death(&mut self, victim: Piece, at: Position) {
        for (&id, state) in &mut self.bosses {
            death_near_boss(state, &mut self.absorbed, &mut self.events, id, &self.board, victim, at);
        }
    }

    pub(in crate::battle) fn boss_copied_action(&mut self, action: &DefaultAction, movement: &mut MoveResolution) -> Result<bool, Error> {
        let Some((kind, original)) = action
            .first
            .transition
            .as_deref()
            .and_then(|tag| tag.strip_prefix("boss_copy:"))
            .and_then(|tag| tag.split_once(':'))
        else {
            return Ok(false);
        };
        let kind = kind
            .parse::<PieceType>()
            .map_err(|_| Error::IllegalAction)?;
        let from = action.first.from;
        let Some(piece) = self.board.piece_at(from)? else {
            return Err(Error::IllegalAction);
        };
        if !self.is_boss_actor(piece) || !self.absorbed.get(&piece.id).is_some_and(|kinds| kinds.contains(&kind)) {
            return Err(Error::IllegalAction);
        }
        let mut copied = action.clone();
        copied.first.transition = (!original.is_empty()).then(|| original.to_string());
        *movement = self.with_copied_kind(from, piece, kind, |battle, _| {
            battle.apply_effect(&copied, ActionSource::PieceMove)
        })?;
        Ok(true)
    }

    pub(in crate::battle) fn with_copied_kind<T>(
        &mut self,
        from: Position,
        actor: Piece,
        kind: PieceType,
        apply: impl FnOnce(&mut Self, Piece) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let effective_actor = Piece { kind, ..actor };
        self.board.set_piece(from, Some(effective_actor))?;
        let original = self.copied_piece_kind.replace((actor.id, actor.kind));
        let result = apply(self, effective_actor);
        self.copied_piece_kind = original;
        if let Some((at, current)) = self.piece_position(actor.id) {
            self.board.set_piece(
                at,
                Some(Piece {
                    kind: actor.kind,
                    ..current
                }),
            )?;
        }
        result
    }

    pub(in crate::battle) fn boss_pull_hooks(&mut self) -> Result<(), Error> {
        let ids: Vec<_> = self.bosses.keys().copied().collect();
        for boss_id in ids {
            let Some((at, piece)) = self.piece_position(boss_id).filter(|(_, p)| p.owner == self.turn) else {
                continue;
            };
            if let Some(id) = self.bosses.get_mut(&boss_id).and_then(|b| b.hook.take()) {
                self.boss_pull_hook(piece, at, id)?;
            }
        }
        Ok(())
    }

    fn boss_pull_hook(&mut self, boss: Piece, boss_at: Position, id: PieceId) -> Result<(), Error> {
        let Some((target_at, target)) = self.piece_position(id) else {
            return Ok(());
        };
        if !self.board.contains_base(target_at) {
            return Ok(());
        }
        let mut empty = [
            (0, -1),
            (1, -1),
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
        ]
        .into_iter()
        .map(|(dx, dy)| Position::new(boss_at.file + dx, boss_at.rank + dy))
        .filter(|&p| self.board.contains_base(p) && self.board.piece_at(p).ok().flatten().is_none())
        .collect::<Vec<_>>();
        let direction = -i32::from(self.board.direction(boss.owner)?);
        empty.sort_by_key(|p| {
            (
                (p.file - target_at.file)
                    .abs()
                    .max((p.rank - target_at.rank).abs()),
                direction * p.rank,
                direction * p.file,
            )
        });
        if let Some(to) = empty.first().copied() {
            let moves = &[(target_at, to)];
            self.relocate_pieces_with_cell_effects(moves)?;
            self.sync_players();
            self.combat_events.push(CombatEvent::ChainPull {
                boss_id: boss.id,
                boss_at,
                piece_id: id,
                from: target_at,
                to,
            });
            self.events.push(format!(
                "갈고리 반격: {}을 {}에서 {}로 끌어왔습니다.",
                self.piece_name(target.kind),
                square(target_at),
                square(to)
            ));
        } else {
            self.events
                .push("갈고리 반격: 독재자 주변에 빈칸이 없어 끌어오지 못했습니다.".into());
        }
        Ok(())
    }

    pub(in crate::battle) fn reload_boss(&mut self, id: PieceId) -> Result<(), Error> {
        let boss = self.bosses.get_mut(&id).ok_or(Error::IllegalAction)?;
        boss.ammo = pieces::tribal_dictator::MAGAZINE;
        self.events.push("부족의 독재자: 샷건 재장전 · 2/2.".into());
        Ok(())
    }

    pub(in crate::battle) fn fire_boss_shot(
        &mut self,
        actor: Piece,
        at: Position,
        toward: Position,
        profile: ShotProfile,
    ) -> Result<(), Error> {
        let directions = Self::boss_shot_directions(at, toward).ok_or(Error::IllegalAction)?;
        let boss = self.bosses.get_mut(&actor.id).ok_or(Error::IllegalAction)?;
        let cost = u8::try_from(profile.ammo_cost).map_err(|_| Error::IllegalAction)?;
        boss.ammo = boss.ammo.checked_sub(cost).ok_or(Error::IllegalAction)?;
        self.events.push(format!(
            "부족의 독재자: 3갈래 샷건 발사 · 탄약 {}/2.",
            boss.ammo
        ));
        let mut rays = vec![];
        let mut hits = vec![];
        let mut triggered_wards = vec![];
        for direction in directions {
            // Resolve against the board at this ray's firing time. Earlier rays
            // can trigger explosions which remove a later ray's first blocker.
            let ray = self.boss_shot_ray(at, direction, profile.max_range);
            if let Some(&target) = ray.cells.last() {
                if let Some(victim) = self.board.piece_at(target)? {
                    let chance = self.shot_hit_chance(at, target, profile).unwrap_or(0);
                    let hit = self.mechanics.boss_shot_hit(chance);
                    self.events.push(format!(
                        "샷건 {} · {}% · {}.",
                        square(target),
                        chance,
                        if hit { "명중" } else { "빗나감" }
                    ));
                    let mut result = ShotgunResult::Miss;
                    if hit {
                        if self.consume_hit_ward(victim.id)? {
                            result = ShotgunResult::Ward;
                            triggered_wards.push((victim.id, target));
                            self.events.push(format!(
                                "가호: {}에게 명중한 사격을 막았습니다.",
                                self.piece_name(victim.kind)
                            ));
                        } else {
                            let damage = self.stats(actor.id).attack.max(0);
                            let before = self.stats(victim.id).health;
                            let origin = CaptureOrigin::from_piece(self.capture_origin_or(CaptureCause::Ability).cause, actor);
                            let health = if self.bosses.contains_key(&victim.id) {
                                self.damage_boss(victim, target, Some(actor.id), damage, origin)?;
                                self.stats(victim.id).health
                            } else {
                                self.stats_mut(victim.id).health = before.saturating_sub(damage);
                                self.resolve_piece_damage(victim, target, before, Some(actor.id))?
                            };
                            if (health <= 0 || victim.kind == pieces::CORPSE)
                                && self.board.piece_at(target)? == Some(victim)
                            {
                                let cause = self.capture_origin_or(CaptureCause::Ability).cause;
                                let origin = CaptureOrigin::from_piece(cause, actor);
                                self.kill_at_by(target, false, None, origin)?;
                            }
                            result = if victim.kind != pieces::CORPSE
                                && self
                                    .piece_position(victim.id)
                                    .is_some_and(|(_, piece)| piece.kind == pieces::CORPSE)
                            {
                                ShotgunResult::Corpse
                            } else {
                                ShotgunResult::Hit
                            };
                            if self.piece_position(victim.id).is_none() {
                                self.record_kill(actor, victim)?;
                            }
                        }
                    }
                    hits.push(ShotgunHit {
                        at: target,
                        piece_id: victim.id,
                        result,
                    });
                }
            }
            rays.push(ray);
        }
        self.combat_events.push(CombatEvent::Shotgun {
            actor_id: actor.id,
            from: at,
            toward,
            rays,
            hits,
        });
        for (piece_id, at) in triggered_wards {
            self.combat_events.push(CombatEvent::StatusTriggered {
                piece_id,
                at,
                status: StatusId::Ward,
            });
        }
        self.sync_players();
        self.update_result(ResultReason::RoyalCaptured);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(file: i32, rank: i32) -> Position {
        Position::new(file, rank)
    }
    fn player(id: PieceId, kind: PieceType, at: Position) -> PlayerPiece {
        PlayerPiece {
            id,
            kind,
            origin: at,
            position: Some(at),
            moved: false,
            upgrades: vec![],
            persistent: BTreeMap::new(),
        }
    }
    fn battle(extra_players: Vec<PlayerPiece>, extra_enemies: Vec<EnemyPiece>) -> Battle {
        let mut players = vec![player(1, pieces::KING, p(7, 7))];
        players.extend(extra_players);
        let mut enemies = vec![EnemyPiece {
            id: 100,
            kind: pieces::TRIBAL_DICTATOR,
            position: p(4, 4),
        }];
        enemies.extend(extra_enemies);
        Battle::new(BattleStart {
            players,
            encounter: Encounter {
                enemies,
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        })
        .unwrap()
    }

    fn action_to(battle: &Battle, from: Position, to: Position) -> DefaultAction {
        battle
            .legal_actions(from)
            .unwrap()
            .into_iter()
            .find(|action| action.steps().last().unwrap().move_to == to)
            .unwrap()
    }

    fn shotgun(battle: &Battle, from: Position, toward: Position) -> DefaultAction {
        battle
            .legal_actions(from)
            .unwrap()
            .into_iter()
            .find(|action| {
                action.first.transition.as_deref() == Some("boss_shot")
                    && action.first.take == toward
            })
            .unwrap()
    }

    #[test]
    fn boss_moves_then_fires_from_new_square_and_resets_next_turn() {
        let mut battle = battle(vec![player(2, pieces::PAWN, p(3, 2))], vec![]);
        battle.end_turn().unwrap();
        assert_eq!(battle.actions_left, 2);
        let movement = action_to(&battle, p(4, 4), p(3, 3));
        battle.apply_piece_action(&movement).unwrap();
        assert_eq!(battle.turn, ENEMY);
        assert_eq!(battle.actions_left, 1);
        assert!(battle.boss().unwrap().movement_used);
        assert!(!battle.boss().unwrap().special_used);
        assert!(battle
            .legal_actions(p(3, 3))
            .unwrap()
            .iter()
            .all(|action| !Battle::boss_action_is_movement(action)));
        let shot = shotgun(&battle, p(3, 3), p(3, 2));
        battle.apply_piece_action(&shot).unwrap();
        assert_eq!(battle.turn, PLAYER);
        assert!(battle.piece_position(2).is_none());
        assert!(matches!(
            battle.combat_events.last(),
            Some(CombatEvent::Shotgun { from, .. }) if *from == p(3, 3)
        ));
        battle.end_turn().unwrap();
        assert_eq!(battle.actions_left, 2);
        assert!(!battle.boss().unwrap().movement_used);
        assert!(!battle.boss().unwrap().special_used);
        let available = battle.legal_actions(p(3, 3)).unwrap();
        assert!(available.iter().any(Battle::boss_action_is_movement));
        assert!(available
            .iter()
            .any(|a| !Battle::boss_action_is_movement(a)));
    }

    #[test]
    fn boss_fires_then_moves_but_cannot_repeat_a_slot_or_gain_a_third_action() {
        let mut battle = battle(vec![], vec![]);
        battle.end_turn().unwrap();
        battle.execute_effect(EffectCommand::ChangeStatus {
            target: 100,
            change: StatusChange::Grant(StatusId::Blessing, 1),
        }).unwrap();
        battle.eat_corpse(100).unwrap();
        assert_eq!(battle.enemy_bonus_moves(), 0);
        assert_eq!(battle.actions_left, 2);
        let shot = shotgun(&battle, p(4, 4), p(4, 3));
        battle.apply_piece_action(&shot).unwrap();
        assert_eq!(battle.turn, ENEMY);
        assert_eq!(battle.actions_left, 1);
        assert!(battle.boss().unwrap().special_used);
        assert!(battle
            .legal_actions(p(4, 4))
            .unwrap()
            .iter()
            .all(Battle::boss_action_is_movement));
        assert!(battle.apply_piece_action_unchecked(&shot).is_err());
        assert_eq!(battle.boss().unwrap().ammo, 1);
        let movement = action_to(&battle, p(4, 4), p(3, 4));
        battle.apply_piece_action(&movement).unwrap();
        assert_eq!(battle.turn, PLAYER);
        assert_eq!(battle.piece_position(100).unwrap().0, p(3, 4));
        assert_eq!(battle.enemy_bonus_moves(), 0);
        battle.end_turn().unwrap();
        assert_eq!(battle.actions_left, 2);
    }

    #[test]
    fn cleansing_the_boss_keeps_its_spent_action_slot() {
        let mut battle = battle(vec![], vec![]);
        battle.grant_death_threshold(100).unwrap();
        battle.end_turn().unwrap();
        let shot = shotgun(&battle, p(4, 4), p(4, 3));
        battle.apply_piece_action(&shot).unwrap();
        battle
            .execute_effect(EffectCommand::ClearStatuses { target: 100 })
            .unwrap();
        assert_eq!(battle.actions_left, 1);
        assert_eq!(battle.turn, ENEMY);
        assert!(battle.boss().unwrap().special_used);
        assert!(battle
            .legal_actions(p(4, 4))
            .unwrap()
            .iter()
            .all(Battle::boss_action_is_movement));
    }

    #[test]
    fn boss_reload_and_copied_shot_share_special_slot_and_allow_movement() {
        let mut reloading = battle(vec![], vec![]);
        reloading.bosses.get_mut(&reloading.boss_id).unwrap().ammo = 0;
        reloading.end_turn().unwrap();
        let reload = reloading
            .legal_actions(p(4, 4))
            .unwrap()
            .into_iter()
            .find(|a| a.first.transition.as_deref() == Some("boss_reload"))
            .unwrap();
        reloading.apply_piece_action(&reload).unwrap();
        assert_eq!(reloading.boss().unwrap().ammo, 2);
        assert_eq!(reloading.turn, ENEMY);
        assert!(reloading
            .legal_actions(p(4, 4))
            .unwrap()
            .iter()
            .all(Battle::boss_action_is_movement));
        let movement = action_to(&reloading, p(4, 4), p(3, 4));
        reloading.apply_piece_action(&movement).unwrap();
        assert_eq!(reloading.turn, PLAYER);

        let mut copied = battle(vec![player(2, pieces::PAWN, p(4, 6))], vec![]);
        copied
            .absorbed
            .entry(100)
            .or_default()
            .insert(pieces::PISTOL_INFANTRY);
        copied.end_turn().unwrap();
        let shot = copied
            .legal_actions(p(4, 4))
            .unwrap()
            .into_iter()
            .find(|a| {
                !Battle::boss_action_is_movement(a)
                    && a.first.take == p(4, 6)
                    && a.first
                        .transition
                        .as_deref()
                        .is_some_and(|tag| tag.starts_with("boss_copy:"))
            })
            .unwrap();
        copied.force_search_shot(false);
        copied.apply_piece_action(&shot).unwrap();
        assert_eq!(copied.turn, ENEMY);
        assert_eq!(
            copied.piece_position(100).unwrap().1.kind,
            pieces::TRIBAL_DICTATOR
        );
        assert!(copied.boss().unwrap().special_used);
        assert!(copied
            .legal_actions(p(4, 4))
            .unwrap()
            .iter()
            .all(Battle::boss_action_is_movement));
        let movement = action_to(&copied, p(4, 4), p(3, 4));
        copied.apply_piece_action(&movement).unwrap();
        assert_eq!(copied.turn, PLAYER);
    }

    #[test]
    fn warded_capture_and_forfeited_intent_spend_their_original_slots() {
        let mut battle = battle(vec![player(2, pieces::PAWN, p(3, 4))], vec![]);
        battle.grant_ward(2).unwrap();
        battle.end_turn().unwrap();
        let capture = action_to(&battle, p(4, 4), p(3, 4));
        let hash = battle.search_hash();
        battle.apply_piece_action(&capture).unwrap();
        assert_eq!(battle.piece_position(100).unwrap().0, p(4, 4));
        assert!(battle.boss().unwrap().movement_used);
        assert_ne!(battle.search_hash(), hash);
        assert!(battle.apply_piece_action_unchecked(&capture).is_err());
        assert!(battle
            .forfeit_boss_battle_action(&BattleAction::Move(capture))
            .is_err());
        let shot = battle
            .boss_battle_action_candidates()
            .into_iter()
            .find(|action| {
                matches!(action, BattleAction::Ability(ability) if ability.id == ActiveAbilityId::BossShot)
                    && action.target() == p(4, 3)
            })
            .unwrap();
        battle.forfeit_boss_battle_action(&shot).unwrap();
        assert_eq!(battle.turn, PLAYER);
        assert_eq!(battle.boss().unwrap().ammo, 2);
    }

    #[test]
    fn ordinary_enemy_shooting_still_ends_a_multi_action_turn() {
        let mut battle = battle(vec![player(2, pieces::PAWN, p(4, 6))], vec![]);
        battle.bosses.clear();
        battle
            .board
            .set_piece(
                p(4, 4),
                Some(Piece {
                    id: 100,
                    owner: ENEMY,
                    kind: pieces::PISTOL_INFANTRY,
                }),
            )
            .unwrap();
        battle.mechanics.enemy_actions = 2;
        battle.end_turn().unwrap();
        assert_eq!(battle.actions_left, 2);
        let shot = battle
            .legal_actions(p(4, 4))
            .unwrap()
            .into_iter()
            .find(|a| a.first.move_to == p(4, 4) && a.first.take == p(4, 6))
            .unwrap();
        battle.force_search_shot(false);
        battle.apply_piece_action(&shot).unwrap();
        assert_eq!(battle.turn, PLAYER);
    }

    #[test]
    fn base_movement_is_king_but_learned_rook_movement_remains_available() {
        let mut battle = battle(vec![player(2, pieces::ROOK, p(3, 4))], vec![]);
        battle.end_turn().unwrap();
        let base: Vec<_> = battle
            .legal_actions(p(4, 4))
            .unwrap()
            .into_iter()
            .filter(|a| a.first.move_to != p(4, 4))
            .collect();
        assert_eq!(base.len(), 8);
        assert!(base.iter().all(|a| {
            (a.first.move_to.file - 4)
                .abs()
                .max((a.first.move_to.rank - 4).abs())
                == 1
        }));
        assert!(base.iter().any(|a| a.first.take == p(3, 4)));

        battle.kill_at(p(3, 4), false).unwrap();
        assert!(battle.absorbed_kinds(100).contains(&pieces::ROOK));
        let learned = battle
            .legal_actions(p(4, 4))
            .unwrap()
            .into_iter()
            .find(|a| a.first.move_to == p(4, 0))
            .unwrap();
        assert!(learned
            .first
            .transition
            .as_deref()
            .unwrap()
            .starts_with("boss_copy:"));
        battle.apply_piece_action(&learned).unwrap();
        assert_eq!(battle.piece_position(100).unwrap().0, p(4, 0));
        assert_eq!(battle.boss().unwrap().hp, 6);
    }

    #[test]
    fn independent_removal_events_lower_hp_and_only_fifth_kills() {
        let mut battle = battle(
            vec![],
            vec![EnemyPiece {
                id: 101,
                kind: pieces::ROOK,
                position: p(0, 0),
            }],
        );
        for remaining in (1..=4).rev() {
            battle.kill_at(p(4, 4), false).unwrap();
            assert_eq!(battle.boss().unwrap().hp, remaining);
            assert!(battle.board.piece_at(p(4, 4)).unwrap().is_some());
        }
        battle.kill_at(p(4, 4), false).unwrap();
        battle.update_result(ResultReason::RoyalCaptured);
        assert_eq!(battle.boss().unwrap().hp, 0);
        assert!(battle.board.piece_at(p(4, 4)).unwrap().is_none());
        assert!(battle.board.piece_at(p(0, 0)).unwrap().is_some());
        assert!(matches!(
            battle.result,
            GameResult::Win { winner: PLAYER, .. }
        ));
    }

    #[test]
    fn area_removal_damages_the_boss_without_a_hook_and_settles_the_lethal_hit() {
        let mut battle = battle(vec![], vec![]);
        battle.set_attack(1, 2);
        for hp in (1..=4).rev() {
            assert_eq!(battle.remove_nonroyals(&[100, 100]).unwrap(), 0);
            assert_eq!(battle.boss().unwrap().hp, hp);
            assert_eq!(battle.boss().unwrap().hook, None);
            assert!(battle.piece_position(100).is_some());
            assert_eq!(battle.result, GameResult::Ongoing);
        }
        assert_eq!(battle.remove_nonroyals(&[100]).unwrap(), 1);
        assert!(battle.boss().is_none());
        assert!(matches!(
            battle.result,
            GameResult::Win { winner: PLAYER, .. }
        ));
        assert_eq!(battle.phase, Phase::Finished);
    }

    #[test]
    fn corpse_transition_heals_once_and_later_corpse_death_heals_again() {
        let mut battle = battle(vec![player(2, pieces::KNIGHT, p(3, 4))], vec![]);
        battle.mechanics.statuses.get_mut(&2).unwrap().ingredient = true;
        battle.kill_at(p(3, 4), true).unwrap();
        assert_eq!(battle.boss().unwrap().hp, 6);
        assert_eq!(
            battle.board.piece_at(p(3, 4)).unwrap().unwrap().kind,
            pieces::CORPSE
        );
        assert!(battle.absorbed_kinds(100).contains(&pieces::KNIGHT));
        battle.kill_at(p(3, 4), false).unwrap();
        assert_eq!(battle.boss().unwrap().hp, 7);
    }

    #[test]
    fn attacker_is_hooked_and_pulled_before_boss_action() {
        let mut battle = battle(vec![player(2, pieces::ROOK, p(4, 6))], vec![]);
        let destination = p(3, 5);
        let boss = battle.board.piece_at(p(4, 4)).unwrap().unwrap();
        battle
            .execute_effect(EffectCommand::ApplyCellEffect {
                at: destination,
                id: crate::content::cell_effects::PLAGUE,
                source: boss.into(),
            })
            .unwrap();
        assert!(!battle.kill_at_by(p(4, 4), false, Some(2), CaptureOrigin::unattributed(CaptureCause::Other)).unwrap());
        assert_eq!(battle.boss().unwrap().hook, Some(2));
        battle.end_turn().unwrap();
        let (at, _) = battle.piece_position(2).unwrap();
        assert_eq!(at, destination);
        assert_eq!(battle.status(2).pest, 3);
        assert_eq!(
            (at.file - p(4, 4).file)
                .abs()
                .max((at.rank - p(4, 4).rank).abs()),
            1
        );
        assert_eq!(battle.boss().unwrap().hook, None);
        assert_eq!(battle.turn, ENEMY);
        assert_eq!(
            battle.combat_events,
            vec![CombatEvent::ChainPull {
                boss_id: 100,
                boss_at: p(4, 4),
                piece_id: 2,
                from: p(4, 6),
                to: at,
            }]
        );
    }

    #[test]
    fn missing_or_blocked_hook_has_no_pull_event() {
        let mut battle = battle(vec![player(2, pieces::ROOK, p(4, 6))], vec![]);
        battle.turn = ENEMY;
        battle.boss_pull_hooks().unwrap();
        assert!(battle.combat_events.is_empty());
        battle.bosses.get_mut(&battle.boss_id).unwrap().hook = Some(999);
        battle.boss_pull_hooks().unwrap();
        assert!(battle.combat_events.is_empty());
        for (index, at) in (3..=5)
            .flat_map(|rank| (3..=5).map(move |file| p(file, rank)))
            .filter(|&at| at != p(4, 4))
            .enumerate()
        {
            battle
                .board
                .set_piece(
                    at,
                    Some(Piece {
                        id: 200 + index as u32,
                        owner: ENEMY,
                        kind: pieces::PAWN,
                    }),
                )
                .unwrap();
        }
        battle.bosses.get_mut(&battle.boss_id).unwrap().hook = Some(2);
        battle.boss_pull_hooks().unwrap();
        assert!(battle.combat_events.is_empty());
        assert_eq!(battle.piece_position(2).unwrap().0, p(4, 6));
    }

    #[test]
    fn shotgun_stops_at_first_piece_and_spends_one_shell() {
        let mut battle = battle(
            vec![
                player(2, pieces::PAWN, p(4, 3)),
                player(3, pieces::QUEEN, p(4, 2)),
            ],
            vec![],
        );
        battle.end_turn().unwrap();
        let action = battle
            .legal_actions(p(4, 4))
            .unwrap()
            .into_iter()
            .find(|a| a.first.transition.as_deref() == Some("boss_shot") && a.first.take == p(4, 3))
            .unwrap();
        let (area, targets) = battle.boss_shot_area(&action);
        assert_eq!(targets, vec![p(4, 3)]);
        assert!(!area.contains(&p(4, 2)));
        assert!(!area.contains(&p(4, 1)));
        battle.apply_piece_action(&action).unwrap();
        assert!(battle.piece_position(2).is_none());
        assert!(battle.piece_position(3).is_some());
        assert_eq!(battle.boss().unwrap().ammo, 1);
        let CombatEvent::Shotgun { rays, hits, .. } = &battle.combat_events[0] else {
            panic!("expected resolved shotgun event");
        };
        assert_eq!(
            rays.iter()
                .flat_map(|ray| ray.cells.iter().copied())
                .collect::<Vec<_>>(),
            area
        );
        assert_eq!(rays[0].cells, vec![p(3, 3), p(2, 2), p(1, 1)]);
        assert_eq!(rays[1].cells, vec![p(4, 3)]);
        assert_eq!(rays[2].cells, vec![p(5, 3), p(6, 2), p(7, 1)]);
        assert_eq!(
            hits,
            &[ShotgunHit {
                at: p(4, 3),
                piece_id: 2,
                result: ShotgunResult::Hit
            }]
        );
    }

    #[test]
    fn shotgun_event_records_resolved_miss_ward_and_corpse_removal() {
        let mut battle = battle(
            vec![
                player(2, pieces::PAWN, p(3, 3)),
                player(3, pieces::PAWN, p(4, 3)),
            ],
            vec![EnemyPiece {
                id: 101,
                kind: pieces::CORPSE,
                position: p(5, 3),
            }],
        );
        battle.end_turn().unwrap();
        battle.grant_ward(3).unwrap();
        let action = battle
            .legal_actions(p(4, 4))
            .unwrap()
            .into_iter()
            .find(|a| a.first.transition.as_deref() == Some("boss_shot") && a.first.take == p(4, 3))
            .unwrap();
        battle.force_search_boss_shots(vec![false, true, true]);
        battle.apply_piece_action(&action).unwrap();
        let CombatEvent::Shotgun { hits, .. } = &battle.combat_events[0] else {
            panic!("expected resolved shotgun event");
        };
        assert_eq!(
            hits.iter().map(|hit| hit.result).collect::<Vec<_>>(),
            vec![ShotgunResult::Miss, ShotgunResult::Ward, ShotgunResult::Hit]
        );
        assert!(battle.piece_position(2).is_some());
        assert!(battle.piece_position(3).is_some());
        assert!(!battle.has_ward(3));
        assert!(battle.piece_position(101).is_none());
    }

    #[test]
    fn shotgun_event_traces_later_rays_after_explosion_removes_blocker() {
        let mut battle = battle(
            vec![
                player(2, pieces::PAWN, p(4, 3)),
                player(3, pieces::QUEEN, p(4, 2)),
            ],
            vec![EnemyPiece {
                id: 101,
                kind: pieces::WAREHOUSE,
                position: p(3, 3),
            }],
        );
        battle.end_turn().unwrap();
        let action = battle
            .legal_actions(p(4, 4))
            .unwrap()
            .into_iter()
            .find(|a| a.first.transition.as_deref() == Some("boss_shot") && a.first.take == p(4, 3))
            .unwrap();
        assert!(!battle.boss_shot_area(&action).0.contains(&p(4, 2)));
        battle.force_search_boss_shots(vec![true, true]);
        battle.apply_piece_action(&action).unwrap();
        let CombatEvent::Shotgun { rays, hits, .. } = &battle.combat_events[0] else {
            panic!("expected resolved shotgun event");
        };
        assert_eq!(rays[1].cells, vec![p(4, 3), p(4, 2)]);
        assert_eq!(
            hits.iter().map(|hit| hit.piece_id).collect::<Vec<_>>(),
            vec![101, 3]
        );
        assert!(battle.piece_position(2).is_none());
        assert!(battle.piece_position(3).is_none());
    }

    #[test]
    fn shotgun_three_rays_hit_allies_and_enemies_and_feed_the_boss() {
        let mut battle = battle(
            vec![
                player(2, pieces::PAWN, p(3, 3)),
                player(3, pieces::PAWN, p(4, 3)),
            ],
            vec![EnemyPiece {
                id: 101,
                kind: pieces::KNIGHT,
                position: p(5, 3),
            }],
        );
        battle.end_turn().unwrap();
        let action = battle
            .legal_actions(p(4, 4))
            .unwrap()
            .into_iter()
            .find(|a| a.first.transition.as_deref() == Some("boss_shot") && a.first.take == p(4, 3))
            .unwrap();
        battle.apply_piece_action(&action).unwrap();
        for id in [2, 3, 101] {
            assert!(battle.piece_position(id).is_none());
        }
        assert_eq!(battle.boss().unwrap().hp, 8);
        assert!(battle.absorbed_kinds(100).contains(&pieces::KNIGHT));
    }

    #[test]
    fn learned_drone_ability_uses_original_explosion_and_boss_hp() {
        let mut battle = battle(
            vec![],
            vec![EnemyPiece {
                id: 101,
                kind: pieces::C4_DRONE,
                position: p(3, 4),
            }],
        );
        battle.kill_at(p(3, 4), false).unwrap();
        assert!(battle.absorbed_kinds(100).contains(&pieces::C4_DRONE));
        let before = battle.boss().unwrap().hp;
        battle.end_turn().unwrap();
        let action = battle
            .legal_actions(p(4, 4))
            .unwrap()
            .into_iter()
            .find(|a| {
                a.first
                    .transition
                    .as_deref()
                    .is_some_and(|tag| tag.starts_with("boss_copy:"))
                    && a.first.take == p(4, 4)
            })
            .unwrap();
        let mut lethal = battle.clone();
        lethal.set_health(100, 1, before);
        lethal.apply_piece_action(&action).unwrap();
        let capture = lethal.capture_records().iter().find(|record| record.victim_id == 100).unwrap();
        assert_eq!(capture.victim_kind, pieces::TRIBAL_DICTATOR);
        assert_eq!(capture.cause, CaptureCause::SelfDestruct);

        battle.apply_piece_action(&action).unwrap();
        assert_eq!(battle.boss().unwrap().hp, before - 1);
        assert_eq!(battle.stats(100).max_health, before);
        assert!(battle.piece_position(100).is_some());
    }
}

pub(crate) mod state;
