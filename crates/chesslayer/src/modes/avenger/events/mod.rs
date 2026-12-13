//! Seeded, eligibility-filtered expedition events. Choice execution is transactional.
use super::{floors, AMBUSH_CARD_OFFERS, AMBUSH_CARD_RARITY, AMBUSH_GOLD};
use crate::cards::{Card, CardKind};
use crate::content::Relic;
use crate::game::nodes::{choice, continue_choice, NodeTransition};
use crate::game::nodes::event::{event_card_view, event_relic_view};
use crate::game::{
    engine_error, EventBattleView, EventBurnProgress, EventChoiceView, EventEffect, EventEntryDraw,
    EventKind, EventOffer, EventOfferKind, EventPiece, EventPieceKind, EventResult,
    EventStage, EventUpgradeCandidate, EventView, Game, HiddenSubtype,
    RouletteOutcome, RunMode, RunPhase,
};
use crate::modes::{state::EventCodec, EventRules};
use crate::save::VisitBody;
use crate::{Phase, PieceId, PieceType, StatusId};
use crate::content::cards::Rarity;
use super::content::encounters;

mod view;
pub(crate) use view::metadata;

pub(super) const RULES: EventRules = EventRules {
    kinds: || EventKind::ALL.to_vec(),
    enter: Game::enter_avenger_event,
    choose: Game::resolve_event_choice,
    refresh: view::refresh,
    uses_mode_commands: |_| false,
    is_shop: |_| false,
    save: EventCodec {
        export: |event| VisitBody::Avenger(event.export_avenger_state()),
        restore: |event, body, ctx| {
            let VisitBody::Avenger(body) = body else {
                return Err(ctx.invalid("event body belongs to a different mode"));
            };
            event.restore_avenger_state(body, ctx)
        },
    },
    duel: None,
    battle_penalty: Some((NEXT_BATTLE_HAND_PENALTY, NEXT_BATTLE_MANA_DELTA)),
};

const NEXT_BATTLE_MANA_PENALTY: u32 = 1;
const NEXT_BATTLE_HAND_PENALTY: usize = 1;
const NEXT_BATTLE_MANA_DELTA: i32 = -(NEXT_BATTLE_MANA_PENALTY as i32);
const NEXT_BATTLE_HAND_DELTA: i32 = -(NEXT_BATTLE_HAND_PENALTY as i32);
const FATE_GOLD_LOSS: i64 = -25;
const FATE_GOLD_GAIN: i64 = 50;
const FATE_ROSTER_FALLBACK: i64 = 25;
const SUPPLIES_GOLD: i64 = 30;

fn burn_choice(card: &Card, label: String) -> EventChoiceView {
    EventChoiceView {
        card: Some(card.kind.definition()),
        card_id: Some(card.id),
        ..choice(card.id, label, true)
    }
}

impl Game {
    fn threshold_candidates(&self) -> Vec<PieceId> {
        self.battle
            .outcome()
            .iter()
            .filter(|p| {
                p.position.is_some()
                    && !self.battle.is_royal_piece(p.id)
                    && p.saved_status(StatusId::DeathThreshold).unwrap_or(0) == 0
            })
            .map(|p| p.id)
            .collect()
    }
    fn event_upgrades(&self) -> Vec<(PieceId, Vec<PieceType>)> {
        let roster = self.battle.player_pieces();
        let catalog = self.mode_definition().piece_catalog();
        let tree = self.mode_definition().upgrades();
        roster
            .iter()
            .filter(|p| p.position.is_some())
            .filter_map(|p| {
                let options: Vec<_> = tree.edges_from(p.kind)
                    .filter(|edge| {
                        tree.has_requirements(catalog, roster, edge)
                    })
                    .map(|edge| edge.to)
                    .collect();
                (!options.is_empty()).then_some((p.id, options))
            })
            .collect()
    }
    fn event_relics(&self, min: Rarity) -> Vec<Relic> {
        self.relic_pool()
            .iter()
            .copied()
            .filter(|r| !self.relics.contains(r) && r.rarity() >= min)
            .collect()
    }
    fn enter_avenger_event(&mut self, specified: Option<EventKind>) -> Result<NodeTransition, String> {
        if let Some(kind) = specified {
            self.enter_debug_event(kind)?;
        } else {
            if self.custom_boss_policy().is_some() {
                self.battle.phase = Phase::Finished;
            }
            self.enter_random_event();
        }
        Ok(NodeTransition::Stay)
    }

