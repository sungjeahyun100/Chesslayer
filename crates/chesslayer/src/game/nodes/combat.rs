use super::*;

pub(super) struct CombatNode;

impl NodeDefinition for CombatNode {
    fn state<'a>(&self, game: &'a Game) -> NodeState<'a> {
        NodeState::Combat {
            battle: &game.battle,
            rewards: &game.nodes.reward,
        }
    }

    fn snapshot(&self, game: &Game, view: &mut Snapshot) {
        let NodeState::Combat { rewards, .. } = self.state(game) else {
            unreachable!()
        };
        let reward_active = game.reward_is_active();
        let reward_available = reward_active && !game.ppongtta_choice_pending();
        view.reward_choice = rewards.legacy_choice();
        view.upgrade_claimed = game.reward_upgrades_claimed() > 0;
        view.rewards = rewards
            .legacy_offers()
            .filter(|_| reward_active)
            .map(|offer| RewardView::from_reward(&offer.reward))
            .collect();
        view.reward_offers = game
            .reward_offers()
            .iter()
            .filter(|_| reward_active)
            .map(|offer| RewardOfferView {
                id: offer.id,
                claimed: offer.is_claimed(),
                can_claim: reward_available && game.can_claim_offer(offer),
                reward: RewardView::from_reward(&offer.reward),
            })
            .collect();
        view.can_continue_reward = reward_available && game.can_continue_reward();
        view.reward_continuation = game.reward_continuation();
        view.can_claim_upgrade =
            reward_available && (game.definition.rewards.can_claim_upgrade)(game);
        view.reward_upgrades_claimed = game.reward_upgrades_claimed();
    }

    fn on_enter(&self, game: &mut Game, spec: Option<&NodeSpec>) -> Result<NodeTransition, String> {
        let spec = match spec {
            Some(NodeSpec::Battle(spec)) => Some(spec),
            _ => None,
        };
        game.start_battle_with_spec(spec)?;
        Ok(NodeTransition::Stay)
    }

    fn available_actions(&self, game: &Game, view: &Snapshot) -> Vec<&'static str> {
        if !view.ppongtta_options.is_empty() {
            return vec!["choose_ppongtta_piece"];
        }
        if game.phase == RunPhase::Reward {
            let mut actions = vec![];
            if view.can_continue_reward {
                actions.push("continue_reward");
            }
            if view.can_claim_upgrade {
                actions.push("claim_upgrade");
            }
            if view.reward_offers.iter().any(|offer| offer.can_claim) {
                actions.push("claim_reward_offer");
            }
            if !view.reinforcement_options.is_empty() {
                actions.push("reinforce");
            }
            if !view.hunger_protection_options.is_empty() {
                actions.push("protect_hunger");
            }
            return actions;
        }
        let NodeState::Combat { battle, .. } = self.state(game) else {
            unreachable!()
        };
        if battle.phase != Phase::Active {
            return vec![];
        }
        if battle.turn == ENEMY {
            return vec!["enemy_step"];
        }
        if battle.time_stop().is_some() {
            return vec!["end_turn"];
        }
        if battle.pending_choice().is_some() {
            return vec!["resolve_effect"];
        }
        let mut actions = vec!["end_turn"];
        if !view.moves.is_empty() {
            actions.push("move");
        }
        if !view.abilities.is_empty() {
            actions.push("use_ability");
        }
        if view.hand.iter().any(|card| card.disabled_reason.is_none()) {
            actions.push("play_card");
        }
        actions
    }

    fn dispatch(&self, game: &mut Game, command: Command) -> Result<NodeTransition, String> {
        match command {
            Command::Move {
                from,
                to,
                promotion,
            } => {
                game.require_player()?;
                let from = battle_pos(from)?;
                let to = battle_pos(to)?;
                let promotion_key = promotion
                    .map(|kind| {
                        game.battle
                            .piece_definition(kind)
                            .map(|d| d.key)
                            .ok_or("등록되지 않은 승격 대상입니다.")
                    })
                    .transpose()?;
                if !game.perform_action(|battle| {
                    Ok(battle
                        .generated_battle_actions(from)?
                        .into_iter()
                        .filter_map(|candidate| {
                            let BattleAction::Move(action) = candidate.action() else {
                                return None;
                            };
                            let last = action.steps().last()?;
                            (last.move_to == to && last.transition.as_deref() == promotion_key)
                                .then_some((!action.free_move, candidate))
                        })
                        .min_by_key(|(spends_right, _)| *spends_right)
                        .map(|(_, candidate)| candidate))
                })? {
                    return Err("합법적인 이동이 아닙니다.".into());
                }
            }
            Command::PlayNamedCard { id, target, name } => {
                game.play_card(
                    id,
                    content::cards::CardSelection {
                        name: Some(name),
                        ..content::cards::CardSelection::single(Some(target))
                    },
                )?;
            }
            Command::PlayCard { id, target } => {
                game.play_card(id, content::cards::CardSelection::single(target))?
            }
            Command::PlayCardSelection {
                id,
                targets,
                upgrades,
            } => game.play_card(
                id,
                content::cards::CardSelection {
                    targets,
                    upgrades: upgrades.into_iter().map(|u| (u.id, u.target)).collect(),
                    ..Default::default()
                },
            )?,
            Command::ResolveEffect { target } => game.resolve_effect(target)?,
            Command::SpecialAction { from, to } => {
                game.require_player()?;
                let from = pos(from)?;
                let to = pos(to)?;
                if !game.perform_action(|battle| {
                    Ok(battle
                        .generated_battle_actions(from)?
                        .into_iter()
                        .find(|candidate| {
                            matches!(candidate.action(), BattleAction::Ability(action)
                            if action.id != ActiveAbilityId::KingReposition
                                && action.targets.as_slice() == [to])
                        }))
                })? {
                    return Err("사용할 수 없는 특수 능력 대상입니다.".into());
                }
            }
            Command::UseAbility {
                from,
                ability,
                targets,
            } => {
                game.use_player_ability(from, ability, targets)?;
            }
            Command::KingReposition { from, targets } => {
                game.use_player_ability(from, ActiveAbilityId::KingReposition, targets)?;
            }
            Command::Reinforce { id } => {
                if game.phase != RunPhase::Reward
                    || game.reinforcement_used
                    || !relics_enable(&game.relics, RunRule::Reinforce)
                {
                    return Err("지금은 충원할 수 없습니다.".into());
                }
                let mut roster = game.battle.outcome();
                let baseline = (game.definition.starting_roster)();
                let base = baseline
                    .iter()
                    .find(|p| p.id == id)
                    .ok_or("초기 부대 기물만 충원할 수 있습니다.")?;
                if roster.iter().any(|p| p.position == Some(base.origin)) {
                    return Err("초기 칸이 점유되어 있습니다.".into());
                }
                let p = roster
                    .iter_mut()
                    .find(|p| p.id == id && p.position.is_none())
                    .ok_or("사망한 기물을 선택하세요.")?;
                let permanent_incapacitated = p.saved_status(StatusId::Incapacitated);
                *p = base.clone();
                if let Some(value) = permanent_incapacitated {
                    p.set_saved_status(StatusId::Incapacitated, Some(value));
                }
                game.battle
                    .replace_roster_at_rest(roster)
                    .map_err(engine_error)?;
                game.reinforcement_used = true;
                game.log("충원: 선택한 기물이 초기 단계로 돌아왔습니다.");
            }
            Command::ProtectHunger { id } => {
                if game.phase != RunPhase::Reward
                    || game.hunger_protection_used
                    || !relics_enable(&game.relics, RunRule::ProtectHunger)
                {
                    return Err("지금은 마지막 접시를 사용할 수 없습니다.".into());
                }
                let mut roster = game.battle.outcome();
                let p = roster
                    .iter_mut()
                    .find(|p| {
                        p.id == id && p.persistent.get("hunger_worsened").copied().unwrap_or(0) > 0
                    })
                    .ok_or("허기가 악화된 아군을 선택하세요.")?;
                if let Some(hunger) = p.saved_status(StatusId::Hunger) {
                    p.set_saved_status(StatusId::Hunger, Some((hunger - 1).max(0)));
                }
                p.persistent.remove("hunger_worsened");
                game.battle
                    .replace_roster_at_rest(roster)
                    .map_err(engine_error)?;
                game.hunger_protection_used = true;
                game.log("마지막 접시: 선택한 아군의 허기 악화를 방지했습니다.");
            }
            Command::EndTurn => {
                game.require_player()?;
                let frozen = game.battle.time_stop().is_some();
                game.battle.end_turn().map_err(engine_error)?;
                game.events();
                game.check_finish()?;
                if game.phase == RunPhase::Combat {
                    if let Some(state) = game.card_state.as_mut().filter(|_| !frozen) {
                        state.combat.end_turn();
                    }
                    game.log("플레이어가 턴을 마쳤습니다.");
                }
            }
            Command::EnemyStep => game.enemy_step()?,
            Command::EnemyStepSelected { from, index } => game.enemy_step_selected(from, index)?,
            Command::EnemyPieceStepSelected { piece_id, index } => {
                game.enemy_piece_step_selected(piece_id, index)?;
            }
            Command::EnemyAbilitySelected {
                from,
                ability,
                targets,
                copied_kind,
            } => {
                game.enemy_battle_step_selected(Some(BattleAction::Ability(AbilityAction {
                    from: battle_pos(from)?,
                    id: ability,
                    targets: targets
                        .into_iter()
                        .map(battle_pos)
                        .collect::<Result<_, _>>()?,
                    copied_kind,
                })))?;
            }
            Command::ChooseReward { index } => {
                // Retain the original one-step command for saved command streams and callers.
                game.claim_legacy_reward(index, true)?;
            }
            Command::ClaimReward { index } => game.claim_legacy_reward(index, false)?,
            Command::ClaimRewardOffer { id } => game.claim_reward_offer(id, false)?,
            Command::ClaimUpgrade { id, target } => game.claim_upgrade(id, target)?,
            Command::ContinueReward => return Ok(NodeTransition::ContinueReward),
            _ => return Err("이 노드에서 실행할 수 없는 행동입니다.".into()),
        }
        Ok(NodeTransition::Stay)
    }
}

