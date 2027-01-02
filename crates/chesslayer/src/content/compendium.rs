//! Read-only views assembled from the same definitions used by a run.
pub mod statuses;

use super::{pieces, statuses::StatusId};
use crate::battle::shooting_profile::compendium_shots;
use crate::{ActiveAbilityDefinition, ActiveAbilityId, Board, Effect, Piece, PieceType, Position};
use chessembly::Program;
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Serialize)]
pub struct RelicEntry {
    pub id: super::Relic,
    pub name: &'static str,
    pub description: &'static str,
    pub rarity: super::relics::Rarity,
    pub kind: &'static str,
    pub activation: Option<&'static str>,
}

pub fn relic_catalog() -> Vec<RelicEntry> {
    use super::relics::{RelicEffect, CATALOG_RELICS};
    CATALOG_RELICS.iter().map(|&id| {
        let ability = id.effects().iter().find_map(|effect| match effect {
            RelicEffect::Active(definition) => Some(*definition),
            _ => None,
        });
        RelicEntry {
            id,
            name: id.name(),
            description: id.description(),
            rarity: id.rarity(),
            kind: if ability.is_some() { "active" } else { "passive" },
            activation: ability.and_then(ActiveAbilityDefinition::presentation_condition),
        }
    }).collect()
}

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
    effect: "아비터 규칙이 적용된 전투의 아군과 적군 모든 기물에 부여됩니다. 전투 중 새로 생성되거나 소환된 기물에도 적용됩니다. 일반·포획 행마에 성공하면 후속 효과와 필수 선택을 모두 처리한 뒤, 행마한 기물의 진영 턴을 종료합니다. 강제 이동과 독립 특수능력은 기존 행동 규칙을 따릅니다.",
    duration: "이번 전투 동안 유지됩니다.",
    stacking: "중첩되지 않으며 행마로 소모되지 않습니다.",
    removal: "전투가 끝나면 사라집니다.",
}];

#[derive(Serialize)]
pub struct AbilityEntry {
    pub id: ActiveAbilityId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copied_kind: Option<PieceType>,
    pub effect_id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<&'static str>,
    pub mana_cost: u32,
    pub cooldown: u8,
}

impl From<&ActiveAbilityDefinition> for AbilityEntry {
    fn from(ability: &ActiveAbilityDefinition) -> Self {
        Self {
            id: ability.id(),
            copied_kind: None,
            effect_id: ability.effect_id(),
            name: ability.name(),
            description: ability.description(),
            icon: ability.icon(),
            condition: ability.presentation_condition(),
            mana_cost: ability.mana_cost(),
            cooldown: ability.cooldown(),
        }
    }
}

impl AbilityEntry {
    pub(crate) fn for_layer(
        definition: &pieces::PieceDefinition,
        layer: pieces::LayerId,
    ) -> Vec<Self> {
        definition.active_abilities_on_layer(layer).iter().map(Self::from).collect()
    }

    pub(crate) fn for_battle_piece(battle: &crate::Battle, piece: Piece) -> Vec<Self> {
        let entry = |ability: &ActiveAbilityDefinition, copied_kind| {
            let mut entry = Self::from(ability);
            entry.copied_kind = copied_kind;
            entry.mana_cost = battle.resolved_ability_mana_cost(piece, ability);
            entry
        };
        let mut entries: Vec<_> = battle
            .active_ability_set(piece, None)
            .iter()
            .map(|ability| entry(ability, None))
            .collect();
        if battle.is_boss_actor(piece) {
            for kind in battle.absorbed_kinds(piece.id) {
                entries.extend(
                    battle.active_ability_set(piece, Some(kind)).iter()
                        .map(|ability| entry(ability, Some(kind))),
                );
            }
        }
        entries
    }
}

#[derive(Serialize)]
pub struct PieceEntry {
    pub kind: PieceType,
    /// Movement cost when fielding this kind as an ally.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub move_mana_cost: Option<u32>,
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
    pub presentation: pieces::PiecePresentationView,
    pub initial_layer: pieces::LayerId,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layer_previews: Vec<LayerPreview>,
}

