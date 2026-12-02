//! relics rules. The call sites retain their original ordering.
use super::*;

use crate::content::relics::{
    AccuracyCondition, OpeningTargets, RelicEffect, RelicOpening, RelicReward, RelicTrigger,
};

#[derive(Clone, Copy)]
pub(super) enum RelicEvent {
    CorpseMeal {
        count: u32,
        eater: PieceId,
        at: Position,
    },
    RegularLoss {
        count: u8,
        victim: PieceId,
    },
    AlliedShotHit {
        count: u8,
        shooter: PieceId,
    },
    UnblockedAlliedShotHit {
        shooter: PieceId,
        at: Position,
    },
}

impl RelicEvent {
    fn triggers(self, trigger: RelicTrigger) -> bool {
        match (self, trigger) {
            (Self::CorpseMeal { count, .. }, RelicTrigger::CorpseMeal { number }) => {
                number.is_none_or(|n| n == count)
            }
            (Self::RegularLoss { count, .. }, RelicTrigger::RegularLoss { every }) => {
                count.checked_rem(every) == Some(0)
            }
            (Self::AlliedShotHit { count, .. }, RelicTrigger::AlliedShotHit { minimum }) => {
                count >= minimum
            }
            (Self::UnblockedAlliedShotHit { .. }, RelicTrigger::UnblockedAlliedShotHit) => true,
            _ => false,
        }
    }
    fn target(self) -> PieceId {
        match self {
            Self::CorpseMeal { eater, .. } => eater,
            Self::RegularLoss { victim, .. } => victim,
            Self::AlliedShotHit { shooter, .. } | Self::UnblockedAlliedShotHit { shooter, .. } => {
                shooter
            }
        }
    }
    fn at(self, battle: &Battle) -> Option<Position> {
        match self {
            Self::CorpseMeal { at, .. } | Self::UnblockedAlliedShotHit { at, .. } => Some(at),
            _ => battle.piece_position(self.target()).map(|(pos, _)| pos),
        }
    }
}