    pub(crate) fn enter_random_event(&mut self) {
        use EventKind::*;
        let removable = !self.event_nonroyals().is_empty();
        let upgradeable = !self.event_upgrades().is_empty();
        let mut pool = vec![UnluckyDay, Supplies, LuckyDay, Hidden, Restaurant];
        if removable && upgradeable {
            pool.push(Roulette);
        }
        if !self.deck().is_empty() {
            pool.push(Disposal);
            pool.extend([RandomBurn, DoubleBurn]);
        }
        if !self.event_state().ambushed
            && self
                .card_pool()
                .iter()
                .any(|k| k.definition().rarity >= AMBUSH_CARD_RARITY)
        {
            pool.push(Ambush);
        }
        pool.retain(|k| {
            Some(*k) != self.event_state().last
                && (*k != UnluckyDay
                    || !self.threshold_candidates().is_empty()
                    || self.gold > 0
                    || !self.event_state().next_battle_penalty)
        });
        let kind = pool[self.rng.index(pool.len())];
        self.enter_event(kind);
    }

    fn enter_debug_event(&mut self, kind: EventKind) -> Result<(), String> {
        match kind {
            EventKind::Hero(_) => return Err("이 부대에 등록되지 않은 이벤트입니다.".into()),
            EventKind::Roulette if self.event_nonroyals().is_empty() || self.event_upgrades().is_empty() =>
                return Err("룰렛에는 희생 가능한 기물과 강화 후보가 필요합니다.".into()),
            EventKind::Disposal | EventKind::DoubleBurn if self.deck().is_empty() =>
                return Err("소각할 카드가 필요합니다.".into()),
            EventKind::UnluckyDay if self.gold == 0 && self.threshold_candidates().is_empty() && self.event_state().next_battle_penalty =>
                return Err("선택할 수 있는 손실이 없습니다.".into()),
            _ => {}
        }
        self.battle.phase = Phase::Finished;
        self.enter_event(kind);
        Ok(())
    }

