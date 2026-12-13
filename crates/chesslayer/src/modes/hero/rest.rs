use super::rewards;
use super::services::{draw_recruit_offers, piece_shop_and_revive_cost, place_recruit, revive};
use crate::game::nodes::{NodeDefinition, NodeTransition, RestState};
use crate::save::{ModeRestSave, RestoreContext, SaveError};
use std::sync::Arc;
use crate::game::{Command, Game, RunPhase, Snapshot};
use crate::{square, Phase, PieceId, PieceType};
use serde_json::{json, Value};

pub(crate) const REST_RECRUIT_SKIP_GOLD: u32 = 10;

#[derive(Clone, Default)]
pub(crate) struct HeroRestState {
    pub(crate) recruit_offers: Vec<PieceType>,
    pub(crate) recruit_done: bool,
    pub(crate) recruit_skipped: bool,
    pub(crate) recruited_kind: Option<PieceType>,
}

static EMPTY_REST: HeroRestState = HeroRestState {
    recruit_offers: Vec::new(),
    recruit_done: false,
    recruit_skipped: false,
    recruited_kind: None,
};

impl Game {
    fn hero_rest_state(&self) -> &HeroRestState {
        self.rest_state::<HeroRestState>().unwrap_or(&EMPTY_REST)
    }
}

pub(super) struct HeroRestNode;

impl NodeDefinition for HeroRestNode {
    fn on_enter(
        &self,
        game: &mut Game,
        _spec: Option<&crate::game::NodeSpec>,
    ) -> Result<NodeTransition, String> {
        game.phase = RunPhase::Rest;
        let offers = draw_recruit_offers(game);
        game.set_rest_state(HeroRestState {
            recruit_offers: offers,
            recruit_done: false,
            recruit_skipped: false,
            recruited_kind: None,
        });
        game.log("휴식 공간 · 시작 기물 영입, 사망 기물 부활, 기물 강화를 자유롭게 진행하세요.");
        Ok(NodeTransition::Stay)
    }

    fn on_exit(&self, game: &mut Game, _reason: crate::game::nodes::NodeExit) {
        game.clear_rest_state();
    }

    fn export_rest_state(&self, state: Option<&RestState>) -> ModeRestSave {
        let state = state.map_or(&EMPTY_REST, |state| {
            state.downcast_ref::<HeroRestState>().expect("hero rest state")
        });
        ModeRestSave(state.export_state())
    }

    fn restore_rest_state(
        &self,
        save: ModeRestSave,
        ctx: &RestoreContext,
    ) -> Result<Option<Arc<RestState>>, SaveError> {
        Ok(Some(Arc::new(HeroRestState::restore_state(save.0, ctx)?)))
    }

    fn available_actions(&self, game: &Game, view: &Snapshot) -> Vec<&'static str> {
        let mut actions = vec!["rest_skip"];
        if view.rest_options.iter().any(|piece| {
            piece.can_revive
                && piece_shop_and_revive_cost(game, piece.kind)
                    .is_some_and(|(_, cost)| game.gold >= cost)
        }) {
            actions.push("rest_revive");
        }
        actions
    }

    fn dispatch(&self, game: &mut Game, command: Command) -> Result<NodeTransition, String> {
        match command {
            Command::RestRevive { id } => {
                revive(game, id, None)?;
                Ok(NodeTransition::Stay)
            }
            Command::RestSkip => {
                if game.phase != RunPhase::Rest {
                    return Err("휴식 중이 아닙니다.".into());
                }
                Ok(NodeTransition::CompleteWithLog("휴식을 마쳤습니다."))
            }
            _ => Err("이 부대의 휴식 공간에서는 실행할 수 없는 행동입니다.".into()),
        }
    }
}

pub(super) fn clear_dead_slot(game: &mut Game, piece_id: PieceId) -> Result<(), String> {
    if game.phase != RunPhase::Rest || game.battle.phase != Phase::Finished {
        return Err("휴식 공간에서만 자리를 비울 수 있습니다.".into());
    }
    if game.battle.is_royal_piece(piece_id) {
        return Err("로얄 기물은 제거할 수 없습니다.".into());
    }
    let roster = game.battle.outcome();
    let piece = roster
        .iter()
        .find(|piece| piece.id == piece_id)
        .ok_or("제거할 기물이 없습니다.")?;
    if piece.position.is_some() {
        return Err("사망한 기물의 자리만 비울 수 있습니다.".into());
    }
    game.battle.combat_events.clear();
    let removed = game.remove_roster_piece(piece_id)?;
    let name = game.battle.piece_name(removed.kind);
    game.log(format!("휴식 자리 비우기 · {name} ({})", square(removed.origin)));
    Ok(())
}

