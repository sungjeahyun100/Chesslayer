use super::super::roster::recruit_placements;
use super::*;

pub(super) struct CombatNode;

impl NodeDefinition for CombatNode {
    fn state<'a>(&self, game: &'a Game) -> NodeState<'a> {
        NodeState::Combat {
            battle: &game.battle,
        }
    }

    fn snapshot(&self, game: &Game, view: &mut Snapshot) {
        let reward_active = game.reward_is_active();
        let reward_available = reward_active;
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
        view.recruit_placements = if reward_active
            || game.phase == RunPhase::Rest
            || game
                .event_view()
                .is_some_and(|event| matches!(event.service, EventService::Recruit { .. }))
        {
            recruit_placements(game)
        } else {
            vec![]
        };
        view.can_continue_reward = reward_available && game.can_continue_reward();
        view.reward_continuation = game.reward_continuation();
        view.reward_recruit_claimed = reward_active && game.reward_recruit_claimed();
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
        if game.phase == RunPhase::Reward {
            let mut actions = vec![];
            if view.can_continue_reward {
                actions.push("continue_reward");
            }
            if view.reward_offers.iter().any(|offer| {
                offer.can_claim && !matches!(offer.reward, RewardView::Recruit { .. })
            }) {
                actions.push("claim_reward_offer");
            }
            if view
                .reward_offers
                .iter()
                .any(|offer| offer.can_claim && matches!(offer.reward, RewardView::Recruit { .. }))
            {
                actions.push("recruit");
            }
            if !view.reinforcement_options.is_empty() {
                actions.push("reinforce");
            }
            if !view.hunger_protection_options.is_empty() {
                actions.push("protect_hunger");
            }
            return actions;
        }
        let NodeState::Combat { battle } = self.state(game) else {
            unreachable!()
        };
        if battle.phase != Phase::Active {
            return vec![];
        }
        if battle.turn == ENEMY {
            return vec!["enemy_step"];
        }
        if battle.is_time_stopped(PLAYER) {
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
        actions
    }

    fn dispatch(&self, game: &mut Game, command: Command) -> Result<NodeTransition, String> {
        match command {
            Command::Ambush { from, to, victim } => {
                game.require_player()?;
                let (from, to, victim) = (battle_pos(from)?, battle_pos(to)?, battle_pos(victim)?);
                if !game.perform_action(|battle| {
                    Ok(battle.generated_battle_actions(from)?.into_iter().find(|candidate| {
                        matches!(candidate.action(), BattleAction::Move(action)
                            if candidate.action().destination() == to
                                && battle.ambush_victim(action) == Some(victim))
                    }))
                })? {
                    return Err("합법적인 변칙 기습이 아닙니다.".into());
                }
            }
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
                            (last.move_to == to && last.transition.as_deref() == promotion_key
                                && battle.ambush_victim(action).is_none())
                                .then_some((!action.free_move, candidate))
                        })
                        .min_by_key(|(spends_right, _)| *spends_right)
                        .map(|(_, candidate)| candidate))
                })? {
                    return Err("합법적인 이동이 아닙니다.".into());
                }
            }
            Command::ResolveEffect { target } => game.resolve_effect(target)?,
            Command::UseAbility {
                from,
                ability,
                targets,
                copied_kind,
            } => {
                game.use_player_ability(from, ability, targets, copied_kind)?;
            }
            Command::Reinforce { id } => {
                if game.phase != RunPhase::Reward
                    || game.reinforcement_used
                    || !relics_enable(&game.relics, RunRule::Reinforce)
                {
                    return Err("지금은 충원할 수 없습니다.".into());
                }
                if id >= super::super::roster::FIRST_RECRUIT_ID {
                    return Err("시작 진형의 기물만 충원할 수 있습니다.".into());
                }
                let mut roster = game.battle.outcome();
                let index = roster
                    .iter()
                    .position(|p| p.id == id)
                    .ok_or("시작 진형의 기물만 충원할 수 있습니다.")?;
                if roster[index].position.is_some() {
                    return Err("사망한 기물을 선택하세요.".into());
                }
                let origin = roster[index].origin;
                if roster.iter().any(|p| p.position == Some(origin)) {
                    return Err("초기 칸이 점유되어 있습니다.".into());
                }
                let base_kind = game
                    .piece_pricing(roster[index].kind)
                    .map_or(roster[index].kind, |pricing| pricing.base_kind);
                let p = &mut roster[index];
                let royal = p.persistent.get("royal").copied();
                let permanent_incapacitated = p.saved_status(StatusId::Incapacitated);
                p.kind = base_kind;
                p.position = Some(origin);
                p.moved = false;
                p.upgrades.clear();
                p.persistent.clear();
                if let Some(value) = royal {
                    p.persistent.insert("royal".into(), value);
                }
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
                game.battle.end_turn().map_err(engine_error)?;
                game.events();
                game.check_finish()?;
                if game.phase == RunPhase::Combat {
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
            Command::ClaimRewardOffer { id } => game.claim_reward_offer(id)?,
            Command::Recruit {
                offer_id,
                cell,
                replace_id,
            } => game.recruit_reward_offer(offer_id, cell, replace_id)?,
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
            self.battle_time_remaining_ms = None;
            self.battle_undo_stack.clear();
            if winner == PLAYER || self.nodes.duel.is_some() {
                self.battle_start_checkpoint = None;
            }
            self.debug_event("battle_end_before", None, None, "전투 종료 처리 시작");
            self.resource_effects();
            // A duel owns a temporary board. Never run normal rewards, run defeat or
            // carried-stat cleanup against the one-piece roster.
            if let Some(duel) = self.nodes.duel.take() {
                let events = std::mem::take(&mut self.battle.combat_events);
                self.battle = std::sync::Arc::unwrap_or_clone(duel.expedition);
                self.battle.combat_events = events;
                self.round = duel.round;
                self.phase = RunPhase::Event;
                self.plan_enemy_turn();
                self.finish_event_duel(duel.instance_id, winner == PLAYER)?;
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
            let gold = self.battle.relic_victory_gold(self.victory_gold());
            self.save_carried_stats();
            self.battle.reset_after_battle().map_err(engine_error)?;
            self.debug_event("roster_reset", None, None, "생존 위치와 전투 상태 정리");
            if winner == PLAYER {
                self.record_node_clear();
                self.phase = RunPhase::Reward;
                self.gold = self.gold.saturating_add(gold);
                self.reinforcement_used = false;
                self.hunger_protection_used = false;
                if self
                    .current_node
                    .is_some_and(|id| self.map.nodes[id].kind == NodeKind::Boss)
                {
                    self.bosses_defeated += 1;
                }
                self.generate_rewards()?;
                self.log(format!("전투 승리 · {reason:?} · 금화 +{gold}"));
                self.debug_event("battle_end_after", None, None, "전투 승리 및 보상 생성");
            } else {
                self.phase = RunPhase::Defeat;
                self.log(format!("패배 · {reason:?}"));
                self.debug_event("battle_end_after", None, None, "전투 패배");
            }
        }
        Ok(())
    }
}
