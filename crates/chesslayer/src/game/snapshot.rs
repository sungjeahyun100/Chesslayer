//! snapshot rules. The call sites retain their original ordering.
use super::*;
use crate::content::compendium::AbilityEntry;

impl Game {
    pub(super) fn map_view(&self) -> MapView {
        let reviewing_reward = self.phase == RunPhase::Reward
            && self.current_node.is_some_and(|id| {
                self.completed.contains(&id)
                    && self.last_cleared_node == Some(id)
                    && self.reward_state.node == Some(id)
            });
        let available = if reviewing_reward {
            self.map.nodes[self.current_node.unwrap()].next.clone()
        } else {
            self.available_nodes()
        };
        MapView {
            rows: self.map.rows,
            lanes: MAP_LANES,
            current: self.current_node,
            path: self.path.clone(),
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
                        name: n.name_with(encounter),
                        description: if self.mode == RunMode::Endless
                            && matches!(n.kind, NodeKind::Combat | NodeKind::Elite | NodeKind::Boss)
                        {
                            self.scaling_for_node(
                                (u64::from(self.floor) - 1) * self.map.rows as u64 + n.row as u64 + 1,
                                n.kind,
                            ).map_or_else(|| n.description_with(encounter), |scaling| scaling.description())
                        } else {
                            n.description_with(encounter)
                        },
                        next: n.next.clone(),
                        available: available.contains(&n.id),
                        visited: self.completed.contains(&n.id),
                        current: self.current_node == Some(n.id),
                        reward_revisit: (self.phase == RunPhase::Map || reviewing_reward)
                            && self.last_cleared_node == Some(n.id)
                            && self.reward_state.node == Some(n.id),
                        unclaimed_reward: (self.phase == RunPhase::Map || reviewing_reward)
                            && self.last_cleared_node == Some(n.id)
                            && self.reward_state.node == Some(n.id)
                            && (self.reward_offers().iter().any(|offer| self.can_claim_offer(offer))
                                || (self.definition.rewards.can_claim_upgrade)(self)),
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
        let upgrade_tree = self.definition.upgrades();
        let time_stop = (self.phase == RunPhase::Combat).then(|| self.battle.time_stop()).flatten();
        let player_can_act = self.phase == RunPhase::Combat
            && self.battle.turn == PLAYER
            && time_stop.is_none();
        let resting = matches!(
            self.phase,
            RunPhase::Rest | RunPhase::Map | RunPhase::Treasure | RunPhase::Event | RunPhase::Shop
        );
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
                        let dice_roll = self.battle.gambler_die(p.id);
                        let absorbed_move_kinds = self.battle.absorbed_kinds(p.id);
                        PieceView {
                            id: p.id,
                            kind: p.kind,
                            layer,
                            name: self
                                .battle
                                .stats(p.id)
                                .name
                                .unwrap_or_else(|| self.battle.active_piece_name(p).into()),
                            stats: self.battle.stats(p.id),
                            class: self.battle.piece_class(p.id),
                            score: self.battle.piece_score(p.id),
                            key: definition.key,
                            image_key: self.battle.piece_image_key(p).unwrap_or(definition.key),
                            movement: self.battle.piece_movement(p),
                            presentation: definition.presentation_view(layer),
                            active_ability_info: AbilityEntry::for_layer(definition, layer),
                            movement_override: statuses.iter()
                                .any(|status| status.id == crate::battle::VisibleStatusId::MovementGod)
                                .then(|| catalog.definition(pieces::MOVEMENT_GOD))
                                .flatten().map(|movement| {
                                    let display = movement.presentation(movement.initial_layer);
                                    MovementOverrideView {
                                        kind: movement.kind,
                                        name: movement.name,
                                        summary: display.movement_archetype.unwrap_or(movement.name),
                                        quick: display.quick_movement.unwrap_or(movement.name),
                                    }
                                }),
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
                            temporary_upgrade: self.battle.has_temporary_upgrade(p.id),
                            limiter: self
                                .battle
                                .limiter_status(p.id)
                                .map(|(active, moves_left)| LimiterView { active, moves_left }),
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
                .filter(|p| {
                    p.owner == PLAYER
                        || (self.battle.card_movement() && self.battle.stats(p.id).move_rights > 0)
                })
                .flat_map(|p| {
                    let from = battle_position(p.cell).unwrap();
                    let mana_cost = self.battle.board.piece_at(from)
                        .ok()
                        .flatten()
                        .and_then(|piece| self.battle.move_mana_cost(piece));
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
                        .map(move |a| MoveView {
                            from: p.cell,
                            to: battle_cell(a.steps().last().unwrap().move_to),
                            mana_cost,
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
                        })
                })
                .collect()
        } else {
            vec![]
        };
        let mode_cards = self.card_state().map(|state| {
            let cards = &state.combat;
            let hand = cards
                .hand
                .iter()
                .map(|c| {
                    let d = cards.effective_definition(c, self.legacy_content);
                    let (mut targets, card_problem) =
                        card_preview(&self.battle, self.card_resource_view(), &d);
                    targets.retain(|id| {
                        (*id >= 10_000 && *id < 10_064) || pieces.iter().any(|p| p.id == *id)
                    });
                    let disabled_reason = if time_stop.is_some() && self.battle.turn == PLAYER {
                        Some("시간정지 중에는 턴 종료만 할 수 있습니다.")
                    } else if self.battle.pending_choice().is_some() {
                        Some("발동 효과의 대상을 먼저 선택하세요.")
                    } else if self.phase != RunPhase::Combat || self.battle.turn != PLAYER {
                        Some("내 턴을 기다리세요.")
                    } else {
                        card_problem
                    };
                    let upgrade_options = vec![];
                    CardView {
                        id: c.id,
                        definition: d,
                        targets,
                        upgrade_options,
                        disabled_reason,
                    }
                })
                .collect();
            let (shop_offers, shop_bought) = self.legacy_card_shop();
            CardModeView {
                mana: self.battle.mana().unwrap_or_default(),
                mana_rule: if relics_enable(&self.relics, RunRule::CarryMana) {
                    "아이스크림: 내 턴 시작마다 남은 코스트에 3을 더합니다."
                } else {
                    "내 턴 시작 시 코스트가 3으로 회복됩니다."
                },
                hand,
                draw_count: cards.draw.len(),
                discard_count: cards.discard.len(),
                exhausted_count: cards.exhausted.len(),
                // Sort public pile contents by stable ID. The draw vector's order is secret.
                draw_pile: sorted_pile_view(&cards.draw),
                discard_pile: sorted_pile_view(&cards.discard),
                exhausted_pile: sorted_pile_view(&cards.exhausted),
                deck_count: state.deck.len(),
                deck: state.deck.iter().map(|card| PileCardView {
                    id: card.id,
                    definition: card.kind.definition(),
                }).collect(),
                burn_cost: self.next_burn_cost(),
                shop_offers: shop_offers.into_iter().map(CardKind::definition).collect(),
                shop_bought,
            }
        });
        let custom = match self.definition.snapshot_view {
            Some(view) => view(self),
            None => self.mode_state().cloned(),
        };
        let mode_state = (mode_cards.is_some() || custom.is_some()).then(|| ModeStateView {
            cards: mode_cards.clone(),
            custom,
        });
        let cards = mode_cards.unwrap_or_default();
        let mana_policy = if self.phase == RunPhase::Combat || self.simulator {
            self.battle.mana_policy()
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
        let opening = RelicOpening::from_relics(&self.relics);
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
                                    kind: p.kind,
                                    layer,
                                    name: definition.display_name(layer).into(),
                                    stats: self.next_battle_stats(p.id, &opening),
                                    class,
                                    score,
                                    key: definition.key,
                                    image_key: definition.image_key(layer),
                                    movement: definition.movement_source(layer),
                                    presentation: definition.presentation_view(layer),
                                    active_ability_info: AbilityEntry::for_layer(definition, layer),
                                    movement_override: None,
                                    rolled_movement: None,
                                    can_act: definition.can_act_on_layer(layer),
                                    description: definition.description(layer),
                                    owner: PLAYER,
                                    cell: battle_cell(position),
                                    square: square(position),
                                    royal: self.battle.is_royal_piece(p.id),
                                    ward: false,
                                    self_defense: false,
                                    temporary_upgrade: false,
                                    limiter: None,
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
        let reward_active = self.reward_is_active();
        let reward_available = reward_active && !self.ppongtta_choice_pending();
        let can_claim_upgrade = reward_available && (self.definition.rewards.can_claim_upgrade)(self);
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
                    can_upgrade: ((self.phase == RunPhase::Rest && self.definition.rest_upgrades) || can_claim_upgrade)
                        && p.position.is_some()
                        && upgrade_tree.permanent_from(p.kind)
                            .any(|edge| upgrade_tree.has_requirements(catalog, &roster, edge)),
                    can_revive: self.phase == RunPhase::Rest
                        && origin.is_some()
                        && p.position.is_none()
                        && p.id != self.battle.king_id
                        && !roster
                            .iter()
                            .any(|other| other.position.is_some() && other.position == origin),
                    dead: p.position.is_none(),
                    statuses: self.battle.visible_statuses(p.id),
                    can_confess: self.phase == RunPhase::Rest
                        && p.saved_status(StatusId::Incapacitated).unwrap_or(0) > 0,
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
                    && (self.definition.starting_roster)()
                        .iter()
                        .any(|base| base.id == p.id)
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
        let ppongtta_options = if self.ppongtta_choice_pending() {
            rest_options
                .iter()
                .filter(|piece| !piece.dead)
                .cloned()
                .collect()
        } else {
            vec![]
        };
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
        let movement = self.definition.battle_rules.player_movement;
        Snapshot {
            game_mode: self.mode_id(),
            capabilities: CapabilitiesView {
                has_cards: self.card_state().is_some(),
                can_end_turn: self.phase == RunPhase::Combat && self.battle.phase == Phase::Active,
                uses_mana_movement: matches!(movement, PlayerMovement::Mana(_)),
                uses_move_rights: matches!(movement, PlayerMovement::MoveRights),
                has_inventory: !self.definition.items().is_empty(),
            },
            mode_state,
            inventory: self.inventory_view(),
            relic_exchange_available: self.mode == RunMode::Endless
                && self.phase == RunPhase::Rest
                && self.relic_pool().iter().any(|r| !self.relics.contains(r)),
            endless_scaling: self.endless_scaling.clone(),
            bosses_defeated: self.bosses_defeated,
            event: self.event_view(),
            subspace: self.battle.subspace().map(SubspaceSnapshotView::from),
            time_stop: time_stop.map(TimeStopSnapshotView::from),
            combat_events: self
                .battle
                .combat_events
                .iter()
                .map(CombatEventView::from)
                .collect(),
            enemy_intents: if self.phase == RunPhase::Combat {
                self.remaining_enemy_intents()
                    .iter()
                    .map(|slot| EnemyIntentView::for_battle(&self.battle, slot.intent))
                    .collect()
            } else {
                vec![]
            },
            boss: if self.phase == RunPhase::Combat {
                self.battle.boss().map(|state| {
                    let hook = state.hook.and_then(|id| self.battle.piece_position(id));
                    BossView {
                        actor_id: self.battle.boss_id,
                        hp: state.hp,
                        ammo: state.ammo,
                        max_ammo: 2,
                        hook_target: hook.map(|(at, _)| battle_cell(at)),
                        hook_name: hook.map(|(_, p)| catalog.piece_name(p.kind)),
                        learned: self
                            .battle
                            .absorbed_kinds(self.battle.boss_id)
                            .into_iter()
                            .map(|kind| catalog.piece_name(kind))
                            .collect(),
                        learned_abilities: self
                            .battle
                            .absorbed_kinds(self.battle.boss_id)
                            .into_iter()
                            .filter_map(|kind| catalog.definition(kind))
                            .map(|definition| BossAbilityView {
                                name: definition.name,
                                description: definition.description,
                            })
                            .collect(),
                        plan: None,
                        plans: vec![],
                    }
                })
            } else {
                None
            },
            effect_choice: self.battle.pending_choice(),
            squad_id: self.mode_id().into(),
            progress: self.progress.clone(),
            final_battle: self.final_battle,
            campaign_last_floor: (self.mode == RunMode::Campaign && !self.simulator)
                .then(|| self.campaign_last_floor()),
            gold: self.gold,
            burn_cost: cards.burn_cost,
            ammo: self.ammo,
            ammo_capacity: self.ammo_capacity(),
            shop_offers: cards.shop_offers,
            shop_bought: cards.shop_bought,
            shop_products: self.shop_products(),
            reinforcement_options,
            hunger_protection_options,
            ppongtta_options,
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
                    node.name_with(node.encounter.and_then(|index| self.encounter_definition(index)))
                })
                .unwrap_or("갈림길의 입구"),
            node_kind: self.node_kind(),
            node_reward: self
                .current_node
                .filter(|&id| self.map.nodes[id].kind == NodeKind::Treasure)
                .and_then(|id| self.map.nodes[id].relic)
                .map(|r| RelicView {
                    id: r,
                    rarity: r.rarity(),
                    status: self.relics.contains(&r).then(|| {
                        "이미 가진 유물입니다. 대신 부대 전용 카드 1장을 얻습니다.".into()
                    }),
                    name: r.name(),
                    description: r.description(),
                }),
            character: self.definition.character.name.into(),
            turn: self.battle.turn,
            round: self.round,
            actions_left: self.battle.actions_left,
            mana: self.battle.mana().unwrap_or_default(),
            mana_rule: cards.mana_rule,
            resources,
            initiative_turns_left: self.battle.initiative_turns_left(),
            enemy_initiative_turns_left: self.battle.enemy_initiative_turns_left(),
            pieces,
            concealed_enemies,
            moves,
            hand: cards.hand,
            draw_count: cards.draw_count,
            discard_count: cards.discard_count,
            exhausted_count: cards.exhausted_count,
            draw_pile: cards.draw_pile,
            discard_pile: cards.discard_pile,
            exhausted_pile: cards.exhausted_pile,
            deck_count: cards.deck_count,
            deck: cards.deck,
            next_battle_pieces,
            relics: self
                .relics
                .iter()
                .map(|r| RelicView {
                    id: *r,
                    rarity: r.rarity(),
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
                    } else if *r == Relic::IceCream && self.phase == RunPhase::Combat {
                        self.card_state().map(|_| format!("이번 전투 누적 코스트 잔액 {}", cards.mana))
                    } else if *r == Relic::PpongttaIceCream {
                        self.ppongtta_piece.and_then(|id| {
                            roster.iter().find(|piece| piece.id == id).map(|piece| {
                                format!("지정 기물 · {} #{}", catalog.piece_name(piece.kind), id)
                            })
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
            reward_choice: self.reward_state.legacy_choice(),
            upgrade_claimed: self.reward_upgrades_claimed() > 0,
            rewards: self
                .reward_state
                .legacy_offers()
                .filter(|_| reward_active)
                .map(|offer| RewardView::from_reward(&offer.reward))
                .collect(),
            reward_offers: self
                .reward_offers()
                .iter()
                .filter(|_| reward_active)
                .map(|offer| RewardOfferView {
                    id: offer.id,
                    claimed: offer.is_claimed(),
                    can_claim: reward_available && self.can_claim_offer(offer),
                    reward: RewardView::from_reward(&offer.reward),
                })
                .collect(),
            can_continue_reward: reward_available && self.can_continue_reward(),
            reward_continuation: self.reward_continuation(),
            can_claim_upgrade,
            reward_upgrades_claimed: self.reward_upgrades_claimed(),
            rest_options,
            upgrade_paths: self.definition.tech_tree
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
            mode: self.mode,
            cleared_stages: self.cleared_stages,
        }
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
        let Some(piece) = piece.filter(|p| p.owner == ENEMY && !fog.hides_piece(p.id)) else {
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
            active_ability_info: AbilityEntry::for_layer(
                self.battle.piece_definition(piece.kind).expect("inspected piece definition"),
                self.battle.active_layer(piece),
            ),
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
#[derive(Clone, Serialize)]
pub struct BossTargetView {
    pub cell: usize,
    pub chance: u8,
    pub name: String,
}
#[derive(Serialize)]
pub struct BossPlanView {
    pub name: String,
    pub from: usize,
    pub to: usize,
    pub area: Vec<usize>,
    pub targets: Vec<BossTargetView>,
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
    pub plan: Option<BossPlanView>,
    pub plans: Vec<BossPlanView>,
}
#[derive(Serialize)]
pub struct BossAbilityView {
    pub name: &'static str,
    pub description: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EnemyIntentView {
    Move,
    Ability {
        ability: ActiveAbilityId,
        name: &'static str,
    },
    Wait,
}

impl EnemyIntentView {
    fn for_battle(battle: &Battle, intent: EnemyIntent) -> Self {
        match intent {
            EnemyIntent::Move => Self::Move,
            EnemyIntent::Ability { ability } => Self::Ability {
                ability,
                name: if ability.is_custom() {
                    battle.enemy_active_ability_name(ability).unwrap_or_else(|| ability.intent_name())
                } else {
                    ability.intent_name()
                },
            },
            EnemyIntent::Wait => Self::Wait,
        }
    }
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
        area: Vec<usize>,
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
    pub remaining: u8,
}
impl From<TimeStopView> for TimeStopSnapshotView {
    fn from(view: TimeStopView) -> Self {
        Self { actor_id: view.actor_id, remaining: view.remaining }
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
                area,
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
                area: area.iter().copied().map(battle_cell).collect(),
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
    pub game_mode: &'static str,
    pub capabilities: CapabilitiesView,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode_state: Option<ModeStateView>,
    pub inventory: Vec<InventoryItemView>,
    pub relic_exchange_available: bool,
    pub endless_scaling: Option<content::endless::Scaling>,
    pub bosses_defeated: u32,
    pub event: Option<EventView>,
    pub combat_events: Vec<CombatEventView>,
    pub enemy_intents: Vec<EnemyIntentView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subspace: Option<SubspaceSnapshotView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_stop: Option<TimeStopSnapshotView>,
    pub boss: Option<BossView>,
    pub effect_choice: Option<crate::EffectChoice>,
    pub squad_id: String,
    pub progress: Progress,
    pub final_battle: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub campaign_last_floor: Option<u8>,
    pub gold: u32,
    pub burn_cost: u32,
    pub ammo: Option<u32>,
    pub ammo_capacity: Option<u32>,
    pub shop_offers: Vec<CardDefinition>,
    pub shop_bought: Vec<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shop_products: Vec<ShopOfferView>,
    pub reinforcement_options: Vec<RestOption>,
    pub hunger_protection_options: Vec<RestOption>,
    pub ppongtta_options: Vec<RestOption>,
    pub abilities: Vec<AbilityView>,
    pub cell_effects: Vec<CellEffectView>,
    pub fallout: Vec<FalloutView>,
    pub plague: Vec<FalloutView>,
    pub phase: RunPhase,
    pub map: MapView,
    pub node_kind: Option<NodeKind>,
    pub node_reward: Option<RelicView>,
    pub encounter: &'static str,
    pub character: String,
    pub turn: u16,
    pub round: u32,
    pub actions_left: u8,
    pub mana: u32,
    pub mana_rule: &'static str,
    pub resources: ResourceView,
    pub initiative_turns_left: u8,
    pub enemy_initiative_turns_left: u8,
    pub pieces: Vec<PieceView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub concealed_enemies: Vec<ConcealedEnemyView>,
    pub moves: Vec<MoveView>,
    pub hand: Vec<CardView>,
    pub draw_count: usize,
    pub discard_count: usize,
    pub exhausted_count: usize,
    pub draw_pile: Vec<PileCardView>,
    pub discard_pile: Vec<PileCardView>,
    pub exhausted_pile: Vec<PileCardView>,
    pub deck_count: usize,
    pub deck: Vec<PileCardView>,
    pub next_battle_pieces: Vec<PieceView>,
    pub relics: Vec<RelicView>,
    pub log: Vec<String>,
    pub reward_choice: Option<usize>,
    pub upgrade_claimed: bool,
    pub rewards: Vec<RewardView>,
    pub reward_offers: Vec<RewardOfferView>,
    pub can_continue_reward: bool,
    pub reward_continuation: Option<RewardContinuation>,
    pub can_claim_upgrade: bool,
    pub reward_upgrades_claimed: usize,
    pub rest_options: Vec<RestOption>,
    pub upgrade_paths: Vec<UpgradeView>,
    pub royal_name: &'static str,
    pub royal_names: Vec<&'static str>,
    pub seed: u32,
    pub floor: u32,
    pub mode: RunMode,
    pub cleared_stages: u64,
}
#[derive(Serialize)]
pub struct CapabilitiesView {
    pub has_cards: bool,
    pub can_end_turn: bool,
    pub uses_mana_movement: bool,
    pub uses_move_rights: bool,
    pub has_inventory: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RewardContinuation {
    Map,
    NextFloor,
    Finale,
    Victory,
}

#[derive(Serialize)]
pub struct ModeStateView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cards: Option<CardModeView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom: Option<serde_json::Value>,
}
#[derive(Clone, Default, Serialize)]
pub struct CardModeView {
    pub mana: u32,
    pub mana_rule: &'static str,
    pub hand: Vec<CardView>,
    pub draw_count: usize,
    pub discard_count: usize,
    pub exhausted_count: usize,
    pub draw_pile: Vec<PileCardView>,
    pub discard_pile: Vec<PileCardView>,
    pub exhausted_pile: Vec<PileCardView>,
    pub deck_count: usize,
    pub deck: Vec<PileCardView>,
    pub burn_cost: u32,
    pub shop_offers: Vec<CardDefinition>,
    pub shop_bought: Vec<usize>,
}
#[derive(Serialize)]
#[serde(tag = "type", content = "definition", rename_all = "snake_case")]
pub enum RewardView {
    Card(CardDefinition),
    Relic(RelicView),
    Custom(CustomReward),
}

impl RewardView {
    fn from_reward(reward: &Reward) -> Self {
        match reward {
            Reward::Card(kind) => Self::Card(kind.definition()),
            Reward::Relic(relic) => Self::Relic(RelicView {
                id: *relic,
                rarity: relic.rarity(),
                status: None,
                name: relic.name(),
                description: relic.description(),
            }),
            Reward::Custom(reward) => Self::Custom(reward.clone()),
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
    pub stats: crate::battle::CombatStats,
    pub class: crate::battle::PieceClass,
    pub score: i32,
    pub statuses: Vec<crate::VisibleStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hatch_turns_remaining: Option<u8>,
    pub dice_roll: Option<u8>,
    pub id: u32,
    pub kind: u16,
    pub layer: pieces::LayerId,
    pub name: String,
    pub key: &'static str,
    pub image_key: &'static str,
    pub movement: Option<String>,
    pub presentation: pieces::PiecePresentationView,
    pub active_ability_info: Vec<AbilityEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub movement_override: Option<MovementOverrideView>,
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
    pub temporary_upgrade: bool,
    pub limiter: Option<LimiterView>,
    pub absorbed_moves: Vec<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub absorbed_move_kinds: Vec<PieceType>,
}
#[derive(Serialize)]
pub struct RolledMovementView {
    pub kind: PieceType,
    pub name: &'static str,
    pub additional: Option<PieceType>,
    pub additional_name: Option<&'static str>,
}
#[derive(Serialize)]
pub struct MovementOverrideView {
    pub kind: PieceType,
    pub name: &'static str,
    pub summary: &'static str,
    pub quick: &'static str,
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
pub struct LimiterView {
    pub active: bool,
    pub moves_left: u8,
}
#[derive(Serialize)]
pub struct MoveView {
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
pub struct CardView {
    pub id: u32,
    pub definition: CardDefinition,
    pub targets: Vec<u32>,
    pub upgrade_options: Vec<CardUpgradeChoice>,
    pub disabled_reason: Option<&'static str>,
}
#[derive(Clone, Serialize)]
pub struct PileCardView {
    pub id: u32,
    pub definition: CardDefinition,
}

fn sorted_pile_view(pile: &[Card]) -> Vec<PileCardView> {
    let mut cards: Vec<_> = pile
        .iter()
        .map(|card| PileCardView {
            id: card.id,
            definition: card.kind.definition(),
        })
        .collect();
    cards.sort_by_key(|card| card.id);
    cards
}
#[derive(Clone, Serialize)]
pub struct RelicView {
    pub id: Relic,
    pub rarity: content::cards::avenger::Rarity,
    pub name: &'static str,
    pub description: &'static str,
    pub status: Option<String>,
}
#[derive(Clone, Serialize)]
pub struct RestOption {
    pub statuses: Vec<crate::VisibleStatus>,
    pub can_confess: bool,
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
    pub can_upgrade: bool,
    pub can_revive: bool,
    pub dead: bool,
}

#[derive(Serialize)]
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

#[derive(Serialize)]
pub struct RequiredPieceView {
    pub kind: PieceType,
    pub name: &'static str,
    pub owned: bool,
}
