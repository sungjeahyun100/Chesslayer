//! Built-in ability effects and dispatch to specialized battle handlers.
use super::*;
use crate::content::cell_effects::{FALLOUT, PLAGUE};
use crate::{ActionStep, Effect};

impl Battle {
    pub(super) fn resolve_active_effect(
        &mut self,
        actor: Piece,
        action: &AbilityAction,
        effect: ActiveAbilityEffect,
    ) -> Result<ActionImpact, Error> {
        let from = action.from;
        let at = action.targets.first().copied().unwrap_or(from);
        let mut impact = ActionImpact::new(ActionResult::None);
        match effect {
            ActiveAbilityEffect::FloorOne(ability) => {
                return self.resolve_floor_one_ability(actor, action, ability);
            }
            ActiveAbilityEffect::PlantExplosive => self.plant_explosive(at)?,
            ActiveAbilityEffect::IgniteExplosives => {
                let centers = self.explosive_centers();
                impact.area = self.ignition_area(&centers);
                impact.hits = self.ignite_explosives(&centers, &impact.area)?;
                impact.targets = Some(centers.into_iter().map(|(at, id)| (at, Some(id))).collect());
                impact.result = ActionResult::Hit;
                self.sync_players();
                self.update_result(ResultReason::RoyalCaptured);
            }
            ActiveAbilityEffect::Shoot(profile) => {
                return self.execute_shot(actor, from, at, profile)
            }
            ActiveAbilityEffect::SelfDestruct { shape, fallout } => {
                impact.result = ActionResult::Hit;
                impact.area = self.explode(
                    from,
                    shape,
                    actor,
                    fallout.then_some((FALLOUT, " · 방사성 낙진 2라운드")),
                    true,
                )?;
                self.sync_players();
                self.update_result(ResultReason::RoyalCaptured);
            }
            ActiveAbilityEffect::CorpseThrow => {
                let hidden_target = self.record_action_events && self.fog_of_war().hides_cell(at);
                self.execute_effect(EffectCommand::ApplyCellEffect {
                    at,
                    id: PLAGUE,
                    source: actor.into(),
                })?;
                impact.area.push(at);
                if hidden_target {
                    self.events.push("시체 투척: 시야 밖에 역병 생성.".into());
                } else {
                    self.events.push(format!("시체 투척: {}에 역병 생성.", square(at)));
                }
            }
            ActiveAbilityEffect::Feast => {
                let ids: Vec<_> = self
                    .living(actor.owner)
                    .into_iter()
                    .filter(|(pos, q)| {
                        q.id != actor.id
                            && (pos.file - from.file)
                                .abs()
                                .max((pos.rank - from.rank).abs())
                                == 1
                            && self.status(q.id).blessing
                    })
                    .map(|(at, q)| (at, q.id))
                    .collect();
                for (at, id) in ids {
                    impact.area.push(at);
                    self.execute_effect(EffectCommand::GrantMoveRights {
                        target: id,
                        count: 1,
                    })?;
                }
                self.events
                    .push("고기다!: 주변 황충의 축복 아군에 행마권 1.".into());
            }
            ActiveAbilityEffect::Sacrifice { draw, hunger } => {
                if self.execute_effect(EffectCommand::MakeCorpse { at })? == EffectOutcome::Prevented {
                    return Ok(ActionImpact::new(ActionResult::Hit));
                }
                impact.result = ActionResult::Corpse;
                impact.area.push(at);
                if draw && actor.owner == PLAYER {
                    self.execute_effect(EffectCommand::GrantResources {
                        draw: 1,
                        mana: 0,
                        ammo: 0,
                    })?;
                }
                if hunger {
                    self.hunger_near(from, actor.owner, 8)?;
                }
                self.events.push(format!(
                    "{}: 아군을 제물로 삼아 시체를 남겼습니다.",
                    self.piece_name(actor.kind)
                ));
                self.sync_players();
                self.update_result(ResultReason::RoyalCaptured);
            }
            ActiveAbilityEffect::Shift => {
                self.apply_effect(
                    &DefaultAction::one(ActionStep::new(from, at, at, Effect::Shift)),
                    ActionSource::PieceMove,
                )?;
            }
            ActiveAbilityEffect::Reposition { shuffle } => {
                self.execute_reposition(actor, &action.targets, shuffle)?;
                impact.area.clone_from(&action.targets);
            }
            ActiveAbilityEffect::BossShot(profile) => {
                self.fire_boss_shot(actor, from, at, profile)?
            }
            ActiveAbilityEffect::BossReload => self.reload_boss(actor.id)?,
            ActiveAbilityEffect::Custom { execute, .. } => {
                impact.result = execute(self, actor, action)?;
            }
        }
        Ok(impact)
    }
}
