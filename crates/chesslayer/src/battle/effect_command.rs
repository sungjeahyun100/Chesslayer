//! Resolved battle effects. The caller chooses targets, amounts and order.
use super::*;
use crate::content::Relic;

/// Identifies the instigator independently of the target. A reacting piece may
/// already have left the board (for example during an explosion).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EffectSource {
    Piece(PieceId),
    Card(CardKind),
    Relic(Relic),
    BattleRule,
}

impl EffectSource {
    fn piece_id(self) -> Option<PieceId> {
        match self {
            Self::Piece(id) => Some(id),
            _ => None,
        }
    }
}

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
    /// Honors royal protection and the boss's hit reaction.
    RemoveNonroyals {
        targets: &'a [PieceId],
    },
    /// Creates the permanent allied pawn used by the family formation cards.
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
    SetAttack {
        target: PieceId,
        attack: i32,
    },
    GrantMoveRights {
        target: PieceId,
        count: u32,
    },
    ChoosePiece {
        prompt: &'static str,
        targets: Vec<PieceId>,
        effect: AbilityEffect,
    },
    ApplyPieceEffect {
        target: PieceId,
        effect: AbilityEffect,
    },
    ChangeStatus {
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
    Removed(usize),
    Summoned(PieceId),
}

impl Battle {
    /// Each handler owns its specific follow-up rules. For example, relocating a
    /// piece resolves square entry, while changing its attack can grant move rights.
    pub(crate) fn execute_effect(
        &mut self,
        source: EffectSource,
        command: EffectCommand<'_>,
    ) -> Result<EffectOutcome, Error> {
        // Reactions from an action already in progress can finish after it settles victory.
        if self.phase != Phase::Active
            && !matches!(
                command,
                EffectCommand::ChoosePiece { .. }
                    | EffectCommand::ApplyPieceEffect {
                        effect: AbilityEffect::RemovePiece | AbilityEffect::WorsenHunger,
                        ..
                    }
            )
        {
            return Err(Error::Finished);
        }
        match command {
            EffectCommand::Relocate { target, to } => self.relocate_for_effect(target, to)?,
            EffectCommand::ForceRemove { targets } => {
                return self.force_remove(targets).map(EffectOutcome::Removed);
            }
            EffectCommand::RemoveNonroyals { targets } => {
                return self
                    .remove_pieces(targets, false, source.piece_id())
                    .map(EffectOutcome::Removed);
            }
            EffectCommand::SummonPawn { at } => {
                return self.spawn_pawn(at).map(EffectOutcome::Summoned)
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
            }
            EffectCommand::SetAttack { target, attack } => {
                self.require_effect_target(target)?;
                self.set_attack(target, attack);
            }
            EffectCommand::GrantMoveRights { target, count }
            | EffectCommand::ApplyPieceEffect {
                target,
                effect: AbilityEffect::GrantMoveRights(count),
            } => self.grant_move_rights(target, count)?,
            EffectCommand::ChoosePiece {
                prompt,
                targets,
                effect,
            } => self.enqueue(
                prompt,
                targets,
                mechanics::ChoiceEffect::Ability { source, effect },
                false,
            ),
            EffectCommand::ApplyPieceEffect {
                target,
                effect: AbilityEffect::RemovePiece,
            } => {
                if let Some((at, _)) = self.piece_position(target) {
                    self.kill_at(at, false)?;
                }
            }
            EffectCommand::ApplyPieceEffect {
                target,
                effect: AbilityEffect::WorsenHunger,
            } => self.apply_status_change(target, StatusChange::WorsenHunger),
            EffectCommand::ChangeStatus { target, change } => {
                self.require_effect_target(target)?;
                self.apply_status_change(target, change);
            }
            EffectCommand::ClearStatuses { target } => {
                self.require_effect_target(target)?;
                self.clear_status_effects(target);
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
        let source = EffectSource::BattleRule;
        let before = battle.clone();
        for command in [
            EffectCommand::SetHealth {
                target: 999,
                health: 3,
                max_health: 3,
            },
            EffectCommand::ChangeStatus {
                target: 999,
                change: StatusChange::Excite,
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
            assert!(battle.execute_effect(source, command).is_err());
            assert_eq!(battle.board.cells(), before.board.cells());
            assert_eq!(battle.player_pieces(), before.player_pieces());
            assert_eq!(battle.debug_state(), before.debug_state());
        }

        let to = Position::new(2, 3);
        let from = battle.piece_position(1).unwrap().0;
        battle
            .execute_effect(source, EffectCommand::Relocate { target: 1, to })
            .unwrap();
        assert!(battle.board.piece_at(from).unwrap().is_none());
        assert_eq!(battle.piece_position(1).unwrap().0, to);
        assert!(battle
            .player_pieces()
            .iter()
            .any(|p| p.id == 1 && p.moved && p.position == Some(to)));
        assert_eq!(battle.actions_left, before.actions_left);

        battle
            .execute_effect(source, EffectCommand::ForceRemove { targets: &[100] })
            .unwrap();
        assert_eq!(battle.phase, Phase::Finished);
        assert_eq!(
            battle.execute_effect(
                source,
                EffectCommand::Relocate {
                    target: 1,
                    to: from
                }
            ),
            Err(Error::Finished)
        );
        assert_eq!(battle.piece_position(1).unwrap().0, to);
    }
}