    fn enter_event(&mut self, kind: EventKind) {
        use EventKind::*;
        let removable = !self.event_nonroyals().is_empty();
        let upgradeable = !self.event_upgrades().is_empty();
        let instance_id = self.begin_event(kind);
        let mut subtype = None;
        let mut entry_draw = None;
        let mut battle = None;
        let mut burn = None;
        let (title, description, grade, choices) = match kind {
            Hero(_) => unreachable!("hero events have their own registration"),
            Ambush => {
                self.event_state_mut().ambushed = true;
                let mut rng = self.rng.clone();
                let index = if self.mode == RunMode::Campaign {
                    floors::ambush_encounter(self.campaign_route(), self.floor, &mut rng)
                } else {
                    encounters::VANGUARD_BOSS
                };
                // Reserve the selected encounter immediately. Commit the RNG advance
                // only when the player commits to the fight.
                self.event_state_mut().ambush_rng_after_draw = Some(rng);
                battle = self.mode_definition().encounter(index).map(EventBattleView::from);
                (
                    kind.metadata().0,
                    kind.metadata().1,
                    "danger",
                    vec![
                        choice("fight", "기습에 맞선다", true),
                        choice("bypass", "우회한다", true),
                    ],
                )
            }
            Roulette => (
                kind.metadata().0,
                kind.metadata().1,
                "common",
                vec![choice("spin", "룰렛을 돌린다", true)],
            ),
            LuckyDay => {
                let mut candidates = self.card_pool().to_vec();
                candidates.sort_unstable();
                candidates.dedup();
                let mut shuffled = candidates.clone();
                self.rng.shuffle(&mut shuffled);
                let selected: Vec<_> = shuffled.into_iter().take(15).map(CardKind::definition).collect();
                let choices = selected.iter().enumerate().map(|(i, card)| EventChoiceView {
                    card: Some(card.clone()),
                    ..choice(i, card.name, true)
                }).collect();
                entry_draw = Some(EventEntryDraw::Cards {
                    candidates: candidates.into_iter().map(CardKind::definition).collect(),
                    selected,
                });
                (
                    kind.metadata().0,
                    kind.metadata().1,
                    "rare",
                    choices,
                )
            }
            UnluckyDay => (
                kind.metadata().0,
                kind.metadata().1,
                "danger",
                vec![
                    choice("gold", "현재 골드의 50%를 잃는다", self.gold > 0),
                    choice(
                        "threshold",
                        "무작위 아군 비로얄에 죽음의 문턱 (다음 전투 즉사)",
                        !self.threshold_candidates().is_empty(),
                    ),
                    choice(
                        "penalty",
                        "다음 전투 초기 마나 −1, 첫 손패 −1",
                        !self.event_state().next_battle_penalty,
                    ),
                ],
            ),
            Hidden => {
                use HiddenSubtype::*;
                let mut outcomes = vec![TwistOfFate];
                if !self.event_relics(Rarity::Common).is_empty() {
                    outcomes.push(HiddenWarehouse);
                }
                if removable && !self.event_relics(Rarity::Epic).is_empty() {
                    outcomes.push(SuspiciousContract);
                }
                if upgradeable {
                    outcomes.push(SecretWeapon);
                }
                let selected = outcomes[self.rng.index(outcomes.len())];
                subtype = Some(selected);
                entry_draw = Some(EventEntryDraw::HiddenSubtype { candidates: outcomes, selected });
                let (title, desc, label) = hidden_metadata(selected);
                (
                    title,
                    desc,
                    "rare",
                    vec![
                        choice("accept", label, true),
                        choice("leave", "떠난다", true),
                    ],
                )
            }
            Supplies => (
                kind.metadata().0,
                kind.metadata().1,
                "common",
                vec![choice("open", "상자를 연다", true)],
            ),
            Disposal => (
                kind.metadata().0,
                kind.metadata().1,
                "common",
                self.deck()
                    .iter()
                    .map(|c| burn_choice(c, format!("{} 소각", c.kind.definition().name)))
                    .collect(),
            ),
            RandomBurn => (
                kind.metadata().0,
                kind.metadata().1,
                "common",
                vec![continue_choice()],
            ),
            DoubleBurn => {
                burn = Some(EventBurnProgress { selected: vec![], remaining: self.deck().len().min(2) });
                (
                    kind.metadata().0,
                    kind.metadata().1,
                    "common",
                    self.deck().iter().map(|c| {
                        burn_choice(c, format!("{} #{} 선택", c.kind.definition().name, c.id))
                    }).collect(),
                )
            }
            Restaurant => (
                kind.metadata().0,
                kind.metadata().1,
                "common",
                vec![
                    choice("eat", "식사하기 · 무료", true),
                    choice("leave", "떠나기", true),
                ],
            ),
        };
        let mut event = EventView {
            subtype,
            title: title.into(),
            description: description.into(),
            grade,
            choices,
            entry_draw,
            burn,
            battle,
            ..EventView::new(instance_id, kind)
        };
        if kind == RandomBurn {
            let candidates = self.deck().iter().map(event_card_view).collect();
            let mut effects = vec![];
            let (selected, message) = if self.deck().is_empty() {
                (None, "소각 가능한 카드가 없습니다.".into())
            } else {
                let deck_len = self.deck().len();
                let index = self.rng.index(deck_len);
                let id = self.deck()[index].id;
                let card = self.burn_card(id).expect("selected deck card exists");
                let message = format!("{} #{} 영구 소각 완료", card.kind.definition().name, id);
                let card = event_card_view(&card);
                effects.push(EventEffect::CardBurn { card: card.clone() });
                (Some(card), message)
            };
            event.entry_draw = Some(EventEntryDraw::CardBurn {
                candidates,
                selected,
            });
            event.stage = EventStage::Resolved;
            event.result = Some(EventResult {
                choice_id: None,
                message,
                roulette: None,
                offers: vec![],
                effects,
            });
        }
        self.set_active_event(event);
    }

