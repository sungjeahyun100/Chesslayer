//! Shared directions, DSL fragments, and unlimited reflection movement.
use crate::{ActionStep, Board, BouncePoint, BounceSurface, DefaultAction, Effect, Position};
use chessembly::Error as MovementError;
use std::collections::HashSet;

// Direction order is intentional: seeded AI tie-breaking uses candidate order.
pub const DIAGONAL: &[(i32, i32)] = &[(-1, -1), (-1, 1), (1, -1), (1, 1)];
pub const ORTHOGONAL: &[(i32, i32)] = &[(-1, 0), (1, 0), (0, -1), (0, 1)];
pub const ALL_DIRECTIONS: &[(i32, i32)] = &[
    (-1, -1),
    (-1, 1),
    (1, -1),
    (1, 1),
    (-1, 0),
    (1, 0),
    (0, -1),
    (0, 1),
];
pub const KNIGHT: &[(i32, i32)] = &[
    (-1, 2),
    (1, 2),
    (-2, 1),
    (2, 1),
    (-2, -1),
    (2, -1),
    (-1, -2),
    (1, -2),
];

pub fn steps(directions: &[(i32, i32)]) -> String {
    directions
        .iter()
        .map(|(x, y)| format!("take-move({x},{y})"))
        .collect::<Vec<_>>()
        .join(";")
}
pub fn slides(directions: &[(i32, i32)]) -> String {
    directions
        .iter()
        .map(|(x, y)| format!("take-move({x},{y}) repeat(1)"))
        .collect::<Vec<_>>()
        .join(";")
}
pub fn all_directions() -> Vec<(i32, i32)> {
    ALL_DIRECTIONS.to_vec()
}

pub(crate) const INITIAL_DOUBLE_STEP: &str = "move(0,1) move(0,1)";

pub(super) fn reflection_directions(dx: i32, dy: i32) -> [(i32, i32); 2] {
    if dx == 0 {
        [(1, 0), (-1, 0)]
    } else if dy == 0 {
        [(0, 1), (0, -1)]
    } else {
        [(-dx, dy), (dx, -dy)]
    }
}

pub(super) fn unlimited_reflections(
    board: &Board,
    origin: Position,
    directions: &[(i32, i32)],
) -> Result<Vec<DefaultAction>, MovementError> {
    let actor = board.piece_at(origin)?.ok_or(MovementError::EmptyOrigin)?;
    let facing = i32::from(board.direction(actor.owner)?);
    let mut actions = Vec::new();
    for &direction in directions {
        let mut pending = vec![(origin, direction, vec![origin], false, Vec::<BouncePoint>::new())];
        // A route can revisit a square after a turn or after touching an elastic wall.
        let mut visited = HashSet::new();
        while let Some((at, (dx, dy), mut route, free_move, bounces)) = pending.pop() {
            if !visited.insert((at, dx, dy, free_move)) {
                continue;
            }
            let next = Position::new(
                at.file.saturating_add(dx * facing),
                at.rank.saturating_sub(dy * facing),
            );
            let on_board = board.contains(next);
            let occupant = if on_board {
                board.piece_at(next)?
            } else {
                None
            };
            let ally = occupant.filter(|piece| piece.owner == actor.owner);
            let free_wall = ally.is_some_and(|piece| piece.kind == super::ELASTIC_BODY);
            if !on_board
                || free_wall
                || ally.is_some_and(|piece| piece.kind == super::BOUNCING_PAWN)
            {
                let bounce = BouncePoint {
                    at,
                    wall: on_board.then_some(next),
                    surface: if !on_board {
                        BounceSurface::Edge
                    } else if free_wall {
                        BounceSurface::FreeWallPiece
                    } else {
                        BounceSurface::WallPiece
                    },
                };
                let mut next_bounces = bounces;
                if next_bounces.last() != Some(&bounce) {
                    next_bounces.push(bounce);
                }
                let [first, second] = reflection_directions(dx, dy);
                pending.push((at, first, route.clone(), free_move || free_wall, next_bounces.clone()));
                pending.push((at, second, route, free_move || free_wall, next_bounces));
            } else if ally.is_none() {
                route.push(next);
                let mut action =
                    DefaultAction::one(ActionStep::new(origin, next, next, Effect::TakeMove));
                action.route = Some(route.clone());
                action.free_move = free_move;
                action.bounces = bounces.clone();
                actions.push(action);
                if occupant.is_none() {
                    pending.push((next, (dx, dy), route, free_move, bounces));
                }
            }
        }
    }
    Ok(actions)
}
