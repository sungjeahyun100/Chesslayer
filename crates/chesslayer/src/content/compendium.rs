//! Read-only views assembled from the same definitions used by a run.
use super::{cards, characters, pieces, relics, statuses::StatusId, Relic};
use crate::battle::shooting_profile::compendium_shots;
use crate::{Board, Effect, Piece, PieceType, Position};
use chessembly::Program;
use serde::Serialize;
use std::collections::BTreeSet;

/// Statuses supplied by an encounter at battle entry or when it spawns a piece.
#[derive(Serialize)]
pub struct EncounterStatusEntry {
    pub kind: StatusId,
    pub name: &'static str,
    pub icon: &'static str,
    pub effect: &'static str,
    pub duration: &'static str,
    pub stacking: &'static str,
    pub removal: &'static str,
}

pub const ENCOUNTER_STATUSES: &[EncounterStatusEntry] = &[EncounterStatusEntry {
    kind: StatusId::Arbiter,
    name: super::statuses::ARBITER_LABEL,
    icon: "⚖",
    effect: "미들(정규 2층)의 아군과 적군 모든 기물에 부여됩니다. 전투 중 새로 생성되거나 소환된 기물에도 적용됩니다. 일반·포획 행마에 성공하면 후속 효과와 필수 선택을 모두 처리한 뒤, 남은 행마권과 무관하게 행마한 기물의 진영 턴을 종료합니다. 강제 이동과 독립 특수능력은 기존 행동 규칙을 따릅니다.",
    duration: "이번 전투 동안 유지됩니다.",
    stacking: "중첩되지 않으며 행마로 소모되지 않습니다.",
    removal: "전투가 끝나면 사라집니다.",
}];

#[derive(Serialize)]
pub struct SquadEntry {
    pub id: &'static str,
    pub cards: Vec<CardEntry>,
    pub relics: Vec<RelicEntry>,
    pub pieces: Vec<PieceEntry>,
}

#[derive(Serialize)]
pub struct CardEntry {
    pub definition: cards::CardDefinition,
    pub starting: bool,
    pub available: bool,
}

#[derive(Serialize)]
pub struct RelicEntry {
    pub id: Relic,
    pub rarity: cards::avenger::Rarity,
    pub name: &'static str,
    pub description: &'static str,
    pub starting: bool,
}

#[derive(Serialize)]
pub struct AbilityEntry {
    pub name: &'static str,
    pub description: &'static str,
}

#[derive(Serialize)]
pub struct PieceEntry {
    pub kind: PieceType,
    pub key: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub movement: String,
    pub moves: Vec<usize>,
    pub captures: Vec<usize>,
    pub shots: Vec<ShotEntry>,
    pub upgrades: Vec<UpgradeEntry>,
    pub starting: bool,
    pub monster_only: bool,
    pub sandbox_available: bool,
    pub starting_stats: Option<(i32, i32)>,
    pub abilities: Vec<AbilityEntry>,
}

#[derive(Serialize)]
pub struct ShotEntry {
    pub cell: usize,
    pub chance: u8,
}

#[derive(Serialize)]
pub struct UpgradeEntry {
    pub from: PieceType,
    pub from_key: &'static str,
    pub from_name: &'static str,
    pub to: PieceType,
    pub to_key: &'static str,
    pub to_name: &'static str,
    pub effect: &'static str,
    pub requirement: &'static str,
    pub required_pieces: Vec<RequiredPiece>,
}

#[derive(Serialize)]
pub struct RequiredPiece {
    pub kind: PieceType,
    pub name: &'static str,
}

fn movement_preview(kind: PieceType) -> (Vec<usize>, Vec<usize>) {
    let Some(def) = pieces::definition(kind) else {
        return (vec![], vec![]);
    };
    let Ok(mut board) = Board::new(8, 8) else {
        return (vec![], vec![]);
    };
    if board
        .set_catalog(
            pieces::catalog(),
            vec!["player".into(), "enemy".into()],
            vec![1, -1],
        )
        .is_err()
    {
        return (vec![], vec![]);
    }
    let origin = Position::new(3, 4);
    if board
        .set_piece(
            origin,
            Some(Piece {
                kind,
                owner: 0,
                id: 1,
            }),
        )
        .is_err()
    {
        return (vec![], vec![]);
    }
    let Ok(program) = Program::parse(&(def.movement)()) else {
        return (vec![], vec![]);
    };
    let actions = |board: &Board| -> Vec<crate::DefaultAction> {
        (if let Some(native) = def.native_movement {
            native(board, origin)
        } else {
            program.execute(board, origin)
        })
        .unwrap_or_default()
    };
    let moves: BTreeSet<usize> = actions(&board)
        .into_iter()
        .filter_map(|action| board.index(action.steps().last()?.move_to))
        .collect();
    let mut captures = BTreeSet::new();
    for cell in 0..64 {
        if cell == 4 * 8 + 3 {
            continue;
        }
        let target = Position::new((cell % 8) as i32, (cell / 8) as i32);
        if board
            .set_piece(
                target,
                Some(Piece {
                    kind: pieces::PAWN,
                    owner: 1,
                    id: 2,
                }),
            )
            .is_err()
        {
            continue;
        }
        if actions(&board).iter().any(|action| {
            action.steps().any(|step| {
                step.take == target
                    && matches!(
                        step.effect,
                        Effect::TakeMove | Effect::Take | Effect::TakeJump | Effect::Catch
                    )
            })
        }) {
            captures.insert(cell);
        }
        let _ = board.set_piece(target, None);
    }
    (moves.into_iter().collect(), captures.into_iter().collect())
}