    fn event_remove_random(&mut self) -> Result<(String, EventEffect), String> {
        let ids = self.event_nonroyals();
        if ids.is_empty() {
            return Err("희생할 비로얄이 없습니다.".into());
        }
        let id = ids[self.rng.index(ids.len())];
        let effect = self.lose_event_piece(id)?;
        let EventEffect::PieceLoss { before, .. } = &effect else { unreachable!() };
        Ok((
            format!("{} 제거 · 휴식이나 보스 격파로 부활 가능", before.definition.name),
            effect,
        ))
    }

    fn event_upgrade_random(&mut self) -> Result<(String, EventEffect), String> {
        let options = self.event_upgrades();
        if options.is_empty() {
            return Err("강화 가능한 기물이 없습니다.".into());
        }
        let (id, paths) = &options[self.rng.index(options.len())];
        let target = paths[self.rng.index(paths.len())];
        let before = self.event_piece(*id);
        self.upgrade_piece(*id, target, "이벤트")?;
        let after = self.event_piece(*id);
        Ok((
            format!("{} 영구 강화", self.battle.piece_name(target)),
            EventEffect::PieceUpgrade { before, after },
        ))
    }

    fn event_piece(&self, id: PieceId) -> EventPiece {
        let piece = self
            .battle
            .player_pieces()
            .iter()
            .find(|p| p.id == id)
            .unwrap();
        EventPiece::with_catalog(piece, self.battle.piece_catalog())
    }

    fn event_grant_relic(&mut self, min: Rarity) -> Result<(String, EventEffect), String> {
        let candidates = self.event_relics(min);
        if candidates.is_empty() {
            return Err("획득할 유물이 없습니다.".into());
        }
        let relic = candidates[self.rng.index(candidates.len())];
        self.grant_relic(relic);
        Ok((
            format!("{} 획득", relic.name()),
            EventEffect::RelicGain {
                relic: event_relic_view(relic),
            },
        ))
    }

    fn event_add_card(&mut self, kind: CardKind) -> (String, EventEffect) {
        self.add_card(kind);
        let card = event_card_view(self.deck().last().unwrap());
        (
            format!("{} 획득", card.definition.name),
            EventEffect::CardGain { card },
        )
    }

    fn event_add_random_card(&mut self) -> (String, EventEffect) {
        let pool = self.card_pool();
        let kind = pool[self.rng.index(pool.len())];
        self.event_add_card(kind)
    }

    fn event_gold(&self, before: u32, requested_delta: i64) -> EventEffect {
        EventEffect::Gold {
            before,
            after: self.gold,
            requested_delta,
        }
    }

    fn event_threshold(&mut self) -> Result<(String, EventEffect), String> {
        let ids = self.threshold_candidates();
        let id = ids[self.rng.index(ids.len())];
        let mut roster = self.battle.outcome();
        let piece = roster.iter_mut().find(|p| p.id == id).unwrap();
        let status = StatusId::DeathThreshold;
        let before = piece.saved_status(status).unwrap_or(0);
        piece.set_saved_status(status, Some(1));
        let effect = EventEffect::PieceStatus {
            status,
            piece: EventPiece::with_catalog(piece, self.battle.piece_catalog()),
            before,
            after: 1,
        };
        self.battle
            .replace_roster_at_rest(roster)
            .map_err(engine_error)?;
        Ok(("죽음의 문턱 부여: 다음 전투에서 즉사합니다.".into(), effect))
    }

