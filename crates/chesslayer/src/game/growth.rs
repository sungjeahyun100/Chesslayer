//! Evolution stones, piece evolution, and experience extraction.
use super::economy::{
    EXTRACTION, IMPERFECT_EVOLUTION, IMPERFECT_EXTRACTION, PERFECT_EVOLUTION, PHILOSOPHERS,
};
use super::{engine_error, Game, ItemDefinition, ItemTarget, RunPhase};
use crate::content::{pieces, upgrades};
use crate::{Phase, PieceId, PieceType, PlayerPiece};
use serde::{Deserialize, Serialize};

const CONVERSION_COST: u32 = 4;
const CONVERSION_OUTPUT: u32 = 1;
const IMPERFECT_REFUND: u32 = 3;
const PERFECT_REFUND: u32 = 1;
const STONE_PHASES: &[RunPhase] = &[RunPhase::Rest, RunPhase::Map, RunPhase::Event];
const ALL_STONE_IDS: &[&str] = &[
    IMPERFECT_EVOLUTION,
    PERFECT_EVOLUTION,
    PHILOSOPHERS,
    IMPERFECT_EXTRACTION,
    EXTRACTION,
];

fn stone_phase_active(game: &Game) -> bool {
    (game.phase == RunPhase::Rest || super::nodes::event::can_use_enhance_service(game))
        && game.battle.phase == Phase::Finished
}

pub(crate) fn total_stone_count(game: &Game) -> u32 {
    ALL_STONE_IDS
        .iter()
        .fold(0u32, |acc, id| acc.saturating_add(game.inventory().quantity(id)))
}

pub(crate) const ITEMS: &[ItemDefinition] = &[
    ItemDefinition {
        id: IMPERFECT_EVOLUTION,
        name: "불완전한 진화석",
        description: "1개 50%, 2개 80%, 3개 95% 확률로 기물을 한 단계 강화합니다.",
        image: IMPERFECT_EVOLUTION,
        phases: STONE_PHASES,
        can_use: |_| false,
        targets: |_| vec![],
        consume: |_, _| Err("휴식 공간의 전용 강화 공간에서 진화석을 사용하세요.".into()),
    },
    ItemDefinition {
        id: PERFECT_EVOLUTION,
        name: "완전한 진화석",
        description: "기물을 한 단계 확정 강화합니다.",
        image: PERFECT_EVOLUTION,
        phases: STONE_PHASES,
        can_use: |_| false,
        targets: |_| vec![],
        consume: |_, _| Err("휴식 공간의 전용 강화 공간에서 진화석을 사용하세요.".into()),
    },
    ItemDefinition {
        id: PHILOSOPHERS,
        name: "현자의 돌",
        description: "현자의 돌 1개와 불완전한 진화석 4개를 완전한 진화석 1개로 변환합니다.",
        image: PHILOSOPHERS,
        phases: STONE_PHASES,
        can_use: |game| {
            stone_phase_active(game) && game.inventory().quantity(IMPERFECT_EVOLUTION) >= CONVERSION_COST
        },
        targets: |_| vec![ItemTarget::None],
        consume: |game, _| {
            game.consume_item(IMPERFECT_EVOLUTION, CONVERSION_COST)?;
            game.grant_item(PERFECT_EVOLUTION, CONVERSION_OUTPUT)
        },
    },
    ItemDefinition {
        id: IMPERFECT_EXTRACTION,
        name: "불완전한 경험 추출석",
        description: "강화 기록을 초기화하고 거슬러 오른 단계마다 불완전한 진화석 3개를 얻습니다.",
        image: IMPERFECT_EXTRACTION,
        phases: STONE_PHASES,
        can_use: stone_phase_active,
        targets: extraction_targets,
        consume: |game, target| extract(game, target, IMPERFECT_EVOLUTION, IMPERFECT_REFUND),
    },
    ItemDefinition {
        id: EXTRACTION,
        name: "경험 추출석",
        description: "강화 기록을 초기화하고 거슬러 오른 단계마다 완전한 진화석 1개를 얻습니다.",
        image: EXTRACTION,
        phases: STONE_PHASES,
        can_use: stone_phase_active,
        targets: extraction_targets,
        consume: |game, target| extract(game, target, PERFECT_EVOLUTION, PERFECT_REFUND),
    },
];

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EvolutionStoneKind {
    Imperfect,
    Perfect,
}

#[derive(Clone, Copy, Serialize)]
pub struct EvolutionCostView {
    pub stone: EvolutionStoneKind,
    pub item_id: &'static str,
    pub count: u32,
    pub chance: usize,
}

#[derive(Clone, Serialize)]
pub struct ExtractionView {
    pub piece_id: PieceId,
    pub root_name: &'static str,
    pub acquired: Vec<PieceType>,
    pub imperfect: usize,
    pub perfect: usize,
}

#[derive(Clone, Serialize)]
pub struct GrowthView {
    pub evolution_costs: Vec<EvolutionCostView>,
    pub conversion_cost: u32,
    pub conversion_output: u32,
    pub extractions: Vec<ExtractionView>,
}

const EVOLUTION_COSTS: &[EvolutionCostView] = &[
    EvolutionCostView {
        stone: EvolutionStoneKind::Imperfect,
        item_id: IMPERFECT_EVOLUTION,
        count: 1,
        chance: 50,
    },
    EvolutionCostView {
        stone: EvolutionStoneKind::Imperfect,
        item_id: IMPERFECT_EVOLUTION,
        count: 2,
        chance: 80,
    },
    EvolutionCostView {
        stone: EvolutionStoneKind::Imperfect,
        item_id: IMPERFECT_EVOLUTION,
        count: 3,
        chance: 95,
    },
    EvolutionCostView {
        stone: EvolutionStoneKind::Perfect,
        item_id: PERFECT_EVOLUTION,
        count: 1,
        chance: 100,
    },
];

