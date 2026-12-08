//! Shared card piles and keyword lifecycle. Definitions live in content/cards.
pub use crate::content::cards::{starter_deck, CardDefinition, CardKind};
use crate::content::cards::{CardSelection, SelectionMode};
use crate::content::{Rng, DRAW_PER_TURN, HAND_LIMIT};
use crate::Battle;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Card {
    pub id: u32,
    pub kind: CardKind,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardTurnRule {
    #[default]
    Standard,
    FreshFive,
}
#[derive(Clone, Default)]
pub struct CardCombat {
    pub draw: Vec<Card>,
    pub hand: Vec<Card>,
    pub discard: Vec<Card>,
    pub exhausted: Vec<Card>,
    pub cost_overrides: std::collections::BTreeMap<u32, u32>,
    pub draw_locked: bool,
    pub turn_rule: CardTurnRule,
}
impl CardCombat {
    pub fn effective_definition(&self, card: &Card, legacy_content: bool) -> CardDefinition {
        let mut d = card.kind.definition();
        if let Some(&cost) = self.cost_overrides.get(&card.id) {
            d.cost = cost;
        } else if legacy_content {
            d.cost = d.legacy_cost.unwrap_or(d.cost);
        }
        d
    }
    pub fn start(deck: &[Card], rng: &mut Rng) -> Self {
        Self::start_with_rule(deck, rng, CardTurnRule::Standard)
    }
    pub fn start_with_rule(deck: &[Card], rng: &mut Rng, turn_rule: CardTurnRule) -> Self {
        let mut draw = deck.to_vec();
        rng.shuffle(&mut draw);
        // pop() draws from the end. Stable partition puts innate cards first.
        draw.sort_by_key(|c| c.kind.definition().innate);
        let mut state = Self {
            draw,
            turn_rule,
            ..Self::default()
        };
        state.begin_turn(rng);
        state
    }
    pub fn begin_turn(&mut self, rng: &mut Rng) {
        self.draw_cards(
            match self.turn_rule {
                CardTurnRule::Standard => DRAW_PER_TURN,
                CardTurnRule::FreshFive => 5,
            },
            rng,
        );
    }
    pub fn draw_cards(&mut self, count: usize, rng: &mut Rng) {
        if self.draw_locked {
            return;
        }
        for _ in 0..count {
            if self.hand.len() >= HAND_LIMIT {
                break;
            }
            if self.draw.is_empty() {
                self.draw = std::mem::take(&mut self.discard);
                rng.shuffle(&mut self.draw);
            }
            if let Some(card) = self.draw.pop() {
                self.hand.push(card);
            } else {
                break;
            }
        }
    }
    pub fn end_turn(&mut self) {
        self.draw_locked = false;
        if self.turn_rule == CardTurnRule::FreshFive {
            self.discard.append(&mut self.hand);
            return;
        }
        // Count the original hand, before ethereal cards are exhausted.
        let discard_hand = self.hand.len() >= 5;
        let mut retained = vec![];
        for card in self.hand.drain(..) {
            let d = card.kind.definition();
            if d.ethereal {
                self.exhausted.push(card);
            } else if d.retain || !discard_hand {
                retained.push(card);
            } else {
                self.discard.push(card);
            }
        }
        self.hand = retained;
    }
}

/// Borrow resources from the mode that owns them.
pub(crate) struct CardResources<'a> {
    pub rng: &'a mut Rng,
    pub gold: Option<&'a mut u32>,
    pub ammo: Option<&'a mut u32>,
    pub legacy_content: bool,
    pub legacy_expansion_content: bool,
}

#[derive(Clone, Copy, Default)]
pub struct CardResourceView {
    pub expedition: bool,
    pub gold: Option<u32>,
    pub ammo: Option<u32>,
}

pub struct CardEffectContext<'a> {
    pub rng: &'a mut Rng,
    pub legacy_expansion_content: bool,
    pub resources: CardResourceView,
    pub effects: Vec<CardResourceEffect>,
}