    fn event_twist_of_fate(&mut self) -> Result<(String, EventEffect), String> {
        match self.rng.index(3) {
            0 => {
                let before = self.gold;
                let (message, delta) = if self.rng.index(2) == 0 {
                    self.gold = self
                        .gold
                        .saturating_sub(FATE_GOLD_LOSS.unsigned_abs() as u32);
                    ("최대 25골드 손실", FATE_GOLD_LOSS)
                } else {
                    self.gold = self.gold.saturating_add(FATE_GOLD_GAIN as u32);
                    ("50골드 획득", FATE_GOLD_GAIN)
                };
                Ok((message.into(), self.event_gold(before, delta)))
            }
            1 => {
                if !self.deck().is_empty() && self.rng.index(2) == 0 {
                    let deck_len = self.deck().len();
                    let index = self.rng.index(deck_len);
                    let id = self.deck()[index].id;
                    let card = event_card_view(&self.burn_card(id)?);
                    Ok((
                        format!("{} 영구 소각", card.definition.name),
                        EventEffect::CardBurn { card },
                    ))
                } else {
                    Ok(self.event_add_random_card())
                }
            }
            _ => {
                if !self.event_nonroyals().is_empty() && self.rng.index(2) == 0 {
                    self.event_remove_random()
                } else if !self.event_upgrades().is_empty() {
                    self.event_upgrade_random()
                } else {
                    let before = self.gold;
                    self.gold = before.saturating_add(FATE_ROSTER_FALLBACK as u32);
                    let gained = i64::from(self.gold - before);
                    Ok((format!("{gained}골드 획득"), self.event_gold(before, gained)))
                }
            }
        }
    }

    fn event_supplies(&mut self) -> Result<(String, EventEffect), String> {
        let count = if self.event_relics(Rarity::Common).is_empty() {
            2
        } else {
            3
        };
        match self.rng.index(count) {
            0 => {
                let before = self.gold;
                self.gold = before.saturating_add(SUPPLIES_GOLD as u32);
                let gained = i64::from(self.gold - before);
                Ok((format!("{gained}골드 획득"), self.event_gold(before, gained)))
            }
            1 => Ok(self.event_add_random_card()),
            _ => self.event_grant_relic(Rarity::Common),
        }
    }

    fn event_clear_hunger(&mut self) -> Result<Vec<EventEffect>, String> {
        let mut roster = self.battle.outcome();
        let mut effects = vec![];
        let status = StatusId::Hunger;
        for piece in &mut roster {
            let before = piece.saved_status(status);
            piece.set_saved_status(status, None);
            let worsened = piece.persistent.remove("hunger_worsened").is_some();
            if before.is_some() || worsened {
                effects.push(EventEffect::PieceStatus {
                    status,
                    piece: EventPiece::with_catalog(piece, self.battle.piece_catalog()),
                    before: before.unwrap_or(0),
                    after: 0,
                });
            }
        }
        self.battle
            .replace_roster_at_rest(roster)
            .map_err(engine_error)?;
        Ok(effects)
    }

