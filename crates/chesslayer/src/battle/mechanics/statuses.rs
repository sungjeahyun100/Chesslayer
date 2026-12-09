//! statuses rules. The call sites retain their original ordering.
use super::*;
use crate::content::statuses::{resolve_phase, Duration, StatusPhase, Trigger, DEFINITIONS};

// PieceStatus retains the public fields used by battle views, callers and replay diagnostics.
// Ward and the two combat-stat flags keep their existing single storage locations.
macro_rules! piece_status_fields {
    (flags { $($flag_id:ident => $flag:ident),* } counts { $($count_id:ident => $count:ident),* }) => {
        impl PieceStatus {
            fn count(&self, id: StatusId) -> u8 {
                match id {
                    $(StatusId::$flag_id => u8::from(self.$flag),)*
                    $(StatusId::$count_id => self.$count,)*
                    StatusId::Ward | StatusId::Disarmed | StatusId::DiesNextTurn => unreachable!("external status storage"),
                }
            }
            fn set_count(&mut self, id: StatusId, amount: u8) {
                match id {
                    $(StatusId::$flag_id => self.$flag = amount > 0,)*
                    $(StatusId::$count_id => self.$count = amount,)*
                    StatusId::Ward | StatusId::Disarmed | StatusId::DiesNextTurn => unreachable!("external status storage"),
                }
            }
        }
    };
}
piece_status_fields! {
    flags { Ingredient => ingredient, Blessing => blessing, SpiritBomb => spirit_bomb,
        Excited => excited, Dining => dining, DeathThreshold => death_threshold, Explosive => explosive, Arbiter => arbiter }
    counts { Hunger => hunger, Madness => madness, Guilt => guilt, Incapacitated => incapacitated,
        Pest => pest, CorpseBags => corpse_bags, Agility => agility, Weakness => weakness }
}

impl PieceStatus {
    /// A simultaneous tick uses its scheduled count even if another reaction refreshed it.
    fn consume_trigger(&mut self, id: StatusId, count_at_trigger: u8) {
        match id.definition().duration {
            Duration::UntilTriggered => self.set_count(id, 0),
            Duration::TurnEndCountdown => self.set_count(id, count_at_trigger.saturating_sub(1)),
            _ => {}
        }
    }
}

impl Battle {
    pub(in crate::battle) fn initialize_statuses(&mut self) {
        self.mechanics.statuses.clear();
        self.mechanics.pending_agility.clear();
        self.mechanics.player_artillery = self.players.iter().any(|p| {
            p.kind == pieces::WAREHOUSE && p.persistent.get("royal") != Some(&0)
        });
        self.mechanics.initial_allies =
            self.players.iter().filter(|p| p.position.is_some()).count();
        for p in &self.players {
            let mut runtime = PieceStatus::default();
            for definition in DEFINITIONS {
                if let Some(saved) = p.saved_status(definition.id) {
                    let count = definition.stacking.grant(0, saved.max(0) as u8);
                    runtime.set_count(definition.id, count);
                }
            }
            self.mechanics.statuses.insert(p.id, runtime);
        }
        // Corpses are neutral, so ordinary Chesssembly capture rules support both sides.
        let corpses: Vec<_> = self
            .board
            .cells()
            .iter()
            .enumerate()
            .filter_map(|(i, p)| p.filter(|p| p.kind == pieces::CORPSE).map(|p| (i, p)))
            .collect();
        for (i, p) in corpses {
            self.board
                .set_piece(
                    Position::new(i as i32 % 8, i as i32 / 8),
                    Some(Piece { owner: 2, ..p }),
                )
                .expect("existing corpse");
        }
    }
    pub(in crate::battle) fn sync_arbiter_status(
        &mut self,
        id: PieceId,
        owner: PlayerId,
    ) -> Result<(), Error> {
        if self.arbiter {
            let affected = owner == ENEMY || (owner == PLAYER && !self.legacy_enemy_only_arbiter);
            let change = if affected {
                StatusChange::Grant(StatusId::Arbiter, 1)
            } else {
                StatusChange::Clear(StatusId::Arbiter)
            };
            self.apply_status_change(id, change)?;
        }
        Ok(())
    }

