//! snapshot rules. The call sites retain their original ordering.
use super::*;
use crate::content::compendium::AbilityEntry;

impl Game {
    pub(super) fn map_view(&self) -> MapView {
        let reviewing_reward = self.phase == RunPhase::Reward
            && self.current_node.is_some_and(|id| {
                self.completed.contains(&id)
                    && self.last_cleared_node == Some(id)
                    && self.nodes.reward.node == Some(id)
            });
        let available = if reviewing_reward {
            self.map.nodes[self.current_node.unwrap()].next.clone()
        } else {
            self.available_nodes()
        };
        let boss_preview = self
            .map
            .nodes
            .iter()
            .find(|n| n.kind == NodeKind::Boss)
            .and_then(|n| {
                let kind = n
                    .encounter
                    .and_then(|index| self.encounter_definition(index))
                    .and_then(|definition| {
                        definition
                            .placements
                            .iter()
                            .find(|_| definition.royal_id == encounters::FIRST_ENCOUNTER_PIECE_ID)
                            .or_else(|| definition.placements.first())
                            .map(|placement| placement.kind)
                    })
                    .or_else(|| self.floor_boss(self.floor))?;
                let definition = pieces::registry().definition(kind)?;
                Some(BossPreviewView {
                    kind: definition.kind,
                    key: definition.key,
                    name: definition.name,
                    summary: definition
                        .presentation
                        .quick_special
                        .unwrap_or(definition.description),
                })
            });
        MapView {
            rows: self.map.rows,
            lanes: MAP_LANES,
            current: self.current_node,
            path: self.path.clone(),
            boss_preview,
            nodes: self
                .map
                .nodes
                .iter()
                .map(|n| {
                    let encounter = n.encounter.and_then(|index| self.encounter_definition(index));
                    NodeView {
                        id: n.id,
                        row: n.row,
                        lane: n.lane,
                        kind: n.kind,
                        name: n.name_with(encounter, Some(self.floor)),
                        description: n.description_with(encounter, Some(self.floor)),
                        next: n.next.clone(),
                        available: available.contains(&n.id),
                        visited: self.completed.contains(&n.id),
                        current: self.current_node == Some(n.id),
                        reward_revisit: (self.phase == RunPhase::Map || reviewing_reward)
                            && self.last_cleared_node == Some(n.id)
                            && self.nodes.reward.node == Some(n.id),
                        unclaimed_reward: (self.phase == RunPhase::Map || reviewing_reward)
                            && self.last_cleared_node == Some(n.id)
                            && self.nodes.reward.node == Some(n.id)
                            && self.reward_offers().iter().any(|offer| self.can_claim_offer(offer)),
                        skipped: self
                            .current_node
                            .is_some_and(|id| n.row <= self.map.nodes[id].row)
                            && !self.path.contains(&n.id),
                    }
                })
                .collect(),
        }
    }
    pub fn snapshot(&self) -> Snapshot {
        let catalog = self.battle.piece_catalog();
        let upgrade_tree = self.battle.upgrade_tree();
        let time_stop = (self.phase == RunPhase::Combat).then(|| self.battle.time_stop()).flatten();
        let player_can_act = self.phase == RunPhase::Combat
            && self.battle.turn == PLAYER
            && !self.battle.is_time_stopped(PLAYER);
        let resting = matches!(
            self.phase,
            RunPhase::Rest | RunPhase::Map | RunPhase::Treasure | RunPhase::Event | RunPhase::Shop
        );
        let opening = RelicOpening::from_relics(&self.relics);
        let fog = self.battle.fog_of_war();
        let concealed_enemies: Vec<_> = self
            .battle
            .board
            .cells()
            .iter()
            .flatten()
            .copied()
            .filter(|piece| !resting && fog.hides_piece(piece.id))
            .map(|piece| {
                let definition = catalog.definition(piece.kind).expect("concealed piece definition");
                ConcealedEnemyView {
                    id: piece.id,
                    kind: piece.kind,
                    key: definition.key,
                    image_key: self.battle.piece_image_key(piece).unwrap_or(definition.key),
                    name: self.battle.active_piece_name(piece),
                    description: self
                        .battle
                        .piece_description(piece)
                        .unwrap_or(definition.description),
                    royal: self.battle.is_enemy_royal(piece.id),
                    effect_id: "conceal_position",
                }
            })
            .collect();
        let pieces: Vec<_> = self
            .battle
            .board
            .cells()
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                p.filter(|&p| (!resting || p.owner == PLAYER) && !fog.hides_piece(p.id))
                    .map(|p| {
                        let definition = catalog.definition(p.kind).expect("board piece definition");
                        let layer = self.battle.active_layer(p);
                        let statuses = self.battle.visible_statuses(p.id);
                        let stats = if p.owner == PLAYER
                            && (resting || self.phase == RunPhase::Reward)
                        {
                            self.next_battle_stats(
                                p.id,
                                crate::CombatStats::preview(
                                    definition,
                                    self.battle.piece_random_abilities(p.id),
                                ),
                                &opening,
                            )
                        } else {
                            self.battle.stats(p.id)
                        };
                        let dice_roll = self.battle.gambler_die(p.id);
                        let absorbed_move_kinds = self.battle.absorbed_kinds(p.id);
                        let active_ability_info = AbilityEntry::for_battle_piece(&self.battle, p);
                        let ability_cooldowns = piece_ability_cooldowns(&active_ability_info, |id| {
                            self.battle.ability_cooldown(p.id, id)
                        });
                        PieceView {
                            id: p.id,
                            boss: self.boss_view(p.id, |id| fog.hides_piece(id)),
                            kind: p.kind,
                            move_mana_cost: self.battle.move_mana_cost(p),
                            layer,
                            name: stats.name.clone()
                                .unwrap_or_else(|| self.battle.active_piece_name(p).into()),
                            stats: PieceStatsView::new(stats),
                            class: self.battle.piece_class(p.id),
                            score: self.battle.piece_score(p.id),
                            key: definition.key,
                            image_key: self.battle.piece_image_key(p).unwrap_or(definition.key),
                            movement: self.battle.piece_movement(p),
                            presentation: definition.presentation_view(layer),
                            active_ability_info,
                            random_abilities: if p.owner == PLAYER {
                                self.battle
                                    .piece_random_abilities(p.id)
                                    .iter()
                                    .copied()
                                    .map(crate::RandomAbilityId::view)
                                    .collect()
                            } else {
                                vec![]
                            },
                            ability_cooldowns,
                            rolled_movement: dice_roll.zip(definition.rolled_movement).and_then(|(roll, rolled)| {
                                let kind = *rolled.faces.get(usize::from(roll.checked_sub(1)?))?;
                                if definition.layer(layer).is_some_and(|layer| layer.movement.is_some()) {
                                    return None;
                                }
                                Some(RolledMovementView {
                                    kind,
                                    name: catalog.piece_name(kind),
                                    additional: rolled.additional,
                                    additional_name: rolled.additional.map(|kind| catalog.piece_name(kind)),
                                })
                            }),
                            can_act: self.battle.can_act(p),
                            description: self
                                .battle
                                .piece_description(p)
                                .unwrap_or(definition.description),
                            owner: p.owner,
                            cell: i,
                            square: square(battle_position(i).unwrap()),
                            royal: self.battle.is_royal_piece(p.id),
                            ward: self.battle.has_ward(p.id),
                            self_defense: self.battle.has_self_defense(p.id),
                            statuses,
                            hatch_turns_remaining: self.battle.hatch_turns_remaining(p),
                            dice_roll,
                            absorbed_moves: absorbed_move_kinds.iter()
                                .map(|&kind| catalog.piece_name(kind))
                                .collect(),
                            absorbed_move_kinds,
                        }
                    })
            })
            .collect();
        let moves = if player_can_act {
            pieces
                .iter()
                .filter(|p| p.owner == PLAYER)
                .flat_map(|p| {
                    let from = battle_position(p.cell).unwrap();
                    self.battle
                        .battle_actions(from)
                        .unwrap_or_default()
                        .into_iter()
                        .filter_map(|action| match action {
                            BattleAction::Move(action)
                                if action.steps().all(|step| {
                                    !fog.hides_cell(step.take) && !fog.hides_cell(step.move_to)
                                }) => Some(action),
                            _ => None,
                        })
                        .map(move |a| {
                            let victim = self.battle.ambush_victim(&a);
                            MoveView {
                            ambush_target: victim.map(battle_cell),
                            ambush_label: victim.and_then(|at| {
                                let enemy = self.battle.board.piece_at(at).ok()??;
                                Some(format!("변칙 기습 · {} {} 포획", square(at), self.battle.active_piece_name(enemy)))
                            }),
                            from: p.cell,
                            to: battle_cell(a.steps().last().unwrap().move_to),
                            mana_cost: p.move_mana_cost.map(|cost| if a.free_move { 0 } else { cost }),
                            promotion: a.steps().last().unwrap().transition.as_ref().and_then(
                                |key| {
                                    catalog.definition_for_key(key).map(|d| {
                                        PromotionView {
                                            kind: d.kind,
                                            key: d.key,
                                            name: d.name,
                                            description: d.description,
                                        }
                                    })
                                },
                            ),
                        }})
                })
                .collect()
        } else {
            vec![]
        };
        let mana_policy = if self.phase == RunPhase::Combat || self.simulator {
            self.battle.effective_mana_policy()
        } else {
            self.configured_mana_policy()
        };
        let resources = ResourceView {
            mana: self.battle.mana().zip(mana_policy).map(|(amount, policy)| ManaView {
                amount,
                policy,
                pays_for_movement: self.battle.uses_mana_movement(),
            }),
        };
        let roster = self.battle.outcome();
        let next_battle_pieces = if !matches!(self.phase, RunPhase::Victory | RunPhase::Defeat) {
            self.starting_roster()
                .map(|players| {
                    players
                        .into_iter()
                        .filter_map(|p| {
                            p.position.map(|position| {
                                let definition = catalog.definition(p.kind).unwrap();
                                let layer = definition.initial_layer;
                                let (class, score) = self.battle.classify_kind(p.kind);
                                PieceView {
                                    id: p.id,
                                    boss: None,
                                    kind: p.kind,
                                    move_mana_cost: Some(
                                        crate::battle::movement_costs::cost(p.kind)
                                            .saturating_add_signed(
                                                self.battle.piece_move_mana_delta(p.id),
                                            ),
                                    ),
                                    layer,
                                    name: definition.display_name(layer).into(),
                                    stats: PieceStatsView::new(self.next_battle_stats(
                                        p.id,
                                        crate::CombatStats::preview(definition, &p.random_abilities),
                                        &opening,
                                    )),
                                    class,
                                    score,
                                    key: definition.key,
                                    image_key: definition.image_key(layer),
                                    movement: definition.movement_source(layer),
                                    presentation: definition.presentation_view(layer),
                                    active_ability_info: AbilityEntry::for_layer(definition, layer),
                                    random_abilities: p
                                        .random_abilities
                                        .iter()
                                        .copied()
                                        .map(crate::RandomAbilityId::view)
                                        .collect(),
                                    ability_cooldowns: definition
                                        .active_abilities_on_layer(layer)
                                        .iter()
                                        .filter(|ability| ability.cooldown() > 0)
                                        .map(|ability| AbilityCooldownView {
                                            id: ability.id(),
                                            copied_kind: None,
                                            name: ability.name(),
                                            cooldown: ability.cooldown(),
                                            remaining: 0,
                                        })
                                        .collect(),
                                    rolled_movement: None,
                                    can_act: definition.can_act_on_layer(layer),
                                    description: definition.description(layer),
                                    owner: PLAYER,
                                    cell: battle_cell(position),
                                    square: square(position),
                                    royal: self.battle.is_royal_piece(p.id),
                                    ward: false,
                                    self_defense: false,
                                    absorbed_moves: vec![],
                                    absorbed_move_kinds: vec![],
                                    statuses: self.battle.visible_statuses(p.id),
                                    hatch_turns_remaining: None,
                                    dice_roll: None,
                                }
                            })
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            vec![]
        };
        let rest_options: Vec<RestOption> = roster
            .iter()
            .map(|p| {
                let origin = Some(p.origin);
                let definition = catalog.definition(p.kind).unwrap();
                RestOption {
                    id: p.id,
                    kind: p.kind,
                    key: definition.key,
                    name: definition.name,
                    description: definition.description,
                    cell: p.position.map(battle_cell),
                    origin: origin.map(battle_cell),
                    upgrades: p.upgrades.clone(),
                    ward: self.battle.has_ward(p.id),
                    square: p.position.or(origin).map(square).unwrap_or_default(),
                    can_revive: self.phase == RunPhase::Rest
                        && !self.rest_state().revive_done
                        && origin.is_some()
                        && p.position.is_none()
                        && p.id != self.battle.king_id
                        && !roster
                            .iter()
                            .any(|other| other.position.is_some() && other.position == origin),
                    dead: p.position.is_none(),
                    statuses: self.battle.visible_statuses(p.id),
                }
            })
            .collect();
        let reinforcement_options = rest_options
            .iter()
            .filter(|p| {
                self.phase == RunPhase::Reward
                    && !self.reinforcement_used
                    && relics_enable(&self.relics, RunRule::Reinforce)
                    && p.dead
                    && p.id < roster::FIRST_RECRUIT_ID
                    && !roster
                        .iter()
                        .any(|r| r.position.is_some() && r.position.map(battle_cell) == p.origin)
            })
            .cloned()
            .collect();
        let hunger_protection_options = rest_options
            .iter()
            .filter(|p| {
                self.phase == RunPhase::Reward
                    && !self.hunger_protection_used
                    && relics_enable(&self.relics, RunRule::ProtectHunger)
                    && roster.iter().find(|r| r.id == p.id).is_some_and(|r| {
                        r.persistent.get("hunger_worsened").copied().unwrap_or(0) > 0
                    })
            })
            .cloned()
            .collect();
        let abilities = if player_can_act {
            pieces
                .iter()
                .filter(|p| p.owner == PLAYER)
                .flat_map(|p| {
                    let from = battle_position(p.cell).unwrap();
                    let candidates = self.battle.ability_candidates(from).unwrap_or_default();
                    let mut abilities = AbilityView::for_piece(&self.battle, p.id, &candidates);
                    if !concealed_enemies.is_empty() {
                        for ability in &mut abilities {
                            ability.targets.retain(|target| !fog.hides_index(target.cell));
                            for target in &mut ability.targets {
                                target.blast.retain(|&cell| fog.sees_index(cell));
                                for path in &mut target.paths {
                                    path.retain(|&cell| fog.sees_index(cell));
                                }
                            }
                            ability.ordered_targets.retain(|selection| {
                                selection.iter().all(|&cell| !fog.hides_index(cell))
                            });
                        }
                        abilities.retain(|ability| ability.targets.len() >= ability.min_targets);
                    }
                    abilities
                })
                .collect()
        } else {
            vec![]
        };
        let relic_availability = crate::battle::RelicActionAvailability {
            alekhine_battery: abilities
                .iter()
                .any(|a| a.id == ActiveAbilityId::AlekhineBattery && !a.targets.is_empty()),
            frontline_leap: abilities
                .iter()
                .any(|a| a.id == ActiveAbilityId::FrontlineLeap && !a.targets.is_empty()),
            irregular_ambush: moves.iter().any(|m| m.ambush_target.is_some()),
        };
        let expedition = ExpeditionView {
            floor: self.floor,
            total_floors: self.total_floors(),
            outcome: self.outcome(),
        };
        let mut view = Snapshot {
            ascension: self.ascension,
            battle_time_limit_ms: AscensionRules::for_level(self.ascension).battle_time_limit_ms,
            battle_time_remaining_ms: self.battle_time_remaining_ms,
            node_actions: vec![],
            can_end_turn: self.phase == RunPhase::Combat && self.battle.phase == Phase::Active,
            can_undo: self.can_undo_battle_action(),
            can_retry_battle: self.can_retry_battle(),
            rest: self.rest_hub_view(),
            growth: (self.phase == RunPhase::Rest || nodes::event::can_use_enhance_service(self))
                .then(|| growth::view(self)),
            recruit_placements: vec![],
            inventory: self.inventory_view(),
            bosses_defeated: self.bosses_defeated,
            event: None,
            subspace: self.battle.subspace().map(SubspaceSnapshotView::from),
            time_stop: time_stop.map(TimeStopSnapshotView::from),
            combat_events: self
                .battle
                .combat_events
                .iter()
                .map(CombatEventView::from)
                .collect(),
            boss: self.boss_view(self.battle.boss_id, |id| fog.hides_piece(id)),
            effect_choice: self.battle.pending_choice(),
            expedition,
            gold: self.gold,
            shop_products: vec![],
            shop_roster: None,
            shop_reroll_cost: None,
            reinforcement_options,
            hunger_protection_options,
            abilities,
            cell_effects: CellEffectView::for_battle(&self.battle),
            fallout: self
                .battle
                .fallout_cells()
                .into_iter()
                .map(|(pos, remaining)| FalloutView {
                    cell: battle_cell(pos),
                    remaining,
                })
                .collect(),
            plague: self
                .battle
                .plague_cells()
                .into_iter()
                .map(|(pos, remaining)| FalloutView {
                    cell: battle_cell(pos),
                    remaining,
                })
                .collect(),
            phase: self.phase,
            map: self.map_view(),
            encounter: self
                .current_node
                .map(|id| {
                    let node = &self.map.nodes[id];
                    node.name_with(
                        node.encounter.and_then(|index| self.encounter_definition(index)),
                        Some(self.floor),
                    )
                })
                .unwrap_or("갈림길의 입구"),
            node_kind: self.node_kind(),
            node_reward: None,
            turn: self.battle.turn,
            round: self.round,
            actions_left: self.battle.actions_left,
            mana: self.battle.mana().unwrap_or_default(),
            resources,
            initiative_turns_left: self.battle.initiative_turns_left(),
            enemy_initiative_turns_left: self.battle.enemy_initiative_turns_left(),
            pieces,
            concealed_enemies,
            moves,
            next_battle_pieces,
            relics: self
                .relics
                .iter()
                .map(|r| RelicView {
                    id: *r,
                    rarity: r.rarity(),
                    visual_state: if r.formation().is_some() {
                        if Some(*r) == self.latest_formation() {
                            crate::content::RelicVisualState::Passive
                        } else {
                            crate::content::RelicVisualState::Inactive
                        }
                    } else if self.phase == RunPhase::Combat {
                        self.battle.relic_visual_state(*r, relic_availability)
                    } else {
                        crate::content::RelicVisualState::Passive
                    },
                    status: if *r == Relic::Initiative {
                        Some(if self.phase != RunPhase::Combat {
                            "다음 전투 시작 시 보호가 활성화됩니다.".into()
                        } else if self.battle.initiative_turns_left() > 0 {
                            format!(
                                "보호 중 · 남은 적 턴 {}회",
                                self.battle.initiative_turns_left()
                            )
                        } else {
                            "보호 종료 · 다음 전투에 다시 적용됩니다.".into()
                        })
                    } else if r.formation().is_some() {
                        Some(if Some(*r) == self.latest_formation() {
                            "선택된 시작 진형".into()
                        } else {
                            "비활성 · 더 최근에 획득한 시작 진형이 있습니다.".into()
                        })
                    } else if self.phase == RunPhase::Combat {
                        self.battle.relic_status(*r)
                    } else {
                        None
                    },
                    name: r.name(),
                    description: r.description(),
                })
                .collect(),
            log: self.log.clone(),
            reward_offers: vec![],
            reward_recruit_claimed: false,
            can_continue_reward: false,
            reward_continuation: None,
            rest_options,
            upgrade_paths: content::upgrades::TECH_TREE
                .iter()
                .map(|edge| {
                    let from = catalog.definition(edge.from).unwrap();
                    let to = catalog.definition(edge.to).unwrap();
                    let required_pieces: Vec<_> = edge.required_owned
                        .iter()
                        .map(|&kind| RequiredPieceView {
                            kind,
                            name: catalog.piece_name(kind),
                            owned: roster
                                .iter()
                                .any(|p| upgrade_tree.owned_matches_kind(catalog, p, kind)),
                        })
                        .collect();
                    UpgradeView {
                        key: edge.key,
                        from: from.kind,
                        from_key: from.key,
                        from_name: from.name,
                        to: to.kind,
                        to_key: to.key,
                        to_name: to.name,
                        effect: edge.effect,
                        requirement: edge.requirement,
                        unlocked: required_pieces.iter().all(|piece| piece.owned),
                        required_pieces,
                    }
                })
                .collect(),
            royal_name: self
                .battle
                .board
                .cells()
                .iter()
                .flatten()
                .find(|p| p.owner == ENEMY && p.id == self.battle.royal_id)
                .map(|p| catalog.piece_name(p.kind))
                .unwrap_or("포획됨"),
            royal_names: self
                .battle
                .board
                .cells()
                .iter()
                .flatten()
                .filter(|p| p.owner == ENEMY && self.battle.is_enemy_royal(p.id))
                .map(|p| catalog.piece_name(p.kind))
                .collect(),
            seed: self.seed,
            floor: self.floor,
            cleared_stages: self.cleared_stages,
        };
        self.project_nodes(&mut view);
        view
    }
    pub fn inspect_enemy(&self, index: usize) -> Result<EnemyInspectionView, String> {
        if self.phase != RunPhase::Combat {
            return Err("전투 중에만 적 기물을 조회할 수 있습니다.".into());
        }
        let from = battle_position(index).ok_or("보드 밖의 칸입니다.")?;
        let piece = self
            .battle
            .board
            .piece_at(from)
            .map_err(|e| engine_error(e.into()))?;
        let fog = self.battle.fog_of_war();
        let Some(piece) = piece.filter(|p| (p.owner == ENEMY || p.kind == pieces::BARRIER) && !fog.hides_piece(p.id)) else {
            return Err("해당 칸에 적 기물이 없습니다.".into());
        };
        let has_hidden_enemy = fog.has_hidden_enemy();
        let moves = self
            .battle
            .preview_actions(from)
            .map_err(engine_error)?
            .into_iter()
            .filter(|preview| {
                !fog.hides_cell(preview.destination)
                    && preview.captures.iter().all(|&at| !fog.hides_cell(at))
            })
            .map(|preview| {
                let route = preview
                    .route
                    .filter(|points| {
                        points.len() > 2
                            && (!has_hidden_enemy
                                || points.iter().all(|&at| fog.sees_index(battle_cell(at))))
                            && (points.windows(2).any(|pair| {
                                (pair[1].file - pair[0].file).abs() > 1
                                    || (pair[1].rank - pair[0].rank).abs() > 1
                            }) || points.windows(3).any(|triple| {
                                let (ax, ay) = (
                                    triple[1].file - triple[0].file,
                                    triple[1].rank - triple[0].rank,
                                );
                                let (bx, by) = (
                                    triple[2].file - triple[1].file,
                                    triple[2].rank - triple[1].rank,
                                );
                                ax * by != ay * bx
                            }))
                    })
                    .map(|points| points.into_iter().map(battle_cell).collect());
                EnemyMoveView {
                    to: battle_cell(preview.destination),
                    captures: preview.captures.into_iter().map(battle_cell).collect(),
                    route,
                }
            })
            .collect();
        let mut effects = Vec::new();
        if self.battle.hatch_turns_remaining(piece).is_some() {
            effects.push(EffectPreviewView::new(
                "divine_egg_hatch", vec![from], self.battle.hatch_area(from),
            ));
        } else {
            let candidates = self.battle
                .ability_candidates_for_turn(from, false)
                .map_err(engine_error)?;
            for candidate in candidates {
                match candidate.id {
                    ActiveAbilityId::PlantExplosive => effects.push(EffectPreviewView::new(
                        candidate.effect_id(), candidate.targets, vec![],
                    ).with_ability(candidate.id)),
                    ActiveAbilityId::IgniteExplosives => {
                        let centers = self.battle.explosive_centers();
                        let area = self.battle.ignition_area(&centers);
                        effects.push(EffectPreviewView::new(
                            candidate.effect_id(),
                            centers.into_iter().map(|(at, _)| at).collect(),
                            area,
                        ).with_ability(candidate.id));
                    }
                    _ if candidate.is_floor_one() || candidate.id.is_custom() => {
                        effects.push(EffectPreviewView::for_ability(&self.battle, &candidate));
                    }
                    _ => {}
                }
            }
        }
        for effect in &mut effects {
            effect.targets.retain(|&cell| !fog.hides_index(cell));
            if has_hidden_enemy {
                effect.area.retain(|&cell| fog.sees_index(cell));
                effect.possible_hits.retain(|&cell| fog.sees_index(cell));
            }
            effect.ordered_targets.retain(|selection| {
                selection.iter().all(|&cell| !fog.hides_index(cell))
            });
        }
        Ok(EnemyInspectionView {
            piece_id: piece.id,
            cell: index,
            moves,
            effects,
            active_ability_info: AbilityEntry::for_battle_piece(&self.battle, piece),
        })
    }
}

#[derive(Serialize)]
pub struct AbilityView {
    pub piece_id: PieceId,
    pub id: ActiveAbilityId,
    pub kind: &'static str,
    pub min_targets: usize,
    pub max_targets: usize,
    pub copied_kind: Option<PieceType>,
    pub name: &'static str,
    pub description: &'static str,
    pub effect_id: &'static str,
    pub icon: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<&'static str>,
    pub mana_cost: u32,
    pub cooldown: u8,
    pub targets: Vec<AbilityTarget>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ordered_targets: Vec<Vec<usize>>,
}
impl AbilityView {
    pub(crate) fn for_piece(
        battle: &Battle,
        piece_id: PieceId,
        candidates: &[AbilityCandidate],
    ) -> Vec<Self> {
        let actor = battle.piece_position(piece_id).map(|(_, piece)| piece);
        candidates
            .iter()
            .map(|candidate| Self {
                piece_id,
                id: candidate.id,
                kind: match candidate.id {
                    ActiveAbilityId::SelfDestruct => "self_destruct",
                    ActiveAbilityId::Feast => "feast_cart",
                    ActiveAbilityId::KingReposition => "king_reposition",
                    _ => "special",
                },
                min_targets: candidate.min_targets,
                max_targets: candidate.max_targets,
                copied_kind: candidate.copied_kind,
                name: candidate.name(),
                description: candidate.description(),
                effect_id: candidate.effect_id(),
                icon: candidate.icon(),
                condition: candidate.presentation_condition(),
                mana_cost: actor.map_or_else(
                    || candidate.mana_cost(),
                    |piece| battle.resolved_ability_mana_cost(piece, candidate.definition()),
                ),
                cooldown: candidate.cooldown(),
                ordered_targets: candidate.ordered_targets.iter().map(|selection| {
                    selection.iter().copied().map(battle_cell).collect()
                }).collect(),
                targets: candidate
                    .targets
                    .iter()
                    .map(|&at| {
                        let (chance, blast, paths) =
                            battle.ability_preview(&candidate.action(vec![at]));
                        AbilityTarget {
                            cell: battle_cell(at),
                            chance,
                            blast: blast.into_iter().map(battle_cell).collect(),
                            paths: paths
                                .into_iter()
                                .map(|path| path.into_iter().map(battle_cell).collect())
                                .collect(),
                        }
                    })
                    .collect(),
            })
            .collect()
    }
}
#[derive(Serialize)]
pub struct AbilityTarget {
    pub cell: usize,
    pub chance: Option<u8>,
    pub blast: Vec<usize>,
    pub paths: Vec<Vec<usize>>,
}
#[derive(Serialize)]
pub struct CellEffectView {
    pub id: CellEffectId,
    pub cell: usize,
    pub source: CellEffectSource,
    pub expires_at_round: u32,
    pub remaining: u32,
}
impl CellEffectView {
    pub(crate) fn for_battle(battle: &Battle) -> Vec<Self> {
        battle
            .cell_effects()
            .map(|(cell, effect, remaining)| Self {
                id: effect.id,
                cell,
                source: effect.source,
                expires_at_round: effect.expires_at_round,
                remaining,
            })
            .collect()
    }
}
#[derive(Serialize)]
pub struct FalloutView {
    pub cell: usize,
    pub remaining: u32,
}
#[derive(Serialize)]
pub struct EnemyInspectionView {
    pub piece_id: PieceId,
    pub cell: usize,
    pub moves: Vec<EnemyMoveView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<EffectPreviewView>,
    pub active_ability_info: Vec<AbilityEntry>,
}
#[derive(Serialize)]
pub struct EffectPreviewView {
    pub effect_id: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ability_id: Option<ActiveAbilityId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_targets: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_targets: Option<usize>,
    pub targets: Vec<usize>,
    pub area: Vec<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ordered_targets: Vec<Vec<usize>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub possible_hits: Vec<usize>,
}
impl EffectPreviewView {
    fn with_ability(mut self, id: ActiveAbilityId) -> Self {
        self.ability_id = Some(id);
        self
    }

    fn new(effect_id: &'static str, targets: Vec<Position>, area: Vec<Position>) -> Self {
        Self {
            effect_id,
            ability_id: None,
            min_targets: None,
            max_targets: None,
            targets: targets.into_iter().map(battle_cell).collect(),
            area: area.into_iter().map(battle_cell).collect(),
            ordered_targets: vec![],
            possible_hits: vec![],
        }
    }

    fn for_ability(battle: &Battle, candidate: &AbilityCandidate) -> Self {
        let selection = candidate.ordered_targets.first().cloned().unwrap_or_else(|| {
            candidate.targets.iter().take(candidate.min_targets).copied().collect()
        });
        let action = candidate.action(selection);
        let (_, area, _) = battle.ability_preview(&action);
        let possible_hits = if candidate.id == ActiveAbilityId::UnequalExchange {
            battle.action_target_chances(&BattleAction::Ability(action))
                .into_iter().map(|(at, _)| battle_cell(at)).collect()
        } else {
            vec![]
        };
        Self {
            effect_id: candidate.effect_id(),
            ability_id: Some(candidate.id),
            min_targets: Some(candidate.min_targets),
            max_targets: Some(candidate.max_targets),
            targets: candidate.targets.iter().copied().map(battle_cell).collect(),
            area: area.into_iter().map(battle_cell).collect(),
            ordered_targets: candidate.ordered_targets.iter().map(|selection| {
                selection.iter().copied().map(battle_cell).collect()
            }).collect(),
            possible_hits,
        }
    }
}
#[derive(Serialize)]
pub struct EnemyMoveView {
    pub to: usize,
    pub captures: Vec<usize>,
    pub route: Option<Vec<usize>>,
}
impl Game {
    fn boss_view(&self, actor_id: PieceId, hidden: impl Fn(PieceId) -> bool) -> Option<BossView> {
        if self.phase != RunPhase::Combat || hidden(actor_id) {
            return None;
        }
        let state = self.battle.boss_state(actor_id)?;
        let hook = state.hook.filter(|&id| !hidden(id))
            .and_then(|id| self.battle.piece_position(id));
        let catalog = self.battle.piece_catalog();
        let learned: Vec<_> = self.battle.absorbed_kinds(actor_id).into_iter()
            .filter_map(|kind| catalog.definition(kind)).collect();
        Some(BossView {
            actor_id,
            hp: state.hp,
            ammo: state.ammo,
            max_ammo: pieces::tribal_dictator::MAGAZINE,
            hook_target: hook.map(|(at, _)| battle_cell(at)),
            hook_name: hook.map(|(_, piece)| catalog.piece_name(piece.kind)),
            learned: learned.iter().map(|definition| definition.name).collect(),
            learned_abilities: learned.iter().map(|definition| BossAbilityView {
                name: definition.name,
                description: definition.description,
            }).collect(),
        })
    }
}

#[derive(Serialize)]
pub struct BossView {
    pub actor_id: PieceId,
    pub hp: i32,
    pub ammo: u8,
    pub max_ammo: u8,
    pub hook_target: Option<usize>,
    pub hook_name: Option<&'static str>,
    pub learned: Vec<&'static str>,
    pub learned_abilities: Vec<BossAbilityView>,
}
#[derive(Serialize)]
pub struct BossAbilityView {
    pub name: &'static str,
    pub description: &'static str,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CombatEventView {
    SpaceExpansion {
        actor_id: PieceId,
        remaining: u8,
        phase: TimedEffectChange,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        relocations: Vec<PieceRelocationView>,
    },
    TimeStop {
        actor_id: PieceId,
        remaining: u8,
        phase: TimedEffectChange,
    },
    ActionResolved {
        action_id: ActionId,
        effect_id: &'static str,
        actor_id: PieceId,
        from: usize,
        targets: Vec<ActionTargetView>,
        destination: Option<usize>,
        result: ActionResult,
        path: Vec<usize>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        bounces: Vec<BouncePointView>,
        area: Vec<usize>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        penetration_rays: Vec<PenetrationRayView>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        hits: Vec<EffectHitView>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        relocations: Vec<PieceRelocationView>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        corpse_changes: Vec<CorpseChangeView>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        removals: Vec<PieceRemovalView>,
    },
    ConcealedImpact {
        targets: Vec<ActionTargetView>,
        result: ActionResult,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        hits: Vec<EffectHitView>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        removals: Vec<PieceRemovalView>,
    },
    Shotgun {
        actor_id: PieceId,
        from: usize,
        toward: usize,
        area: Vec<usize>,
        rays: Vec<ShotgunRayView>,
        hits: Vec<ShotgunHitView>,
    },
    ChainPull {
        boss_id: PieceId,
        boss_cell: usize,
        piece_id: PieceId,
        from: usize,
        to: usize,
    },
    StatusTriggered {
        piece_id: PieceId,
        cell: usize,
        status: StatusId,
    },
}
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TimedEffectChange {
    Started,
    Ended,
}
impl TimedEffectChange {
    fn at_remaining(remaining: u8) -> Self {
        if remaining == 0 { Self::Ended } else { Self::Started }
    }
}
#[derive(Serialize)]
pub struct BouncePointView {
    pub cell: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall: Option<usize>,
    pub surface: &'static str,
}
impl From<&BouncePoint> for BouncePointView {
    fn from(bounce: &BouncePoint) -> Self {
        Self {
            cell: battle_cell(bounce.at),
            wall: bounce.wall.map(battle_cell),
            surface: match bounce.surface {
                BounceSurface::Edge => "edge",
                BounceSurface::WallPiece => "bouncing_pawn",
                BounceSurface::FreeWallPiece => "elastic_body",
            },
        }
    }
}
#[derive(Serialize)]
pub struct ActionTargetView {
    pub cell: usize,
    pub piece_id: Option<PieceId>,
}
#[derive(Serialize)]
pub struct EffectHitView {
    pub cell: usize,
    pub piece_id: PieceId,
    pub hp_before: i32,
    pub hp_after: i32,
}

#[derive(Serialize)]
pub struct SubspaceSnapshotView {
    pub actor_id: PieceId,
    pub remaining: u8,
    pub cells: Vec<SubspaceCellView>,
}
#[derive(Serialize)]
pub struct SubspaceCellView {
    pub cell: usize,
    pub file: i32,
    pub rank: i32,
}
impl From<SubspaceView> for SubspaceSnapshotView {
    fn from(view: SubspaceView) -> Self {
        Self {
            actor_id: view.actor_id,
            remaining: view.remaining,
            cells: SUBSPACE_CELLS.iter().map(|&at| SubspaceCellView {
                cell: battle_cell(at),
                file: at.file,
                rank: at.rank,
            }).collect(),
        }
    }
}

#[derive(Serialize)]
pub struct TimeStopSnapshotView {
    pub actor_id: PieceId,
    pub frozen_owner: PlayerId,
    pub remaining: u8,
}
impl From<TimeStopView> for TimeStopSnapshotView {
    fn from(view: TimeStopView) -> Self {
        Self { actor_id: view.actor_id, frozen_owner: view.frozen_owner, remaining: view.remaining }
    }
}
impl From<&EffectHit> for EffectHitView {
    fn from(hit: &EffectHit) -> Self {
        Self {
            cell: battle_cell(hit.at),
            piece_id: hit.piece_id,
            hp_before: hit.hp_before,
            hp_after: hit.hp_after,
        }
    }
}
#[derive(Serialize)]
pub struct PieceRelocationView {
    pub piece_id: PieceId,
    pub from: usize,
    pub to: usize,
}
#[derive(Serialize)]
pub struct CorpseChangeView {
    pub piece_id: PieceId,
    pub cell: usize,
    pub change: CorpseChangeKind,
}
#[derive(Serialize)]
pub struct PieceRemovalView {
    pub piece_id: PieceId,
    pub cell: usize,
}
impl From<&PieceRemoval> for PieceRemovalView {
    fn from(removal: &PieceRemoval) -> Self {
        Self {
            piece_id: removal.piece_id,
            cell: battle_cell(removal.at),
        }
    }
}
#[derive(Serialize)]
pub struct PenetrationRayView {
    pub direction: (i32, i32),
    pub cells: Vec<usize>,
    pub contacts: Vec<PenetrationContactView>,
}
#[derive(Serialize)]
pub struct PenetrationContactView {
    pub cell: usize,
    pub piece_id: PieceId,
    pub result: ActionResult,
    pub removed: bool,
}
#[derive(Serialize)]
pub struct ShotgunRayView {
    pub direction: (i32, i32),
    pub cells: Vec<usize>,
}
#[derive(Serialize)]
pub struct ShotgunHitView {
    pub cell: usize,
    pub piece_id: PieceId,
    pub result: ShotgunResult,
}
impl From<&CombatEvent> for CombatEventView {
    fn from(event: &CombatEvent) -> Self {
        match event {
            CombatEvent::SpaceExpansion { actor_id, remaining, return_move } => Self::SpaceExpansion {
                actor_id: *actor_id,
                remaining: *remaining,
                phase: TimedEffectChange::at_remaining(*remaining),
                relocations: return_move.iter().map(|&(from, to)| PieceRelocationView {
                    piece_id: *actor_id,
                    from: battle_cell(from),
                    to: battle_cell(to),
                }).collect(),
            },
            CombatEvent::TimeStop { actor_id, remaining } => Self::TimeStop {
                actor_id: *actor_id,
                remaining: *remaining,
                phase: TimedEffectChange::at_remaining(*remaining),
            },
            CombatEvent::ActionResolved {
                action_id,
                effect_id,
                actor_id,
                from,
                targets,
                destination,
                result,
                path,
                bounces,
                area,
                penetration_rays,
                hits,
                relocations,
                corpse_changes,
                removals,
            } => Self::ActionResolved {
                action_id: *action_id,
                effect_id,
                actor_id: *actor_id,
                from: battle_cell(*from),
                targets: targets
                    .iter()
                    .map(|&(at, piece_id)| ActionTargetView { cell: battle_cell(at), piece_id })
                    .collect(),
                destination: destination.map(battle_cell),
                result: *result,
                path: path.iter().copied().map(battle_cell).collect(),
                bounces: bounces.iter().map(BouncePointView::from).collect(),
                area: area.iter().copied().map(battle_cell).collect(),
                penetration_rays: penetration_rays
                    .iter()
                    .map(|ray| PenetrationRayView {
                        direction: ray.direction,
                        cells: ray.cells.iter().copied().map(battle_cell).collect(),
                        contacts: ray
                            .contacts
                            .iter()
                            .map(|contact| PenetrationContactView {
                                cell: battle_cell(contact.at),
                                piece_id: contact.piece_id,
                                result: contact.result,
                                removed: contact.removed,
                            })
                            .collect(),
                    })
                    .collect(),
                hits: hits.iter().map(EffectHitView::from).collect(),
                relocations: relocations.iter().map(|relocation| PieceRelocationView {
                    piece_id: relocation.piece_id,
                    from: battle_cell(relocation.from),
                    to: battle_cell(relocation.to),
                }).collect(),
                corpse_changes: corpse_changes.iter().map(|change| CorpseChangeView {
                    piece_id: change.piece_id,
                    cell: battle_cell(change.at),
                    change: change.change,
                }).collect(),
                removals: removals.iter().map(PieceRemovalView::from).collect(),
            },
            CombatEvent::StatusTriggered {
                piece_id,
                at,
                status,
            } => Self::StatusTriggered {
                piece_id: *piece_id,
                cell: battle_cell(*at),
                status: *status,
            },
            CombatEvent::ConcealedImpact { targets, result, hits, removals } => Self::ConcealedImpact {
                targets: targets.iter().map(|&(at, piece_id)| ActionTargetView {
                    cell: battle_cell(at),
                    piece_id,
                }).collect(),
                result: *result,
                hits: hits.iter().map(EffectHitView::from).collect(),
                removals: removals.iter().map(PieceRemovalView::from).collect(),
            },
            CombatEvent::Shotgun {
                actor_id,
                from,
                toward,
                rays,
                hits,
            } => Self::Shotgun {
                actor_id: *actor_id,
                from: battle_cell(*from),
                toward: battle_cell(*toward),
                area: rays
                    .iter()
                    .flat_map(|ray| ray.cells.iter().copied().map(battle_cell))
                    .collect(),
                rays: rays
                    .iter()
                    .map(|ray| ShotgunRayView {
                        direction: ray.direction,
                        cells: ray.cells.iter().copied().map(battle_cell).collect(),
                    })
                    .collect(),
                hits: hits
                    .iter()
                    .map(|hit| ShotgunHitView {
                        cell: battle_cell(hit.at),
                        piece_id: hit.piece_id,
                        result: hit.result,
                    })
                    .collect(),
            },
            CombatEvent::ChainPull {
                boss_id,
                boss_at,
                piece_id,
                from,
                to,
            } => Self::ChainPull {
                boss_id: *boss_id,
                boss_cell: battle_cell(*boss_at),
                piece_id: *piece_id,
                from: battle_cell(*from),
                to: battle_cell(*to),
            },
        }
    }
}
#[derive(Serialize)]
pub struct Snapshot {
    pub ascension: u8,
    pub battle_time_limit_ms: Option<u32>,
    pub battle_time_remaining_ms: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub node_actions: Vec<&'static str>,
    pub can_end_turn: bool,
    pub can_undo: bool,
    pub can_retry_battle: bool,
    pub rest: Option<RestHubView>,
    pub growth: Option<GrowthView>,
    pub recruit_placements: Vec<RecruitPlacement>,
    pub inventory: Vec<InventoryItemView>,
    pub bosses_defeated: u32,
    pub event: Option<EventView>,
    pub combat_events: Vec<CombatEventView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subspace: Option<SubspaceSnapshotView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_stop: Option<TimeStopSnapshotView>,
    pub boss: Option<BossView>,
    pub effect_choice: Option<crate::EffectChoice>,
    pub expedition: ExpeditionView,
    pub gold: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shop_products: Vec<ShopOfferView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shop_roster: Option<ShopRosterView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shop_reroll_cost: Option<u32>,
    pub reinforcement_options: Vec<RestOption>,
    pub hunger_protection_options: Vec<RestOption>,
    pub abilities: Vec<AbilityView>,
    pub cell_effects: Vec<CellEffectView>,
    pub fallout: Vec<FalloutView>,
    pub plague: Vec<FalloutView>,
    pub phase: RunPhase,
    pub map: MapView,
    pub node_kind: Option<NodeKind>,
    pub node_reward: Option<RelicView>,
    pub encounter: &'static str,
    pub turn: u16,
    pub round: u32,
    pub actions_left: u8,
    pub mana: u32,
    pub resources: ResourceView,
    pub initiative_turns_left: u8,
    pub enemy_initiative_turns_left: u8,
    pub pieces: Vec<PieceView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub concealed_enemies: Vec<ConcealedEnemyView>,
    pub moves: Vec<MoveView>,
    pub next_battle_pieces: Vec<PieceView>,
    pub relics: Vec<RelicView>,
    pub log: Vec<String>,
    pub reward_offers: Vec<RewardOfferView>,
    pub reward_recruit_claimed: bool,
    pub can_continue_reward: bool,
    pub reward_continuation: Option<RewardContinuation>,
    pub rest_options: Vec<RestOption>,
    pub upgrade_paths: Vec<UpgradeView>,
    pub royal_name: &'static str,
    pub royal_names: Vec<&'static str>,
    pub seed: u32,
    pub floor: u32,
    pub cleared_stages: u64,
}
#[derive(Clone, Serialize)]
pub struct ExpeditionView {
    pub floor: u32,
    pub total_floors: u32,
    pub outcome: Option<ExpeditionOutcome>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RewardContinuation {
    Map,
    NextFloor,
    Victory,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RewardView {
    Relic { definition: RelicView },
    Item { id: &'static str, name: &'static str, description: &'static str, image: &'static str, quantity: u32 },
    Recruit { kind: PieceType, name: &'static str, description: &'static str, image: &'static str },
}

impl RewardView {
    pub(super) fn from_reward(reward: &Reward) -> Self {
        match *reward {
            Reward::Item { id, name, description, image, quantity } => Self::Item { id, name, description, image, quantity },
            Reward::Recruit { kind } => {
                let piece = pieces::registry().definition(kind).expect("registered reward piece");
                Self::Recruit { kind, name: piece.name, description: piece.description, image: piece.key }
            }
            Reward::Relic(relic) => Self::Relic { definition: RelicView {
                id: relic,
                rarity: relic.rarity(),
                visual_state: crate::content::RelicVisualState::Passive,
                status: None,
                name: relic.name(),
                description: relic.description(),
            } },
        }
    }
}

#[derive(Serialize)]
pub struct RewardOfferView {
    pub id: RewardId,
    pub claimed: bool,
    pub can_claim: bool,
    pub reward: RewardView,
}
#[derive(Serialize)]
pub struct PieceView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boss: Option<BossView>,
    pub stats: PieceStatsView,
    pub class: crate::battle::PieceClass,
    pub score: i32,
    pub statuses: Vec<crate::VisibleStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hatch_turns_remaining: Option<u8>,
    pub dice_roll: Option<u8>,
    pub id: u32,
    pub kind: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub move_mana_cost: Option<u32>,
    pub layer: pieces::LayerId,
    pub name: String,
    pub key: &'static str,
    pub image_key: &'static str,
    pub movement: Option<String>,
    pub presentation: pieces::PiecePresentationView,
    pub active_ability_info: Vec<AbilityEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub random_abilities: Vec<crate::RandomAbilityView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ability_cooldowns: Vec<AbilityCooldownView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rolled_movement: Option<RolledMovementView>,
    pub can_act: bool,
    pub description: &'static str,
    pub owner: u16,
    pub cell: usize,
    pub square: String,
    pub royal: bool,
    pub ward: bool,
    pub self_defense: bool,
    pub absorbed_moves: Vec<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub absorbed_move_kinds: Vec<PieceType>,
}
#[derive(Serialize)]
pub struct AbilityCooldownView {
    pub id: ActiveAbilityId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copied_kind: Option<PieceType>,
    pub name: &'static str,
    pub cooldown: u8,
    pub remaining: u8,
}

fn piece_ability_cooldowns(
    abilities: &[AbilityEntry],
    remaining: impl Fn(ActiveAbilityId) -> u8,
) -> Vec<AbilityCooldownView> {
    // Copied variants retain their own base cost while sharing the timer for the command ID.
    abilities
        .iter()
        .filter_map(|ability| {
            let remaining = remaining(ability.id);
            (ability.cooldown > 0 || remaining > 0).then_some(AbilityCooldownView {
                id: ability.id,
                copied_kind: ability.copied_kind,
                name: ability.name,
                cooldown: ability.cooldown,
                remaining,
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PieceStatsView {
    pub health: i32,
    pub max_health: i32,
    pub attack: i32,
    pub move_rights: u32,
    pub disarmed: bool,
    pub name: Option<String>,
}
impl PieceStatsView {
    pub(crate) fn new(stats: crate::battle::CombatStats) -> Self {
        Self {
            health: stats.health,
            max_health: stats.max_health,
            attack: stats.attack,
            move_rights: stats.move_rights,
            disarmed: stats.disarmed,
            name: stats.name,
        }
    }
}
#[derive(Serialize)]
pub struct RolledMovementView {
    pub kind: PieceType,
    pub name: &'static str,
    pub additional: Option<PieceType>,
    pub additional_name: Option<&'static str>,
}
#[derive(Serialize)]
pub struct ConcealedEnemyView {
    pub id: PieceId,
    pub kind: PieceType,
    pub key: &'static str,
    pub image_key: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub royal: bool,
    pub effect_id: &'static str,
}
#[derive(Serialize)]
pub struct MoveView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ambush_target: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ambush_label: Option<String>,
    pub from: usize,
    pub to: usize,
    pub mana_cost: Option<u32>,
    pub promotion: Option<PromotionView>,
}
#[derive(Serialize)]
pub struct ResourceView {
    pub mana: Option<ManaView>,
}
#[derive(Serialize)]
pub struct ManaView {
    pub amount: u32,
    pub policy: ManaPolicy,
    pub pays_for_movement: bool,
}
#[derive(Serialize)]
pub struct PromotionView {
    pub kind: PieceType,
    pub key: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}
#[derive(Clone, Serialize)]
pub struct RelicView {
    pub id: Relic,
    pub rarity: Rarity,
    pub visual_state: crate::content::RelicVisualState,
    pub name: &'static str,
    pub description: &'static str,
    pub status: Option<String>,
}
#[derive(Clone, Serialize)]
pub struct RestOption {
    pub statuses: Vec<crate::VisibleStatus>,
    pub id: u32,
    pub kind: PieceType,
    pub key: &'static str,
    pub description: &'static str,
    pub cell: Option<usize>,
    pub origin: Option<usize>,
    pub upgrades: Vec<String>,
    pub ward: bool,
    pub name: &'static str,
    pub square: String,
    pub can_revive: bool,
    pub dead: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpgradeView {
    pub key: &'static str,
    pub from: PieceType,
    pub from_key: &'static str,
    pub from_name: &'static str,
    pub to: PieceType,
    pub to_key: &'static str,
    pub to_name: &'static str,
    pub effect: &'static str,
    pub requirement: &'static str,
    pub required_pieces: Vec<RequiredPieceView>,
    pub unlocked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RequiredPieceView {
    pub kind: PieceType,
    pub name: &'static str,
    pub owned: bool,
}
