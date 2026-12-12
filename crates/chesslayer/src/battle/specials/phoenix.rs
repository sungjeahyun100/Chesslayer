//! Defeat and hatching reactions registered by the Phoenix and egg definitions.
use crate::battle::*;
use pieces::{
    divine_egg, nova_phoenix, DIVINE_EGG, NOVA_PHOENIX, NOVA_PHOENIX_BODY_LAYER,
    NOVA_PHOENIX_EGG_LAYER,
};

impl Battle {
    /// The egg keeps the royal identity and occupies the contact square.
    /// In particular a melee attacker cannot land on top of the egg.
    pub(crate) fn phoenix_to_egg(&mut self, piece: Piece, at: Position) -> Result<(), Error> {
        self.transition_piece_layer(at, NOVA_PHOENIX_EGG_LAYER)?;
        self.mechanics
            .statuses
            .entry(piece.id)
            .or_default()
            .hatch_turns_remaining = divine_egg::HATCH_TURNS;
        // The body's last limiter action can itself trigger this replacement.
        self.limiter.remove(&piece.id);
        self.record_phoenix_reaction("nova_phoenix_to_egg", piece.id, at, vec![], vec![]);
        Ok(())
    }

    pub fn hatch_turns_remaining(&self, piece: Piece) -> Option<u8> {
        (piece.kind == DIVINE_EGG
            || (piece.kind == NOVA_PHOENIX && self.active_layer(piece) == NOVA_PHOENIX_EGG_LAYER))
            .then(|| self.status(piece.id).hatch_turns_remaining)
    }

    pub fn hatch_area(&self, at: Position) -> Vec<Position> {
        self.blast_cells(at, BlastShape::Cross)
            .into_iter()
            .filter(|&p| p != at)
            .collect()
    }

    pub(crate) fn hatch_divine_egg(&mut self, egg: Piece, at: Position) -> Result<(), Error> {
        let count = &mut self
            .mechanics
            .statuses
            .entry(egg.id)
            .or_default()
            .hatch_turns_remaining;
        *count = count.saturating_sub(1);
        if *count > 0 {
            return Ok(());
        }
        let area = self.hatch_area(at);
        let hits = self.with_capture_origin(
            CaptureOrigin::from_piece(CaptureCause::FollowUp, egg),
            |battle| battle.damage_area(&area, divine_egg::HATCH_DAMAGE),
        )?;
        // Secondary defeat reactions can remove the egg while its blast resolves.
        let hatched =
            self.board.piece_at(at)? == Some(egg) && self.hatch_turns_remaining(egg).is_some();
        let effect = if hatched {
            if egg.kind == DIVINE_EGG {
                // Explicit placements from before layers still use the registered legacy kind.
                self.board.set_piece(
                    at,
                    Some(Piece {
                        kind: NOVA_PHOENIX,
                        ..egg
                    }),
                )?;
                self.apply_layer_entry_stats(
                    egg.id,
                    nova_phoenix::REVIVED_HEALTH,
                    nova_phoenix::ATTACK,
                );
            } else {
                self.transition_piece_layer(at, NOVA_PHOENIX_BODY_LAYER)?;
            }
            "divine_egg_hatch"
        } else {
            "divine_egg_blast"
        };
        self.record_phoenix_reaction(effect, egg.id, at, area, hits);
        self.sync_players();
        self.update_result(ResultReason::RoyalCaptured);
        Ok(())
    }

