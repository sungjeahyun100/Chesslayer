//! progression rules. The call sites retain their original ordering.
use super::*;

impl Game {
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
        self.exit_node(nodes::NodeExit::Completed);
        if self.custom_boss_policy().is_some() && self.map.nodes[id].next.is_empty() {
            self.phase = RunPhase::Victory;
        }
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
        if let Some(policy) = self.custom_boss_policy() {
            return if policy == CustomBossPolicy::FollowEdges
                && self.current_node.is_some_and(|id| !self.map.nodes[id].next.is_empty())
            {
                RewardContinuation::Map
            } else {
                RewardContinuation::Victory
            };
        }
        if self.route.has_next_dungeon() {
            RewardContinuation::NextFloor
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
    pub(crate) fn finish_boss(&mut self) -> Result<(), String> {
        if self.custom_boss_policy().is_some() {
            self.phase = if self.boss_reward_continuation() == RewardContinuation::Map {
                RunPhase::Map
            } else {
                self.log("원정을 완수했습니다.");
                RunPhase::Victory
            };
            return Ok(());
        }
        self.debug_event("floor_transition_before", None, None, "보스 격파 후 층 처리 시작");
        let continuation = self.boss_reward_continuation();
        if continuation == RewardContinuation::Victory {
            self.phase = RunPhase::Victory;
            self.log("원정을 완수했습니다.");
            return Ok(());
        }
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
        // Incapacitation lasts within one floor, across its battles.
        let mut roster = self.battle.outcome();
        for piece in &mut roster {
            content::statuses::expire_floor_statuses(&mut piece.persistent);
        }
        self.battle
            .replace_roster_at_rest(roster)
            .map_err(engine_error)?;
        self.route.advance();
        self.floor = self.route.current_floor();
        self.current_node = None;
        self.path.clear();
        self.completed.clear();
        self.nodes.reward.clear();
        self.last_cleared_node = None;
        self.last_counted_node = None;
        self.phase = RunPhase::Map;
        let seed = self.seed ^ self.floor.wrapping_mul(0x9e37_79b9);
        self.map = self.generate_map(seed);
        self.log(format!("다음 던전 · {}으로 향합니다.", self.active_dungeon().name));
        self.debug_event("floor_transition_after", None, None, "다음 층 지도 생성 완료");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use content::pieces::RIFLEMAN;

    #[test]
    fn monopiece_encounters_use_the_authored_formation_in_mono_dungeon() {
        let mut game = Game::new_dungeon(17, content::dungeons::MONO_ID).unwrap();
        let id = game.available_nodes()[0];
        let encounter = game
            .encounter_definition(game.map.nodes[id].encounter.unwrap())
            .unwrap();
        assert_eq!(encounter.tier, content::encounters::EncounterTier::Normal);
        assert!(encounter.id.starts_with("mono-3F-"));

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
        assert!(game.battle.is_enemy_royal(royal.id));
        assert_eq!(royal.kind, placement.kind);
        assert_eq!(position, Position::new(placement.file, placement.rank));
        assert_eq!(game.battle.royal_id, royal.id);
    }

    #[test]
    fn sandbox_allows_upgradeable_mono_pieces_and_excludes_encounter_only_kinds() {
        let mut sandbox = crate::sandbox::Sandbox::new().unwrap();
        sandbox.place(PAWN, PLAYER, 0).unwrap();
        sandbox.place(pieces::KILLER_QUEEN, ENEMY, 1).unwrap();
        sandbox.change_kind(0, pieces::SLIME).unwrap();
        for kind in [pieces::NOVA_PHOENIX, pieces::BARRIER] {
            assert!(pieces::ALL.iter().all(|p| p.kind != kind));
            assert!(sandbox.place(kind, ENEMY, 2).is_err());
            assert!(sandbox.change_kind(0, kind).is_err());
        }
    }

    #[test]
    fn cooldowns_reset_between_battles_and_floor_transitions_advance_map() {
        let mut game = Game::new_chronicle(13).unwrap();
        let mut players = Battle::standard_roster();
        for p in &mut players {
            if p.kind != KING && p.kind != BISHOP {
                p.position = None;
            }
        }
        let rifle = players.iter_mut().find(|p| p.kind == BISHOP).unwrap();
        rifle.kind = RIFLEMAN;
        rifle.position = Some(Position::new(4, 6));
        rifle.upgrades = vec!["stealth_bishop".into(), "rifleman".into()];
        let mut battle = Battle::new(BattleStart {
            players,
            encounter: Encounter {
                enemies: vec![
                    EnemyPiece {
                        id: 100,
                        kind: KING,
                        position: Position::new(7, 0),
                        stats_override: None,
                    },
                    EnemyPiece {
                        id: 101,
                        kind: PAWN,
                        position: Position::new(4, 4),
                        stats_override: None,
                    },
                ],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        })
        .unwrap();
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
        assert_eq!(game.battle.ability_cooldown(rifle_id(&game), ActiveAbilityId::Shoot), 1);
        assert_eq!(game.battle.mana(), Some(3));
        assert!(game.battle.special_actions(from).is_empty());
        game.current_node = game
            .map
            .nodes
            .iter()
            .position(|node| node.encounter.is_some());
        game.start_battle().unwrap();
        assert_eq!(
            game.battle.ability_cooldown(rifle_id(&game), ActiveAbilityId::Shoot),
            0,
            "cooldowns reset at battle start"
        );
        game.battle.phase = Phase::Finished;
        game.phase = RunPhase::Map;
        game.current_node = None;
        game.debug_enter_node(NodeKind::Boss, Some(content::encounters::VANGUARD_BOSS))
            .unwrap();
        game.debug_finish_battle(PLAYER).unwrap();
        assert_eq!(game.phase, RunPhase::Reward);
        let gold = game.gold;
        game.dispatch(Command::ContinueReward).unwrap();
        assert_eq!((game.phase, game.floor), (RunPhase::Map, 2));
        assert!(game.current_node.is_none());
        assert!(!game.available_nodes().is_empty());
        assert_eq!(game.gold, gold);
    }

    fn rifle_id(game: &Game) -> PieceId {
        game.battle
            .outcome()
            .into_iter()
            .find(|piece| piece.kind == RIFLEMAN)
            .unwrap()
            .id
    }
}

pub(crate) mod state;
