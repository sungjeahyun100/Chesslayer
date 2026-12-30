use super::super::growth::{self, total_stone_count};
use super::super::roster::{
    draw_recruit_offers, piece_shop_and_revive_cost, place_recruit, recruit_placements, revive,
    RecruitPlacement,
};
use super::*;

pub(crate) const REST_RECRUIT_SKIP_GOLD: u32 = 10;

#[derive(Clone, Default)]
pub(crate) struct RestVisitState {
    pub(crate) recruit_offers: Vec<PieceType>,
    pub(crate) recruit_done: bool,
    pub(crate) recruit_skipped: bool,
    pub(crate) recruited_kind: Option<PieceType>,
    pub(crate) revive_done: bool,
    pub(crate) evolve_done: bool,
}

impl RestVisitState {
    pub(crate) fn ensure_can_evolve(&self) -> Result<(), String> {
        if self.evolve_done {
            return Err("이번 휴식의 기물 강화는 이미 완료했습니다.".into());
        }
        Ok(())
    }
}

static EMPTY_REST: RestVisitState = RestVisitState {
    recruit_offers: Vec::new(),
    recruit_done: false,
    recruit_skipped: false,
    recruited_kind: None,
    revive_done: false,
    evolve_done: false,
};

#[derive(Clone, Serialize)]
pub struct RestStarterOfferView {
    pub index: usize,
    pub kind: PieceType,
    pub key: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

#[derive(Clone, Serialize)]
pub struct RestReviveCostView {
    pub piece_id: PieceId,
    pub shop_price: u32,
    pub revive_cost: u32,
}

#[derive(Clone, Serialize)]
pub struct RestHubView {
    pub recruit_done: bool,
    pub recruit_skipped: bool,
    pub recruited_kind: Option<PieceType>,
    pub revive_done: bool,
    pub evolve_done: bool,
    pub has_free_slot: bool,
    pub skip_gold: u32,
    pub recruit_offers: Vec<RestStarterOfferView>,
    pub recruit_placements: Vec<RecruitPlacement>,
    pub revive_costs: Vec<RestReviveCostView>,
    pub enhancement_stones_total: u32,
}

impl Game {
    pub(crate) fn rest_state(&self) -> &RestVisitState {
        self.nodes.rest.as_ref().unwrap_or(&EMPTY_REST)
    }

    pub(crate) fn rest_hub_view(&self) -> Option<RestHubView> {
        if self.phase != RunPhase::Rest {
            return None;
        }
        let catalog = pieces::registry();
        let rest_state = self.rest_state();
        let recruit_offers = rest_state
            .recruit_offers
            .iter()
            .enumerate()
            .filter_map(|(index, &kind)| {
                let def = catalog.definition(kind)?;
                Some(RestStarterOfferView {
                    index,
                    kind,
                    key: def.key,
                    name: def.name,
                    description: def.description,
                })
            })
            .collect();
        let revive_costs = self
            .battle
            .outcome()
            .iter()
            .filter(|piece| piece.position.is_none() && piece.id != self.battle.king_id)
            .filter_map(|piece| {
                let (shop_price, revive_cost) = piece_shop_and_revive_cost(self, piece.kind)?;
                Some(RestReviveCostView {
                    piece_id: piece.id,
                    shop_price,
                    revive_cost,
                })
            })
            .collect();
        Some(RestHubView {
            recruit_done: rest_state.recruit_done,
            recruit_skipped: rest_state.recruit_skipped,
            recruited_kind: rest_state.recruited_kind,
            revive_done: rest_state.revive_done,
            evolve_done: rest_state.evolve_done,
            has_free_slot: self.free_recruit_origin().is_some(),
            skip_gold: REST_RECRUIT_SKIP_GOLD,
            recruit_offers,
            recruit_placements: recruit_placements(self),
            revive_costs,
            enhancement_stones_total: total_stone_count(self),
        })
    }
}

pub(super) struct RestNode;

impl NodeDefinition for RestNode {
    fn on_enter(
        &self,
        game: &mut Game,
        _spec: Option<&NodeSpec>,
    ) -> Result<NodeTransition, String> {
        game.phase = RunPhase::Rest;
        let offers = draw_recruit_offers(game);
        game.nodes.rest = Some(RestVisitState {
            recruit_offers: offers,
            ..RestVisitState::default()
        });
        game.log("휴식 공간 · 기물 영입, 사망 기물 부활, 기물 강화를 각각 한 번씩 할 수 있습니다.");
        Ok(NodeTransition::Stay)
    }

    fn on_exit(&self, game: &mut Game, _reason: NodeExit) {
        game.nodes.rest = None;
    }

