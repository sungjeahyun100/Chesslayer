//! battle flow rules. The call sites retain their original ordering.
use super::*;

enum EnemySelection {
    Indexed { from: Position, index: usize },
    Typed(BattleAction),
}

impl EnemySelection {
    fn from(&self) -> Position {
        match self {
            Self::Indexed { from, .. } => *from,
            Self::Typed(action) => action.from(),
        }
    }
}

impl Game {
    pub(super) fn starting_roster(&self) -> Result<Vec<PlayerPiece>, String> {
        let mut roster = self.battle.outcome();
        let mut occupied = HashSet::new();
        let formation = self.latest_formation();
        let mut unplaced = vec![];
        for (index, p) in roster.iter_mut().enumerate() {
            if p.position.is_none() {
                continue; // A preset must never revive a dead ID.
            }
            let desired = formation.and_then(|r| r.position(p.id));
            p.moved = false;
            if let Some(pos) = desired.filter(|pos| occupied.insert(*pos)) {
                p.position = Some(pos);
            } else {
                unplaced.push(index);
            }
        }
        // IDs missing from a preset use their permanent home.
        // Preset positions have priority; a blocked home uses the first free square
        // in a1..h1, a2..h2, ... order. No survivor is displaced or removed.
        for index in unplaced {
            let p = &mut roster[index];
            let pos = if !occupied.contains(&p.origin) {
                p.origin
            } else {
                (0..8)
                    .rev()
                    .flat_map(|rank| (0..8).map(move |file| Position::new(file, rank)))
                    .find(|pos| !occupied.contains(pos))
                    .ok_or("아군을 배치할 빈 칸이 없습니다.")?
            };
            occupied.insert(pos);
            p.position = Some(pos);
        }
        Ok(roster)
    }
    pub(super) fn start_battle(&mut self) -> Result<(), String> {
        let (index, kind) = self
            .current_node
            .and_then(|id| {
                let node = &self.map.nodes[id];
                node.encounter.map(|index| (index, node.kind))
            })
            .ok_or("전투 노드가 아닙니다.")?;
        self.debug_event("battle_start_before", None, None, "전투 시작 전 상태");
        let mut encounter = encounter(index);
        content::encounters::choose_random_royal(index, &mut encounter, &mut self.rng);
        self.log(format!("{} · 전투 시작", ENCOUNTERS[index].name));
        let mut players = self.starting_roster()?;
        self.debug_event("formation", None, None, "생존 로스터를 시작 진형에 배치");
        for piece in &mut players {
            piece.persistent.remove("hunger_worsened");
        }
        if let Some(relic) = self.latest_formation() {
            self.log(format!("{}: 시작 진형을 적용했습니다.", relic.name()));
        }
        let occupied: Vec<_> = players.iter().filter_map(|p| p.position).collect();
        self.endless_scaling = (self.mode == RunMode::Endless)
            .then(|| content::endless::Scaling::for_node(self.seed, self.cleared_stages + 1, kind));
        content::encounters::deploy(
            &mut encounter,
            kind,
            &occupied,
            self.endless_scaling.as_ref(),
        );
        let haste = self.relics.contains(&Relic::Haste);
        let options = BattleOptions {
            enemy_racing_goal: self.relics.contains(&Relic::Omnipotence).then_some(7),
            actions_per_turn: if haste { HASTE_ACTIONS } else { 1 },
            self_defense: self.relics.contains(&Relic::SelfDefense),
            initiative: self.relics.contains(&Relic::Initiative),
            enemy_initiative: ENCOUNTERS[index]
                .has_start_rule(content::encounters::StartRule::EnemyInitiative),
        };
        let mut battle =
            Battle::with_options(BattleStart { players, encounter }, options, &mut self.rng)
                .map_err(engine_error)?;
        battle.legacy_divinity = self.battle.legacy_divinity.take();
        battle.legacy_cell_effects = self.battle.legacy_cell_effects;
        self.battle = battle;
        if options.initiative && options.enemy_initiative {
            self.log("선공권: 양측 효과가 서로 상쇄되었습니다.");
        }
        if haste {
            self.log(format!("민첩성: 턴마다 최대 {HASTE_ACTIONS}회 이동합니다."));
        }
        self.phase = RunPhase::Combat;
        self.round = 1;
        self.cards = CardCombat::start_with_rule(
            &self.deck,
            &mut self.rng,
            content::characters::definition(&self.squad_id)
                .expect("registered squad")
                .turn_rule,
        );
        self.debug_event("combat_cards", None, None, "전투 카드 상태와 마나 초기화");
        if self.event_state.next_battle_penalty {
            if let Some(card) = self.cards.hand.pop() {
                self.cards.draw.push(card);
            }
        }
        self.battle.configure_v030(&self.relics);
        self.debug_event("relic_setup", None, None, "보유 유물의 전투 설정 적용");
        self.configure_expansion()?;
        self.debug_event("expansion_setup", None, None, "부대별 전투 시작 효과 적용");
        if let Some(scaling) = &self.endless_scaling {
            scaling.apply(&mut self.battle);
        }
        if self.event_state.next_battle_penalty {
            self.cards.mana = self.cards.mana.saturating_sub(1);
            self.event_state.next_battle_penalty = false;
        }
        self.resource_effects();
        self.events();
        self.check_finish()?;
        self.plan_boss();
        self.debug_event("battle_start_after", None, None, "전투 시작 처리 완료");
        Ok(())
    }
    pub(super) fn perform_action<F>(&mut self, select: F) -> Result<bool, String>
    where
        F: for<'a> FnOnce(&'a Battle) -> Result<Option<GeneratedBattleAction<'a>>, Error>,
    {
        let side = self.battle.turn;
        let Some((action, piece, captured)) = self
            .battle
            .select_and_apply_battle_action(select)
            .map_err(engine_error)?
        else {
            return Ok(false);
        };
        let from = action.from();
        let destination = action.destination();
        let still_at = self
            .battle
            .board
            .piece_at(from)
            .ok()
            .flatten()
            .is_some_and(|p| p.id == piece.id);
        let (dx, dy) = (
            (destination.file - from.file).abs(),
            (destination.rank - from.rank).abs(),
        );
        let ability = match &action {
            BattleAction::Ability(ability) => Some(ability.id),
            BattleAction::Move(_) => None,
        };
        let rule = if ability == Some(ActiveAbilityId::TyphoonShift) {
            " · 태풍 조정"
        } else if side != ENEMY {
            ""
        } else if piece.kind == content::pieces::UNICORN && !matches!((dx, dy), (1, 2) | (2, 1)) {
            " · 규칙: 빈칸 순간이동"
        } else if piece.kind == content::pieces::EMPEROR && (dx > 1 || dy > 1) {
            " · 규칙: 포획한 기물의 행마 흡수"
        } else if matches!(&action, BattleAction::Move(movement) if !movement.continuation.is_empty())
        {
            " · 규칙: 특수 경로 행마"
        } else if still_at
            && matches!(
                ability,
                Some(ActiveAbilityId::Shoot | ActiveAbilityId::BossShot)
            )
        {
            " · 규칙: 제자리 사격 (명중·빗나감은 아래 기록)"
        } else if piece.kind == content::pieces::TEMPEST_PAWN && dy == 2 {
            " · 규칙: 템페스트 폰의 전방 두 칸 포획"
        } else {
            ""
        };
        if ability != Some(ActiveAbilityId::KingReposition)
            && !(side == PLAYER && ability == Some(ActiveAbilityId::SelfDestruct))
        {
            self.log(format!(
                "{} {} · {} → {}{}{}",
                if side == PLAYER { "백" } else { "흑" },
                piece_name(piece.kind),
                square(from),
                square(destination),
                if still_at {
                    " (제자리 판정)".to_string()
                } else {
                    captured
                        .map(|p| format!(" · {} 포획", piece_name(p.kind)))
                        .unwrap_or_default()
                },
                rule
            ));
        }
        if let BattleAction::Move(movement) = &action {
            if !still_at {
                if let Some(key) = movement
                    .steps()
                    .last()
                    .and_then(|s| s.transition.as_deref())
                {
                    if let Some(d) = content::pieces::ALL.iter().find(|d| d.key == key) {
                        self.log(format!("승격: {} → {}", piece_name(piece.kind), d.name));
                    }
                }
            }
        }
        self.events();
        self.check_finish()?;
        if self.phase == RunPhase::Combat && self.battle.turn != side {
            if side == PLAYER {
                self.cards.end_turn();
            } else {
                self.begin_player_turn();
            }
        }
        Ok(true)
    }
    pub(super) fn begin_player_turn(&mut self) {
        self.round = self.round.saturating_add(1);
        self.cards
            .begin_turn(&mut self.rng, self.relics.contains(&Relic::IceCream));
        self.plan_boss();
    }
    pub(super) fn plan_boss(&mut self) {
        self.boss_plans.clear();
        self.boss_sequence_step = 0;
        if self.phase != RunPhase::Combat || self.battle.boss().is_none() {
            return;
        }
        self.boss_plans = ai::choose_dictator_plan(&self.battle)
            .unwrap_or_default()
            .into_iter()
            .map(|(before, action)| Self::describe_boss_action(&before, action))
            .collect();
    }
    pub(super) fn describe_boss_action(battle: &Battle, action: BattleAction) -> BossPlan {
        let from = action.from();
        let to = action.destination();
        let target = action.target();
        let occupied = |at| battle.board.piece_at(at).ok().flatten();
        let (name, area, target_positions) = match &action {
            BattleAction::Ability(ability) => {
                let (_, blast, paths) = battle.ability_preview(ability);
                match ability.id {
                    ActiveAbilityId::BossReload => {
                        ("샷건 재장전 · 행동 1회".into(), vec![], vec![])
                    }
                    ActiveAbilityId::BossShot => {
                        let (area, targets) = battle.boss_battle_shot_area(&action);
                        (
                            format!("3갈래 샷건 · {} 방향 · 탄도별 첫 기물 공격", square(target)),
                            area,
                            targets,
                        )
                    }
                    _ => {
                        let name = format!(
                            "습득 능력 · {} · {}",
                            piece_name(
                                ability
                                    .copied_kind
                                    .unwrap_or(content::pieces::TRIBAL_DICTATOR)
                            ),
                            if ability.id == ActiveAbilityId::SelfDestruct {
                                "자폭".into()
                            } else {
                                square(target)
                            },
                        );
                        let (area, targets) = if ability.id == ActiveAbilityId::SelfDestruct {
                            let targets = blast
                                .iter()
                                .copied()
                                .filter(|&at| occupied(at).is_some())
                                .collect();
                            (blast, targets)
                        } else if ability.id == ActiveAbilityId::KingReposition {
                            (ability.targets.clone(), ability.targets.clone())
                        } else {
                            let mut area = vec![target];
                            area.extend(blast);
                            area.extend(paths.into_iter().flatten());
                            (area, vec![target])
                        };
                        (name, area, targets)
                    }
                }
            }
            BattleAction::Move(movement) => {
                let take = movement.first.take;
                let copied = movement
                    .first
                    .transition
                    .as_deref()
                    .and_then(|tag| tag.strip_prefix("boss_copy:"))
                    .and_then(|tag| tag.split_once(':'))
                    .and_then(|(kind, _)| kind.parse::<PieceType>().ok());
                let name = if let Some(kind) = copied {
                    format!("습득 행마 · {} · {}", piece_name(kind), square(to))
                } else if occupied(take).is_some_and(|p| p.owner == PLAYER) {
                    format!("포획 · {}", square(take))
                } else {
                    format!("이동 · {}", square(to))
                };
                (
                    name,
                    vec![to],
                    occupied(take).map(|_| vec![take]).unwrap_or_default(),
                )
            }
        };
        let targets = target_positions
            .into_iter()
            .filter_map(|at| {
                occupied(at).map(|p| BossTargetView {
                    cell: cell(at),
                    chance: match &action {
                        BattleAction::Ability(ability) if ability.id == ActiveAbilityId::Shoot => {
                            battle.battle_action_hit_chance(&action)
                        }
                        _ => battle.hit_chance(from, at),
                    }
                    .unwrap_or(100),
                    name: piece_name(p.kind).into(),
                })
            })
            .collect();
        BossPlan {
            action,
            name,
            area: area.into_iter().map(cell).collect(),
            targets,
        }
    }
    pub fn enemy_recommendation(&self) -> Result<Option<(usize, usize)>, String> {
        self.enemy_choice(true)?
            .as_ref()
            .map(|action| self.indexed_enemy_choice(action))
            .transpose()
    }
    pub fn enemy_battle_recommendation(&self) -> Result<Option<Command>, String> {
        let Some(action) = self.enemy_choice(false)? else {
            return Ok(None);
        };
        let command = match action {
            BattleAction::Move(_) => {
                let (from, index) = self.indexed_enemy_choice(&action)?;
                Command::EnemyStepSelected {
                    from: Some(from),
                    index: Some(index),
                }
            }
            BattleAction::Ability(ability) => Command::EnemyAbilitySelected {
                from: cell(ability.from),
                ability: ability.id,
                targets: ability.targets.into_iter().map(cell).collect(),
                copied_kind: ability.copied_kind,
            },
        };
        Ok(Some(command))
    }
    fn indexed_enemy_choice(&self, action: &BattleAction) -> Result<(usize, usize), String> {
        let from = action.from();
        let index = self
            .battle
            .battle_actions(from)
            .map_err(engine_error)?
            .into_iter()
            .filter(|candidate| candidate.legacy_action().is_some())
            .position(|candidate| &candidate == action)
            .ok_or("AI가 선택한 행동이 현재 전투에서 유효하지 않습니다.")?;
        Ok((cell(from), index))
    }
    fn enemy_choice(&self, legacy: bool) -> Result<Option<BattleAction>, String> {
        if self.phase != RunPhase::Combat || self.battle.turn != ENEMY {
            return Err("적의 턴이 아닙니다.".into());
        }
        if self.battle.boss().is_some() {
            let plan = self.boss_plans.get(usize::from(self.boss_sequence_step));
            return Ok(plan.and_then(|plan| {
                if legacy && plan.action.legacy_action().is_none() {
                    return None;
                }
                self.battle
                    .battle_actions(plan.action.from())
                    .ok()?
                    .into_iter()
                    .find(|action| action == &plan.action)
            }));
        }
        let budget = if self
            .endless_scaling
            .as_ref()
            .is_some_and(|s| s.modifiers.contains(&"전술 교리"))
        {
            Budget::boss()
        } else {
            match self.current_node.map(|id| self.map.nodes[id].kind) {
                Some(NodeKind::Boss) => Budget::boss(),
                Some(NodeKind::Elite) => Budget::elite(),
                _ => Budget::normal(),
            }
        };
        let choose = if legacy {
            ai::choose_legacy
        } else {
            ai::choose
        };
        choose(&self.battle, budget).map_err(engine_error)
    }
    pub(super) fn enemy_step(&mut self) -> Result<(), String> {
        // Historical commands without a recorded selection used the indexed action list.
        if self.replaying_command {
            let selected = self.enemy_recommendation()?;
            self.enemy_step_selected(selected.map(|s| s.0), selected.map(|s| s.1))
        } else {
            let action = self.enemy_choice(false)?;
            self.enemy_battle_step_selected(action)
        }
    }
    pub(super) fn enemy_step_selected(
        &mut self,
        from: Option<usize>,
        index: Option<usize>,
    ) -> Result<(), String> {
        let selected = match (from, index) {
            (Some(from), Some(index)) => Some(EnemySelection::Indexed {
                from: pos(from)?,
                index,
            }),
            (None, None) => None,
            _ => return Err("적의 턴이 아닙니다.".into()),
        };
        self.perform_enemy_selection(selected)
    }
    pub(super) fn enemy_battle_step_selected(
        &mut self,
        action: Option<BattleAction>,
    ) -> Result<(), String> {
        self.perform_enemy_selection(action.map(EnemySelection::Typed))
    }
    fn perform_enemy_selection(&mut self, selected: Option<EnemySelection>) -> Result<(), String> {
        if self.phase != RunPhase::Combat
            || self.battle.turn != ENEMY
            || self.battle.pending_choice().is_some()
        {
            return Err("적의 턴이 아닙니다.".into());
        }
        let boss_fight = self.battle.boss().is_some();
        let replaying = self.replaying_command;
        let planned = self
            .boss_plans
            .get(usize::from(self.boss_sequence_step))
            .map(|p| p.action.clone());
        let acted = self.perform_action(|battle| {
            let Some(selection) = selected else {
                if boss_fight {
                    return Ok(None);
                }
                for (i, piece) in battle.board.cells().iter().enumerate() {
                    if !piece.is_some_and(|p| p.owner == ENEMY) {
                        continue;
                    }
                    let from = pos(i).map_err(|_| Error::IllegalAction)?;
                    let has_actions = if replaying {
                        !battle.legal_actions(from)?.is_empty()
                    } else {
                        !battle.battle_actions(from)?.is_empty()
                    };
                    if has_actions {
                        return Err(Error::IllegalAction);
                    }
                }
                return Ok(None);
            };
            let from = selection.from();
            if boss_fight && !replaying {
                let Some(plan) = planned.as_ref() else {
                    return Ok(None);
                };
                if plan.from() != from
                    || matches!(&selection, EnemySelection::Typed(action) if action != plan)
                {
                    return Err(Error::IllegalAction);
                }
                return Ok(battle
                    .generated_battle_actions(from)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|candidate| candidate.action() == plan));
            }
            let result = match selection {
                EnemySelection::Indexed { index, .. } => battle
                    .generated_battle_actions(from)?
                    .into_iter()
                    .filter(|candidate| candidate.action().legacy_action().is_some())
                    .nth(index),
                EnemySelection::Typed(BattleAction::Ability(action)) => {
                    return battle.generated_ability_action(action).map(Some);
                }
                EnemySelection::Typed(action) => battle
                    .generated_battle_actions(from)?
                    .into_iter()
                    .find(|candidate| candidate.action() == &action),
            };
            result.map(Some).ok_or(Error::IllegalAction)
        })?;
        if !acted {
            if boss_fight {
                if let Some(action) = &planned {
                    self.battle
                        .forfeit_boss_battle_action(action)
                        .map_err(engine_error)?;
                } else {
                    self.battle.end_turn().map_err(engine_error)?;
                }
                self.boss_sequence_step = self.boss_sequence_step.saturating_add(1);
            } else {
                self.battle.end_turn().map_err(engine_error)?;
            }
            self.events();
            self.check_finish()?;
            if boss_fight && planned.is_some() && self.phase == RunPhase::Combat {
                self.log("예고된 적 행동이 불가능해져 실패했습니다.");
            }
            if self.phase == RunPhase::Combat && self.battle.turn == PLAYER {
                self.begin_player_turn();
                if !boss_fight {
                    self.log("적에게 합법적인 수가 없어 턴을 넘겼습니다. 전투는 계속됩니다.");
                }
            }
        } else if boss_fight && self.phase == RunPhase::Combat && self.battle.turn == ENEMY {
            self.boss_sequence_step = self.boss_sequence_step.saturating_add(1);
        }
        if boss_fight
            && self.phase == RunPhase::Combat
            && self.battle.turn == ENEMY
            && (self.legacy_boss_turn
                || usize::from(self.boss_sequence_step) >= self.boss_plans.len())
            && self.battle.pending_choice().is_none()
        {
            self.battle.end_turn().map_err(engine_error)?;
            self.events();
            self.check_finish()?;
            if self.phase == RunPhase::Combat {
                self.begin_player_turn();
            }
        }
        Ok(())
    }
}