    pub(crate) fn set_legacy_arbiter_replay(&mut self, enabled: bool) -> Result<(), Error> {
        if self.legacy_enemy_only_arbiter == enabled {
            return Ok(());
        }
        self.legacy_enemy_only_arbiter = enabled;
        if self.arbiter && self.phase == Phase::Active {
            for (_, piece) in self.living(PLAYER) {
                self.sync_arbiter_status(piece.id, PLAYER)?;
            }
        }
        Ok(())
    }

    pub(crate) fn trigger_death_thresholds(&mut self) -> Result<(), Error> {
        let targets: Vec<_> = self
            .players
            .iter()
            .filter(|p| p.position.is_some() && self.status(p.id).death_threshold)
            .filter_map(|p| p.position.map(|pos| (p.id, pos)))
            .collect();
        for (id, pos) in targets {
            self.combat_events.push(CombatEvent::StatusTriggered {
                piece_id: id,
                at: pos,
                status: StatusId::DeathThreshold,
            });
            self.mechanics
                .statuses
                .entry(id)
                .or_default()
                .consume_trigger(StatusId::DeathThreshold, 1);
            if let Some(p) = self.players.iter_mut().find(|p| p.id == id) {
                p.set_saved_status(StatusId::DeathThreshold, None);
            }
            self.execute_effect_follow_up(EffectCommand::RemoveOccupantWithReactions {
                at: pos,
                leave_ingredient_corpse: false,
            })?;
            self.events.push(format!(
                "죽음의 문턱: {}의 기물이 전투 시작 시 사망했습니다.",
                square(pos)
            ));
        }
        self.sync_players();
        Ok(())
    }
    pub fn status(&self, id: PieceId) -> PieceStatus {
        self.mechanics
            .statuses
            .get(&id)
            .cloned()
            .unwrap_or_default()
    }
    pub(crate) fn debug_set_status(
        &mut self, target: PieceId, id: StatusId, stacks: u8, ignore_cap: bool,
    ) -> Result<(), Error> {
        if self.piece_position(target).is_none_or(|(_, piece)| piece.owner > ENEMY) {
            return Err(Error::IllegalAction);
        }
        let stacks = if ignore_cap { stacks } else { id.definition().stacking.normalize(stacks) };
        self.apply_status_change(target, StatusChange::Set(id, stacks))
    }

