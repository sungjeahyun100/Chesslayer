//! battle flow rules. The call sites retain their original ordering.
use super::*;

impl Game {
    /// Preserve the original action sequence until the recorded prefix has replayed.
    pub fn set_legacy_arbiter_replay(&mut self, enabled: bool) -> Result<(), String> {
        self.battle
            .set_legacy_arbiter_replay(enabled)
            .map_err(engine_error)
    }

    pub(super) fn starting_roster(&self) -> Result<Vec<PlayerPiece>, String> {
        let mut roster = self.battle.outcome();
        if self.uses_debug_roster() {
            for piece in &mut roster { piece.moved = false; }
            return Ok(roster);
        }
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
        self.start_battle_with_spec(None)
    }

    pub(super) fn start_battle_with_spec(&mut self, spec: Option<&BattleSpec>) -> Result<(), String> {
        let (index, kind) = self
            .current_node
            .and_then(|id| {
                let node = &self.map.nodes[id];
                node.encounter.map(|index| (index, node.kind))
            })
            .ok_or("전투 노드가 아닙니다.")?;
        self.debug_event("battle_start_before", None, None, "전투 시작 전 상태");
        let definition = self.encounter_definition(index)
            .ok_or("이 모드에 등록되지 않은 전투 상대입니다.")?;
        let mut encounter = definition.encounter();
        definition.choose_random_royal(&mut encounter, &mut self.rng);
        self.log(format!("{} · 전투 시작", definition.name));
        let players = self.starting_roster()?;
        self.debug_event("formation", None, None, "생존 로스터를 시작 진형에 배치");
        if let Some(relic) = self.latest_formation() {
            self.log(format!("{}: 시작 진형을 적용했습니다.", relic.name()));
        }
        self.endless_scaling = self.scaling_for_node(self.cleared_stages + 1, kind);
        if let Some(deploy) = self.definition.deploy {
            let occupied: Vec<_> = players.iter().filter_map(|p| p.position).collect();
            deploy(definition, &mut encounter, kind, &occupied, self.endless_scaling.as_ref());
        }
        if self.uses_debug_roster() {
            avoid_debug_deployment_overlap(&players, &mut encounter)?;
        }
        let opening = RelicOpening::from_relics(&self.relics);
        let mut options = BattleOptions {
            enemy_initiative: definition
                .has_start_rule(content::encounters::StartRule::EnemyInitiative),
            ..opening.options
        };
        if let Some(configure) = self.definition.configure_battle {
            let rules_floor = spec.and_then(|spec| spec.rules_floor).map_or(self.floor, u32::from);
            configure(self, definition, rules_floor, &mut options);
        }
        if let Some(arbiter) = spec.and_then(|spec| spec.arbiter) {
            options.arbiter = arbiter;
        }
        let policy_kind = if self.nodes.event.ambush_combat && definition.tier == content::encounters::EncounterTier::Elite {
            NodeKind::Elite
        } else {
            kind
        };
        self.begin_combat(players, encounter, policy_kind, options, opening)
    }

