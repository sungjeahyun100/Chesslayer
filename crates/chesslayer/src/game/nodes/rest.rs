use super::*;

pub(super) struct RestNode;

impl NodeDefinition for RestNode {
    fn on_enter(
        &self,
        game: &mut Game,
        _spec: Option<&NodeSpec>,
    ) -> Result<NodeTransition, String> {
        game.phase = RunPhase::Rest;
        game.log(if game.definition.rest_upgrades {
            "작은 쉼터 · 강화 또는 부활을 한 번 선택하세요."
        } else {
            "작은 쉼터 · 전사한 기물을 한 번 부활시킬 수 있습니다."
        });
        Ok(NodeTransition::Stay)
    }

    fn snapshot(&self, game: &Game, view: &mut Snapshot) {
        view.relic_exchange_available = game.mode == RunMode::Endless
            && game.phase == RunPhase::Rest
            && game
                .relic_pool()
                .iter()
                .any(|relic| !game.relics.contains(relic));
    }

    fn available_actions(&self, game: &Game, view: &Snapshot) -> Vec<&'static str> {
        let mut actions = vec!["rest_skip"];
        if view.rest_options.iter().any(|piece| piece.can_upgrade) {
            actions.push("rest_upgrade");
        }
        if view.rest_options.iter().any(|piece| piece.can_revive) {
            actions.push("rest_revive");
        }
        if view.rest_options.iter().any(|piece| piece.can_confess) {
            actions.push("rest_confess");
        }
        if game
            .ammo
            .zip(game.ammo_capacity())
            .is_some_and(|(ammo, capacity)| ammo < capacity)
        {
            actions.push("rest_supply");
        }
        if game.mode == RunMode::Endless && !game.deck().is_empty() {
            actions.push("rest_burn");
        }
        if view.relic_exchange_available && !game.relics.is_empty() {
            actions.push("rest_replace_relic");
        }
        actions
    }

    fn dispatch(&self, game: &mut Game, command: Command) -> Result<NodeTransition, String> {
        match command {
            Command::RestConfess { id } => {
                if game.phase != RunPhase::Rest {
                    return Err("쉼터에서만 고해성사할 수 있습니다.".into());
                }
                let mut roster = game.battle.outcome();
                let p = roster
                    .iter_mut()
                    .find(|p| {
                        p.id == id && p.saved_status(StatusId::Incapacitated).unwrap_or(0) > 0
                    })
                    .ok_or("전투불능인 기물을 선택하세요.")?;
                p.set_saved_status(StatusId::Incapacitated, None);
                game.battle
                    .replace_roster_at_rest(roster)
                    .map_err(engine_error)?;
                Ok(NodeTransition::CompleteWithLog(
                    "고해성사: 전투불능이 해제되었습니다.",
                ))
            }
            Command::RestSupply { id: _ } => {
                if game.phase != RunPhase::Rest {
                    return Err("쉼터에서만 포탄을 보충합니다.".into());
                }
                let capacity = game.ammo_capacity().ok_or("포탄 자원이 없습니다.")?;
                let current = game.ammo.unwrap();
                if current >= capacity {
                    return Err("포탄이 이미 가득 찼습니다.".into());
                }
                // The artillery depot restored 10% of current ammunition.
                // A one-shell minimum keeps the scaled 10-shell pool refillable.
                let restored = (current / 10).max(1);
                game.ammo = Some(current.saturating_add(restored).min(capacity));
                game.log(format!("휴식: 포탄량 {} → {}", current, game.ammo.unwrap()));
                Ok(NodeTransition::Complete)
            }
            Command::RestUpgrade { id, target } => {
                if game.phase != RunPhase::Rest {
                    return Err("쉼터에서만 강화할 수 있습니다.".into());
                }
                if !game.definition.rest_upgrades {
                    return Err("이 부대는 쉼터에서 강화할 수 없습니다.".into());
                }
                game.upgrade_piece(id, target, "휴식")?;
                game.record_upgrade(crate::save::UpgradeSource::Rest, id, target);
                Ok(NodeTransition::Complete)
            }
            Command::RestRevive { id } => {
                if game.phase != RunPhase::Rest {
                    return Err("쉼터에서만 부활할 수 있습니다.".into());
                }
                let mut roster = game.battle.outcome();
                let origin = roster
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| p.origin)
                    .ok_or("잘못된 기물입니다.")?;
                if roster.iter().any(|p| p.position == Some(origin)) {
                    return Err("원래 초기 위치가 점유되어 부활할 수 없습니다.".into());
                }
                let p = roster
                    .iter_mut()
                    .find(|p| p.id == id && p.position.is_none() && p.id != game.battle.king_id)
                    .ok_or("사망한 아군 기물을 선택하세요.")?;
                p.position = Some(origin);
                p.moved = false;
                game.battle
                    .replace_roster_at_rest(roster)
                    .map_err(engine_error)?;
                game.log(format!("휴식: {}에서 아군이 부활했습니다.", square(origin)));
                Ok(NodeTransition::Complete)
            }
            Command::RestBurn { id } => {
                if game.phase != RunPhase::Rest || game.mode != RunMode::Endless {
                    return Err("무한 원정의 휴식에서만 무료 소각할 수 있습니다.".into());
                }
                let card = game.burn_card(id)?;
                game.log(format!("휴식: {} 무료 소각", card.kind.definition().name));
                Ok(NodeTransition::Complete)
            }
            Command::RestReplaceRelic { relic } => {
                if game.phase != RunPhase::Rest || game.mode != RunMode::Endless {
                    return Err("무한 원정의 휴식에서만 유물을 교체할 수 있습니다.".into());
                }
                let index = game
                    .relics
                    .iter()
                    .position(|r| *r == relic)
                    .ok_or("보유하지 않은 유물입니다.")?;
                let candidates: Vec<_> = game
                    .relic_pool()
                    .iter()
                    .copied()
                    .filter(|r| !game.relics.contains(r))
                    .collect();
                if candidates.is_empty() {
                    return Err("교체할 미보유 유물이 없습니다.".into());
                }
                let replacement = candidates[game.rng.index(candidates.len())];
                game.relics.remove(index);
                let loses_rule = |rule| {
                    relic.enables(rule)
                        && !replacement.enables(rule)
                        && !relics_enable(&game.relics, rule)
                };
                if loses_rule(RunRule::CarryHealth) {
                    game.carried_health.clear();
                }
                if loses_rule(RunRule::CarryAttack) {
                    game.carried_attack.clear();
                }
                if loses_rule(RunRule::CarrySelectedMoveRights) {
                    game.ppongtta_piece = None;
                }
                game.grant_relic(replacement);
                Ok(NodeTransition::Complete)
            }
            Command::RestSkip => {
                if game.phase != RunPhase::Rest {
                    return Err("휴식 중이 아닙니다.".into());
                }
                Ok(NodeTransition::CompleteWithLog("휴식을 마쳤습니다."))
            }
            _ => Err("이 노드에서 실행할 수 없는 행동입니다.".into()),
        }
    }
}