    pub(in crate::battle) fn apply_status_change(
        &mut self,
        target: PieceId,
        change: StatusChange,
    ) -> Result<(), Error> {
        let id = match change {
            StatusChange::Grant(id, _) | StatusChange::Reduce(id, _) | StatusChange::Set(id, _) | StatusChange::Clear(id) => {
                id
            }
        };
        let definition = id.definition();
        let update = |current| match change {
            StatusChange::Grant(_, n) => definition.stacking.grant(current, n),
            StatusChange::Reduce(_, n) => u8::saturating_sub(current, n),
            StatusChange::Clear(_) => 0,
            StatusChange::Set(_, n) => n,
        };
        match id {
            StatusId::Ward => {
                if update(u8::from(self.has_ward(target))) > 0 {
                    self.wards.insert(target);
                } else {
                    self.wards.remove(&target);
                }
            }
            StatusId::Disarmed => {
                let stats = self.stats_mut(target);
                stats.disarmed = update(u8::from(stats.disarmed)) > 0;
            }
            StatusId::DiesNextTurn => {
                let stats = self.stats_mut(target);
                stats.dies_next_turn = update(u8::from(stats.dies_next_turn)) > 0;
            }
            _ => {
                let runtime = self.mechanics.statuses.entry(target).or_default();
                let before = runtime.count(id);
                let after = update(before);
                runtime.set_count(id, after);
                if matches!(definition.duration, Duration::OwnerTurnsAfterGrant) {
                    if matches!(change, StatusChange::Grant(_, _) | StatusChange::Set(_, 1..)) {
                        runtime.incapacitated_fresh = true;
                    } else if after == 0 {
                        runtime.incapacitated_fresh = false;
                    }
                }
                if matches!(change, StatusChange::Set(StatusId::Agility, _))
                    && self.piece_position(target).is_some_and(|(_, piece)| piece.owner == self.turn)
                {
                    self.actions_left = self.actions_left
                        .saturating_add(after.saturating_sub(before))
                        .saturating_sub(before.saturating_sub(after));
                }
                if matches!(change, StatusChange::Grant(_, _)) {
                    match definition.trigger {
                        Trigger::ActionBudget => {
                            if self
                                .piece_position(target)
                                .is_some_and(|(_, p)| p.owner == self.turn)
                            {
                                self.actions_left =
                                    self.actions_left.saturating_add(after - before);
                            }
                        }
                        Trigger::Conscience(_) => self.resolve_conscience(target)?,
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }

    pub(in crate::battle) fn consume_hit_ward(&mut self, target: PieceId) -> Result<bool, Error> {
        if !self.has_ward(target) {
            return Ok(false);
        }
        self.execute_effect_follow_up(EffectCommand::ChangeSelectedStatus {
            target,
            change: StatusChange::Clear(StatusId::Ward),
        })?;
        Ok(true)
    }

    pub(in crate::battle) fn expire_piece_statuses(
        &mut self,
        target: PieceId,
        duration: Duration,
    ) -> Result<(), Error> {
        for definition in DEFINITIONS.iter().filter(|d| d.duration == duration) {
            self.apply_status_change(target, StatusChange::Clear(definition.id))?;
        }
        Ok(())
    }

    pub(in crate::battle) fn clear_status_effects(&mut self, target: PieceId) -> Result<(), Error> {
        let had_agility = self.agility(target) > 0;
        for definition in DEFINITIONS.iter().filter(|d| d.cleansable) {
            self.apply_status_change(target, StatusChange::Clear(definition.id))?;
        }
        self.mechanics.pending_agility.remove(&target);
        self.mechanics.suppressed.remove(&target);
        let limiter = self.limiter.remove(&target);
        if (had_agility || limiter.is_some())
            && self
                .piece_position(target)
                .is_some_and(|(_, p)| p.owner == self.turn)
        {
            self.refresh_remaining_turn_budget();
        }
        if let Some(player) = self.players.iter_mut().find(|p| p.id == target) {
            for definition in DEFINITIONS.iter().filter(|d| d.cleansable) {
                player.set_saved_status(definition.id, None);
            }
            player.persistent.remove("hunger_worsened");
        }
        Ok(())
    }
    pub(in crate::battle) fn agility(&self, id: PieceId) -> u8 {
        self.mechanics.statuses.get(&id).map_or(0, |s| s.agility)
    }
    pub fn grant_agility(&mut self, id: PieceId, n: u8) {
        self.execute_effect_follow_up(EffectCommand::ChangeSelectedStatus {
            target: id,
            change: StatusChange::Grant(StatusId::Agility, n),
        })
        .expect("granting agility only updates the action budget");
    }
    pub(in crate::battle) fn filter_hunger(&self, p: Piece, actions: &mut Vec<BattleAction>) {
        let hunger = self.status(p.id).hunger;
        if hunger < 2 {
            return;
        }
        let corpse = |action: &BattleAction| {
            self.action_capture_squares(action).any(|at| {
                self.board
                    .piece_at(at)
                    .ok()
                    .flatten()
                    .is_some_and(|p| p.kind == pieces::CORPSE)
            })
        };
        if actions.iter().any(corpse) {
            actions.retain(|action| {
                corpse(action)
                    || (hunger == 2
                        && self
                            .action_capture_squares(action)
                            .all(|at| self.board.piece_at(at).ok().flatten().is_none()))
            });
        }
    }
    /// Project the battle roster with the statuses that carry into the expedition.
    pub fn outcome(&self) -> Vec<PlayerPiece> {
        let mut out = self.players.clone();
        for p in &mut out {
            if let Some(s) = self.mechanics.statuses.get(&p.id) {
                for definition in DEFINITIONS {
                    if definition.carry.save_key().is_some() {
                        let count = i32::from(s.count(definition.id));
                        p.set_saved_status(definition.id, (count > 0).then_some(count));
                    }
                }
            }
        }
        out
    }
    pub(in crate::battle) fn finish_persistent_statuses(&mut self) {
        if self.mechanics.finished {
            return;
        }
        self.mechanics.finished = true;
        self.mechanics.choices.clear();
        for p in &mut self.players {
            let s = self.mechanics.statuses.entry(p.id).or_default();
            let worsened = StatusId::Hunger.definition().stacking.grant(s.hunger, 1);
            if p.position.is_some() && s.hunger > 0 && worsened > s.hunger {
                s.hunger = worsened;
                p.persistent.insert("hunger_worsened".into(), 1);
            }
        }
    }
    pub(in crate::battle) fn finish_mechanics_turn(&mut self) -> Result<(), Error> {
        self.resolve_cell_occupant_turn_end()?;
        if !self.sandbox {
            self.sync_players();
            self.update_result(ResultReason::RoyalCaptured);
            if self.phase != Phase::Active {
                return Ok(());
            }
        }
        if !self.sandbox
            && self.turn == PLAYER
            && self.mechanics.last_stand
            && !self.mechanics.killed_this_turn
        {
            self.result = GameResult::Win {
                winner: ENEMY,
                reason: ResultReason::RoyalCaptured,
            };
            self.phase = Phase::Finished;
            self.finish_persistent_statuses();
            self.events
                .push("마지막 저항: 이번 턴 적을 처치하지 못해 패배했습니다.".into());
            return Ok(());
        }
        resolve_phase(self, StatusPhase::TurnEnd)?;
        if !self.sandbox {
            self.sync_players();
            self.update_result(ResultReason::RoyalCaptured);
            if self.phase != Phase::Active {
                return Ok(());
            }
        }
        let ids: Vec<_> = self.living(self.turn).iter().map(|(_, p)| p.id).collect();
        for id in ids {
            let status = self.mechanics.statuses.entry(id).or_default();
            for definition in DEFINITIONS {
                match definition.duration {
                    Duration::OwnerTurn => status.set_count(definition.id, 0),
                    Duration::OwnerTurnsAfterGrant if status.incapacitated_fresh => {
                        status.incapacitated_fresh = false;
                    }
                    Duration::OwnerTurnsAfterGrant => {
                        status.set_count(
                            definition.id,
                            status.count(definition.id).saturating_sub(1),
                        );
                    }
                    _ => {}
                }
            }
        }
        self.resolve_turn_abilities(false)?;
        if self.phase != Phase::Active {
            return Ok(());
        }
        if self.turn == PLAYER {
            self.mechanics
                .entrenched_pending
                .retain(|id| !self.mechanics.turn_moved.contains(id));
            self.mechanics.entrenched_ready.clear();
            self.mechanics.human_wave_left = 0;
            self.mechanics.wave_movers.clear();
            self.mechanics.fire_data_sharing = false;
            self.mechanics.shared_target = None;
            self.mechanics.endless = false;
            self.mechanics.last_stand = false;
            self.mechanics.killed_this_turn = false;
        }
        self.mechanics.turn_used.clear();
        self.mechanics.shot_hits_this_turn = 0;
        self.mechanics.turn_moved.clear();
        if self.turn == ENEMY {
            self.mechanics.suppressed.clear();
            self.mechanics.rounds += 1;
            self.expire_cell_effects();
            self.resolve_banquet_bells()?;
        }
        self.advance_turn_end_layers(self.turn)
    }
    pub(in crate::battle) fn start_mechanics_turn(&mut self) -> Result<(), Error> {
        if self.turn == ENEMY {
            self.boss_pull_hook()?;
        }
        if self.turn == PLAYER {
            self.mechanics.mobilization_left = 0;
            self.mechanics.revenge_ready = false;
            self.mechanics.relief_ready = false;
            self.mechanics.last_defense_ready = false;
            self.mechanics.reckless.clear();
            self.mechanics.entrenched_ready =
                std::mem::take(&mut self.mechanics.entrenched_pending);
        }
        resolve_phase(self, StatusPhase::OwnerTurnStart)?;
        self.sync_players();
        self.update_result(ResultReason::RoyalCaptured);
        Ok(())
    }
    pub(crate) fn advance_pest(&mut self) -> Result<(), Error> {
        // Snapshot the counts before spreading. A reinfection must not change another
        // piece's already scheduled tick or death this turn.
        let infected: Vec<_> = self
            .living(PLAYER)
            .into_iter()
            .chain(self.living(ENEMY))
            .map(|(at, p)| (at, p, self.status(p.id).pest))
            .collect();
        for (at, p, stacks) in infected {
            if stacks == 0 {
                continue;
            }
            self.mechanics
                .statuses
                .entry(p.id)
                .or_default()
                .consume_trigger(StatusId::Pest, stacks);
            let neighbors: Vec<_> = self
                .board
                .cells()
                .iter()
                .flatten()
                .copied()
                .filter(|q| q.kind != pieces::CORPSE && q.id != p.id)
                .filter(|q| {
                    self.piece_position(q.id)
                        .is_some_and(|(pos, _)| {
                            (self.board.contains_base(pos) || q.owner == p.owner)
                                && distance(at, pos) == 1
                        })
                })
                .map(|q| q.id)
                .collect();
            for target in neighbors {
                if self.mechanics.rng.index(2) == 0 {
                    self.execute_effect(EffectCommand::ChangeStatus {
                        target,
                        change: StatusChange::Grant(StatusId::Pest, 3),
                    })?;
                }
            }
            if stacks == 1 {
                if let Some((pos, _)) = self.piece_position(p.id) {
                    self.execute_effect_follow_up(EffectCommand::RemoveOccupantWithReactions {
                        at: pos,
                        leave_ingredient_corpse: false,
                    })?;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn resolve_weakness(&mut self) -> Result<(), Error> {
        let targets = self.living(self.turn);
        for (pos, p) in targets {
            let weakness = self.status(p.id).weakness;
            if weakness == 0 {
                continue;
            }
            self.mechanics
                .statuses
                .entry(p.id)
                .or_default()
                .consume_trigger(StatusId::Weakness, weakness);
            let mut kind = p.kind;
            let mut dead = false;
            for step in 0..weakness {
                let recorded_parent =
                    self.players
                        .iter()
                        .find(|owned| owned.id == p.id)
                        .and_then(|owned| {
                            self.upgrade_tree
                                .upgrade_lineage(self.piece_catalog, owned.kind, &owned.upgrades)
                                .get(step as usize + 1)
                                .copied()
                        });
                if let Some(parent) =
                    recorded_parent.or_else(|| self.upgrade_tree.previous_upgrade(kind))
                {
                    kind = parent;
                } else {
                    dead = true;
                    break;
                }
            }
            if dead {
                self.execute_effect_follow_up(EffectCommand::RemoveOccupantWithReactions {
                    at: pos,
                    leave_ingredient_corpse: false,
                })?;
            } else {
                self.board.set_piece(pos, Some(Piece { kind, ..p }))?;
                if let Some(owned) = self.players.iter_mut().find(|q| q.id == p.id) {
                    owned.kind = kind;
                    owned
                        .upgrades
                        .truncate(owned.upgrades.len().saturating_sub(usize::from(weakness)));
                }
            }
        }
        Ok(())
    }

    pub(in crate::battle) fn make_corpse(&mut self, at: Position) -> Result<(), Error> {
        let p = self.board.piece_at(at)?.ok_or(Error::IllegalAction)?;
        self.combat_stats.remove(&p.id);
        self.boss_on_death(p, at);
        self.board.set_piece(
            at,
            Some(Piece {
                kind: pieces::CORPSE,
                owner: 2,
                ..p
            }),
        )?;
        self.sync_arbiter_status(p.id, 2)?;
        self.wards.remove(&p.id);
        self.limiter.remove(&p.id);
        self.sync_players();
        Ok(())
    }
    pub(in crate::battle) fn hunger_near(
        &mut self,
        at: Position,
        owner: PlayerId,
        range: i32,
    ) -> Result<(), Error> {
        if owner == PLAYER {
            let targets = self
                .living(ENEMY)
                .into_iter()
                .filter(|(pos, p)| self.board.contains_base(*pos)
                    && distance(*pos, at) <= range && !self.is_royal_piece(p.id))
                .map(|(_, p)| p.id)
                .collect();
            self.enqueue(
                "허기를 악화시킬 적 선택",
                targets,
                ChoiceEffect::Status(StatusChange::Grant(StatusId::Hunger, 1)),
                false,
            );
            return Ok(());
        }
        if let Some((_, p)) = self
            .living(if owner == PLAYER { ENEMY } else { PLAYER })
            .into_iter()
            .filter(|(pos, p)| self.board.contains_base(*pos)
                && distance(*pos, at) <= range && !self.is_royal_piece(p.id))
            .min_by_key(|(pos, p)| (distance(*pos, at), p.id))
        {
            self.execute_effect_follow_up(EffectCommand::ChangeStatus {
                target: p.id,
                change: StatusChange::Grant(StatusId::Hunger, 1),
            })?;
        }
        Ok(())
    }
    pub(in crate::battle) fn ally_near(
        &self,
        at: Position,
        owner: PlayerId,
        except: PieceId,
        range: i32,
    ) -> Option<PieceId> {
        self.living(owner)
            .into_iter()
            .filter(|(pos, p)| p.id != except && distance(*pos, at) <= range)
            .min_by_key(|(pos, p)| (distance(*pos, at), p.id))
            .map(|(_, p)| p.id)
    }
    pub(in crate::battle) fn eat_corpse(&mut self, id: PieceId) -> Result<(), Error> {
        let Some((at, p)) = self.piece_position(id) else {
            return Ok(());
        };
        let owner = p.owner;
        if owner > 1 {
            return Ok(());
        }
        self.execute_effect_follow_up(EffectCommand::ChangeStatus {
            target: id,
            change: StatusChange::Clear(StatusId::Hunger),
        })?;
        if self.status(id).blessing {
            let pending = self.mechanics.pending_agility.entry(id).or_default();
            *pending = pending.saturating_add(3);
            self.events.push(format!(
                "{} 과흥분: 다음 자기 진영 턴에 민첩 3.",
                self.piece_name(p.kind)
            ));
        } else if !self.piece_has_passive(p, pieces::PassiveAbility::MealImmunity) {
            let draw = self.mechanics.rng.index(2);
            let selected = self.mechanics.search_random_index.take().unwrap_or(draw) % 2;
            self.mechanics.search_random_arity = Some(2);
            let status = if selected == 0 {
                StatusId::Madness
            } else {
                StatusId::Guilt
            };
            self.execute_effect_follow_up(EffectCommand::ChangeStatus {
                target: id,
                change: StatusChange::Grant(status, 1),
            })?;
        }
        self.mechanics.corpse_eaten[usize::from(owner)] += 1;
        let eaten = self.mechanics.corpse_eaten[usize::from(owner)];
        // Keep the captor's side at capture time, including when the meal caused defection.
        self.resolve_battle_event(BattleEvent::CorpseCaptured { captor: p, at })?;
        if self.side_has_passive(owner, pieces::PassiveAbility::EternalBanquet) {
            self.apply_ability_effects(
                owner,
                pieces::eternal_guest::meal_reward(eaten),
                id,
                false,
            )?;
        }
        if owner == PLAYER {
            self.resolve_relic_event(RelicEvent::CorpseMeal {
                count: eaten,
                eater: id,
                at,
            })?;
            if self.mechanics.endless && !self.is_royal_piece(id) {
                self.grant_agility(id, 1);
            }
        }
        Ok(())
    }
    pub(in crate::battle) fn resolve_conscience(&mut self, id: PieceId) -> Result<(), Error> {
        let reached = |count, id: StatusId| matches!(id.definition().trigger, Trigger::Conscience(threshold) if count >= threshold);
        let runtime = self.status(id);
        let switched = reached(runtime.madness, StatusId::Madness);
        if switched {
            self.mechanics
                .statuses
                .entry(id)
                .or_default()
                .consume_trigger(StatusId::Madness, runtime.madness);
            self.apply_status_change(id, StatusChange::Grant(StatusId::Blessing, 1))?;
        }
        if reached(runtime.guilt, StatusId::Guilt) {
            self.mechanics
                .statuses
                .entry(id)
                .or_default()
                .consume_trigger(StatusId::Guilt, runtime.guilt);
            self.apply_status_change(id, StatusChange::Grant(StatusId::Incapacitated, 1))?;
        }
        if switched && !self.enemy_royal_locks_objective(id) {
            if let Some((pos, p)) = self.piece_position(id) {
                let owner = if p.owner == PLAYER { ENEMY } else { PLAYER };
                self.board.set_piece(pos, Some(Piece { owner, ..p }))?;
                self.sync_arbiter_status(id, owner)?;
                if p.owner == PLAYER {
                    if let Some(owned) = self.players.iter_mut().find(|q| q.id == id) {
                        owned.persistent.insert("defected".into(), 1);
                    }
                }
                self.events.push(format!(
                    "광기: {}이 황충의 축복을 받고 상대 진영으로 전향했습니다.",
                    self.piece_name(p.kind)
                ));
            }
        }
        if self.status(id).incapacitated > 0 {
            let lost = self.agility(id);
            self.mechanics.statuses.entry(id).or_default().agility = 0;
            if self
                .piece_position(id)
                .is_some_and(|(_, p)| p.owner == self.turn)
            {
                self.actions_left = self.actions_left.saturating_sub(lost);
            }
            self.events
                .push("죄책감: 전투불능. 자기 턴 종료 시 중첩이 1 감소합니다.".into());
        }
        Ok(())
    }
}