#[derive(Serialize)]
pub struct LayerPreview {
    pub id: pieces::LayerId,
    pub image_key: &'static str,
    pub moves: Vec<usize>,
    pub captures: Vec<usize>,
    pub shots: Vec<ShotEntry>,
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

#[derive(Serialize)]
pub struct MovementPreview {
    pub moves: Vec<usize>,
    pub captures: Vec<usize>,
    pub shots: Vec<ShotEntry>,
}

fn preview_moves_at(
    catalog: &pieces::PieceCatalog,
    kind: PieceType,
    layer: pieces::LayerId,
    origin: Position,
    owner: u16,
) -> (Vec<usize>, Vec<usize>) {
    let Some(def) = catalog.definition(kind) else {
        return (vec![], vec![]);
    };
    let Ok(mut board) = Board::new(8, 8) else {
        return (vec![], vec![]);
    };
    if board
        .set_catalog(
            catalog.catalog(),
            vec!["player".into(), "enemy".into()],
            vec![1, -1],
        )
        .is_err()
    {
        return (vec![], vec![]);
    }
    let owner_id = if owner == 1 { 1 } else { 0 };
    let target_owner = if owner_id == 0 { 1 } else { 0 };
    if board
        .set_piece(
            origin,
            Some(Piece {
                kind,
                owner: owner_id,
                id: 1,
            }),
        )
        .is_err()
    {
        return (vec![], vec![]);
    }
    let native = match def.layer(layer).and_then(|layer| layer.movement) {
        Some(pieces::LayerMovement::Native(movement)) => Some(movement),
        Some(pieces::LayerMovement::Program(_)) => None,
        None => def.native_movement,
    };
    let program = def.movement_source(layer)
        .filter(|_| native.is_none())
        .and_then(|source| Program::parse(&source).ok());
    let actions = |board: &Board| -> Vec<crate::DefaultAction> {
        let result = if let Some(native) = native {
            native(board, origin)
        } else if let Some(program) = &program {
            program.execute(board, origin)
        } else {
            return vec![];
        };
        result.unwrap_or_default()
    };
    let moves: BTreeSet<usize> = actions(&board)
        .into_iter()
        .filter_map(|action| board.index(action.steps().last()?.move_to))
        .collect();
    let mut captures = BTreeSet::new();
    let target_kind = if catalog.definition(pieces::PAWN).is_some() {
        pieces::PAWN
    } else {
        kind
    };
    let origin_cell = (origin.rank * 8 + origin.file) as usize;
    for cell in 0..64 {
        if cell == origin_cell {
            continue;
        }
        let target = Position::new((cell % 8) as i32, (cell / 8) as i32);
        if board
            .set_piece(
                target,
                Some(Piece {
                    kind: target_kind,
                    owner: target_owner,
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

fn movement_preview(
    catalog: &pieces::PieceCatalog,
    kind: PieceType,
    layer: pieces::LayerId,
) -> (Vec<usize>, Vec<usize>) {
    preview_moves_at(catalog, kind, layer, Position::new(3, 4), 0)
}

fn shooting_preview_at(
    catalog: &pieces::PieceCatalog,
    kind: PieceType,
    layer: pieces::LayerId,
    origin: Position,
) -> Vec<ShotEntry> {
    compendium_shots(catalog, kind, layer, origin)
        .into_iter()
        .flatten()
        .map(|(cell, chance)| ShotEntry { cell, chance })
        .collect()
}

fn shooting_preview(
    catalog: &pieces::PieceCatalog,
    kind: PieceType,
    layer: pieces::LayerId,
) -> Vec<ShotEntry> {
    shooting_preview_at(catalog, kind, layer, Position::new(3, 4))
}

/// Computes moves, captures, and shots for a piece placed at an arbitrary 8x8 cell.
pub fn preview_at(kind: PieceType, origin: usize, owner: u16) -> MovementPreview {
    if origin >= 64 {
        return MovementPreview {
            moves: vec![],
            captures: vec![],
            shots: vec![],
        };
    }
    let catalog = pieces::registry();
    let Some(definition) = catalog.definition(kind) else {
        return MovementPreview {
            moves: vec![],
            captures: vec![],
            shots: vec![],
        };
    };
    let layer = definition.initial_layer;
    let pos = Position::new((origin % 8) as i32, (origin / 8) as i32);
    let (moves, captures) = preview_moves_at(catalog, kind, layer, pos, owner);
    let shots = shooting_preview_at(catalog, kind, layer, pos);
    MovementPreview {
        moves,
        captures,
        shots,
    }
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct LobbyMovement {
    pub moves: Vec<usize>,
    pub captures: Vec<usize>,
}

/// Computes legal move and strike (capture) cells on an arbitrary N×M board using chessembly rules.
pub fn lobby_movement_at(
    kind: PieceType,
    width: usize,
    height: usize,
    origin_file: usize,
    origin_rank: usize,
    targets: &[(usize, usize)],
) -> LobbyMovement {
    if width == 0 || height == 0 || width > 32 || height > 32 || origin_file >= width || origin_rank >= height {
        return LobbyMovement {
            moves: vec![],
            captures: vec![],
        };
    }
    let catalog = pieces::registry();
    let Some(def) = catalog.definition(kind) else {
        return LobbyMovement {
            moves: vec![],
            captures: vec![],
        };
    };
    let Ok(mut board) = Board::new(width, height) else {
        return LobbyMovement {
            moves: vec![],
            captures: vec![],
        };
    };
    if board
        .set_catalog(
            catalog.catalog(),
            vec!["player".into(), "enemy".into()],
            vec![1, -1],
        )
        .is_err()
    {
        return LobbyMovement {
            moves: vec![],
            captures: vec![],
        };
    }
    let origin = Position::new(origin_file as i32, origin_rank as i32);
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
        return LobbyMovement {
            moves: vec![],
            captures: vec![],
        };
    }
    let target_kind = if catalog.definition(pieces::PAWN).is_some() {
        pieces::PAWN
    } else {
        kind
    };
    let mut target_cells = BTreeSet::new();
    for (i, &(tf, tr)) in targets.iter().enumerate() {
        if tf >= width || tr >= height || (tf == origin_file && tr == origin_rank) {
            continue;
        }
        let target_pos = Position::new(tf as i32, tr as i32);
        if board
            .set_piece(
                target_pos,
                Some(Piece {
                    kind: target_kind,
                    owner: 1,
                    id: 2 + i as u32,
                }),
            )
            .is_ok()
        {
            target_cells.insert(tr * width + tf);
        }
    }
    let layer = def.initial_layer;
    let native = match def.layer(layer).and_then(|layer| layer.movement) {
        Some(pieces::LayerMovement::Native(movement)) => Some(movement),
        Some(pieces::LayerMovement::Program(_)) => None,
        None => def.native_movement,
    };
    let program = def
        .movement_source(layer)
        .filter(|_| native.is_none())
        .and_then(|source| Program::parse(&source).ok());
    let actions = if let Some(native) = native {
        native(&board, origin).unwrap_or_default()
    } else if let Some(program) = &program {
        program.execute(&board, origin).unwrap_or_default()
    } else {
        vec![]
    };
    let mut moves = BTreeSet::new();
    let mut captures = BTreeSet::new();
    for action in actions {
        for step in action.steps() {
            if matches!(
                step.effect,
                Effect::TakeMove | Effect::Take | Effect::TakeJump | Effect::Catch
            ) {
                if let Some(idx) = board.index(step.take) {
                    if target_cells.contains(&idx) {
                        captures.insert(idx);
                    }
                }
            }
        }
        if let Some(last) = action.steps().last() {
            if let Some(idx) = board.index(last.move_to) {
                if target_cells.contains(&idx) {
                    captures.insert(idx);
                } else {
                    moves.insert(idx);
                }
            }
        }
    }
    LobbyMovement {
        moves: moves.into_iter().collect(),
        captures: captures.into_iter().collect(),
    }
}

pub fn catalog() -> Vec<PieceEntry> {
    let initial: BTreeSet<_> = crate::game::starting_roster().iter().map(|piece| piece.kind).collect();
    let catalog = pieces::registry();
    let movement = crate::battle::movement_costs::expedition_rules().player_movement;
            let kinds: BTreeSet<_> = catalog
                .battle_definitions()
                .map(|definition| definition.kind)
                .collect();
            let tree = super::upgrades::upgrade_tree();
            kinds
                .into_iter()
                .filter_map(|kind| {
                    let definition = catalog.definition(kind)?;
                    let layer = definition.initial_layer;
                    let (moves, captures) = movement_preview(catalog, kind, layer);
                    Some(PieceEntry {
                        kind,
                        move_mana_cost: movement.mana_cost_for_kind(kind),
                        key: definition.key,
                        name: definition.display_name(layer),
                        description: definition.description(layer),
                        movement: definition.movement_source(layer).unwrap_or_default(),
                        moves,
                        captures,
                        shots: shooting_preview(catalog, kind, layer),
                        upgrades: tree.edges_from(kind)
                            .filter_map(|edge| {
                                let target = catalog.definition(edge.to)?;
                                Some(UpgradeEntry {
                                    from: kind,
                                    from_key: definition.key,
                                    from_name: definition.name,
                                    to: target.kind,
                                    to_key: target.key,
                                    to_name: target.name,
                                    effect: edge.effect,
                                    requirement: edge.requirement,
                                    required_pieces: edge.required_owned.iter().map(|&kind| RequiredPiece {
                                        kind,
                                        name: catalog.piece_name(kind),
                                    }).collect(),
                                })
                            })
                            .collect(),
                        starting: initial.contains(&kind),
                        monster_only: catalog.is_monster_only(kind)
                            && !initial.contains(&kind)
                            && !tree.has_permanent_path(kind),
                        sandbox_available: !catalog.is_monopiece(kind),
                        starting_stats: definition.starting_stats,
                        abilities: AbilityEntry::for_layer(definition, layer),
                        presentation: definition.presentation_view(layer),
                        initial_layer: layer,
                        layer_previews: std::iter::once(0)
                            .filter(|_| definition.layer(0).is_none())
                            .chain(definition.layers.iter().map(|form| form.id))
                            .filter(|&id| id != layer)
                            .map(|id| {
                                let (moves, captures) = movement_preview(catalog, kind, id);
                                LayerPreview {
                                    id,
                                    image_key: definition.image_key(id),
                                    moves,
                                    captures,
                                    shots: shooting_preview(catalog, kind, id),
                                }
                            })
                            .collect(),
                    })
                })
                .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_at_computes_origin_dependent_moves_and_handles_both_owners() {
        // Knight at center D4 (cell 35) has 8 moves; at corner A1 (cell 56) has only 2 moves.
        let center = preview_at(pieces::KNIGHT, 35, 0);
        let corner = preview_at(pieces::KNIGHT, 56, 0);
        assert_eq!(center.moves.len(), 8);
        assert_eq!(corner.moves.len(), 2);
        assert!(corner.moves.contains(&41));
        assert!(corner.moves.contains(&50));

        // Pawn forward direction flips by owner (0 moves up rank, 1 moves down rank).
        let ally_pawn = preview_at(pieces::PAWN, 35, 0);
        let enemy_pawn = preview_at(pieces::PAWN, 35, 1);
        assert!(ally_pawn.moves.contains(&27));
        assert!(!ally_pawn.moves.contains(&43));
        assert!(enemy_pawn.moves.contains(&43));
        assert!(!enemy_pawn.moves.contains(&27));

        // Out-of-bounds origin returns empty preview safely.
        let oob = preview_at(pieces::QUEEN, 64, 0);
        assert!(oob.moves.is_empty());
        assert!(oob.captures.is_empty());
        assert!(oob.shots.is_empty());
    }

    #[test]
    fn ability_entry_always_serializes_mana_cost_and_cooldown() {
        let entries = catalog();
        let rifleman = entries.iter().find(|entry| entry.key == "rifleman").unwrap();
        let rifle_json = serde_json::to_value(&rifleman.abilities[0]).unwrap();
        assert_eq!(rifle_json["mana_cost"], 0);
        assert_eq!(rifle_json["cooldown"], 1);

        let sniper = entries.iter().find(|entry| entry.key == "sniper").unwrap();
        let sniper_json = serde_json::to_value(&sniper.abilities[0]).unwrap();
        assert_eq!(sniper_json["mana_cost"], 0);
        assert_eq!(sniper_json["cooldown"], 1);

        let drone = entries.iter().find(|entry| entry.key == "drone").unwrap();
        let drone_json = serde_json::to_value(&drone.abilities[0]).unwrap();
        assert_eq!(drone_json["mana_cost"], 0);
        assert_eq!(drone_json["cooldown"], 0);
    }

    #[test]
    fn lobby_movement_at_supports_12x12_boards_and_targets() {
        // King at center (5, 6) of 12x12 has 8 empty moves.
        let center = lobby_movement_at(pieces::KNIGHT, 12, 12, 5, 6, &[]);
        assert_eq!(center.moves.len(), 8);
        assert!(center.captures.is_empty());

        let king_center = lobby_movement_at(pieces::KING, 12, 12, 5, 6, &[]);
        assert_eq!(king_center.moves.len(), 8);
        assert!(king_center.captures.is_empty());

        // Adjacent target moves from `moves` to `captures`.
        let with_target = lobby_movement_at(pieces::KING, 12, 12, 5, 6, &[(4, 6)]);
        let target_idx = 6 * 12 + 4;
        assert_eq!(with_target.moves.len(), 7);
        assert_eq!(with_target.captures, vec![target_idx]);
        assert!(!with_target.moves.contains(&target_idx));

        // King at corner (0, 0) of 12x12 has 3 moves.
        let corner = lobby_movement_at(pieces::KING, 12, 12, 0, 0, &[]);
        assert_eq!(corner.moves.len(), 3);
        assert!(corner.captures.is_empty());

        // Rook on 12x12 is blocked beyond target cell and reports it in captures.
        let rook = lobby_movement_at(pieces::ROOK, 12, 12, 2, 6, &[(5, 6)]);
        assert!(rook.captures.contains(&(6 * 12 + 5)));
        assert!(rook.moves.contains(&(6 * 12 + 4)));
        assert!(!rook.moves.contains(&(6 * 12 + 6)));
        assert!(!rook.moves.contains(&(6 * 12 + 5)));
    }
}
