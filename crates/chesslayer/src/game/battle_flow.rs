//! battle flow rules. The call sites retain their original ordering.
use super::*;

impl Game {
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
        let node = self
            .current_node
            .and_then(|id| self.map.nodes.get(id))
            .filter(|node| matches!(node.kind, NodeKind::Combat | NodeKind::Elite | NodeKind::Boss))
            .ok_or("전투 노드가 아닙니다.")?;
        let kind = node.kind;
        let mut definition = node
            .encounter
            .map(|index| self.encounter_definition(index).ok_or("등록되지 않은 전투 상대입니다."))
            .transpose()?;
        let generation_seed = self.seed ^ (node.id as u32).wrapping_mul(0x9e37_79b9);
        let name = node.name_with(definition, Some(self.floor));
        let mut players = self.starting_roster()?;
        self.debug_event("battle_start_before", None, None, "전투 시작 전 상태");
        self.log(format!("{name} · 전투 시작"));
        self.debug_event("formation", None, None, "생존 로스터를 시작 진형에 배치");
        if let Some(relic) = self.latest_formation() {
            self.log(format!("{}: 시작 진형을 적용했습니다.", relic.name()));
        }

        let custom = spec.and_then(|s| s.custom_encounter.as_ref());
        let encounter = if let Some(board) = custom {
            board.encounter(&players)?
        } else if let Some(definition) = definition {
            let mut encounter = definition.encounter();
            definition.choose_random_royal(&mut encounter, &mut self.rng);
            let occupied: Vec<_> = players.iter().filter_map(|p| p.position).collect();
            definition.deploy(&mut encounter, kind, &occupied);
            if self.uses_debug_roster() {
                avoid_debug_deployment_overlap(&players, &mut encounter)?;
            }
            encounter
        } else if kind == NodeKind::Boss {
            let boss_kind = self
                .floor_boss(self.floor)
                .ok_or("이 층의 보스가 배정되지 않았습니다.")?;
            if boss_kind == pieces::TRIBAL_DICTATOR {
                let final_def = &encounters::final_boss::DEFINITION;
                definition = Some(final_def);
                let mut encounter = final_def.encounter();
                final_def.choose_random_royal(&mut encounter, &mut self.rng);
                let occupied: Vec<_> = players.iter().filter_map(|p| p.position).collect();
                final_def.deploy(&mut encounter, kind, &occupied);
                if self.uses_debug_roster() {
                    avoid_debug_deployment_overlap(&players, &mut encounter)?;
                } else {
                    let relocated = resolve_generated_deployment_overlap(&mut players, &encounter)?;
                    if relocated > 0 {
                        self.log(format!("배치가 겹친 아군 기물 {relocated}기를 빈 칸에 배치했습니다."));
                    }
                }
                encounter
            } else {
                let floor = u8::try_from(self.floor).map_err(|_| "전투 층이 범위를 벗어났습니다.")?;
                let encounter = encounters::generate_boss_encounter(floor, boss_kind, generation_seed)
                    .ok_or("이 층에서 생성할 수 없는 보스 전투입니다.")?;
                let relocated = resolve_generated_deployment_overlap(&mut players, &encounter)?;
                if relocated > 0 {
                    self.log(format!("배치가 겹친 아군 기물 {relocated}기를 빈 칸에 배치했습니다."));
                }
                encounter
            }
        } else {
            let floor = u8::try_from(self.floor).map_err(|_| "전투 층이 범위를 벗어났습니다.")?;
            let encounter = encounters::generate_scaled_encounter(
                floor,
                kind,
                generation_seed,
                AscensionRules::for_level(self.ascension).enemy_budget_bonus_percent,
            )
            .ok_or("이 층에서 생성할 수 없는 전투입니다.")?;
            let relocated = resolve_generated_deployment_overlap(&mut players, &encounter)?;
            if relocated > 0 {
                self.log(format!("배치가 겹친 아군 기물 {relocated}기를 빈 칸에 배치했습니다."));
            }
            encounter
        };