pub(crate) fn evolve(
    game: &mut Game,
    piece_id: PieceId,
    target: PieceType,
    stone: EvolutionStoneKind,
    count: u32,
) -> Result<(), String> {
    if game.phase == RunPhase::Rest {
        game.rest_state().ensure_can_evolve()?;
    }
    if !stone_phase_active(game) {
        return Err("휴식 공간에서만 진화석을 사용할 수 있습니다.".into());
    }
    if game.phase == RunPhase::Event && !super::nodes::event::can_enhance(game) {
        return Err("이번 방문의 기물 강화 기회를 모두 사용했습니다.".into());
    }
    let cost = EVOLUTION_COSTS
        .iter()
        .find(|cost| cost.stone == stone && cost.count == count)
        .ok_or("진화석 종류에 맞는 사용 수량을 선택하세요.")?;
    let item = cost.item_id;
    let roster = game.battle.outcome();
    let piece = roster
        .iter()
        .find(|piece| piece.id == piece_id && piece.position.is_some())
        .ok_or("살아 있는 아군 기물을 선택하세요.")?;
    let tree = upgrades::upgrade_tree();
    let catalog = pieces::registry();
    let edge = tree
        .permanent_from(piece.kind)
        .find(|edge| edge.to == target)
        .ok_or("이 기물에 정의된 강화 경로가 없습니다.")?;
    if !tree.has_requirements(catalog, &roster, edge) {
        return Err("영구 로스터의 강화 조건을 충족하지 않았습니다.".into());
    }
    if game.inventory().quantity(item) < count {
        return Err("보유한 진화석 수량이 부족합니다.".into());
    }
    game.battle.combat_events.clear();
    if cost.chance < 100 && game.rng.index(100) >= cost.chance {
        return evolution_failed(game, piece.kind, count);
    }
    game.consume_item(item, count)?;
    let source = game
        .item_definition(item)
        .expect("registered evolution stone")
        .name;
    game.upgrade_piece(piece_id, target, source)
}

fn evolution_failed(game: &mut Game, kind: PieceType, count: u32) -> Result<(), String> {
    game.consume_item(IMPERFECT_EVOLUTION, count)?;
    game.log(format!(
        "{} 강화 실패 · 불완전한 진화석 {count}개 소모",
        game.battle.piece_name(kind)
    ));
    Ok(())
}

fn extraction_lineage(piece: &PlayerPiece) -> Option<Vec<PieceType>> {
    if piece.position.is_none() {
        return None;
    }
    let tree = upgrades::upgrade_tree();
    if !piece.upgrades.is_empty() {
        let lineage = tree.upgrade_lineage(pieces::registry(), piece.kind, &piece.upgrades);
        return (lineage.len() - 1 == piece.upgrades.len()).then_some(lineage);
    }
    let mut lineage = vec![piece.kind];
    let mut current = piece.kind;
    while let Some(previous) = tree.previous_permanent_upgrade(current) {
        if lineage.contains(&previous) {
            break;
        }
        lineage.push(previous);
        current = previous;
    }
    (lineage.len() > 1).then_some(lineage)
}

fn extraction_targets(game: &Game) -> Vec<ItemTarget> {
    game.battle
        .outcome()
        .iter()
        .filter(|piece| extraction_lineage(piece).is_some())
        .map(|piece| ItemTarget::Piece { id: piece.id })
        .collect()
}

fn extract(game: &mut Game, target: ItemTarget, refund: &str, per_node: u32) -> Result<(), String> {
    let ItemTarget::Piece { id } = target else {
        return Err("경험을 추출할 기물을 선택하세요.".into());
    };
    let mut roster = game.battle.outcome();
    let piece = roster
        .iter_mut()
        .find(|piece| piece.id == id)
        .ok_or("기물이 없습니다.")?;
    let lineage =
        extraction_lineage(piece).ok_or("유효한 강화 기록이 있는 생존 기물을 선택하세요.")?;
    let count = ((lineage.len() - 1) as u32) * per_node;
    let previous_kind = piece.kind;
    let root = *lineage.last().unwrap();
    piece.kind = root;
    piece.upgrades.clear();
    game.battle
        .replace_roster_at_rest(roster)
        .map_err(engine_error)?;
    game.grant_item(refund, count)?;
    let item = game
        .item_definition(refund)
        .expect("registered extraction refund");
    game.log(format!(
        "경험 추출 · {} → {} · {} {count}개 획득",
        game.battle.piece_name(previous_kind),
        game.battle.piece_name(root),
        item.name
    ));
    Ok(())
}

pub(crate) fn view(game: &Game) -> GrowthView {
    let catalog = pieces::registry();
    let extractions = game
        .battle
        .outcome()
        .iter()
        .filter_map(|piece| {
            let mut lineage = extraction_lineage(piece)?;
            let steps = lineage.len() - 1;
            let root = lineage.pop().unwrap();
            lineage.reverse();
            Some(ExtractionView {
                piece_id: piece.id,
                root_name: catalog.piece_name(root),
                acquired: lineage,
                imperfect: steps * IMPERFECT_REFUND as usize,
                perfect: steps * PERFECT_REFUND as usize,
            })
        })
        .collect();
    GrowthView {
        evolution_costs: EVOLUTION_COSTS.to_vec(),
        conversion_cost: CONVERSION_COST,
        conversion_output: CONVERSION_OUTPUT,
        extractions,
    }
}