impl Battle {
    pub(super) fn resolve_relic_event(&mut self, event: RelicEvent) -> Result<(), Error> {
        let mut reactions: Vec<_> = self
            .mechanics
            .relics
            .iter()
            .flat_map(|&relic| {
                relic
                    .effects()
                    .iter()
                    .filter_map(move |effect| match effect {
                        RelicEffect::Reaction(ability) if event.triggers(ability.trigger) => {
                            Some((relic, ability))
                        }
                        _ => None,
                    })
            })
            .collect();
        // Legacy reactions resolve in registration order (not acquisition order).
        // In particular the tray's ally choice precedes the mask's enemy choice.
        reactions.sort_by_key(|(relic, _)| *relic);
        for (relic, ability) in reactions {
            if !self.use_relic_ability(relic, ability.id, ability.limit) {
                continue;
            }
            match ability.reward {
                RelicReward::Apply(effects) => {
                    self.apply_ability_effects(PLAYER, effects, event.target(), false)?
                }
                RelicReward::ChooseAllyAgility {
                    range,
                    amount,
                    prompt,
                } => {
                    let actor = event.target();
                    let at = event.at(self).ok_or(Error::InvalidSetup)?;
                    self.choose_ally(at, PLAYER, actor, range, amount, prompt);
                }
                RelicReward::ChooseEnemyHunger { range } => {
                    let at = event.at(self).ok_or(Error::InvalidSetup)?;
                    self.hunger_near(at, PLAYER, range)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn relic_shot_bonus(&self, shooter: Piece) -> i32 {
        self.mechanics
            .relics
            .iter()
            .flat_map(|r| r.effects())
            .filter_map(|e| {
                let RelicEffect::ShotAccuracy(condition, amount) = e else {
                    return None;
                };
                // Stationary historically applies to either side. Shot counts only advance for allies.
                let applies = match condition {
                    AccuracyCondition::Allied => shooter.owner == PLAYER,
                    AccuracyCondition::HasFired => {
                        self.mechanics
                            .shot_counts
                            .get(&shooter.id)
                            .copied()
                            .unwrap_or(0)
                            >= 1
                    }
                    AccuracyCondition::Stationary => {
                        !self.mechanics.turn_moved.contains(&shooter.id)
                    }
                };
                applies.then_some(*amount)
            })
            .sum()
    }

    fn recruit_rear_pawn(&self) -> Option<EffectCommand<'static>> {
        let cell = self.friendly_empty_cells(true).first().copied()? - 10000;
        let at = Position::new((cell % 8) as i32, (cell / 8) as i32);
        Some(EffectCommand::SummonReservePawn { at })
    }

    fn apply_opening_statuses(&mut self, relics: &[Relic], targets: OpeningTargets) {
        for &effect in relics.iter().flat_map(|relic| relic.effects()) {
            let RelicEffect::OpeningStatus(recipients, status, amount) = effect else {
                continue;
            };
            if recipients != targets {
                continue;
            }
            let eligible = self
                .board
                .cells()
                .iter()
                .flatten()
                .filter(|p| {
                    p.kind != pieces::CORPSE
                        && match recipients {
                            OpeningTargets::AllLiving => true,
                            OpeningTargets::LivingAllies => p.owner == PLAYER,
                            OpeningTargets::FirstEnemyNonroyal => {
                                p.owner == ENEMY && !self.is_royal_piece(p.id)
                            }
                        }
                })
                .map(|p| p.id);
            let ids: Vec<_> = if targets == OpeningTargets::FirstEnemyNonroyal {
                eligible.take(1).collect()
            } else {
                eligible.collect()
            };
            for id in ids {
                self.grant_setup_status(id, status, amount);
            }
        }
    }

    pub fn configure_v030(&mut self, relics: &[Relic]) {
        let previous = std::mem::take(&mut self.mechanics.relics);
        let mut added = vec![];
        for &relic in relics {
            if !self.mechanics.relics.contains(&relic) {
                self.mechanics.relics.push(relic);
                if !previous.contains(&relic) {
                    added.push(relic);
                }
            }
        }
        let opening = RelicOpening::from_relics(&added);
        if opening.recruit_rear_pawn {
            if let Some(command) = self.recruit_rear_pawn() {
                let _ = self.execute_effect_follow_up(command);
            }
        }
        self.apply_opening_statuses(&added, OpeningTargets::AllLiving);
        self.apply_opening_statuses(&added, OpeningTargets::LivingAllies);
        self.configure_piece_rules();
        self.apply_opening_statuses(&added, OpeningTargets::FirstEnemyNonroyal);
    }
    pub fn sandbox_set_relic(&mut self, relic: Relic, enabled: bool) -> Result<(), String> {
        if !self.sandbox {
            return Err("테스트장에서만 유물을 설정할 수 있습니다.".into());
        }
        let owned = self.mechanics.relics.contains(&relic);
        if enabled && !owned {
            if RelicOpening::from_relics(&[relic]).recruit_rear_pawn {
                if let Some(command) = self.recruit_rear_pawn() {
                    self.execute_effect(command).map_err(|e| format!("{e:?}"))?;
                }
            }
            self.mechanics.relics.push(relic);
        } else if !enabled {
            self.mechanics.relics.retain(|r| *r != relic);
        }
        Ok(())
    }
    pub fn sandbox_relics(&self) -> &[Relic] {
        &self.mechanics.relics
    }
    pub fn relic_status(&self, relic: Relic) -> Option<String> {
        match relic {
            Relic::RecruitmentOffice => Some(format!(
                "임시 폰 {}기 생존",
                self.mechanics
                    .temporary_pieces
                    .iter()
                    .filter(|id| self.piece_position(**id).is_some())
                    .count()
            )),
            Relic::WarBonds => Some(format!(
                "정규 아군 포획 누적 {}회",
                self.mechanics.regular_losses
            )),
            Relic::PopulationMobilization => Some("첫 부활 대기 중".into()),
            Relic::BallisticComputer => Some(format!(
                "사격한 기물 {}기",
                self.mechanics.shot_counts.len()
            )),
            Relic::AmmunitionLine => Some(format!(
                "이번 턴 명중 {}회",
                self.mechanics.shot_hits_this_turn
            )),
            Relic::GunMount => Some(format!(
                "이번 턴 이동한 아군 {}기",
                self.mechanics.turn_moved.len()
            )),
            _ => None,
        }
    }
}
