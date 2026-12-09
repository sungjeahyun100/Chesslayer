//! Seeded, eligibility-filtered expedition events. Choice execution is transactional.
use super::*;
use crate::content::cards::Rarity;
use crate::modes::avenger::content::encounters;
use crate::modes::avenger::{expansion_upgrade_allowed, floors, AMBUSH_CARD_OFFERS, AMBUSH_CARD_RARITY, AMBUSH_GOLD};

mod view;
pub use view::*;
use view::{event_card_view, event_relic_view};

pub(super) const NEXT_BATTLE_MANA_PENALTY: u32 = 1;
pub(super) const NEXT_BATTLE_HAND_PENALTY: usize = 1;
const NEXT_BATTLE_MANA_DELTA: i32 = -(NEXT_BATTLE_MANA_PENALTY as i32);
const NEXT_BATTLE_HAND_DELTA: i32 = -(NEXT_BATTLE_HAND_PENALTY as i32);
const FATE_GOLD_LOSS: i64 = -25;
const FATE_GOLD_GAIN: i64 = 50;
const FATE_ROSTER_FALLBACK: i64 = 25;
const SUPPLIES_GOLD: i64 = 30;

#[derive(Clone, Default)]
pub(crate) struct EventState {
    pub active: Option<EventView>,
    pub last: Option<EventKind>,
    pub ambushed: bool,
    pub ambush_combat: bool,
    pub next_battle_penalty: bool,
    instance_id: u32,
    ambush_rng_after_draw: Option<Rng>,
}

fn choice(id: impl ToString, label: impl ToString, enabled: bool) -> EventChoiceView {
    EventChoiceView {
        id: id.to_string(),
        label: label.to_string(),
        disabled: !enabled,
        card: None,
        card_id: None,
        offers: vec![],
    }
}

fn burn_choice(card: &Card, label: String) -> EventChoiceView {
    EventChoiceView {
        card: Some(card.kind.definition()),
        card_id: Some(card.id),
        ..choice(card.id, label, true)
    }
}

fn continue_choice() -> EventChoiceView {
    choice("continue", "원정 경로로 돌아가기", true)
}