    fn begin_combat(
        &mut self,
        players: Vec<PlayerPiece>,
        encounter: Encounter,
        policy_kind: NodeKind,
        options: BattleOptions,
        opening: RelicOpening,
    ) -> Result<(), String> {
        self.enemy_policy =
            EnemyPolicy::for_encounter(&encounter, policy_kind, self.endless_scaling.as_ref(), self.definition.piece_catalog());
        self.enemy_intent_policy = encounter
            .enemies
            .iter()
            .find(|piece| piece.id == encounter.royal_id)
            .and_then(|piece| self.definition.piece_catalog().definition(piece.kind))
            .and_then(|definition| definition.enemy_intents);
        let mut battle_rules = self.definition.battle_rules;
        battle_rules.mana = self.configured_mana_policy();
        let mut battle =
            Battle::with_mode(
                BattleStart { players, encounter }, options, &mut self.rng,
                self.definition.piece_catalog(), self.definition.upgrades(), battle_rules,
            ).map_err(engine_error)?;
        battle
            .set_legacy_arbiter_replay(self.battle.legacy_enemy_only_arbiter)
            .map_err(engine_error)?;
        battle.legacy_divinity = self.battle.legacy_divinity.take();
        battle.legacy_summons = self.battle.legacy_summons.take();
        battle.legacy_cell_effects = self.battle.legacy_cell_effects;
        battle.set_legacy_subspace_replay(self.battle.legacy_subspace);
        self.battle = battle;
        if options.initiative && options.enemy_initiative {
            self.log("선공권: 양측 효과가 서로 상쇄되었습니다.");
        }
        if options.actions_per_turn > 1 {
            self.log(format!(
                "민첩성: 턴마다 최대 {}회 이동합니다.",
                options.actions_per_turn
            ));
        }
        self.phase = RunPhase::Combat;
        self.round = 1;
        self.enemy_ability_rounds.clear();
        if let (Some(rules), Some(state)) = (&self.definition.cards, &mut self.card_state) {
            state.combat = CardCombat::start_with_rule(&state.deck, &mut self.rng, rules.turn);
        }
        self.debug_event("combat_cards", None, None, "전투 카드 상태와 마나 초기화");
        if let Some(state) = self.card_state.as_mut().filter(|_| self.nodes.event.next_battle_penalty) {
            for _ in 0..NEXT_BATTLE_HAND_PENALTY {
                if let Some(card) = state.combat.hand.pop() {
                    state.combat.draw.push(card);
                }
            }
        }
        self.battle.configure_v030(&self.relics);
        self.debug_event("relic_setup", None, None, "보유 유물의 전투 설정 적용");
        self.configure_expansion(&opening)?;
        self.debug_event("expansion_setup", None, None, "부대별 전투 시작 효과 적용");
        if let Some(scaling) = &self.endless_scaling {
            scaling.apply(&mut self.battle);
        }
        if self.nodes.event.next_battle_penalty {
            if self.card_state.is_some() {
                self.battle.adjust_mana(-(NEXT_BATTLE_MANA_PENALTY as i32)).map_err(engine_error)?;
            }
            self.nodes.event.next_battle_penalty = false;
        }
        self.resource_effects();
        self.events();
        if self.battle.phase == Phase::Active { self.apply_debug_opening_statuses()?; }
        self.check_finish()?;
        self.plan_enemy_turn();
        self.debug_event("battle_start_after", None, None, "전투 시작 처리 완료");
        Ok(())
    }
    pub(crate) fn start_event_duel(
        &mut self,
        participant: PlayerPiece,
        enemy: EnemyPiece,
        finish: fn(&mut Game, bool) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.phase != RunPhase::Event || self.battle.phase != Phase::Finished || self.nodes.duel.is_some() {
            return Err("지금은 이벤트 전투를 시작할 수 없습니다.".into());
        }
        let encounter = Encounter {
            royal_id: enemy.id,
            additional_royal_ids: vec![],
            enemies: vec![enemy],
        };
        self.nodes.duel = Some(nodes::EventDuel {
            expedition: std::sync::Arc::new(self.battle.clone()),
            round: self.round,
            ammo: self.ammo,
            finish,
        });
        let options = BattleOptions { capture_duel: true, ..BattleOptions::default() };
        self.begin_combat(vec![participant], encounter, NodeKind::Event, options, RelicOpening::default())
    }

