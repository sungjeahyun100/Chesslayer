use super::{queen, PieceDefinition};
use crate::ai::{intent::WeightedIntent, EnemyIntent, IntentPolicy};
use crate::content::pieces::PiecePresentation;
use crate::battle::{EffectCommand, EffectHit, StatusChange, PLAYER};
use crate::{
    ActiveAbilityDefinition, ActiveAbilityId, Battle, BattleAction, Error, PieceId, PieceType,
    Position, StatusId,
};

pub const KILLER_QUEEN: PieceType = 101;
pub(crate) const IGNITION_DAMAGE: i32 = 4;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        ..PiecePresentation::new("퀸")
    },
    starting_stats: Some((3, 1)),
    active_abilities: &[
        ActiveAbilityDefinition::PLANT_EXPLOSIVE,
        ActiveAbilityDefinition::IGNITE_EXPLOSIVES,
    ],
    enemy_intents: Some(IntentPolicy::Random(&[
        WeightedIntent {
            intent: EnemyIntent::Ability {
                ability: ActiveAbilityId::IgniteExplosives,
            },
            weight: 100,
            condition: Some(|battle, _, _| should_ignite(battle)),
        },
        WeightedIntent {
            intent: EnemyIntent::Ability {
                ability: ActiveAbilityId::PlantExplosive,
            },
            weight: 100,
            condition: Some(|battle, _, _| !should_ignite(battle) && should_plant(battle)),
        },
        WeightedIntent {
            intent: EnemyIntent::Move,
            weight: 10,
            condition: Some(|battle, _, _| !should_ignite(battle) && !should_plant(battle)),
        },
        WeightedIntent {
            intent: EnemyIntent::Ability {
                ability: ActiveAbilityId::PlantExplosive,
            },
            weight: 5,
            condition: Some(|battle, _, _| !should_ignite(battle) && !should_plant(battle)),
        },
        WeightedIntent {
            intent: EnemyIntent::Ability {
                ability: ActiveAbilityId::IgniteExplosives,
            },
            weight: 2,
            condition: Some(|battle, _, _| !should_ignite(battle) && !should_plant(battle)),
        },
    ])),
    description:
        "인접한 기물에 폭발물을 설치합니다. 점화하면 표식과 상하좌우 칸의 기물이 피해를 받습니다.",
    ..PieceDefinition::new(KILLER_QUEEN, "killer_queen", "킬러 퀸", queen::DEFINITION.movement)
};

fn has_legal_ability(battle: &Battle, id: ActiveAbilityId) -> bool {
    let Some((from, _)) = battle.piece_position(battle.royal_id) else {
        return false;
    };
    battle
        .generated_battle_actions(from)
        .is_ok_and(|actions| {
            actions
                .iter()
                .any(|candidate| matches!(candidate.action(), BattleAction::Ability(a) if a.id == id))
        })
}

fn should_ignite(battle: &Battle) -> bool {
    let centers = battle.explosive_centers();
    if centers.is_empty() || !has_legal_ability(battle, ActiveAbilityId::IgniteExplosives) {
        return false;
    }
    let area = battle.ignition_area(&centers);
    let hits_player = area
        .into_iter()
        .filter(|&at| {
            battle
                .board
                .piece_at(at)
                .ok()
                .flatten()
                .is_some_and(|piece| piece.owner == PLAYER && piece.kind != super::CORPSE)
        })
        .count();
    hits_player >= 2
}

fn should_plant(battle: &Battle) -> bool {
    battle.explosive_centers().is_empty()
        && has_legal_ability(battle, ActiveAbilityId::PlantExplosive)
}

impl Battle {
    pub(crate) fn explosive_plant_targets(&self, from: Position) -> Vec<Position> {
        let mut targets = Vec::new();
        for rank in from.rank - 1..=from.rank + 1 {
            for file in from.file - 1..=from.file + 1 {
                let at = Position::new(file, rank);
                if at != from
                    && self
                        .board
                        .piece_at(at)
                        .ok()
                        .flatten()
                        .is_some_and(|piece| !self.status(piece.id).explosive)
                {
                    targets.push(at);
                }
            }
        }
        targets
    }

    pub(crate) fn explosive_centers(&self) -> Vec<(Position, PieceId)> {
        let width = self.board.width();
        self.board
            .base_cells()
            .iter()
            .enumerate()
            .filter_map(|(i, piece)| {
                let piece = (*piece)?;
                self.status(piece.id).explosive.then_some((
                    Position::new((i % width) as i32, (i / width) as i32),
                    piece.id,
                ))
            })
            .collect()
    }

    pub(crate) fn ignition_area(&self, centers: &[(Position, PieceId)]) -> Vec<Position> {
        let mut area: Vec<_> = centers
            .iter()
            .flat_map(|&(at, _)| self.blast_cells(at, crate::BlastShape::Cross))
            .collect();
        area.sort_unstable_by_key(|at| (at.rank, at.file));
        area.dedup();
        area
    }

