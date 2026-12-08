//! progression rules. The call sites retain their original ordering.
use super::*;

impl Game {
    pub fn begin_legacy_expansion_replay(&mut self) {
        self.legacy_expansion_content = true;
        self.assign_map_relics();
    }

    pub(super) fn assign_map_relics(&mut self) {
        let pool = self.relic_pool();
        let mut rng = Rng::new(self.seed ^ 0x0300_00ab);
        for node in &mut self.map.nodes {
            if node.relic.is_some() {
                node.relic = (!pool.is_empty()).then(|| pool[rng.index(pool.len())]);
            }
        }
    }
    pub fn available_nodes(&self) -> Vec<usize> {
        if self.phase != RunPhase::Map {
            return vec![];
        }
        match self.current_node {
            None => self.map.starts(),
            Some(id) if self.completed.contains(&id) => self.map.nodes[id].next.clone(),
            Some(_) => vec![],
        }
    }
    pub(super) fn complete_node(&mut self) {
        let id = self.current_node.expect("content requires a selected node");
        self.record_node_clear();
        if !self.completed.contains(&id) {
            self.completed.push(id);
        }
        self.last_cleared_node = Some(id);
        self.phase = RunPhase::Map;
        self.complete_event();
    }
    pub(super) fn record_node_clear(&mut self) {
        let Some(id) = self.current_node else {
            return;
        };
        // Traversal only moves forward; the sole revisit is this node's rewards.
        // A won battle counts immediately, before its reward screen is closed.
        if self.last_counted_node != Some(id) {
            self.cleared_stages += 1;
            self.last_counted_node = Some(id);
        }
    }
    pub(super) fn continue_reward(&mut self) -> Result<(), String> {
        let mut next = self.clone();
        next.battle.combat_events.clear();
        next.finish_reward_stage()?;
        *self = next;
        Ok(())
    }
    pub(super) fn can_continue_reward(&self) -> bool {
        self.reward_is_active()
            && (self.current_node.is_some_and(|id| self.completed.contains(&id))
                || (self.definition.rewards.can_continue)(self))
    }
    pub(super) fn reward_continuation(&self) -> Option<RewardContinuation> {
        if !self.reward_is_active() {
            return None;
        }
        let id = self.current_node.expect("reward requires a selected node");
        Some(if self.completed.contains(&id) || self.map.nodes[id].kind != NodeKind::Boss {
            RewardContinuation::Map
        } else {
            self.boss_reward_continuation()
        })
    }

    fn boss_reward_continuation(&self) -> RewardContinuation {
        if self.final_battle {
            RewardContinuation::Victory
        } else if self.mode != RunMode::Campaign || self.floor != u32::from(self.campaign_last_floor()) {
            RewardContinuation::NextFloor
        } else if self.definition.route.finale.is_some() {
            RewardContinuation::Finale
        } else {
            RewardContinuation::Victory
        }
    }

