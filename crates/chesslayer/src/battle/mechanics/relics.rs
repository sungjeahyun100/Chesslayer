//! relics rules. The call sites retain their original ordering.
use super::*;
mod ambush;
mod placement;
mod reinforcements;

use crate::content::relics::{
    AccuracyCondition, OpeningTargets, RelicEffect, RelicOpening, RelicReward, RelicTrigger,
    RelicVisualState,
};

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct RelicActionAvailability {
    pub alekhine_battery: bool,
    pub frontline_leap: bool,
    pub irregular_ambush: bool,
}

#[derive(Clone, Copy)]
pub(super) enum RelicEvent {
    CorpseMeal {
        count: u32,
        eater: PieceId,
        at: Position,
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
    pub(crate) fn relic_victory_gold(&self, base: u32) -> u32 {
        let state = &self.mechanics.relic_state;
        base.saturating_add(5 * state.frenzy_awarded.len() as u32)
            .saturating_sub(3 * u32::from(state.exiled))
    }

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
        // Resolve reactions in registration order.
        reactions.sort_by_key(|(relic, _)| *relic);
        for (relic, ability) in reactions {
            if !self.use_relic_ability(relic, ability.id, ability.limit) {
                continue;
            }
            match ability.reward {
                RelicReward::Apply(effects) => {
                    self.apply_ability_effects(PLAYER, effects, event.target(), false)?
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
                // Stationary applies to either side. Shot counts advance for allies.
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

    pub fn configure_relics(&mut self, relics: &[Relic]) {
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
        self.configure_reinforcements(&added);
        self.configure_frenzy(&added);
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
    pub(in crate::battle) fn relic_mana_bonus(&self) -> i32 {
        RelicOpening::from_relics(&self.mechanics.relics).mana_bonus
    }

    pub fn sandbox_relics(&self) -> &[Relic] {
        &self.mechanics.relics
    }
    pub(crate) fn relic_visual_state(
        &self,
        relic: Relic,
        availability: RelicActionAvailability,
    ) -> RelicVisualState {
        let state = &self.mechanics.relic_state;
        let reaction = relic.effects().iter().find_map(|effect| match effect {
            RelicEffect::Reaction(ability) => Some(ability),
            _ => None,
        });
        if self.phase != Phase::Active {
            return match relic {
                Relic::AlekhineBattery
                | Relic::FrontlineLeap
                | Relic::IrregularAmbush
                | Relic::PhantomReinforcements
                | Relic::CellDivision
                | Relic::VanguardFrenzy
                | Relic::DesperationBanner
                | Relic::Initiative
                | Relic::DressCode
                | Relic::RecruitmentOffice => RelicVisualState::Inactive,
                _ if reaction.is_some() => RelicVisualState::Inactive,
                _ => RelicVisualState::Passive,
            };
        }
        let active = match relic {
            Relic::AlekhineBattery => availability.alekhine_battery,
            Relic::FrontlineLeap => availability.frontline_leap,
            Relic::IrregularAmbush => availability.irregular_ambush,
            Relic::PhantomReinforcements => {
                self.board
                    .piece_at(Position::new(0, 7))
                    .is_ok_and(|p| p.is_none())
                    || state
                        .free_rook
                        .is_some_and(|id| self.piece_position(id).is_some())
            }
            Relic::CellDivision => {
                state.split_pawns.len() < 4
                    && self.living(PLAYER).iter().any(|(_, p)| self.relic_pawn(p.kind))
            }
            Relic::VanguardFrenzy => state
                .frenzy
                .keys()
                .any(|&id| self.piece_position(id).is_some()),
            Relic::DesperationBanner => {
                state
                    .banner_pawns
                    .iter()
                    .any(|&id| self.piece_position(id).is_some())
                    || state.banner_mana > 0
            }
            Relic::Initiative => self.initiative_turns_left() > 0,
            Relic::DressCode => false,
            Relic::RecruitmentOffice => self
                .mechanics
                .temporary_pieces
                .iter()
                .filter(|id| !state.split_pawns.contains(id) && !state.phantom_rooks.contains(id))
                .any(|id| self.piece_position(*id).is_some()),
            _ => {
                if let Some(ability) = reaction {
                    match ability.limit {
                        AbilityLimit::OncePerTurn => !self
                            .mechanics
                            .turn_used
                            .contains(&AbilityUse::Relic(relic, ability.id)),
                        AbilityLimit::OncePerBattle => !self
                            .mechanics
                            .used
                            .contains(&AbilityUse::Relic(relic, ability.id)),
                        AbilityLimit::Unlimited => match ability.trigger {
                            RelicTrigger::CorpseMeal { number: Some(n) } => {
                                self.mechanics.corpse_eaten[PLAYER as usize] < n
                            }
                            _ => true,
                        },
                    }
                } else {
                    return RelicVisualState::Passive;
                }
            }
        };
        if active {
            RelicVisualState::Active
        } else {
            RelicVisualState::Inactive
        }
    }

    pub fn relic_status(&self, relic: Relic) -> Option<String> {
        let state = &self.mechanics.relic_state;
        match relic {
            Relic::AlekhineBattery if self.phase == Phase::Active => Some(
                if state.battery_used { "이번 턴 사용 완료" } else { "이번 턴 1회 남음" }.into()
            ),
            Relic::FrontlineLeap if self.phase == Phase::Active => Some(format!("남은 도약 {}회", 2 - state.leaps_used)),
            Relic::CellDivision if self.phase == Phase::Active => Some(format!("소환 {}/4기", state.split_pawns.len())),
            Relic::VanguardFrenzy if self.phase == Phase::Active => Some(format!(
                "광란 {}기 · 보상 금화 +{}", state.frenzy.len(), state.frenzy_awarded.len() * 5
            )),
            Relic::PhantomReinforcements if self.phase == Phase::Active => Some(format!(
                "a1 빈 턴 {}/{}", state.reinforcement_turns, if state.early_reinforcement { 3 } else { 5 }
            )),
            Relic::DressCode if state.exiled > 0 => Some(format!(
                "추방 {}기 · 보상 금화 -{}", state.exiled, 3 * state.exiled
            )),
            Relic::RecruitmentOffice => Some(format!(
                "임시 폰 {}기 생존",
                self.mechanics
                    .temporary_pieces
                    .iter()
                    .filter(|id| !state.split_pawns.contains(id) && !state.phantom_rooks.contains(id))
                    .filter(|id| self.piece_position(**id).is_some())
                    .count()
            )),
            _ => None,
        }
    }
}

#[cfg(test)]
fn expedition(
    allies: &[(PieceType, i32, i32)],
    enemies: &[(PieceType, i32, i32)],
    relics: &[Relic],
) -> Battle {
    let players = allies.iter().enumerate().map(|(index, &(kind, x, y))| {
        let at = Position::new(x, y);
        PlayerPiece {
            id: index as PieceId + 1,
            kind,
            origin: at,
            position: Some(at),
            moved: false,
            upgrades: vec![],
            persistent: if index == 0 { [("royal".into(), 1)].into() } else { BTreeMap::new() },
            random_abilities: vec![],
        }
    }).collect();
    let enemies = enemies.iter().enumerate().map(|(index, &(kind, x, y))| EnemyPiece {
        id: 100 + index as PieceId,
        kind,
        position: Position::new(x, y),
        stats_override: None,
    }).collect();
    let mut battle = Battle::with_registered_rules(
        BattleStart {
            players,
            encounter: Encounter { enemies, royal_id: 100, additional_royal_ids: vec![] },
        },
        BattleOptions::default(),
        &mut Rng::new(7),
        pieces::registry(),
        upgrade_tree(),
        crate::save::BattleRulesSave::expedition(false),
        BattleSetup::Combat,
    ).unwrap();
    battle.configure_relics(relics);
    battle
}

#[cfg(test)]
fn round_trip(battle: &Battle) -> Battle {
    let save = battle.export_state();
    let json = serde_json::to_string(&save).unwrap();
    let restored = Battle::restore_state(crate::save::BattleSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(restored.export_state(), save);
    restored
}

#[cfg(test)]
#[test]
fn relic_visual_state_reflects_exhausted_cell_division_and_frenzy() {
    let mut battle = expedition(
        &[(KING, 7, 7), (PAWN, 2, 6)],
        &[(KING, 0, 0)],
        &[Relic::CellDivision, Relic::VanguardFrenzy, Relic::DressCode, Relic::Sugar],
    );
    let none = RelicActionAvailability::default();
    assert_eq!(battle.relic_visual_state(Relic::Sugar, none), RelicVisualState::Passive);
    assert_eq!(battle.relic_visual_state(Relic::DressCode, none), RelicVisualState::Inactive);
    assert_eq!(battle.relic_visual_state(Relic::CellDivision, none), RelicVisualState::Active);
    assert_eq!(battle.relic_visual_state(Relic::VanguardFrenzy, none), RelicVisualState::Active);

    battle.mechanics.relic_state.split_pawns = [901, 902, 903, 904].into_iter().collect();
    assert_eq!(battle.relic_visual_state(Relic::CellDivision, none), RelicVisualState::Inactive);

    battle.mechanics.relic_state.frenzy.clear();
    assert_eq!(battle.relic_visual_state(Relic::VanguardFrenzy, none), RelicVisualState::Inactive);
}