    pub(crate) fn plant_explosive(&mut self, at: Position) -> Result<(), Error> {
        let piece = self.board.piece_at(at)?.ok_or(Error::IllegalAction)?;
        self.execute_effect(EffectCommand::ChangeStatus {
            target: piece.id,
            change: StatusChange::Grant(StatusId::Explosive, 1),
        })?;
        Ok(())
    }

    pub(crate) fn ignite_explosives(
        &mut self,
        centers: &[(Position, PieceId)],
        area: &[Position],
    ) -> Result<Vec<EffectHit>, Error> {
        // Floor-one beta tuning: one hit per cell, consuming each detonated mark.
        for &(_, id) in centers {
            self.execute_effect(EffectCommand::ChangeStatus {
                target: id,
                change: StatusChange::Clear(StatusId::Explosive),
            })?;
        }
        self.damage_area(area, IGNITION_DAMAGE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Rng;
    use crate::{
        AbilityAction, ActiveAbilityId, BattleAction, BattleOptions, BattleStart, CombatEvent,
        Encounter, EnemyPiece, PlayerPiece, ENEMY, KING, PAWN, PLAYER,
    };

    #[test]
    fn killer_queen_ignites_current_centers_once_and_reports_actual_hits() {
        let from = Position::new(3, 4);
        let first = Position::new(2, 3);
        let moved = Position::new(2, 2);
        let second = Position::new(3, 3);
        let shared = Position::new(3, 2);
        let players = [
            (1, KING, Position::new(7, 7)),
            (2, PAWN, first),
            (3, PAWN, second),
            (4, PAWN, shared),
        ]
        .map(|(id, kind, at)| PlayerPiece {
            id,
            kind,
            origin: at,
            position: Some(at),
            moved: false,
            upgrades: vec![],
            persistent: if id == 1 { [("royal".into(), 1)].into() } else { Default::default() },
            random_abilities: vec![],
        });
        let mut battle = Battle::with_options(
            BattleStart {
                players: players.into(),
                encounter: Encounter {
                    enemies: vec![EnemyPiece {
                        id: 100,
                        kind: KILLER_QUEEN,
                        position: from,
                        stats_override: None,
                    }],
                    royal_id: 100,
                    additional_royal_ids: vec![],
                },
            },
            BattleOptions {
                actions_per_turn: 2,
                ..Default::default()
            },
            &mut Rng::new(1),
        )
        .unwrap();
        assert_eq!(battle.stats(100).health, 3);
        battle.set_health(4, 6, 6);
        battle.end_turn().unwrap();
        let action = |id, at| {
            BattleAction::Ability(AbilityAction {
                id,
                from,
                targets: vec![at],
                copied_kind: None,
            })
        };
        let ignite = action(ActiveAbilityId::IgniteExplosives, from);
        assert!(!battle.battle_actions(from).unwrap().contains(&ignite));
        battle
            .apply_battle_action(&action(ActiveAbilityId::PlantExplosive, first))
            .unwrap();
        assert_eq!(battle.turn, PLAYER);
        assert!(battle.status(2).explosive);
        let movement = battle
            .battle_actions(first)
            .unwrap()
            .into_iter()
            .find(|action| action.destination() == moved)
            .unwrap();
        battle.apply_battle_action(&movement).unwrap();
        battle.end_turn().unwrap();
        battle
            .apply_battle_action(&action(ActiveAbilityId::PlantExplosive, second))
            .unwrap();
        assert_eq!(battle.turn, PLAYER);
        battle.end_turn().unwrap();
        assert_eq!(battle.turn, ENEMY);
        let centers = battle.explosive_centers();
        assert_eq!(centers, [(moved, 2), (second, 3)]);
        let preview = battle.ignition_area(&centers);
        assert_eq!(preview.iter().filter(|&&at| at == shared).count(), 1);
        battle.apply_battle_action(&ignite).unwrap();
        let Some(CombatEvent::ActionResolved {
            effect_id: "ignite_explosives",
            targets,
            area,
            hits,
            destination,
            ..
        }) = battle.combat_events.last()
        else {
            panic!("missing ignition")
        };
        assert_eq!(targets, &[(moved, Some(2)), (second, Some(3))]);
        assert_eq!(area, &preview);
        assert_eq!(*destination, None);
        let hp: Vec<_> = hits
            .iter()
            .map(|hit| (hit.piece_id, hit.hp_before, hit.hp_after))
            .collect();
        assert_eq!(hp, [(2, 1, 0), (4, 6, 2), (3, 1, 0), (100, 3, 0)]);
        assert_eq!(battle.stats(4).health, 2);
        assert!(!battle.status(2).explosive && !battle.status(3).explosive);
    }
}