pub enum CardResourceEffect {
    Draw(usize),
    LockDraw,
    GainMana(u32),
    ReduceHandCosts(u32),
    SetHandCosts(u32),
    SpendGold(u32),
    GainAmmo(u32),
}

impl CardResources<'_> {
    fn view(&self) -> CardResourceView {
        CardResourceView {
            expedition: self.gold.is_some(),
            gold: self.gold.as_deref().copied(),
            ammo: self.ammo.as_deref().copied(),
        }
    }

    fn apply(
        &mut self,
        battle: &mut Battle,
        cards: &mut CardCombat,
        effect: CardResourceEffect,
    ) -> Result<(), String> {
        match effect {
            CardResourceEffect::Draw(count) => cards.draw_cards(count, self.rng),
            CardResourceEffect::LockDraw => cards.draw_locked = true,
            CardResourceEffect::GainMana(amount) => {
                let mana = battle.mana().ok_or("마나를 사용하지 않는 전투입니다.")?;
                battle
                    .set_mana(mana.saturating_add(amount))
                    .map_err(crate::game::engine_error)?;
            }
            CardResourceEffect::ReduceHandCosts(amount) => {
                for card in &cards.hand {
                    let cost = cards.effective_definition(card, self.legacy_content).cost;
                    cards
                        .cost_overrides
                        .insert(card.id, cost.saturating_sub(amount));
                }
            }
            CardResourceEffect::SetHandCosts(cost) => {
                for card in &cards.hand {
                    cards.cost_overrides.insert(card.id, cost);
                }
            }
            CardResourceEffect::SpendGold(amount) => {
                let gold = self.gold.as_deref_mut().ok_or("원정 골드가 없습니다.")?;
                *gold = gold.checked_sub(amount).ok_or("골드가 부족합니다.")?;
            }
            CardResourceEffect::GainAmmo(amount) => {
                let ammo = self.ammo.as_deref_mut().ok_or("포탄 자원이 없습니다.")?;
                *ammo = ammo.saturating_add(amount);
            }
        }
        Ok(())
    }
}

fn check_requirement(
    battle: &Battle,
    resources: CardResourceView,
    definition: &CardDefinition,
) -> Result<(), &'static str> {
    if battle.time_stop().is_some() {
        return Err("시간정지 중에는 턴 종료만 할 수 있습니다.");
    }
    if !resources.expedition {
        if let Some(reason) = definition.expedition_only {
            return Err(reason);
        }
    }
    if definition.once_per_turn && battle.card_used_this_turn(definition.kind) {
        return Err("이번 턴에 이미 발동한 카드입니다.");
    }
    (definition.requirement)(battle, resources)
}

pub(crate) fn card_preview(
    battle: &Battle,
    resources: CardResourceView,
    definition: &CardDefinition,
) -> (Vec<crate::PieceId>, Option<&'static str>) {
    if let Err(reason) = check_requirement(battle, resources, definition) {
        return (vec![], Some(reason));
    }
    let targets = (definition.target_candidates)(battle);
    let cost = if definition.cost_per_target { 1 } else { definition.cost };
    let disabled_reason = if !battle.can_afford_mana(cost) {
        Some("마나가 부족합니다.")
    } else if definition.targeted && targets.is_empty() {
        Some("선택 가능한 기물이 없습니다.")
    } else {
        None
    };
    (targets, disabled_reason)
}

#[must_use = "settle the card's turn effects before committing"]
pub(crate) struct CardResolution {
    pub name: &'static str,
    pub cost: u32,
    previous_turn: crate::PlayerId,
    ends_turn: bool,
}

impl CardResolution {
    pub fn finish_turn(self, battle: &mut Battle, cards: &mut CardCombat) -> Result<(), String> {
        let explicit_end = self.ends_turn && battle.phase == crate::Phase::Active;
        if explicit_end {
            battle.end_turn().map_err(crate::game::engine_error)?;
        } else {
            battle
                .finish_forced_turn()
                .map_err(crate::game::engine_error)?;
        }
        if explicit_end || battle.turn != self.previous_turn {
            cards.end_turn();
        }
        Ok(())
    }
}

