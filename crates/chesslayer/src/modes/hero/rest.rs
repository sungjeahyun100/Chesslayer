use super::rewards;
use crate::content::pieces::{PieceCatalog, BISHOP, KING, KNIGHT, PAWN, QUEEN, ROOK};
use crate::content::Rng;
use crate::game::economy::{get_piece_price, get_revive_cost};
use crate::game::nodes::{standard_rest_node, NodeDefinition, NodeTransition};
use crate::game::{engine_error, Command, Game, RunPhase, Snapshot};
use crate::{square, Phase, PieceId, PieceType};
use serde_json::{json, Value};

pub(crate) const REST_STARTER_POOL: &[PieceType] = &[PAWN, KNIGHT, BISHOP, ROOK, QUEEN, KING];
pub(crate) const REST_RECRUIT_OFFERS: usize = 3;
pub(crate) const REST_RECRUIT_SKIP_GOLD: u32 = 10;

#[derive(Clone, Default)]
pub(crate) struct HeroRestState {
    pub(crate) recruit_offers: Vec<PieceType>,
    pub(crate) recruit_done: bool,
    pub(crate) recruit_skipped: bool,
    pub(crate) recruited_kind: Option<PieceType>,
}

impl HeroRestState {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
}

pub(crate) fn starter_pool(catalog: &PieceCatalog) -> Vec<PieceType> {
    REST_STARTER_POOL
        .iter()
        .copied()
        .filter(|&kind| {
            catalog.definition(kind).is_some()
                && !catalog.is_monster_only(kind)
                && !catalog.has_boss_rules(kind)
        })
        .collect()
}

fn draw_recruit_offers(game: &Game) -> Vec<PieceType> {
    let mut pool = starter_pool(game.mode_definition().piece_catalog());
    let base_seed = game.rng.clone().index(u32::MAX as usize) as u32;
    let node = game.current_node.unwrap_or(0) as u32;
    let visit = game.path.len() as u32;
    let seed = base_seed
        ^ game.floor.wrapping_mul(0x9e37_79b9)
        ^ visit.wrapping_mul(0x85eb_ca6b)
        ^ node.wrapping_mul(0xc2b2_ae35);
    Rng::new(seed).shuffle(&mut pool);
    pool.truncate(REST_RECRUIT_OFFERS);
    pool
}

pub(crate) fn piece_shop_and_revive_cost(game: &Game, kind: PieceType) -> Option<(u32, u32)> {
    let pricing = game.piece_pricing(kind)?;
    Some((get_piece_price(pricing), get_revive_cost(pricing)))
}

pub(super) struct HeroRestNode;

impl NodeDefinition for HeroRestNode {
    fn on_enter(
        &self,
        game: &mut Game,
        spec: Option<&crate::game::NodeSpec>,
    ) -> Result<NodeTransition, String> {
        if game.legacy_hero_economy {
            return standard_rest_node().on_enter(game, spec);
        }
        game.phase = RunPhase::Rest;
        let offers = draw_recruit_offers(game);
        *game.hero_rest_state_mut() = HeroRestState {
            recruit_offers: offers,
            recruit_done: false,
            recruit_skipped: false,
            recruited_kind: None,
        };
        game.log("휴식 공간 · 시작 기물 영입, 사망 기물 부활, 기물 강화를 자유롭게 진행하세요.");
        Ok(NodeTransition::Stay)
    }

    fn on_exit(&self, game: &mut Game, _reason: crate::game::nodes::NodeExit) {
        game.hero_rest_state_mut().clear();
    }

    fn snapshot(&self, game: &Game, view: &mut Snapshot) {
        if game.legacy_hero_economy {
            standard_rest_node().snapshot(game, view);
        }
    }

    fn available_actions(&self, game: &Game, view: &Snapshot) -> Vec<&'static str> {
        if game.legacy_hero_economy {
            return standard_rest_node().available_actions(game, view);
        }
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
        if game.legacy_hero_economy {
            return standard_rest_node().dispatch(game, command);
        }
        match command {
            Command::RestRevive { id } => {
                revive_piece(game, id)?;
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

pub(super) fn revive_piece(game: &mut Game, id: PieceId) -> Result<(), String> {
    if game.phase != RunPhase::Rest || game.battle.phase != Phase::Finished {
        return Err("휴식 공간에서만 부활할 수 있습니다.".into());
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
    let kind = roster
        .iter()
        .find(|p| p.id == id && p.position.is_none() && p.id != game.battle.king_id)
        .map(|p| p.kind)
        .ok_or("사망한 아군 기물을 선택하세요.")?;
    let (_, cost) = piece_shop_and_revive_cost(game, kind).ok_or("등록되지 않은 기물입니다.")?;
    if game.gold < cost {
        return Err(format!("금화가 부족합니다. (필요: {cost}G)"));
    }
    let piece = roster
        .iter_mut()
        .find(|p| p.id == id && p.position.is_none() && p.id != game.battle.king_id)
        .expect("dead non-king piece checked above");
    piece.position = Some(origin);
    piece.moved = false;
    let name = game.battle.piece_name(kind);
    game.battle
        .replace_roster_at_rest(roster)
        .map_err(engine_error)?;
    game.gold -= cost;
    game.log(format!(
        "휴식 부활 · {name} ({}) · 금화 {cost}",
        square(origin)
    ));
    Ok(())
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
    let origin = crate::battle_position(cell).ok_or("보드 밖의 칸입니다.")?;
    if !rewards::placements(game)
        .iter()
        .any(|placement| placement.cell == cell && placement.replace_id == replace_id)
    {
        return Err("영입 기물을 둘 수 없는 칸입니다.".into());
    }
    game.battle.combat_events.clear();
    game.recruit_piece(kind, origin, replace_id)?;
    let state = game.hero_rest_state_mut();
    state.recruit_done = true;
    state.recruited_kind = Some(kind);
    let name = game.battle.piece_name(kind);
    game.log(format!("휴식 영입 · {name} ({})", square(origin)));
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
    let state = game.hero_rest_state_mut();
    state.recruit_done = true;
    state.recruit_skipped = true;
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