fn shooting_preview(kind: PieceType) -> Vec<ShotEntry> {
    compendium_shots(kind, Position::new(3, 4))
        .into_iter()
        .flatten()
        .map(|(cell, chance)| ShotEntry { cell, chance })
        .collect()
}

pub fn catalog() -> Vec<SquadEntry> {
    characters::ALL
        .iter()
        .map(|character| {
            let starter: BTreeSet<_> = cards::starting_deck(character.id)
                .iter()
                .map(|c| c.kind)
                .collect();
            let card_kinds: BTreeSet<_> = starter
                .iter()
                .copied()
                .chain(cards::reward_pool(character.id).iter().copied())
                .collect();
            let cards = card_kinds
                .into_iter()
                .map(|kind| CardEntry {
                    definition: kind.definition(),
                    starting: starter.contains(&kind),
                    available: starter.contains(&kind)
                        || cards::reward_pool(character.id).contains(&kind),
                })
                .collect();
            let relic_kinds: BTreeSet<_> = std::iter::once(character.relic)
                .chain(relics::reward_pool(character.id).iter().copied())
                .collect();
            let relics = relic_kinds
                .into_iter()
                .map(|relic| RelicEntry {
                    id: relic,
                    rarity: relic.rarity(),
                    name: relic.name(),
                    description: relic.description(),
                    starting: relic == character.relic,
                })
                .collect();
            let initial: BTreeSet<_> = characters::roster(character.id)
                .iter()
                .map(|p| p.kind)
                .collect();
            // Pieces are shared content, independent of the playable squad.
            let kinds: BTreeSet<_> = pieces::battle_definitions()
                .map(|definition| definition.kind)
                .collect();
            let upgrades: Vec<_> = pieces::ALL
                .iter()
                .filter(|d| kinds.contains(&d.kind))
                .flat_map(|definition| {
                    definition.upgrades.iter().filter_map(move |upgrade| {
                        let target = pieces::definition(upgrade.target)?;
                        Some(UpgradeEntry {
                            from: definition.kind,
                            from_key: definition.key,
                            from_name: definition.name,
                            to: target.kind,
                            to_key: target.key,
                            to_name: target.name,
                            effect: upgrade.effect,
                            requirement: upgrade.requirement,
                            required_pieces: pieces::required_owned(target.kind)
                                .iter()
                                .map(|kind| RequiredPiece {
                                    kind: *kind,
                                    name: pieces::piece_name(*kind),
                                })
                                .collect(),
                        })
                    })
                })
                .collect();
            let pieces = kinds
                .into_iter()
                .filter_map(|kind| {
                    let definition = pieces::definition(kind)?;
                    let (moves, captures) = movement_preview(kind);
                    Some(PieceEntry {
                        kind,
                        key: definition.key,
                        name: definition.name,
                        description: definition.description,
                        movement: (definition.movement)(),
                        moves,
                        captures,
                        shots: shooting_preview(kind),
                        upgrades: upgrades
                            .iter()
                            .filter(|edge| edge.from == kind)
                            .map(|edge| UpgradeEntry {
                                from: edge.from,
                                from_key: edge.from_key,
                                from_name: edge.from_name,
                                to: edge.to,
                                to_key: edge.to_key,
                                to_name: edge.to_name,
                                effect: edge.effect,
                                requirement: edge.requirement,
                                required_pieces: edge
                                    .required_pieces
                                    .iter()
                                    .map(|piece| RequiredPiece {
                                        kind: piece.kind,
                                        name: piece.name,
                                    })
                                    .collect(),
                            })
                            .collect(),
                        starting: initial.contains(&kind),
                        monster_only: pieces::is_monster_only(kind),
                        sandbox_available: !pieces::is_monopiece(kind),
                        starting_stats: definition.starting_stats,
                        abilities: definition
                            .active_abilities
                            .iter()
                            .map(|ability| AbilityEntry {
                                name: ability.name(),
                                description: ability.description(),
                            })
                            .collect(),
                    })
                })
                .collect();
            SquadEntry {
                id: character.id,
                cards,
                relics,
                pieces,
            }
        })
        .collect()
}