        let opening = RelicOpening::from_relics(&self.relics);
        let mut options = BattleOptions {
            enemy_initiative: definition
                .is_some_and(|definition| definition.has_start_rule(encounters::StartRule::EnemyInitiative)),
            ..opening.options
        };
        options.arbiter = spec.and_then(|spec| spec.arbiter).unwrap_or_else(|| {
            let authored = content::dungeons::registry();
            if let Some(floor) = spec.and_then(|spec| spec.rules_floor) {
                authored.by_position(usize::from(floor - 1))
                    .is_some_and(|definition| definition.settings.arbiter)
            } else {
                definition.is_some_and(|definition| {
                    authored.dungeon_for_encounter_id(definition.id)
                        .is_some_and(|group| group.settings.arbiter)
                        || definition.has_start_rule(encounters::StartRule::Arbiter)
                })
            }
        });
        self.begin_combat(players, encounter, kind, options, opening, custom)
    }

    fn begin_combat(
        &mut self,
        players: Vec<PlayerPiece>,
        encounter: Encounter,
        policy_kind: NodeKind,
        options: BattleOptions,
        opening: RelicOpening,
        custom: Option<&CustomEncounterSpec>,
    ) -> Result<(), String> {
        self.enemy_policy =
            EnemyPolicy::for_encounter(&encounter, policy_kind, pieces::registry());
        let monopiece = self.uses_monopiece_intents();
        let intent_source = encounter
            .enemies
            .iter()
            .find(|piece| piece.id == encounter.royal_id)
            .and_then(|piece| pieces::registry().definition(piece.kind))
            .filter(|definition| {
                monopiece
                    || (policy_kind == NodeKind::Boss
                        && self.enemy_policy != EnemyPolicy::TribalDictator
                        && definition.enemy_intents.is_some())
            })
            .map(|definition| {
                (definition.kind, definition.enemy_intents.unwrap_or(IntentPolicy::Uniform))
            });
        (self.enemy_intent_source, self.enemy_intent_policy) = intent_source.unzip();
        let profile = self.battle_rules_profile();
        let neutrals: Vec<_> = custom.iter().flat_map(|b| &b.enemies)
            .filter(|p| p.neutral).map(|p| p.id).collect();
        let setup = if neutrals.is_empty() {
            BattleSetup::Combat
        } else {
            BattleSetup::Custom(&neutrals)
        };
        let battle = Battle::with_registered_rules(
            BattleStart { players, encounter }, options, &mut self.rng, pieces::registry(), content::upgrades::upgrade_tree(),
            profile, setup,
        ).map_err(engine_error)?;
        self.battle = battle;
        if options.initiative && options.enemy_initiative {
            self.log("선공권: 양측 효과가 서로 상쇄되었습니다.");
        }
        if options.actions_per_turn > 1 {
            self.log(format!(
                "턴마다 최대 {}회 이동합니다.",
                options.actions_per_turn
            ));
        }
        self.phase = RunPhase::Combat;
        self.battle_time_remaining_ms = AscensionRules::for_level(self.ascension).battle_time_limit_ms;
        self.round = 1;
        self.enemy_ability_rounds.clear();
        self.battle.configure_relics(&self.relics);
        if policy_kind == NodeKind::Combat {
            self.battle.apply_dress_code();
        }
        self.debug_event("relic_setup", None, None, "보유 유물의 전투 설정 적용");
        self.configure_expansion(&opening)?;
        if let Some(board) = custom {
            board.apply(&mut self.battle)?;
        }
        self.resource_effects();
        self.events();
        if self.battle.phase == Phase::Active { self.apply_debug_opening_statuses()?; }
        self.check_finish()?;
        self.plan_enemy_turn();
        self.debug_event("battle_start_after", None, None, "전투 시작 처리 완료");
        self.capture_battle_start();
        Ok(())
    }

    pub(super) fn sync_battle_timer(&mut self, remaining_ms: u32) -> Result<(), String> {
        let Some(previous) = self.battle_time_remaining_ms else {
            return Err("시간 제한이 있는 전투가 아닙니다.".into());
        };
        if self.phase != RunPhase::Combat || self.battle.turn != PLAYER {
            return Err("플레이어의 전투 턴에만 시간을 갱신할 수 있습니다.".into());
        }
        let remaining = previous.min(remaining_ms);
        if remaining == 0 {
            self.end_expedition_in_defeat("전투 시간 제한(3분)을 초과했습니다.");
        } else {
            self.battle_time_remaining_ms = Some(remaining);
        }
        Ok(())
    }

    pub(super) fn capture_battle_start(&mut self) {
        self.battle_undo_stack.clear();
        self.battle_start_checkpoint =
            (self.phase == RunPhase::Combat).then(|| self.export_state());
    }

    pub(crate) fn start_event_duel(
        &mut self,
        participant: PlayerPiece,
        enemy: EnemyPiece,
        instance_id: u32,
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
            instance_id,
        });
        let options = BattleOptions { capture_duel: true, ..BattleOptions::default() };
        self.begin_combat(vec![participant], encounter, NodeKind::Event, options, RelicOpening::default(), None)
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
        if let Some(ability) = ability.filter(|_| side == ENEMY && self.enemy_intent_policy.is_some()) {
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
        self.finish_action(side)?;
        if side == ENEMY {
            self.finish_enemy_plan()?;
        }
        Ok(())
    }
    pub(super) fn finish_action(&mut self, side: PlayerId) -> Result<(), String> {
        self.events();
        self.check_finish()?;
        if self.phase == RunPhase::Combat && side == ENEMY && self.battle.turn == PLAYER {
            self.begin_player_turn();
        }
        Ok(())
    }

    pub(super) fn begin_player_turn(&mut self) {
        self.round = self.round.saturating_add(1);
        self.plan_enemy_turn();
    }

    pub(super) fn configured_mana_policy(&self) -> Option<ManaPolicy> {
        let policy = self.battle_rules_profile().rules().mana?;
        Some(policy.with_bonus(RelicOpening::from_relics(&self.relics).mana_bonus))
    }

    fn battle_rules_profile(&self) -> crate::save::BattleRulesSave {
        crate::save::BattleRulesSave::expedition(
            relics_enable(&self.relics, RunRule::CarryMana),
        )
    }
}


/// Keep the generated formation intact when allied deployment overlaps it.
fn resolve_generated_deployment_overlap(
    players: &mut [PlayerPiece],
    encounter: &Encounter,
) -> Result<usize, String> {
    let enemies: HashSet<_> = encounter.enemies.iter().map(|piece| piece.position).collect();
    let mut occupied = enemies.clone();
    occupied.extend(players.iter().filter_map(|piece| piece.position));
    let mut relocated = 0;
    for player in players {
        if !player.position.is_some_and(|position| enemies.contains(&position)) {
            continue;
        }
        let free = (0..8)
            .rev()
            .flat_map(|rank| (0..8).map(move |file| Position::new(file, rank)))
            .find(|position| occupied.insert(*position))
            .ok_or("아군을 배치할 빈 칸이 없습니다.")?;
        player.position = Some(free);
        relocated += 1;
    }
    Ok(relocated)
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
