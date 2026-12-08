//! Resolved battle effects. The caller chooses targets, amounts and order.
use super::*;

/// Engine-internal protocol. Movement programs and ordinary captures resolve
/// through DefaultAction. Batch operations retain their native resolution order.
#[derive(Debug)]
pub(crate) enum EffectCommand<'a> {
    /// Effect displacement to an empty square, without spending an action.
    Relocate {
        target: PieceId,
        to: Position,
    },
    /// Bypasses HP and wards, even on royals. Resolves the outcome after the batch.
    ForceRemove {
        targets: &'a [PieceId],
    },
    /// Remove the whole batch by force, then dispatch its registered defeat reactions.
    ForceRemoveWithDefeatReactions {
        targets: &'a [PieceId],
    },
    /// Applies direct HP loss and settles the outcome after the batch.
    DamageArea {
        cells: &'a [Position],
        damage: i32,
    },
    /// Honors royal protection and the boss's hit reaction.
    RemoveNonroyals {
        targets: &'a [PieceId],
    },
    /// Uses normal defeat reactions without applying capture damage or consuming a ward.
    /// The enclosing action or choice settles the result.
    RemoveWithReactions {
        target: PieceId,
    },
    /// Resolve removal against the current occupant at a previously selected square.
    RemoveOccupantWithReactions {
        at: Position,
        leave_ingredient_corpse: bool,
    },
    /// Sacrifice converts the occupant even when it has no ingredient mark.
    MakeCorpse {
        at: Position,
    },
    ApplyCellEffect {
        at: Position,
        id: CellEffectId,
        source: CellEffectSource,
    },
    #[allow(dead_code, reason = "available to battle effects that explicitly clear a cell")]
    RemoveCellEffect {
        at: Position,
        id: CellEffectId,
    },
    /// Creates a battle-only allied pawn without assigning a roster slot.
    SummonPawn {
        at: Position,
    },
    /// Creates a temporary ally in the friendly half without assigning a roster slot.
    SummonReservePawn {
        at: Position,
    },
    SetHealth {
        target: PieceId,
        health: i32,
        max_health: i32,
    },
    AddScore {
        target: PieceId,
        amount: i32,
    },
    SetAttack {
        target: PieceId,
        attack: i32,
    },
    /// Deliver rewards at the normal game resource collection checkpoint.
    GrantResources {
        draw: u32,
        mana: i32,
        ammo: i32,
    },
    GrantMoveRights {
        target: PieceId,
        count: u32,
    },
    ChangeStatus {
        target: PieceId,
        change: StatusChange,
    },
    /// A recorded recipient keeps the choice/status even if it left the board.
    ChangeSelectedStatus {
        target: PieceId,
        change: StatusChange,
    },
    /// Existing cleanse, including pending and persistent statuses. Ward is separate.
    ClearStatuses {
        target: PieceId,
    },
    TemporaryUpgrades {
        choices: &'a [(PieceId, PieceType)],
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EffectOutcome {
    Applied,
    Prevented,
    Removed(usize),
    Summoned(PieceId),
}

impl Battle {
    pub(crate) fn execute_effect(
        &mut self,
        command: EffectCommand<'_>,
    ) -> Result<EffectOutcome, Error> {
        if self.phase != Phase::Active {
            return Err(Error::Finished);
        }
        self.execute_effect_follow_up(command)
    }

    /// An already-triggered reaction can finish after the enclosing action settles victory.
    /// Individual handlers still enforce their own prerequisites.
    pub(crate) fn execute_effect_follow_up(
        &mut self,
        command: EffectCommand<'_>,
    ) -> Result<EffectOutcome, Error> {
        match command {
            EffectCommand::Relocate { target, to } => self.relocate_for_effect(target, to)?,
            EffectCommand::ForceRemove { targets } => {
                return self.force_remove_batch(targets, false).map(EffectOutcome::Removed);
            }
            EffectCommand::ForceRemoveWithDefeatReactions { targets } => {
                return self.force_remove_with_defeat_reactions(targets).map(EffectOutcome::Removed);
            }
            EffectCommand::DamageArea { cells, damage } => {
                self.damage_area(cells, damage)?;
                self.sync_players();
                self.update_result(ResultReason::RoyalCaptured);
            }
            EffectCommand::RemoveNonroyals { targets } => {
                return self
                    .remove_pieces(targets, false)
                    .map(EffectOutcome::Removed);
            }
            EffectCommand::RemoveWithReactions { target } => {
                let (at, _) = self.piece_position(target).ok_or(Error::IllegalAction)?;
                self.kill_at(at, false)?;
            }
            EffectCommand::RemoveOccupantWithReactions {
                at,
                leave_ingredient_corpse,
            } => self.kill_at(at, leave_ingredient_corpse)?,
            EffectCommand::MakeCorpse { at } => {
                let victim = self.board.piece_at(at)?.ok_or(Error::IllegalAction)?;
                let origin = self.capture_origin_or(CaptureCause::Other);
                let health = self.stats(victim.id).health;
                if !self.can_resolve_capture(at, victim, health, true, origin)? {
                    return Ok(EffectOutcome::Prevented);
                }
                self.make_corpse(at)?;
                self.record_capture(victim, at, origin)?;
            }
            EffectCommand::ApplyCellEffect { at, id, source } => {
                self.apply_cell_effect(at, id, source)?;
            }
            EffectCommand::RemoveCellEffect { at, id } => {
                return self.remove_cell_effect(at, id).map(EffectOutcome::Removed);
            }
            EffectCommand::SummonPawn { at } => {
                return self.summon_pawn(at).map(EffectOutcome::Summoned)
            }
            EffectCommand::SummonReservePawn { at } => {
                return self.spawn_reserve_pawn(at).map(EffectOutcome::Summoned)
            }
            EffectCommand::SetHealth {
                target,
                health,
                max_health,
            } => {
                self.require_effect_target(target)?;
                self.set_health(target, health, max_health);
                if health <= 0
                    && self.piece_position(target).is_some_and(|(_, piece)| {
                        self.piece_definition(piece.kind)
                            .is_some_and(|definition| definition.resolves_zero_health_immediately)
                    })
                {
                    self.force_remove_batch(&[target], false)?;
                }
            }
            EffectCommand::AddScore { target, amount } => {
                self.require_effect_target(target)?;
                self.stats_mut(target).score_bonus += amount;
            }
            EffectCommand::SetAttack { target, attack } => {
                self.require_effect_target(target)?;
                self.set_attack(target, attack);
            }
            EffectCommand::GrantResources { draw, mana, ammo } => {
                self.mechanics.pending_draw += draw;
                self.mechanics.pending_mana += mana;
                self.mechanics.pending_ammo += ammo;
            }
            EffectCommand::GrantMoveRights { target, count } => {
                self.grant_move_rights(target, count)?;
            }
            EffectCommand::ChangeStatus { target, change } => {
                self.require_effect_target(target)?;
                self.apply_status_change(target, change)?;
            }
            EffectCommand::ChangeSelectedStatus { target, change } => {
                self.apply_status_change(target, change)?
            }
            EffectCommand::ClearStatuses { target } => {
                self.require_effect_target(target)?;
                self.clear_status_effects(target)?;
            }
            EffectCommand::TemporaryUpgrades { choices } => self.temporary_upgrades(choices)?,
        }
        Ok(EffectOutcome::Applied)
    }

    fn require_effect_target(&self, target: PieceId) -> Result<(), Error> {
        self.piece_position(target)
            .map(|_| ())
            .ok_or(Error::IllegalAction)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_effects_leave_board_roster_and_combat_state_intact() {
        let mut battle = Battle::new(BattleStart {
            players: Battle::standard_roster(),
            encounter: Encounter {
                enemies: vec![EnemyPiece {
                    id: 100,
                    kind: KING,
                    position: Position::new(4, 0),
                }],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        })
        .unwrap();
        let before = battle.clone();
        for command in [
            EffectCommand::RemoveWithReactions { target: 999 },
            EffectCommand::SetHealth {
                target: 999,
                health: 3,
                max_health: 3,
            },
            EffectCommand::ChangeStatus {
                target: 999,
                change: StatusChange::Grant(StatusId::Excited, 1),
            },
            EffectCommand::Relocate {
                target: 1,
                to: Position::new(4, 0),
            },
            EffectCommand::Relocate {
                target: 1,
                to: Position::new(-1, 4),
            },
            EffectCommand::TemporaryUpgrades {
                choices: &[(1, TEMPEST_ROOK), (999, TEMPEST_PAWN)],
            },
        ] {
            assert!(battle.execute_effect(command).is_err());
            assert_eq!(battle.board.cells(), before.board.cells());
            assert_eq!(battle.player_pieces(), before.player_pieces());
            assert_eq!(battle.debug_state(), before.debug_state());
        }

        let to = Position::new(2, 3);
        let from = battle.piece_position(1).unwrap().0;
        battle
            .execute_effect(EffectCommand::Relocate { target: 1, to })
            .unwrap();
        assert!(battle.board.piece_at(from).unwrap().is_none());
        assert_eq!(battle.piece_position(1).unwrap().0, to);
        assert!(battle
            .player_pieces()
            .iter()
            .any(|p| p.id == 1 && p.moved && p.position == Some(to)));
        assert_eq!(battle.actions_left, before.actions_left);

        battle
            .execute_effect(EffectCommand::ForceRemove { targets: &[100] })
            .unwrap();
        assert_eq!(battle.phase, Phase::Finished);
        for command in [
            EffectCommand::Relocate {
                target: 1,
                to: from,
            },
            EffectCommand::ChangeStatus {
                target: 1,
                change: StatusChange::Grant(StatusId::Hunger, 1),
            },
            EffectCommand::RemoveWithReactions { target: 1 },
        ] {
            assert_eq!(battle.execute_effect(command), Err(Error::Finished));
        }
        assert_eq!(battle.status(1).hunger, 0);
        assert_eq!(battle.piece_position(1).unwrap().0, to);
    }
}
