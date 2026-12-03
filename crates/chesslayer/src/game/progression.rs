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
                node.relic = Some(pool[rng.index(pool.len())]);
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
        if self.phase != RunPhase::Reward {
            return Err("지금은 다음으로 진행할 수 없습니다.".into());
        }
        self.debug_event("reward_continue_before", None, None, "보상 화면 종료 전");
        let id = self.current_node.expect("reward requires a selected node");
        if self.completed.contains(&id) {
            self.phase = RunPhase::Map;
        } else {
            self.complete_node();
        }
        if self.map.nodes[id].kind == NodeKind::Boss {
            self.finish_boss()?;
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
            self.log("부족의 독재자를 쓰러뜨렸습니다. 원정을 완수했습니다.");
            self.debug_event("floor_transition_after", None, None, "최종 원정 완료");
            return Ok(());
        }
        self.floor += 1;
        // Incapacitation lasts within one floor, across its battles.
        let mut roster = self.battle.outcome();
        for piece in &mut roster {
            content::statuses::expire_floor_statuses(&mut piece.persistent);
        }
        self.battle
            .replace_roster_at_rest(roster)
            .map_err(engine_error)?;
        self.final_battle = self.mode == RunMode::Campaign && self.floor == 5;
        self.current_node = None;
        self.path.clear();
        self.completed.clear();
        self.reward_node = None;
        self.reward_choice = None;
        self.last_cleared_node = None;
        self.last_counted_node = None;
        self.upgrade_claimed = false;
        self.phase = RunPhase::Map;
        self.map = if self.mode == RunMode::Endless {
            ActMap::generate_endless(self.seed, self.floor)
        } else if self.final_battle {
            self.floor = 4;
            ActMap {
                rows: 1,
                nodes: vec![MapNode {
                    id: 0,
                    row: 0,
                    lane: 2,
                    kind: NodeKind::Boss,
                    encounter: Some(content::encounters::DICTATOR_BOSS),
                    relic: None,
                    next: vec![],
                }],
            }
        } else {
            ActMap::generate_for_floor(
                self.seed ^ self.floor.wrapping_mul(0x9e37_79b9),
                self.floor as u8,
            )
        };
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
            if self.mode == RunMode::FloorOneBeta
                && winner == PLAYER
                && self
                    .current_node
                    .is_some_and(|id| self.map.nodes[id].kind == NodeKind::Boss)
            {
                self.complete_node();
                self.bosses_defeated += 1;
                self.phase = RunPhase::Victory;
                self.log("신성의 알을 파괴했습니다. 1층 리워크 베타를 클리어했습니다.");
                return Ok(());
            }
            self.save_carried_stats();
            self.battle.reset_after_battle().map_err(engine_error)?;
            self.debug_event("roster_reset", None, None, "생존 위치와 전투 상태 정리");
            self.cards = CardCombat::default();
            self.debug_event("combat_cards_reset", None, None, "전투 카드 상태 초기화");
            if winner == PLAYER {
                self.record_node_clear();
                self.phase = RunPhase::Reward;
                self.gold += if self.event_state.ambush_combat {
                    45
                } else if self
                    .current_node
                    .is_some_and(|id| self.map.nodes[id].kind == NodeKind::Combat)
                {
                    15
                } else {
                    30
                };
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
                self.reward_node = self.current_node;
                self.reward_choice = None;
                self.upgrade_claimed = false;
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
    fn floor_one_beta_encounters_stay_out_of_regular_pools() {
        let game = Game::new_run_with_mode(
            "avenger",
            17,
            1,
            Progress::default(),
            RunMode::FloorOneBeta,
        )
        .unwrap();
        assert!(game
            .map
            .nodes
            .iter()
            .filter_map(|node| node.encounter)
            .all(|index| content::encounters::floor_one_beta::definition(index).is_some()));
        for mode in [RunMode::Campaign, RunMode::Endless] {
            let other =
                Game::new_run_with_mode("avenger", 17, 1, Progress::default(), mode).unwrap();
            assert!(other
                .map
                .nodes
                .iter()
                .filter_map(|n| n.encounter)
                .all(|id| ENCOUNTERS.get(id).is_some()));
        }
        let mut sandbox = crate::sandbox::Sandbox::new().unwrap();
        sandbox.place(PAWN, PLAYER, 0).unwrap();
        for kind in [pieces::KILLER_QUEEN, pieces::NOVA_PHOENIX, pieces::DIVINE_EGG] {
            assert!(pieces::ALL.iter().all(|p| p.kind != kind));
            assert!(sandbox.place(kind, ENEMY, 1).is_err());
            assert!(sandbox.change_kind(0, kind).is_err());
        }
        assert!(Game::new_run_with_mode(
            "avenger",
            17,
            2,
            Progress::default(),
            RunMode::FloorOneBeta,
        )
        .is_err());
    }

    #[test]
    fn floor_one_beta_simulator_preserves_each_authored_placement() {
        use content::encounters::{floor_one_beta, EncounterTier};

        let mut indices = HashSet::new();
        let mut ids = HashSet::new();
        let mut tiers = [0; 3];
        for definition in floor_one_beta::definitions() {
            assert!(indices.insert(definition.index));
            assert!(ids.insert(definition.id));
            assert!(ENCOUNTERS.get(definition.index).is_none());
            assert_eq!(definition.placements.len(), 1);

            let game = Game::new_simulator(&SimulatorConfig {
                squad: "avenger".into(),
                encounter: definition.index,
                seed: 17,
                deck: vec![],
                relics: vec![],
                upgrades: vec![],
            })
            .unwrap();
            let expected = definition.encounter();
            let (at, piece) = game.battle.piece_position(expected.royal_id).unwrap();
            assert_eq!(at, expected.enemies[0].position);
            assert_eq!(piece.kind, expected.enemies[0].kind);
            assert_eq!(
                game.battle
                    .board
                    .cells()
                    .iter()
                    .flatten()
                    .filter(|p| p.owner == ENEMY)
                    .count(),
                1,
            );
            assert!(pieces::is_monster_only(piece.kind));
            tiers[match definition.tier {
                EncounterTier::Normal => 0,
                EncounterTier::Elite => 1,
                EncounterTier::Boss => 2,
            }] += 1;
        }
        assert_eq!(tiers, [5, 4, 1]);
    }

    #[test]
    fn floor_one_beta_generated_route_reaches_the_boss_through_regular_nodes() {
        let mut game = Game::new_run_with_mode(
            "avenger",
            17,
            1,
            Progress::default(),
            RunMode::FloorOneBeta,
        )
        .unwrap();
        use NodeKind::*;
        // A connected seed-17 route visits every kind of room in the normal graph.
        let route = [
            (0, Combat), (4, Event), (9, Elite), (14, Combat), (19, Combat),
            (23, Combat), (28, Rest), (33, Shop), (37, Treasure), (41, Elite),
            (47, Combat), (51, Combat), (55, Combat), (58, Combat), (63, Rest), (68, Boss),
        ];
        for (id, kind) in route {
            assert_eq!(game.map.nodes[id].kind, kind);
            assert!(game.available_nodes().contains(&id));
            game.dispatch(Command::SelectNode { id }).unwrap();
            match kind {
                Combat | Elite => {
                    let index = game.map.nodes[id].encounter.unwrap();
                    let encounter = content::encounters::floor_one_beta::definition(index).unwrap();
                    assert_eq!(
                        game.battle.piece_position(100).unwrap().1.kind,
                        encounter.placements[0].kind
                    );
                    game.battle.force_remove(&[100]).unwrap();
                    game.check_finish().unwrap();
                    assert_eq!(game.phase, RunPhase::Reward);
                    assert!(!game.rewards.is_empty());
                    game.dispatch(Command::ContinueReward).unwrap();
                }
                Event => {
                    let event = game.event_state.active.as_ref().unwrap();
                    let choice = event
                        .choices
                        .iter()
                        .find(|choice| !choice.disabled)
                        .unwrap()
                        .id
                        .clone();
                    game.dispatch(Command::EventChoice { choice }).unwrap();
                    if game.phase == RunPhase::Combat {
                        game.battle.force_remove(&[100]).unwrap();
                        game.check_finish().unwrap();
                        game.dispatch(Command::ContinueReward).unwrap();
                    } else if game.phase == RunPhase::Event {
                        game.dispatch(Command::EventChoice {
                            choice: "continue".into(),
                        }).unwrap();
                    }
                    assert_eq!(game.phase, RunPhase::Map);
                }
                Rest => game.dispatch(Command::RestSkip).unwrap(),
                Shop => {
                    assert!(!game.shop_offers.is_empty());
                    game.dispatch(Command::ShopLeave).unwrap();
                }
                Treasure => {
                    let relic = game.map.nodes[id].relic.unwrap();
                    game.dispatch(Command::ClaimTreasure).unwrap();
                    assert!(game.relics.contains(&relic));
                    if let Some(option) = game.snapshot().ppongtta_options.first() {
                        game.dispatch(Command::ChoosePpongttaPiece { id: option.id }).unwrap();
                    }
                }
                Boss => {
                    assert_eq!(game.battle.piece_position(100).unwrap().1.kind, pieces::NOVA_PHOENIX);
                    game.battle.force_remove(&[100]).unwrap();
                    game.check_finish().unwrap();
                    assert_eq!(game.battle.piece_position(100).unwrap().1.kind, pieces::DIVINE_EGG);
                    game.battle.force_remove(&[100]).unwrap();
                    game.check_finish().unwrap();
                }
            }
        }
        assert_eq!((game.phase, game.floor, game.bosses_defeated), (RunPhase::Victory, 1, 1));
        assert_eq!(game.path.len(), game.map.rows);
        assert_eq!(game.cleared_stages, game.map.rows as u64);
    }

    #[test]
    fn floor_one_beta_ends_when_the_egg_is_destroyed() {
        let campaign_progress = Progress {
            final_defeated: true,
            ..Progress::default()
        };
        let mut game =
            Game::new_run_with_mode("avenger", 17, 1, campaign_progress, RunMode::FloorOneBeta)
                .unwrap();
        game.use_legacy_floor_one_beta_map().unwrap();
        assert!(!game.progress.final_defeated);
        assert_eq!(game.available_nodes(), [0, 2, 3, 4, 5]);
        game.dispatch(Command::SelectNode { id: 0 }).unwrap();
        let enemies = game
            .snapshot()
            .pieces
            .into_iter()
            .filter(|p| p.owner == ENEMY)
            .map(|p| p.kind)
            .collect::<Vec<_>>();
        assert_eq!(enemies, [content::pieces::KILLER_QUEEN]);
        game.battle.force_remove(&[100]).unwrap();
        game.check_finish().unwrap();
        assert_eq!(game.phase, RunPhase::Reward);
        game.dispatch(Command::ContinueReward).unwrap();
        game.dispatch(Command::SelectNode { id: 1 }).unwrap();
        assert_eq!(
            game.battle.piece_position(100).unwrap().1.kind,
            content::pieces::NOVA_PHOENIX
        );

        // Open the d-file for two lethal attacks by the player's queen.
        game.battle.force_remove(&[12]).unwrap();
        game.battle.set_attack(4, 3);
        game.battle.grant_move_rights(4, 2).unwrap();
        let attack = Command::Move {
            from: 59,
            to: 3,
            promotion: None,
        };
        game.dispatch(attack.clone()).unwrap();
        assert_eq!(game.phase, RunPhase::Combat);
        assert_eq!(
            game.battle.piece_position(100).unwrap().1.kind,
            content::pieces::DIVINE_EGG
        );
        game.dispatch(attack).unwrap();
        assert_eq!((game.phase, game.floor), (RunPhase::Victory, 1));
        assert_eq!(game.cleared_stages, 2);
        assert_eq!(game.bosses_defeated, 1);
        assert_eq!(game.completed, [0, 1]);
        assert!(!game.progress.final_defeated);
        assert!(game.dispatch(Command::AdvanceFloor).is_err());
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
        game.battle = battle;
        game.cards.mana = 3;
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
        assert_eq!(game.cards.mana, 3);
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
        let deck = game.deck.clone();
        let gold = game.gold;
        game.dispatch(Command::ContinueReward).unwrap();
        assert_eq!((game.phase, game.floor), (RunPhase::Map, 2));
        assert!(game.current_node.is_none());
        assert!(!game.available_nodes().is_empty());
        assert_eq!(game.ammo, game.ammo_capacity());
        assert_eq!(game.deck, deck);
        assert_eq!(game.gold, gold);
    }
}