/// Resolve on staged state so the caller can commit together with its battle aftermath.
pub(crate) fn resolve_selection(
    battle: &mut Battle,
    cards: &mut CardCombat,
    resources: &mut CardResources<'_>,
    id: u32,
    selection: &CardSelection,
) -> Result<CardResolution, String> {
    let index = cards
        .hand
        .iter()
        .position(|card| card.id == id)
        .ok_or("손패에 없는 카드입니다.")?;
    let side = battle.turn;
    let d = cards.effective_definition(&cards.hand[index], resources.legacy_content);
    let resource_view = resources.view();
    check_requirement(battle, resource_view, &d)?;
    validate_selection(battle, selection, &d)?;
    let cost = d.selected_cost(selection)?;
    if !battle.can_afford_mana(cost) {
        return Err("마나가 부족합니다.".into());
    }

    // Free the hand slot before the effect. The played card enters its pile
    // after direct draw and hand discounts have finished.
    let card = cards.hand.remove(index);
    cards.cost_overrides.remove(&id);
    if let Some(target) = selection.target {
        battle.prepare_card_target(target);
    }
    let mut context = CardEffectContext {
        rng: resources.rng,
        legacy_expansion_content: resources.legacy_expansion_content,
        resources: resource_view,
        effects: vec![],
    };
    let origin = crate::battle::CaptureOrigin::from_owner(crate::CaptureCause::Ability, side);
    battle.with_capture_origin(origin, |battle| (d.effect)(battle, selection, &mut context))?;
    if d.once_per_turn {
        battle.mark_card_used_this_turn(d.kind);
    }

    battle.spend_mana(cost).map_err(crate::game::engine_error)?;
    for effect in context.effects {
        resources.apply(battle, cards, effect)?;
    }
    if d.exhaust {
        cards.exhausted.push(card);
    } else {
        cards.discard.push(card);
    }

    Ok(CardResolution {
        name: d.name,
        cost,
        previous_turn: side,
        ends_turn: d.ends_turn,
    })
}

fn validate_selection(
    battle: &Battle,
    selection: &CardSelection,
    d: &CardDefinition,
) -> Result<(), String> {
    match d.selection_mode {
        SelectionMode::None
            if selection.target.is_some()
                || !selection.targets.is_empty()
                || !selection.upgrades.is_empty() =>
        {
            return Err("이 카드는 대상을 선택하지 않습니다.".into());
        }
        SelectionMode::Single
            if !selection.targets.is_empty() || !selection.upgrades.is_empty() =>
        {
            return Err("기물 하나만 선택하세요.".into());
        }
        SelectionMode::Multiple if selection.target.is_some() || !selection.upgrades.is_empty() => {
            return Err("복수 기물 선택이 올바르지 않습니다.".into());
        }
        SelectionMode::Upgrade if selection.target.is_some() || !selection.targets.is_empty() => {
            return Err("강화 경로 선택이 올바르지 않습니다.".into());
        }
        _ => {}
    }
    match (d.requires_name, selection.name.as_ref()) {
        (true, None) => return Err("기물 이름을 선택하세요.".into()),
        (false, Some(_)) => return Err("이 카드는 기물 이름을 선택하지 않습니다.".into()),
        _ => {}
    }
    if d.targeted {
        let targets = (d.target_candidates)(battle);
        let valid = match d.selection_mode {
            SelectionMode::Single => {
                targets.contains(&selection.target.ok_or("대상을 선택하세요.")?)
            }
            SelectionMode::Multiple => selection.targets.iter().all(|id| targets.contains(id)),
            SelectionMode::Upgrade => selection
                .upgrades
                .iter()
                .all(|(id, _)| targets.contains(id)),
            SelectionMode::None => true,
        };
        if !valid {
            return Err("조건을 충족하는 대상을 선택하세요.".into());
        }
    }
    Ok(())
}