impl Game {
    pub(in crate::game) fn require_player(&self) -> Result<(), String> {
        if self.phase != RunPhase::Combat || self.battle.turn != PLAYER {
            return Err("플레이어의 전투 턴에만 사용할 수 있습니다.".into());
        }
        if self.battle.pending_choice().is_some() {
            return Err("먼저 발동한 효과의 대상을 선택하세요.".into());
        }
        Ok(())
    }
    pub(in crate::game) fn check_finish(&mut self) -> Result<(), String> {
        if self.phase != RunPhase::Combat {
            return Ok(());
        }
        if let GameResult::Win { winner, reason } = self.battle.result {
            self.debug_event("battle_end_before", None, None, "전투 종료 처리 시작");
            self.resource_effects();
            // A duel owns a temporary board. Never run normal rewards, run defeat or
            // carried-stat cleanup against the one-piece roster.
            if let Some(duel) = self.nodes.duel.take() {
                let events = std::mem::take(&mut self.battle.combat_events);
                self.battle = std::sync::Arc::unwrap_or_clone(duel.expedition);
                self.battle.combat_events = events;
                self.ammo = duel.ammo;
                self.round = duel.round;
                self.phase = RunPhase::Event;
                self.plan_enemy_turn();
                (duel.finish)(self, winner == PLAYER)?;
                self.debug_event("battle_end_after", None, None, "이벤트 전투 결과 반영");
                return Ok(());
            }
            if self.simulator {
                self.phase = if winner == PLAYER {
                    RunPhase::Victory
                } else {
                    RunPhase::Defeat
                };
                self.log(if winner == PLAYER {
                    format!("시뮬레이터 승리 · {reason:?}")
                } else {
                    format!("시뮬레이터 패배 · {reason:?}")
                });
                return Ok(());
            }
            if let Some(on_battle_finished) = self.definition.on_battle_finished {
                on_battle_finished(self);
            }
            self.save_carried_stats();
            self.battle.reset_after_battle().map_err(engine_error)?;
            self.debug_event("roster_reset", None, None, "생존 위치와 전투 상태 정리");
            if let Some(state) = &mut self.card_state {
                state.combat = CardCombat::default();
            }
            self.debug_event("combat_cards_reset", None, None, "전투 카드 상태 초기화");
            if winner == PLAYER {
                self.record_node_clear();
                self.phase = RunPhase::Reward;
                let gold = (self.definition.rewards.victory_gold)(self);
                self.gold = self.gold.saturating_add(gold);
                self.reinforcement_used = false;
                self.hunger_protection_used = false;
                if self
                    .current_node
                    .is_some_and(|id| self.map.nodes[id].kind == NodeKind::Boss)
                {
                    self.bosses_defeated += 1;
                    self.unlock_boss();
                }
                self.generate_rewards()?;
                self.debug_event("reward_generated", None, None, "실제 보상 생성 완료");
                self.nodes.event.ambush_combat = false;
                self.log(match reason {
                    ResultReason::SelfDefense => "승리! 호신용품으로 적 로얄이 사망했습니다.",
                    ResultReason::RacingGoal => "승리! 킹이 상대 진영 끝 랭크에 도달했습니다.",
                    ResultReason::HillGoal => "승리! 언덕의 왕이 중앙에 도달했습니다.",
                    _ => "승리! 적 로얄을 직접 포획했습니다.",
                });
                self.log("생존 기물이 시작 칸으로 복귀합니다.");
            } else {
                self.phase = RunPhase::Defeat;
                self.exit_node(NodeExit::Defeated);
                self.debug_event("run_defeat", None, None, "원정 패배 확정");
                self.log(match reason {
                    ResultReason::Counterattack => "역습으로 킹을 잃었습니다. 원정이 끝났습니다.",
                    ResultReason::RacingGoal => {
                        "적 킹이 아군 진영 끝 랭크에 도달했습니다. 원정이 끝났습니다."
                    }
                    ResultReason::HillGoal => {
                        "적 언덕의 왕이 중앙에 도달했습니다. 원정이 끝났습니다."
                    }
                    _ => "킹이 포획되었습니다. 원정이 끝났습니다.",
                });
            }
            self.debug_event("battle_end_after", None, None, "전투 종료 처리 완료");
        }
        Ok(())
    }
}