    pub(super) fn perform_action<F>(&mut self, select: F) -> Result<bool, String>
    where
        F: for<'a> FnOnce(&'a Battle) -> Result<Option<GeneratedBattleAction<'a>>, Error>,
    {
        let before = self.battle.fog_of_war();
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
        if let Some(ability) = ability.filter(|_| side == ENEMY) {
            self.enemy_ability_rounds.insert(ability, self.round);
        }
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
        if self.battle.is_stealth_enemy(piece) {
            self.log(format!("흑 {} · 행동", self.battle.piece_name(piece.kind)));
        } else if before.hides_cell(action.target()) || before.hides_cell(destination) {
            self.log(format!("{} · 시야 밖 행동", self.battle.piece_name(piece.kind)));
        } else if ability != Some(ActiveAbilityId::KingReposition)
            && !(side == PLAYER && ability == Some(ActiveAbilityId::SelfDestruct))
        {
            self.log(format!(
                "{} {} · {} → {}{}{}",
                if side == PLAYER { "백" } else { "흑" },
                self.battle.piece_name(piece.kind),
                square(from),
                square(destination),
                if still_at {
                    " (제자리 판정)".to_string()
                } else {
                    captured
                        .map(|record| {
                            let name = self.battle.piece_definition(record.victim_kind)
                                .map_or("기물", |definition| definition.display_name(record.victim_layer));
                            format!(" · {name} 포획")
                        })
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
                    if let Some(d) = self.battle.piece_catalog().all().iter().find(|d| d.key == key) {
                        self.log(format!("승격: {} → {}", self.battle.piece_name(piece.kind), d.name));
                    }
                }
            }
        }
        self.finish_action(side)?;
        Ok(true)
    }
    pub(super) fn resolve_effect(&mut self, target: PieceId) -> Result<(), String> {
        if self.phase != RunPhase::Combat {
            return Err("지금은 효과 대상을 선택할 수 없습니다.".into());
        }
        let side = self.battle.turn;
        self.battle.resolve_choice(target)?;
        self.finish_legacy_enemy_slot(side)?;
        self.finish_action(side)?;
        self.resume_plan_after_legacy_choice();
        if side == ENEMY {
            self.finish_enemy_intent_turn()?;
        }
        Ok(())
    }
    pub(super) fn finish_action(&mut self, side: PlayerId) -> Result<(), String> {
        self.events();
        self.check_finish()?;
        if self.phase == RunPhase::Combat && self.battle.turn != side {
            if side == PLAYER {
                if let Some(state) = &mut self.card_state { state.combat.end_turn(); }
            } else {
                self.begin_player_turn();
            }
        }
        Ok(())
    }
    pub(super) fn begin_player_turn(&mut self) {
        self.round = self.round.saturating_add(1);
        if let Some(state) = self.card_state.as_mut().filter(|_| self.battle.time_stop().is_none()) {
            state.combat.begin_turn(&mut self.rng);
        }
        self.plan_enemy_turn();
    }

    pub(super) fn configured_mana_policy(&self) -> Option<ManaPolicy> {
        let mut policy = self.definition.battle_rules.mana?;
        if relics_enable(&self.relics, RunRule::CarryMana) {
            policy.turn_start = ManaRecovery::Add(BASE_MANA);
        }
        Some(policy)
    }
}


/// Preserve authored enemy positions whenever they do not overlap the injected army.
fn avoid_debug_deployment_overlap(players: &[PlayerPiece], encounter: &mut Encounter) -> Result<(), String> {
    let allies: HashSet<_> = players.iter().filter_map(|piece| piece.position).collect();
    let mut occupied = allies.clone();
    occupied.extend(encounter.enemies.iter().map(|piece| piece.position));
    for enemy in &mut encounter.enemies {
        if allies.contains(&enemy.position) {
            let origin = enemy.position;
            let at = (0..8).flat_map(|rank| (0..8).map(move |file| Position::new(file, rank)))
                .filter(|at| !occupied.contains(at))
                .min_by_key(|at| (at.file - origin.file).abs() + (at.rank - origin.rank).abs())
                .ok_or("아군 로스터와 적 조우를 배치할 빈 칸이 없습니다.")?;
            enemy.position = at;
            occupied.insert(at);
        }
    }
    Ok(())
}