    fn resolve_event_choice(
        &mut self,
        id: &str,
        instance_id: u32,
    ) -> Result<bool, String> {
        if self.phase != RunPhase::Event {
            return Err("이벤트 중이 아닙니다.".into());
        }
        let event = self.event_state()
            .active
            .as_ref()
            .ok_or("이벤트가 없습니다.")?;
        if event.instance_id != instance_id {
            return Err("현재 이벤트의 선택지가 아닙니다.".into());
        }
        let selection = event
            .choices
            .iter()
            .find(|c| c.id == id && !c.disabled)
            .ok_or("사용할 수 없는 선택지입니다.")?;
        if event.stage == EventStage::Resolved {
            return Ok(true);
        }

        let mut next = self.clone();
        let event_kind = event.kind;
        let mut result = EventResult {
            choice_id: Some(id.into()),
            message: String::new(),
            roulette: None,
            offers: self.event_offers(event_kind, event.subtype, selection),
            effects: vec![],
        };
        use EventKind::*;
        let (message, effect) = match event_kind {
            Hero(_) => return Err("이 부대에 등록되지 않은 이벤트입니다.".into()),
            Ambush => {
                let fight = id == "fight";
                let view = next.active_event_mut();
                let battle = view.battle.as_ref().unwrap();
                let encounter = battle.index;
                if fight {
                    result.message = format!("{} · 기습에 맞선다", battle.name);
                    result.effects.push(EventEffect::BattleStarted {
                        encounter_id: battle.id,
                    });
                } else {
                    result.message = "기습을 우회했습니다.".into();
                }
                view.stage = EventStage::Resolved;
                view.result = Some(result);
                view.choices.clear();
                let rng = next.event_state_mut().ambush_rng_after_draw.take().unwrap();
                if fight {
                    next.rng = rng;
                    next.event_state_mut().ambush_combat = true;
                    next.start_event_encounter(encounter)?;
                }
                *self = next;
                return Ok(!fight);
            }
            Roulette => {
                if next.rng.index(2) == 0 {
                    result.roulette = Some(RouletteOutcome::Failure);
                    next.event_remove_random()?
                } else {
                    result.roulette = Some(RouletteOutcome::Success);
                    next.event_upgrade_random()?
                }
            }
            LuckyDay => next.event_add_card(selection.card.as_ref().unwrap().kind),
            UnluckyDay => match id {
                "gold" => {
                    let before = next.gold;
                    let n = before.div_ceil(2);
                    next.gold -= n;
                    (
                        format!("{n}골드 손실"),
                        next.event_gold(before, -i64::from(n)),
                    )
                }
                "threshold" => next.event_threshold()?,
                _ => {
                    let before = next.event_state().next_battle_penalty;
                    next.event_state_mut().next_battle_penalty = true;
                    (
                        "다음 전투 초기 마나와 첫 손패 각각 −1".into(),
                        EventEffect::NextBattlePenalty {
                            before,
                            after: true,
                            mana_delta: NEXT_BATTLE_MANA_DELTA,
                            hand_delta: NEXT_BATTLE_HAND_DELTA,
                        },
                    )
                }
            },
            Hidden if id == "leave" => {
                next.resolve_event(result, "계약을 거절하고 떠났습니다.".into());
                *self = next;
                return Ok(false);
            }
            Hidden => match event.subtype.unwrap() {
                HiddenSubtype::HiddenWarehouse => next.event_grant_relic(Rarity::Common)?,
                HiddenSubtype::SuspiciousContract => {
                    let (loss, effect) = next.event_remove_random()?;
                    result.effects.push(effect);
                    let (gain, relic) = next.event_grant_relic(Rarity::Epic)?;
                    (format!("{loss} · {gain}"), relic)
                }
                HiddenSubtype::SecretWeapon => next.event_upgrade_random()?,
                HiddenSubtype::TwistOfFate => next.event_twist_of_fate()?,
            },
            Supplies => next.event_supplies()?,
            Disposal => {
                let card = next.burn_card(selection.card_id.unwrap())?;
                (
                    format!("{} · 무료 소각 완료", selection.label),
                    EventEffect::CardBurn {
                        card: event_card_view(&card),
                    },
                )
            }
            DoubleBurn => {
                let card_id = selection.card_id.unwrap();
                let card = next
                    .deck()
                    .iter()
                    .find(|card| card.id == card_id)
                    .map(event_card_view)
                    .ok_or("덱의 다른 카드를 선택하세요.")?;
                let view = next.active_event_mut();
                let burn = view.burn.as_mut().unwrap();
                burn.selected.push(card);
                burn.remaining -= 1;
                if burn.remaining > 0 {
                    view.choices
                        .iter_mut()
                        .find(|c| c.id == id)
                        .unwrap()
                        .disabled = true;
                    view.description =
                        "한 장을 선택했습니다. 소각할 다른 카드를 선택하세요.".into();
                    *self = next;
                    return Ok(false);
                }
                let cards = burn.selected.clone();
                let mut names = Vec::new();
                for card in cards {
                    next.burn_card(card.id)?;
                    names.push(format!("{} #{}", card.definition.name, card.id));
                    result.effects.push(EventEffect::CardBurn { card });
                }
                next.resolve_event(result, format!("{} 영구 소각 완료", names.join(", ")));
                *self = next;
                return Ok(false);
            }
            RandomBurn => return Err("이미 소각 결과를 확인했습니다.".into()),
            Restaurant => {
                if id == "eat" {
                    result.effects = next.event_clear_hunger()?;
                }
                next.resolve_event(result, "식당을 떠날 준비가 되었습니다.".into());
                *self = next;
                return Ok(false);
            }
        };
        result.effects.push(effect);
        next.resolve_event(result, message);
        *self = next;
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Command;

    #[test]
    fn event_removed_piece_can_revive_at_rest_and_after_boss() {
        let mut game = Game::new("avenger", 37).unwrap();
        game.battle.phase = Phase::Finished;
        let original = game.battle.outcome();
        let (message, _) = game.event_remove_random().unwrap();
        assert!(message.contains("부활 가능"));
        let roster = game.battle.outcome();
        assert_eq!(roster.len(), original.len());
        let removed = roster.iter().find(|p| p.position.is_none()).unwrap();
        let before = original.iter().find(|p| p.id == removed.id).unwrap();
        assert!(!game.battle.is_royal_piece(removed.id));
        assert_eq!(removed.kind, before.kind);
        assert_eq!(removed.origin, before.origin);
        assert_eq!(removed.upgrades, before.upgrades);
        assert_eq!(removed.persistent, before.persistent);
        assert!(!game.event_nonroyals().contains(&removed.id));
        let removed_id = removed.id;

        let mut boss = game.clone();
        boss.finish_boss().unwrap();
        let recovered = boss.battle.outcome();
        assert_eq!(recovered.len(), original.len());
        assert_eq!(
            recovered
                .iter()
                .find(|p| p.id == removed_id)
                .unwrap()
                .position,
            Some(before.origin)
        );

        game.phase = RunPhase::Rest;
        game.current_node = Some(0);
        assert!(
            game.snapshot()
                .rest_options
                .iter()
                .find(|p| p.id == removed_id)
                .unwrap()
                .can_revive
        );
        game.dispatch(Command::RestRevive { id: removed_id })
            .unwrap();
        let revived = game.battle.outcome();
        assert_eq!(revived.len(), original.len());
        assert_eq!(
            revived
                .iter()
                .find(|p| p.id == removed_id)
                .unwrap()
                .position,
            Some(before.origin)
        );
    }
}

pub(crate) mod state;

fn hidden_metadata(subtype: HiddenSubtype) -> (&'static str, &'static str, &'static str) {
    use HiddenSubtype::*;
    match subtype {
                    HiddenWarehouse => ("히든 · 숨겨진 창고","봉인된 창고에서 유물을 발견했습니다.","무작위 유물 획득"),
                    SuspiciousContract => ("히든 · 수상한 계약","위험: 무작위 아군 비로얄 하나를 제거합니다. 휴식이나 보스 격파로 부활할 수 있습니다. 영웅 이상 유물 하나를 얻습니다.","희생을 받아들인다"),
                    SecretWeapon => ("히든 · 비밀 병기","무작위 아군 하나를 한 단계 영구 강화합니다.","강화한다"),
                    TwistOfFate => ("히든 · 운명의 반전","위험: 골드·덱·부대 중 하나가 무작위로 바뀝니다. 골드 25 손실, 카드 영구 제거, 비로얄 기물 제거가 발생할 수 있습니다. 제거된 기물은 부활할 수 있습니다.","운명을 바꾼다"),
    }
}