    fn available_actions(&self, game: &Game, view: &Snapshot) -> Vec<&'static str> {
        let mut actions = vec!["rest_skip"];
        if !game.rest_state().revive_done
            && view.rest_options.iter().any(|piece| {
                piece.can_revive
                    && piece_shop_and_revive_cost(game, piece.kind)
                        .is_some_and(|(_, cost)| game.gold >= cost)
            })
        {
            actions.push("rest_revive");
        }
        if !game.rest_state().recruit_done {
            actions.push("rest_recruit");
            if game.free_recruit_origin().is_none() {
                actions.push("rest_skip_recruit");
            }
        }
        if view
            .rest_options
            .iter()
            .any(|piece| piece.dead && piece.id != game.battle.king_id)
        {
            actions.push("rest_clear_slot");
        }
        actions
    }

    fn dispatch(&self, game: &mut Game, command: Command) -> Result<NodeTransition, String> {
        match command {
            Command::RestRevive { id } => {
                if game.rest_state().revive_done {
                    return Err("이번 휴식의 기물 부활은 이미 완료했습니다.".into());
                }
                revive(game, id, None)?;
                let mut state = game.rest_state().clone();
                state.revive_done = true;
                game.nodes.rest = Some(state);
                Ok(NodeTransition::Stay)
            }
            Command::RestRecruit { .. } | Command::RestSkipRecruit
                if game.rest_state().recruit_done =>
            {
                Err("이번 휴식의 시작 기물 영입은 이미 완료했습니다.".into())
            }
            Command::RestRecruit {
                offer_index,
                cell,
                replace_id,
            } => {
                recruit_starter(game, offer_index, cell, replace_id)?;
                Ok(NodeTransition::Stay)
            }
            Command::RestSkipRecruit => {
                skip_recruit(game)?;
                Ok(NodeTransition::Stay)
            }
            Command::RestClearSlot { piece_id } => {
                clear_dead_slot(game, piece_id)?;
                Ok(NodeTransition::Stay)
            }
            Command::Evolve {
                piece_id,
                target,
                stone,
                count,
            } => {
                game.rest_state().ensure_can_evolve()?;
                growth::evolve(game, piece_id, target, stone, count)?;
                let mut state = game.rest_state().clone();
                state.evolve_done = true;
                game.nodes.rest = Some(state);
                Ok(NodeTransition::Stay)
            }
            Command::RestSkip => {
                if game.phase != RunPhase::Rest {
                    return Err("휴식 중이 아닙니다.".into());
                }
                Ok(NodeTransition::CompleteWithLog("휴식을 마쳤습니다."))
            }
            _ => Err("휴식 공간에서는 실행할 수 없는 행동입니다.".into()),
        }
    }
}

pub(crate) fn clear_dead_slot(game: &mut Game, piece_id: PieceId) -> Result<(), String> {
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

fn recruit_starter(
    game: &mut Game,
    offer_index: usize,
    cell: usize,
    replace_id: Option<PieceId>,
) -> Result<(), String> {
    if game.phase != RunPhase::Rest || game.battle.phase != Phase::Finished {
        return Err("휴식 공간에서만 시작 기물을 영입할 수 있습니다.".into());
    }
    let kind = *game
        .rest_state()
        .recruit_offers
        .get(offer_index)
        .ok_or("유효한 시작 기물 후보를 선택하세요.")?;
    place_recruit(game, kind, cell, replace_id, RecruitmentSource::Rest)?;
    let mut state = game.rest_state().clone();
    state.recruit_done = true;
    state.recruited_kind = Some(kind);
    game.nodes.rest = Some(state);
    let name = game.battle.piece_name(kind);
    game.log(format!(
        "휴식 영입 · {name} ({})",
        square(crate::battle_position(cell).unwrap())
    ));
    Ok(())
}

fn skip_recruit(game: &mut Game) -> Result<(), String> {
    if game.phase != RunPhase::Rest || game.battle.phase != Phase::Finished {
        return Err("휴식 공간에서만 영입을 스킵할 수 있습니다.".into());
    }
    if game.free_recruit_origin().is_some() {
        return Err("아군 진형이 가득 찬 경우에만 영입을 스킵하고 금화를 받을 수 있습니다.".into());
    }
    game.battle.combat_events.clear();
    game.gold = game.gold.saturating_add(REST_RECRUIT_SKIP_GOLD);
    let mut state = game.rest_state().clone();
    state.recruit_done = true;
    state.recruit_skipped = true;
    game.nodes.rest = Some(state);
    game.log(format!("휴식 영입 스킵 · 금화 {REST_RECRUIT_SKIP_GOLD} 획득"));
    Ok(())
}

pub(crate) mod state;