    pub(super) fn finish_reward_stage(&mut self) -> Result<(), String> {
        if !self.can_continue_reward() {
            return Err("지금은 다음으로 진행할 수 없습니다.".into());
        }
        self.debug_event("reward_continue_before", None, None, "보상 화면 종료 전");
        let continuation = self.reward_continuation().expect("active reward has a destination");
        let id = self.current_node.expect("reward requires a selected node");
        if self.completed.contains(&id) {
            self.phase = RunPhase::Map;
        } else {
            self.complete_node();
            if continuation != RewardContinuation::Map {
                self.finish_boss()?;
            }
        }
        self.debug_event("reward_continue_after", None, None, "노드 완료 및 다음 진행 반영");
        Ok(())
    }
    pub(super) fn finish_boss(&mut self) -> Result<(), String> {
        self.debug_event("floor_transition_before", None, None, "보스 격파 후 층 처리 시작");
        let mut roster = self.battle.outcome();
        let mut occupied: HashSet<_> = roster.iter().filter_map(|p| p.position).collect();
        let mut revived = 0;
        for piece in roster.iter_mut().filter(|p| p.position.is_none()) {
            let position = if !occupied.contains(&piece.origin) {
                piece.origin
            } else {
                (0..8)
                    .rev()
                    .flat_map(|rank| (0..8).map(move |file| Position::new(file, rank)))
                    .find(|pos| !occupied.contains(pos))
                    .ok_or("아군을 부활시킬 빈 칸이 없습니다.")?
            };
            occupied.insert(position);
            piece.position = Some(position);
            piece.moved = false;
            revived += 1;
        }
        if revived > 0 {
            self.battle
                .replace_roster_at_rest(roster)
                .map_err(engine_error)?;
            self.log(format!(
                "보스 격파: 아군 기물 {revived}기가 회복되었습니다."
            ));
        }
        if let Some(capacity) = self.ammo_capacity() {
            self.ammo = Some(capacity);
        }
        if self.final_battle {
            self.phase = RunPhase::Victory;
            self.log(self.definition.route.finale.as_ref()
                .map_or("원정을 완수했습니다.", |finale| finale.victory_message));
            self.debug_event("floor_transition_after", None, None, "최종 원정 완료");
            return Ok(());
        }
        // Incapacitation lasts within one floor, across its battles.
        let mut roster = self.battle.outcome();
        for piece in &mut roster {
            content::statuses::expire_floor_statuses(&mut piece.persistent);
        }
        self.battle
            .replace_roster_at_rest(roster)
            .map_err(engine_error)?;
        let continuation = self.boss_reward_continuation();
        if continuation == RewardContinuation::Victory {
            self.phase = RunPhase::Victory;
            self.log("원정을 완수했습니다.");
            return Ok(());
        }
        self.final_battle = continuation == RewardContinuation::Finale;
        if !self.final_battle {
            self.floor += 1;
        }
        self.current_node = None;
        self.path.clear();
        self.completed.clear();
        self.reward_state.clear();
        self.last_cleared_node = None;
        self.last_counted_node = None;
        self.phase = RunPhase::Map;
        let seed = if self.mode == RunMode::Endless {
            self.seed
        } else {
            self.seed ^ self.floor.wrapping_mul(0x9e37_79b9)
        };
        self.map = self.generate_map(seed)?;
        self.assign_map_relics();
        self.log(if self.final_battle {
            "최종 결전으로 향합니다."
        } else {
            "다음 층으로 향합니다."
        });
        self.debug_event("floor_transition_after", None, None, "다음 층 지도 생성 완료");
        Ok(())
    }
    pub(super) fn unlock_boss(&mut self) {
        if self.mode != RunMode::Campaign {
            return;
        }
        if self.final_battle {
            self.progress.final_defeated = true;
        }
    }
    pub(super) fn check_finish(&mut self) -> Result<(), String> {
        if self.phase != RunPhase::Combat {
            return Ok(());
        }
        if let GameResult::Win { winner, reason } = self.battle.result {
            self.debug_event("battle_end_before", None, None, "전투 종료 처리 시작");
            self.resource_effects();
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
            if let Some(state) = &mut self.card_state { state.combat = CardCombat::default(); }
            self.debug_event("combat_cards_reset", None, None, "전투 카드 상태 초기화");
            if winner == PLAYER {
                self.record_node_clear();
                self.phase = RunPhase::Reward;
                self.gold += (self.definition.rewards.victory_gold)(self.node_kind(), self.is_ambush());
                self.reinforcement_used = false;
                self.hunger_protection_used = false;
                if self
                    .current_node
                    .is_some_and(|id| self.map.nodes[id].kind == NodeKind::Boss)
                {
                    self.bosses_defeated += 1;
                    self.unlock_boss();
                }
                self.generate_rewards();
                self.debug_event("reward_generated", None, None, "실제 보상 생성 완료");
                self.event_state.ambush_combat = false;
                self.log(match reason {
                    ResultReason::SelfDefense => "승리! 호신용품으로 적 로얄이 사망했습니다.",
                    ResultReason::RacingGoal => "승리! 킹이 상대 진영 끝 랭크에 도달했습니다.",
                    ResultReason::HillGoal => "승리! 언덕의 왕이 중앙에 도달했습니다.",
                    _ => "승리! 적 로얄을 직접 포획했습니다.",
                });
                self.log("생존 기물이 시작 칸으로 복귀합니다.");
            } else {
                self.phase = RunPhase::Defeat;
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

#[cfg(test)]
mod tests {
    use super::*;
    use content::pieces::RIFLEMAN;

    #[test]
    fn monopiece_encounters_use_the_authored_formation_on_campaign_floor_three() {
        let mut game = Game::new_run("avenger", 17, 3, Progress::default()).unwrap();
        let id = game.available_nodes()[0];
        let encounter = &ENCOUNTERS[game.map.nodes[id].encounter.unwrap()];
        assert_eq!(encounter.floor, 3);
        assert_eq!(encounter.tier, content::encounters::EncounterTier::Normal);

        game.dispatch(Command::SelectNode { id }).unwrap();
        let enemies: Vec<_> = game
            .battle
            .board
            .cells()
            .iter()
            .flatten()
            .filter(|piece| piece.owner == ENEMY)
            .collect();
        assert_eq!(enemies.len(), 1);
        let (position, royal) = game.battle.piece_position(encounter.royal_id).unwrap();
        let placement = encounter.placements[0];
        assert!(pieces::is_monster_only(royal.kind));
        assert_eq!(royal.kind, placement.kind);
        assert_eq!(position, Position::new(placement.file, placement.rank));
        assert_eq!(game.battle.royal_id, royal.id);
    }

    #[test]
    fn monopiece_monsters_remain_unavailable_in_the_sandbox() {
        let mut sandbox = crate::sandbox::Sandbox::new().unwrap();
        sandbox.place(PAWN, PLAYER, 0).unwrap();
        for kind in [pieces::KILLER_QUEEN, pieces::NOVA_PHOENIX, pieces::DIVINE_EGG] {
            assert!(pieces::ALL.iter().all(|p| p.kind != kind));
            assert!(sandbox.place(kind, ENEMY, 1).is_err());
            assert!(sandbox.change_kind(0, kind).is_err());
        }
    }

    #[test]
    fn revised_campaign_enters_the_finale_after_the_phoenix_reward_and_floor_cleanup() {
        let mut game = Game::new_run("avenger", 19, 1, Progress::default()).unwrap();
        let legacy = Game::new_run_with_route(
            "avenger",
            19,
            1,
            Progress::default(),
            RunMode::Campaign,
            CampaignRoute::Legacy,
        )
        .unwrap();
        assert_eq!(game.map, legacy.map);

        for floor in 1..=3 {
            game.debug_jump(floor, MAP_ROWS).unwrap();
            let id = game.available_nodes()[0];
            assert_eq!(game.map.nodes[id].kind, NodeKind::Boss);
            let encounter = ENCOUNTERS[game.map.nodes[id].encounter.unwrap()];
            game.dispatch(Command::SelectNode { id }).unwrap();
            if floor == 2 {
                assert_eq!(encounter.name, "최종진화체");
            }
            assert!(game
                .battle
                .board
                .cells()
                .iter()
                .flatten()
                .filter(|piece| piece.owner <= ENEMY)
                .all(|piece| game.battle.status(piece.id).arbiter == (floor == 2)));
            if floor < 3 {
                game.debug_finish_battle(PLAYER).unwrap();
                assert_eq!(
                    game.snapshot().reward_continuation,
                    Some(RewardContinuation::NextFloor)
                );
                game.dispatch(Command::ContinueReward).unwrap();
                assert_eq!(
                    (game.phase, game.floor),
                    (RunPhase::Map, u32::from(floor + 1))
                );
                continue;
            }

            assert_eq!(encounter.name, "신성 불사조");
            let royal = game.battle.royal_id;
            assert_eq!(
                game.battle
                    .board
                    .cells()
                    .iter()
                    .flatten()
                    .filter(|piece| piece.owner == ENEMY)
                    .count(),
                1
            );
            assert_eq!(
                game.battle.piece_position(royal).unwrap().1.kind,
                pieces::NOVA_PHOENIX
            );
            assert!(!game.battle.status(royal).arbiter);
            game.battle.force_remove(&[1, royal]).unwrap();
            game.check_finish().unwrap();
            assert_eq!(game.phase, RunPhase::Combat);
            let (_, egg) = game.battle.piece_position(royal).unwrap();
            assert_eq!(egg.kind, pieces::NOVA_PHOENIX);
            assert_eq!(game.battle.active_layer(egg), pieces::NOVA_PHOENIX_EGG_LAYER);
            game.battle.force_remove(&[royal]).unwrap();
            game.check_finish().unwrap();
            assert_eq!(game.phase, RunPhase::Reward);
            assert_eq!(
                game.snapshot().reward_continuation,
                Some(RewardContinuation::Finale)
            );
            assert_eq!(game.capture_records().last().unwrap().victim_id, royal);
            assert_eq!(
                game.capture_records().last().unwrap().victim_layer,
                pieces::NOVA_PHOENIX_EGG_LAYER
            );
            assert!(!game.final_battle);
            assert!(game.battle.piece_position(1).is_none());
            game.ammo = Some(0);
            let mut roster = game.battle.outcome();
            roster
                .iter_mut()
                .find(|piece| piece.id == 5)
                .unwrap()
                .persistent
                .insert("incapacitated".into(), 1);
            game.battle.replace_roster_at_rest(roster).unwrap();
            game.dispatch(Command::ContinueReward).unwrap();
        }

        assert_eq!(
            (game.phase, game.floor, game.bosses_defeated),
            (RunPhase::Map, 3, 3)
        );
        assert!(game.final_battle);
        assert_eq!(game.map, ActMap::single_boss(content::encounters::DICTATOR_BOSS));
        assert_eq!(game.snapshot().campaign_last_floor, Some(3));
        assert!(game.battle.piece_position(1).is_some());
        assert_eq!(game.ammo, game.ammo_capacity());
        assert!(game
            .battle
            .player_pieces()
            .iter()
            .all(|p| !p.persistent.contains_key("incapacitated")));
        game.dispatch(Command::SelectNode { id: 0 }).unwrap();
        assert!(game.battle.boss().is_some());
        assert!(game.battle.board.cells().iter().flatten()
            .all(|piece| !game.battle.status(piece.id).arbiter));
        game.debug_finish_battle(PLAYER).unwrap();
        game.dispatch(Command::ContinueReward).unwrap();
        assert_eq!(game.phase, RunPhase::Victory);
        assert!(game.progress.final_defeated);
    }

    #[test]
    fn ammunition_persists_through_combat_and_refills_on_floor_transition() {
        let mut game = Game::new("avenger", 13).unwrap();
        assert_eq!(
            (game.snapshot().ammo, game.snapshot().ammo_capacity),
            (Some(10), Some(10))
        );
        let mut players = Battle::standard_roster();
        for p in &mut players {
            if p.kind != KING && p.kind != BISHOP {
                p.position = None;
            }
        }
        let rifle = players.iter_mut().find(|p| p.kind == BISHOP).unwrap();
        rifle.kind = RIFLEMAN;
        rifle.position = Some(Position::new(4, 6));
        rifle.upgrades = vec!["rifleman".into()];
        let mut battle = Battle::new(BattleStart {
            players,
            encounter: Encounter {
                enemies: vec![
                    EnemyPiece {
                        id: 100,
                        kind: KING,
                        position: Position::new(7, 0),
                    },
                    EnemyPiece {
                        id: 101,
                        kind: PAWN,
                        position: Position::new(4, 4),
                    },
                ],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        })
        .unwrap();
        battle.set_ammunition(10);
        battle.configure_mana(ManaPolicy {
            initial: BASE_MANA,
            turn_start: ManaRecovery::Reset(BASE_MANA),
        });
        game.battle = battle;
        let from = Position::new(4, 6);
        let shot = game
            .battle
            .special_actions(from)
            .into_iter()
            .find(|a| a.first.take == Position::new(4, 4))
            .unwrap();
        game.battle.apply_piece_action(&shot).unwrap();
        game.resource_effects();
        assert_eq!(game.ammo, Some(9));
        assert_eq!(game.battle.mana(), Some(3));
        game.ammo = Some(0);
        game.battle.set_ammunition(0);
        assert!(game.battle.special_actions(from).is_empty());
        game.current_node = game
            .map
            .nodes
            .iter()
            .position(|node| node.encounter.is_some());
        game.start_battle().unwrap();
        assert_eq!(
            game.snapshot().ammo,
            Some(0),
            "shells persist between battles"
        );
        game.battle.phase = Phase::Finished;
        game.phase = RunPhase::Rest;
        game.current_node = Some(0);
        game.dispatch(Command::RestSupply { id: 0 }).unwrap();
        assert_eq!(game.ammo, Some(1));
        game.debug_enter_node(NodeKind::Boss, Some(content::encounters::VANGUARD_BOSS))
            .unwrap();
        game.debug_finish_battle(PLAYER).unwrap();
        assert_eq!(game.phase, RunPhase::Reward);
        let deck = game.card_state().unwrap().deck.clone();
        let gold = game.gold;
        game.dispatch(Command::ContinueReward).unwrap();
        assert_eq!((game.phase, game.floor), (RunPhase::Map, 2));
        assert!(game.current_node.is_none());
        assert!(!game.available_nodes().is_empty());
        assert_eq!(game.ammo, game.ammo_capacity());
        assert_eq!(game.card_state().unwrap().deck, deck);
        assert_eq!(game.gold, gold);
    }
}
