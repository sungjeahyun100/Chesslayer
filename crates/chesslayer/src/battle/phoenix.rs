//! Replacement on defeat and enemy turn-end hatching for the first-floor beta boss.
use super::*;
use pieces::{divine_egg, nova_phoenix, DIVINE_EGG, NOVA_PHOENIX};

impl Battle {
    pub(super) fn living_phoenix_royal(&self) -> bool {
        self.piece_position(self.royal_id)
            .is_some_and(|(_, p)| matches!(p.kind, NOVA_PHOENIX | DIVINE_EGG))
    }

    /// A replaced piece keeps the royal identity and occupies the contact square.
    /// In particular a melee attacker cannot land on top of the egg.
    pub(super) fn replace_defeated_phoenix(
        &mut self,
        at: Position,
        piece: Piece,
    ) -> Result<bool, Error> {
        if piece.kind != NOVA_PHOENIX {
            return Ok(false);
        }
        self.change_phoenix_form(at, piece, DIVINE_EGG)?;
        // The body's last limiter action can itself trigger this replacement.
        self.limiter.remove(&piece.id);
        self.record_phoenix_reaction("nova_phoenix_to_egg", piece.id, at, vec![], vec![]);
        Ok(true)
    }

    fn change_phoenix_form(
        &mut self,
        at: Position,
        piece: Piece,
        kind: PieceType,
    ) -> Result<(), Error> {
        let (health, attack) = if kind == DIVINE_EGG {
            divine_egg::STATS
        } else {
            (nova_phoenix::REVIVED_HEALTH, nova_phoenix::ATTACK)
        };
        self.board.set_piece(at, Some(Piece { kind, ..piece }))?;
        self.set_health(piece.id, health, health);
        let stats = self.stats_mut(piece.id);
        stats.attack = attack;
        stats.temporary_health = 0;
        stats.temporary_attack = 0;
        stats.dies_next_turn = false;
        let status = self.mechanics.statuses.entry(piece.id).or_default();
        status.hatch_turns_remaining = if kind == DIVINE_EGG {
            divine_egg::HATCH_TURNS
        } else {
            0
        };
        Ok(())
    }

    pub fn hatch_area(&self, at: Position) -> Vec<Position> {
        self.blast_cells(at, BlastShape::Cross)
            .into_iter()
            .filter(|&p| p != at)
            .collect()
    }

    pub(super) fn advance_divine_egg(&mut self) -> Result<(), Error> {
        let Some((at, egg)) = self
            .piece_position(self.royal_id)
            .filter(|(_, piece)| piece.owner == ENEMY && piece.kind == DIVINE_EGG)
        else {
            return Ok(());
        };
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
        let hits = self.damage_area(&area, divine_egg::HATCH_DAMAGE)?;
        // Secondary defeat reactions can remove the egg while its blast resolves.
        let hatched = self.board.piece_at(at)? == Some(egg);
        if hatched {
            self.change_phoenix_form(at, egg, NOVA_PHOENIX)?;
        }
        let effect = if hatched {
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
        let mut players = Battle::standard_roster();
        players.retain(|p| p.id == ROOK_ID || p.kind == KING);
        players[0].kind = kind;
        players[0].position = Some(D7);
        Battle::new(BattleStart {
            players,
            encounter: Encounter {
                enemies: vec![EnemyPiece {
                    id: BOSS,
                    kind: NOVA_PHOENIX,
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

    #[test]
    fn phoenix_body_stops_the_capture_and_only_egg_destruction_wins() {
        let mut battle = encounter();
        assert_eq!(battle.stats(BOSS).health, 3);
        battle.stats_mut(ROOK_ID).attack = 3;
        take(&mut battle, D7, D8);
        assert_eq!(battle.piece_position(ROOK_ID).unwrap().0, D7);
        assert_eq!(battle.board.piece_at(D8).unwrap().unwrap().kind, DIVINE_EGG);
        assert_eq!(battle.result, GameResult::Ongoing);
        assert!(battle.is_enemy_royal(BOSS));
        assert_eq!(battle.stats(BOSS).attack, 0);
        assert_eq!(battle.stats(BOSS).health, 2);
        assert_eq!(battle.status(BOSS).hatch_turns_remaining, 2);
        assert!(battle.battle_actions(D8).unwrap().is_empty());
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
    fn phoenix_self_defense_replaces_the_captor_on_its_landing_square() {
        let mut battle = encounter();
        battle.self_defense_target = Some(ROOK_ID);
        battle.end_turn().unwrap();
        take(&mut battle, D8, D7);
        assert_eq!(battle.result, GameResult::Ongoing);
        assert!(battle.piece_position(ROOK_ID).is_none());
        assert_eq!(battle.board.piece_at(D7).unwrap().unwrap().kind, DIVINE_EGG);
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
        assert_eq!(battle.board.piece_at(D8).unwrap().unwrap().kind, DIVINE_EGG);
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