pub(super) fn recruit_starter(
    game: &mut Game,
    offer_index: usize,
    cell: usize,
    replace_id: Option<PieceId>,
) -> Result<(), String> {
    if game.phase != RunPhase::Rest || game.battle.phase != Phase::Finished {
        return Err("휴식 공간에서만 시작 기물을 영입할 수 있습니다.".into());
    }
    if game.hero_rest_state().recruit_done {
        return Err("이번 휴식의 시작 기물 영입은 이미 완료했습니다.".into());
    }
    let kind = *game
        .hero_rest_state()
        .recruit_offers
        .get(offer_index)
        .ok_or("유효한 시작 기물 후보를 선택하세요.")?;
    place_recruit(game, kind, cell, replace_id)?;
    let mut state = game.hero_rest_state().clone();
    state.recruit_done = true;
    state.recruited_kind = Some(kind);
    game.set_rest_state(state);
    let name = game.battle.piece_name(kind);
    game.log(format!(
        "휴식 영입 · {name} ({})",
        square(crate::battle_position(cell).unwrap())
    ));
    Ok(())
}

pub(super) fn skip_recruit(game: &mut Game) -> Result<(), String> {
    if game.phase != RunPhase::Rest || game.battle.phase != Phase::Finished {
        return Err("휴식 공간에서만 영입을 스킵할 수 있습니다.".into());
    }
    if game.hero_rest_state().recruit_done {
        return Err("이번 휴식의 시작 기물 영입은 이미 완료했습니다.".into());
    }
    if game.free_recruit_origin().is_some() {
        return Err("부대 슬롯이 가득 찬 경우에만 영입을 스킵하고 금화를 받을 수 있습니다.".into());
    }
    game.battle.combat_events.clear();
    game.gold = game.gold.saturating_add(REST_RECRUIT_SKIP_GOLD);
    let mut state = game.hero_rest_state().clone();
    state.recruit_done = true;
    state.recruit_skipped = true;
    game.set_rest_state(state);
    game.log(format!("휴식 영입 스킵 · 금화 {REST_RECRUIT_SKIP_GOLD} 획득"));
    Ok(())
}

pub(super) fn view(game: &Game) -> Value {
    let mut value = super::growth::view(game);
    let catalog = game.mode_definition().piece_catalog();
    let rest_state = game.hero_rest_state();
    let recruit_offers: Vec<_> = rest_state
        .recruit_offers
        .iter()
        .enumerate()
        .filter_map(|(index, &kind)| {
            let def = catalog.definition(kind)?;
            Some(json!({
                "index": index,
                "kind": kind,
                "key": def.key,
                "name": def.name,
                "description": def.description,
            }))
        })
        .collect();
    let revive_costs: Vec<_> = game
        .battle
        .outcome()
        .iter()
        .filter(|piece| piece.position.is_none() && piece.id != game.battle.king_id)
        .filter_map(|piece| {
            let (shop_price, revive_cost) = piece_shop_and_revive_cost(game, piece.kind)?;
            Some(json!({
                "piece_id": piece.id,
                "shop_price": shop_price,
                "revive_cost": revive_cost,
            }))
        })
        .collect();
    let rest_hub = json!({
        "recruit_done": rest_state.recruit_done,
        "recruit_skipped": rest_state.recruit_skipped,
        "recruited_kind": rest_state.recruited_kind,
        "has_free_slot": game.free_recruit_origin().is_some(),
        "skip_gold": REST_RECRUIT_SKIP_GOLD,
        "recruit_offers": recruit_offers,
        "recruit_placements": rewards::placements(game),
        "revive_costs": revive_costs,
        "enhancement_stones_total": super::growth::total_stone_count(game),
    });
    if let Some(map) = value.as_object_mut() {
        map.insert("rest_hub".into(), rest_hub);
    }
    value
}

pub(crate) mod state;