    fn record_phoenix_reaction(
        &mut self,
        effect_id: &'static str,
        id: PieceId,
        at: Position,
        area: Vec<Position>,
        hits: Vec<EffectHit>,
    ) {
        if self.record_action_events {
            self.combat_events.push(CombatEvent::ActionResolved {
                action_id: ActionId::Reaction,
                effect_id,
                actor_id: id,
                from: at,
                targets: vec![(at, Some(id))],
                destination: self.piece_position(id).map(|(pos, _)| pos),
                result: ActionResult::None,
                path: vec![at],
                area,
                hits,
                relocations: vec![],
                corpse_changes: vec![],
                removals: vec![],
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOSS: PieceId = 100;
    const ROOK_ID: PieceId = 1;
    const D8: Position = Position::new(3, 0);
    const D7: Position = Position::new(3, 1);

    fn encounter() -> Battle {
        encounter_with_ally(ROOK)
    }

    fn encounter_with_ally(kind: PieceType) -> Battle {
        encounter_with_pieces(kind, NOVA_PHOENIX)
    }

    fn encounter_with_pieces(ally_kind: PieceType, royal_kind: PieceType) -> Battle {
        let mut players = Battle::standard_roster();
        players.retain(|p| p.id == ROOK_ID || p.kind == KING);
        players[0].kind = ally_kind;
        players[0].position = Some(D7);
        Battle::new(BattleStart {
            players,
            encounter: Encounter {
                enemies: vec![EnemyPiece {
                    id: BOSS,
                    kind: royal_kind,
                    position: D8,
                }],
                royal_id: BOSS,
                additional_royal_ids: vec![],
            },
        })
        .unwrap()
    }

    fn take(battle: &mut Battle, from: Position, at: Position) {
        let action = battle
            .legal_actions(from)
            .unwrap()
            .into_iter()
            .find(|action| action.first.take == at)
            .unwrap();
        battle.apply_piece_action(&action).unwrap();
    }

    fn assert_egg(battle: &Battle, at: Position) {
        let (current, piece) = battle.piece_position(BOSS).unwrap();
        assert_eq!(current, at);
        assert_eq!(
            (piece.id, piece.kind, piece.owner),
            (BOSS, NOVA_PHOENIX, ENEMY)
        );
        assert_eq!(battle.active_layer(piece), NOVA_PHOENIX_EGG_LAYER);
        assert_eq!(battle.piece_image_key(piece), Some(divine_egg::KEY));
        assert_eq!(battle.piece_movement(piece).as_deref(), Some("false"));
        assert!(battle.battle_actions_from(at, false).unwrap().is_empty());
    }

    #[test]
    fn phoenix_body_stops_the_capture_and_only_egg_destruction_wins() {
        let mut battle = encounter();
        let body = battle.piece_position(BOSS).unwrap().1;
        assert_eq!(battle.active_layer(body), NOVA_PHOENIX_BODY_LAYER);
        assert_eq!(battle.piece_image_key(body), Some("nova_phoenix"));
        assert!(!battle.battle_actions_from(D8, false).unwrap().is_empty());
        assert_eq!(battle.stats(BOSS).health, 3);
        let card = DefaultAction::one(crate::ActionStep::new(D7, D8, D8, crate::Effect::Take));
        assert_eq!(battle.apply_resolved_card_effect(&card), Err(Error::ProtectedRoyal));
        assert_eq!(battle.active_layer(body), NOVA_PHOENIX_BODY_LAYER);
        battle.stats_mut(ROOK_ID).attack = 3;
        take(&mut battle, D7, D8);
        assert_eq!(battle.piece_position(ROOK_ID).unwrap().0, D7);
        assert_egg(&battle, D8);
        assert!(battle.capture_records().is_empty());
        assert_eq!(battle.result, GameResult::Ongoing);
        assert!(battle.is_enemy_royal(BOSS));
        assert_eq!(battle.stats(BOSS).attack, 0);
        assert_eq!(battle.stats(BOSS).health, 2);
        assert_eq!(battle.status(BOSS).hatch_turns_remaining, 2);
        assert!(matches!(&battle.combat_events[..], [
            CombatEvent::ActionResolved { action_id: ActionId::Reaction, effect_id: "nova_phoenix_to_egg", from, .. },
            CombatEvent::ActionResolved { action_id: ActionId::Move, destination: Some(to), .. },
        ] if *from == D8 && *to == D7));
        battle.end_turn().unwrap();
        assert_eq!(battle.status(BOSS).hatch_turns_remaining, 1);
        take(&mut battle, D7, D8);
        assert!(battle.piece_position(BOSS).is_none());
        assert!(matches!(
            battle.result,
            GameResult::Win { winner: PLAYER, .. }
        ));
        assert_eq!(
            battle.capture_records(),
            &[CaptureRecord {
                victim_id: BOSS,
                victim_kind: NOVA_PHOENIX,
                victim_layer: NOVA_PHOENIX_EGG_LAYER,
                victim_owner: ENEMY,
                captor_id: Some(ROOK_ID),
                captor_owner: Some(PLAYER),
                cause: CaptureCause::Movement,
            }]
        );
    }

    #[test]
    fn phoenix_hatches_after_two_enemy_turn_ends_and_can_repeat() {
        let mut battle = encounter();
        battle.set_health(ROOK_ID, 3, 3);
        for before in [3, 2] {
            assert_eq!(battle.force_remove(&[BOSS, BOSS]).unwrap(), 0);
            assert_eq!(battle.status(BOSS).hatch_turns_remaining, 2);
            battle.end_turn().unwrap();
            assert_eq!(battle.status(BOSS).hatch_turns_remaining, 2);
            battle.end_turn().unwrap();
            assert_eq!(battle.status(BOSS).hatch_turns_remaining, 1);
            battle.end_turn().unwrap();
            battle.end_turn().unwrap();
            assert_eq!(battle.piece_position(BOSS).unwrap().1.kind, NOVA_PHOENIX);
            assert_eq!(
                battle.active_layer(battle.piece_position(BOSS).unwrap().1),
                NOVA_PHOENIX_BODY_LAYER
            );
            assert_eq!(battle.stats(BOSS).health, 2);
            assert_eq!(battle.stats(BOSS).attack, 1);
            assert_eq!(battle.status(BOSS).hatch_turns_remaining, 0);
            assert_eq!(battle.stats(ROOK_ID).health, before - 1);
            let Some(CombatEvent::ActionResolved {
                action_id: ActionId::Reaction,
                effect_id: "divine_egg_hatch",
                area,
                hits,
                ..
            }) = battle.combat_events.last()
            else {
                panic!("missing hatch reaction")
            };
            assert_eq!(area, &battle.hatch_area(D8));
            assert_eq!(
                hits,
                &[EffectHit {
                    at: D7,
                    piece_id: ROOK_ID,
                    hp_before: before,
                    hp_after: before - 1
                }]
            );
        }
    }

    #[test]
    fn allied_phoenix_hatches_on_allied_turns_and_keeps_capture_provenance() {
        let mut battle = encounter_with_pieces(NOVA_PHOENIX, ROOK);
        battle.stats_mut(BOSS).attack = 3;
        battle.end_turn().unwrap();
        take(&mut battle, D8, D7);
        let egg = battle.piece_position(ROOK_ID).unwrap().1;
        assert_eq!(egg.owner, PLAYER);
        assert!(!battle.is_royal_piece(egg.id));
        assert_eq!(battle.active_layer(egg), NOVA_PHOENIX_EGG_LAYER);
        assert_eq!(battle.hatch_turns_remaining(egg), Some(2));
        assert!(battle.capture_records().is_empty());

        battle.end_turn().unwrap();
        assert_eq!(battle.hatch_turns_remaining(egg), Some(1));
        let mut egg_captured = battle.clone();
        take(&mut egg_captured, D8, D7);
        assert!(egg_captured.piece_position(egg.id).is_none());
        assert_eq!(egg_captured.result, GameResult::Ongoing);
        assert_eq!(
            egg_captured.capture_records(),
            &[CaptureRecord {
                victim_id: egg.id,
                victim_kind: NOVA_PHOENIX,
                victim_layer: NOVA_PHOENIX_EGG_LAYER,
                victim_owner: PLAYER,
                captor_id: Some(BOSS),
                captor_owner: Some(ENEMY),
                cause: CaptureCause::Movement,
            }]
        );

        battle.end_turn().unwrap();
        assert_eq!(battle.hatch_turns_remaining(egg), Some(1));
        battle.end_turn().unwrap();
        assert_eq!(battle.piece_position(egg.id), Some((D7, egg)));
        assert_eq!(battle.active_layer(egg), NOVA_PHOENIX_BODY_LAYER);
        assert_eq!(battle.stats(egg.id).health, nova_phoenix::REVIVED_HEALTH);
        assert_eq!(
            battle.capture_records(),
            &[CaptureRecord {
                victim_id: BOSS,
                victim_kind: ROOK,
                victim_layer: 0,
                victim_owner: ENEMY,
                captor_id: Some(egg.id),
                captor_owner: Some(PLAYER),
                cause: CaptureCause::FollowUp,
            }]
        );
        assert!(matches!(
            battle.result,
            GameResult::Win { winner: PLAYER, .. }
        ));
    }

    #[test]
    fn additional_enemy_royal_hatches_and_locks_the_objective() {
        let secondary = 101;
        let mut battle = encounter_with_pieces(ROOK, KING);
        battle.additional_royal_ids.push(secondary);
        battle
            .place_new_piece(
                Position::new(0, 0),
                Piece {
                    id: secondary,
                    kind: NOVA_PHOENIX,
                    owner: ENEMY,
                },
            )
            .unwrap();
        battle
            .execute_effect(EffectCommand::ChangeStatus {
                target: secondary,
                change: StatusChange::Grant(StatusId::Madness, 3),
            })
            .unwrap();
        assert_eq!(battle.piece_position(secondary).unwrap().1.owner, ENEMY);

        assert_eq!(battle.force_remove(&[BOSS, secondary]).unwrap(), 1);
        assert_eq!(battle.result, GameResult::Ongoing);
        assert!(battle.enemy_royal_objective_locked());
        for _ in 0..4 {
            battle.end_turn().unwrap();
        }
        let (_, phoenix) = battle.piece_position(secondary).unwrap();
        assert_eq!(battle.active_layer(phoenix), NOVA_PHOENIX_BODY_LAYER);
        assert!(battle.enemy_royal_objective_locked());
    }

    #[test]
    fn standalone_egg_placement_uses_the_same_hatching_rule() {
        let mut battle = encounter_with_pieces(ROOK, DIVINE_EGG);
        let egg = battle.piece_position(BOSS).unwrap().1;
        assert_eq!(egg.kind, DIVINE_EGG);
        assert_eq!(battle.piece_image_key(egg), Some(divine_egg::KEY));
        assert_eq!(battle.hatch_turns_remaining(egg), Some(0));
        battle.set_health(ROOK_ID, 2, 2);
        battle.end_turn().unwrap();
        battle.end_turn().unwrap();
        let (at, phoenix) = battle.piece_position(BOSS).unwrap();
        assert_eq!(
            (at, phoenix.kind, phoenix.id, phoenix.owner),
            (D8, NOVA_PHOENIX, BOSS, ENEMY)
        );
        assert_eq!(battle.active_layer(phoenix), NOVA_PHOENIX_BODY_LAYER);
        assert_eq!(battle.stats(BOSS).health, 2);
        assert_eq!(battle.stats(ROOK_ID).health, 1);
    }

    #[test]
    fn phoenix_self_defense_replaces_the_captor_on_its_landing_square() {
        let mut battle = encounter();
        battle.self_defense_target = Some(ROOK_ID);
        battle.end_turn().unwrap();
        take(&mut battle, D8, D7);
        assert_eq!(battle.result, GameResult::Ongoing);
        assert!(battle.piece_position(ROOK_ID).is_none());
        assert_egg(&battle, D7);
        // The enemy move finished its own turn after the reaction.
        assert_eq!(battle.status(BOSS).hatch_turns_remaining, 1);
    }

    #[test]
    fn phoenix_shot_and_zero_health_card_resolve_one_form_at_a_time() {
        let mut battle = encounter_with_ally(pieces::RIFLEMAN);
        battle.stats_mut(ROOK_ID).attack = 3;
        battle.mechanics.ammo = 1;
        battle.force_search_shot(true);
        battle
            .apply_battle_action(&BattleAction::Ability(AbilityAction {
                from: D7,
                id: ActiveAbilityId::Shoot,
                targets: vec![D8],
                copied_kind: None,
            }))
            .unwrap();
        assert_egg(&battle, D8);
        assert_eq!(battle.result, GameResult::Ongoing);
        battle
            .execute_effect(EffectCommand::SetHealth {
                target: BOSS,
                health: 0,
                max_health: 2,
            })
            .unwrap();
        assert!(matches!(
            battle.result,
            GameResult::Win { winner: PLAYER, .. }
        ));
    }

    #[test]
    fn divine_egg_blast_records_hits_if_a_defeat_reaction_prevents_hatching() {
        let mut battle = encounter_with_ally(pieces::WAREHOUSE);
        battle.force_remove(&[BOSS]).unwrap();
        for _ in 0..4 {
            battle.end_turn().unwrap();
        }
        assert!(battle.piece_position(BOSS).is_none());
        assert!(
            matches!(battle.combat_events.last(), Some(CombatEvent::ActionResolved {
            effect_id: "divine_egg_blast", destination: None, hits, ..
        }) if hits.iter().any(|hit| hit.piece_id == ROOK_ID && hit.hp_after == 0))
        );
    }

    #[test]
    fn phoenix_royal_stays_the_objective_across_both_forms() {
        let mut battle = encounter();
        let recruit = Piece {
            id: 101,
            kind: PAWN,
            owner: ENEMY,
        };
        battle
            .board
            .set_piece(Position::new(0, 0), Some(recruit))
            .unwrap();
        let king = battle.board.piece_at(Position::new(4, 7)).unwrap().unwrap();
        let hill = Piece {
            kind: pieces::HILL_KING,
            ..king
        };
        let center = Position::new(4, 4);
        battle.board.set_piece(Position::new(4, 7), None).unwrap();
        battle.board.set_piece(center, Some(hill)).unwrap();
        for _ in 0..2 {
            battle.check_king_goal(hill, Position::new(4, 5));
            assert!(battle.enemy_royal_candidates().is_empty());
            assert!(battle.change_enemy_royal(recruit.id).is_err());
            battle
                .execute_effect(EffectCommand::ChangeStatus {
                    target: BOSS,
                    change: StatusChange::Grant(StatusId::Madness, 3),
                })
                .unwrap();
            assert_eq!(battle.piece_position(BOSS).unwrap().1.owner, ENEMY);
            assert_eq!(battle.result, GameResult::Ongoing);
            battle.force_remove(&[BOSS]).unwrap();
        }
        assert!(matches!(
            battle.result,
            GameResult::Win { winner: PLAYER, .. }
        ));
    }
}
