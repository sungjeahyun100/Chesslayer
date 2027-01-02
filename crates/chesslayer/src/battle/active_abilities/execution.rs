//! Ability costs, resolution checkpoints and action completion.
use super::*;

impl Battle {
    pub(in crate::battle) fn apply_active_ability(
        &mut self,
        actor: Piece,
        action: &AbilityAction,
    ) -> Result<(), Error> {
        let definition = self
            .ability_definition(actor, action)
            .ok_or(Error::IllegalAction)?;
        let from = action.from;
        let at = action.targets.first().copied().unwrap_or(from);
        let boss_actor = self.is_boss_actor(actor);
        let target_piece = self.board.piece_at(at)?;
        let record = self.record_action_events
            && !matches!(definition.effect, ActiveAbilityEffect::BossShot(_));
        let targets = if record {
            action
                .targets
                .iter()
                .map(|&at| (at, self.board.piece_at(at).ok().flatten().map(|p| p.id)))
                .collect()
        } else {
            vec![]
        };
        let swapped = if action.moves_on_board() {
            target_piece
        } else {
            None
        };
        if let Some(cost) = self.total_ability_mana_cost(actor, definition)? {
            self.spend_mana(cost)?;
        }
        let blocked = !matches!(
            definition.effect,
            ActiveAbilityEffect::Shoot(_) | ActiveAbilityEffect::BossShot(_)
        ) && action.affected_square().is_some()
            && self.consume_capture_ward(at, target_piece.filter(|p| p.owner != actor.owner))?;
        let impact = if blocked {
            ActionImpact::new(ActionResult::Ward)
        } else {
            let impact = self.apply_active_ability_effect(actor, action, definition)?;
            if !matches!(definition.effect, ActiveAbilityEffect::Reposition { .. } | ActiveAbilityEffect::RelicPlacement) {
                self.resolve_piece_action(actor, from, swapped.map(|piece| (piece, at)))?;
            }
            impact
        };
        if record {
            let path = if from != at
                && matches!(
                    definition.effect,
                    ActiveAbilityEffect::Shoot(_)
                        | ActiveAbilityEffect::Shift
                        | ActiveAbilityEffect::CorpseThrow
                ) {
                vec![from, at]
            } else {
                vec![from]
            };
            self.combat_events.push(CombatEvent::ActionResolved {
                action_id: ActionId::Ability(action.id),
                effect_id: definition.effect.id(),
                actor_id: actor.id,
                from,
                targets: impact.targets.unwrap_or(targets),
                destination: self.piece_position(actor.id).map(|(at, _)| at),
                result: impact.result,
                path,
                bounces: vec![],
                area: impact.area,
                penetration_rays: impact.penetration_rays,
                hits: impact.hits,
                relocations: impact.relocations,
                corpse_changes: impact.corpse_changes,
                removals: impact.removals,
            });
        }
        if matches!(definition.effect, ActiveAbilityEffect::RelicPlacement) {
            return Ok(());
        }
        if boss_actor {
            self.spend_boss_slot(actor.id, action.moves_on_board());
        }
        if actor.owner == ENEMY
            && !matches!(definition.effect, ActiveAbilityEffect::Reposition { .. })
        {
            self.en_passant = None;
        }
        let uses_mana_budget = self.player_uses_mana_movement();
        let uses_move_rights = self.uses_move_rights() && self.turn == PLAYER;
        let ends_turn = match definition.turn_rule {
            TurnRule::ActionBudget => false,
            TurnRule::EndAfterShot => !boss_actor && !self.uses_move_rights() && !uses_mana_budget,
            TurnRule::EndTurn => true,
            TurnRule::EndTurnUnlessMoveRights => !uses_move_rights,
        };
        self.forced_turn_end |= ends_turn;
        let spend_as_movement = matches!(definition.action_cost, ActionCost::Standard)
            && !(uses_move_rights || uses_mana_budget);
        self.complete_action(
            actor,
            spend_as_movement,
            spend_as_movement,
            uses_mana_budget,
            ends_turn,
        )
    }

    #[cfg(test)]
    pub(in crate::battle) fn apply_battle_action_effect_only(
        &mut self,
        action: &BattleAction,
    ) -> Result<(), Error> {
        let origin = CaptureOrigin::unattributed(CaptureCause::FollowUp);
        self.with_capture_origin(origin, |battle| battle.apply_follow_up_action(action))
    }

    #[cfg(test)]
    fn apply_follow_up_action(&mut self, action: &BattleAction) -> Result<(), Error> {
        let actor = self.board.piece_at(action.from())?.ok_or(Error::IllegalAction)?;
        if !self.can_act(actor) {
            return Err(Error::IllegalAction);
        }
        match action {
            BattleAction::Move(action) => self.apply_movement_with_cell_effects(action).map(|_| ()),
            BattleAction::Ability(action) => {
                let definition = self
                    .ability_definition(actor, action)
                    .ok_or(Error::IllegalAction)?;
                self.apply_active_ability_effect(actor, action, definition)?;
                Ok(())
            }
        }
    }

    fn apply_active_ability_effect(
        &mut self,
        actor: Piece,
        action: &AbilityAction,
        definition: &ActiveAbilityDefinition,
    ) -> Result<ActionImpact, Error> {
        if matches!(definition.effect, ActiveAbilityEffect::Reposition { .. } | ActiveAbilityEffect::RelicPlacement) {
            // Reposition uses the target order for its own cell checkpoint.
            self.execute_active_effect(actor, action, definition)
        } else {
            self.resolve_action_cell_effects(|battle| {
                battle.execute_active_effect(actor, action, definition)
            })
        }
    }

    fn execute_active_effect(
        &mut self,
        actor: Piece,
        action: &AbilityAction,
        definition: &ActiveAbilityDefinition,
    ) -> Result<ActionImpact, Error> {
        let cause = if matches!(definition.effect, ActiveAbilityEffect::SelfDestruct { .. }) {
            CaptureCause::SelfDestruct
        } else {
            self.capture_origin_or(CaptureCause::Ability).cause
        };
        let origin = CaptureOrigin::from_piece(cause, actor);
        let impact = self.with_capture_origin(origin, |battle| {
            if let Some(kind) = action.copied_kind {
                battle.with_copied_kind(action.from, actor, kind, |battle, effective_actor| {
                    battle.resolve_active_effect(effective_actor, action, definition.effect)
                })
            } else {
                battle.resolve_active_effect(actor, action, definition.effect)
            }
        })?;
        if matches!(definition.condition, Condition::OncePerTurn) {
            self.mechanics
                .turn_used
                .insert(AbilityUse::Active(actor.id, definition.id));
        }
        if definition.cooldown() > 0 {
            self.mechanics
                .ability_cooldowns
                .insert((actor.id, definition.id), definition.cooldown());
        }
        if matches!(definition.cost, Cost::CorpseBag) {
            self.execute_effect_follow_up(EffectCommand::ChangeSelectedStatus {
                target: actor.id,
                change: StatusChange::Reduce(StatusId::CorpseBags, 1),
            })?;
        }
        Ok(impact)
    }
}