impl Game {
    fn event_nonroyals(&self) -> Vec<PieceId> {
        self.battle
            .player_pieces()
            .iter()
            .filter(|p| p.position.is_some() && !self.battle.is_royal_piece(p.id))
            .map(|p| p.id)
            .collect()
    }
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
        let catalog = self.definition.piece_catalog();
        let tree = self.definition.upgrades();
        roster
            .iter()
            .filter(|p| p.position.is_some())
            .filter_map(|p| {
                let options: Vec<_> = tree.edges_from(p.kind)
                    .filter(|edge| {
                        expansion_upgrade_allowed(edge.to, self.legacy_expansion_content)
                            && tree.has_requirements(catalog, roster, edge)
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
            if !self.legacy_content {
                pool.extend([RandomBurn, DoubleBurn]);
            }
        }
        if !self.nodes.event.ambushed
            && self
                .card_pool()
                .iter()
                .any(|k| k.definition().rarity >= AMBUSH_CARD_RARITY)
        {
            pool.push(Ambush);
        }
        pool.retain(|k| {
            Some(*k) != self.nodes.event.last
                && (*k != UnluckyDay
                    || !self.threshold_candidates().is_empty()
                    || self.gold > 0
                    || !self.nodes.event.next_battle_penalty)
        });
        let kind = pool[self.rng.index(pool.len())];
        self.enter_event(kind);
    }

    pub(crate) fn enter_debug_event(&mut self, kind: EventKind) -> Result<(), String> {
        match kind {
            EventKind::Roulette if self.event_nonroyals().is_empty() || self.event_upgrades().is_empty() =>
                return Err("룰렛에는 희생 가능한 기물과 강화 후보가 필요합니다.".into()),
            EventKind::Disposal | EventKind::DoubleBurn if self.deck().is_empty() =>
                return Err("소각할 카드가 필요합니다.".into()),
            EventKind::UnluckyDay if self.gold == 0 && self.threshold_candidates().is_empty() && self.nodes.event.next_battle_penalty =>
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
        self.clear_event();
        self.nodes.event.instance_id += 1;
        self.nodes.event.last = Some(kind);
        self.phase = RunPhase::Event;
        let mut subtype = None;
        let mut entry_draw = None;
        let mut battle = None;
        let mut burn = None;
        let (title, description, grade, choices) = match kind {
            Ambush => {
                self.nodes.event.ambushed = true;
                let mut rng = self.rng.clone();
                let index = if self.mode == RunMode::Campaign {
                    floors::ambush_encounter(self.campaign_route, self.floor, &mut rng)
                } else {
                    encounters::VANGUARD_BOSS
                };
                // Reserve the selected encounter immediately. Commit the RNG advance
                // only on fight, at the same point as in existing command histories.
                self.nodes.event.ambush_rng_after_draw = Some(rng);
                battle = self.definition.encounter(index).map(EventBattleView::from);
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
                let kinds: Vec<_> = if self.legacy_content {
                    (0..15).map(|_| candidates[self.rng.index(candidates.len())]).collect()
                } else {
                    candidates.sort_unstable();
                    candidates.dedup();
                    let mut shuffled = candidates.clone();
                    self.rng.shuffle(&mut shuffled);
                    shuffled.into_iter().take(15).collect()
                };
                let selected: Vec<_> = kinds.into_iter().map(CardKind::definition).collect();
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
                        !self.nodes.event.next_battle_penalty,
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
                let (title, desc, label) = match selected {
                    HiddenWarehouse => ("히든 · 숨겨진 창고","봉인된 창고에서 유물을 발견했습니다.","무작위 유물 획득"),
                    SuspiciousContract => ("히든 · 수상한 계약","위험: 무작위 아군 비로얄 하나를 제거합니다. 휴식이나 보스 격파로 부활할 수 있습니다. 영웅 이상 유물 하나를 얻습니다.","희생을 받아들인다"),
                    SecretWeapon => ("히든 · 비밀 병기","무작위 아군 하나를 한 단계 영구 강화합니다.","강화한다"),
                    TwistOfFate => ("히든 · 운명의 반전","위험: 골드·덱·부대 중 하나가 무작위로 바뀝니다. 골드 25 손실, 카드 영구 제거, 비로얄 기물 제거가 발생할 수 있습니다. 제거된 기물은 부활할 수 있습니다.","운명을 바꾼다"),
                };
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
            instance_id: self.nodes.event.instance_id,
            kind,
            subtype,
            stage: EventStage::Choosing,
            title: title.into(),
            description: description.into(),
            grade,
            choices,
            entry_draw,
            burn,
            battle,
            result: None,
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
        self.nodes.event.active = Some(event);
    }

    pub(super) fn clear_event(&mut self) {
        self.nodes.event.active = None;
        self.nodes.event.ambush_rng_after_draw = None;
    }

    pub(super) fn complete_event(&mut self) {
        if let Some(event) = &mut self.nodes.event.active {
            event.stage = EventStage::Completed;
            event.choices.clear();
        }
    }

    fn event_remove_random(&mut self) -> Result<(String, EventEffect), String> {
        let ids = self.event_nonroyals();
        if ids.is_empty() {
            return Err("희생할 비로얄이 없습니다.".into());
        }
        let id = ids[self.rng.index(ids.len())];
        let mut roster = self.battle.outcome();
        let piece = roster.iter_mut().find(|p| p.id == id).unwrap();
        let before = EventPiece::with_catalog(piece, self.battle.piece_catalog());
        piece.position = None;
        piece.moved = false;
        let after = EventPiece::with_catalog(piece, self.battle.piece_catalog());
        self.battle
            .replace_roster_at_rest(roster)
            .map_err(engine_error)?;
        Ok((
            format!(
                "{} 제거 · 휴식이나 보스 격파로 부활 가능",
                before.definition.name
            ),
            EventEffect::PieceLoss { before, after },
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

    pub(in crate::game) fn resolve_event_choice(
        &mut self,
        id: &str,
        instance_id: Option<u32>,
    ) -> Result<bool, String> {
        if self.phase != RunPhase::Event {
            return Err("이벤트 중이 아닙니다.".into());
        }
        let event = self
            .nodes.event
            .active
            .as_ref()
            .ok_or("이벤트가 없습니다.")?;
        if instance_id.is_some_and(|id| event.instance_id != id) {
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
            Ambush => {
                let fight = id == "fight";
                let view = next.nodes.event.active.as_mut().unwrap();
                let battle = view.battle.as_ref().unwrap();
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
                let rng = next.nodes.event.ambush_rng_after_draw.take().unwrap();
                if fight {
                    next.rng = rng;
                    next.nodes.event.ambush_combat = true;
                    next.map.nodes[next.current_node.unwrap()].encounter = Some(battle.index);
                    next.start_battle()?;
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
                    let before = next.nodes.event.next_battle_penalty;
                    next.nodes.event.next_battle_penalty = true;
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
                let view = next.nodes.event.active.as_mut().unwrap();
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

    fn resolve_event(&mut self, mut result: EventResult, message: String) {
        self.log(message.clone());
        result.message = message;
        let view = self.nodes.event.active.as_mut().unwrap();
        view.stage = EventStage::Resolved;
        view.result = Some(result);
        view.choices = vec![continue_choice()];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
