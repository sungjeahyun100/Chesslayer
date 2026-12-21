use super::mechanics::distance;
use super::*;

const BASE_WIDTH: usize = 8;
const BASE_CELLS: usize = BASE_WIDTH * BASE_WIDTH;
const SUBSPACE_DURATION: u8 = 2;
const TIME_STOP_DURATION: u8 = 3;

const fn subspace_cells() -> [Position; 36] {
    let mut cells = [Position::new(0, 0); 36];
    let mut index = 0;
    let mut rank = -1;
    while rank <= 8 {
        let mut file = -1;
        while file <= 8 {
            if file == -1 || file == 8 || rank == -1 || rank == 8 {
                cells[index] = Position::new(file, rank);
                index += 1;
            }
            file += 1;
        }
        rank += 1;
    }
    cells
}

/// Extended cells in row-major order, appended to the existing 0–63 IDs.
pub const SUBSPACE_CELLS: [Position; 36] = subspace_cells();

pub(crate) fn base_cell(at: Position) -> bool {
    (0..8).contains(&at.file) && (0..8).contains(&at.rank)
}

pub fn battle_cell(at: Position) -> usize {
    if base_cell(at) {
        (at.rank * 8 + at.file) as usize
    } else {
        SUBSPACE_CELLS
            .iter()
            .position(|&cell| cell == at)
            .map_or(usize::MAX, |index| BASE_CELLS + index)
    }
}

pub fn battle_position(cell: usize) -> Option<Position> {
    if cell < BASE_CELLS {
        Some(Position::new(
            (cell % BASE_WIDTH) as i32,
            (cell / BASE_WIDTH) as i32,
        ))
    } else {
        SUBSPACE_CELLS.get(cell - BASE_CELLS).copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SubspaceView {
    pub actor_id: PieceId,
    pub remaining: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeStopView {
    pub actor_id: PieceId,
    pub frozen_owner: PlayerId,
    pub remaining: u8,
}

#[derive(Clone, Copy, Hash)]
struct Subspace {
    view: SubspaceView,
    owner: PlayerId,
    casting_turn: bool,
}

#[derive(Clone, Default, Hash)]
pub(super) struct TimedEffects {
    subspace: Option<Subspace>,
    time_stop: Option<TimeStopView>,
    world_requires_normal_turn: [bool; 2],
}

impl Battle {
    pub fn subspace(&self) -> Option<SubspaceView> {
        self.timed_effects.subspace.map(|state| state.view)
    }

    pub fn time_stop(&self) -> Option<TimeStopView> {
        self.timed_effects.time_stop
    }

    pub fn is_time_stopped(&self, owner: PlayerId) -> bool {
        self.time_stop().is_some_and(|state| state.frozen_owner == owner)
    }

    #[cfg(test)]
    pub(crate) fn force_time_stop_for_test(&mut self, actor_id: PieceId, frozen_owner: PlayerId, remaining: u8) {
        self.timed_effects.time_stop = Some(TimeStopView {
            actor_id,
            frozen_owner,
            remaining,
        });
    }

    pub(super) fn can_open_subspace(&self, _actor: Piece) -> bool {
        self.subspace().is_none()
    }

    pub(super) fn open_subspace(&mut self, actor: Piece) -> Result<(), Error> {
        if !self.can_open_subspace(actor) {
            return Err(Error::IllegalAction);
        }
        self.board.set_extra_cells(&SUBSPACE_CELLS)?;
        self.timed_effects.subspace = Some(Subspace {
            view: SubspaceView {
                actor_id: actor.id,
                remaining: SUBSPACE_DURATION,
            },
            owner: actor.owner,
            casting_turn: true,
        });
        if self.record_action_events {
            self.combat_events.push(CombatEvent::SpaceExpansion {
                actor_id: actor.id,
                remaining: SUBSPACE_DURATION,
                return_move: None,
            });
        }
        Ok(())
    }

    pub(super) fn can_stop_time(&self, actor: Piece) -> bool {
        actor.owner <= ENEMY
            && self.time_stop().is_none()
            && !self.timed_effects.world_requires_normal_turn[usize::from(actor.owner)]
    }

    pub(super) fn stop_time(&mut self, actor: Piece) -> Result<(), Error> {
        if !self.can_stop_time(actor) {
            return Err(Error::IllegalAction);
        }
        self.timed_effects.time_stop = Some(TimeStopView {
            actor_id: actor.id,
            frozen_owner: 1 - actor.owner,
            remaining: TIME_STOP_DURATION,
        });
        if self.record_action_events {
            self.combat_events.push(CombatEvent::TimeStop {
                actor_id: actor.id,
                remaining: TIME_STOP_DURATION,
            });
        }
        Ok(())
    }

    pub(super) fn finish_timed_turn(&mut self) -> Result<(), Error> {
        let opposing_side = usize::from(1 - self.turn);
        if let Some(state) = self.timed_effects.time_stop.as_mut()
            .filter(|state| state.frozen_owner == self.turn)
        {
            state.remaining -= 1;
            if state.remaining == 0 {
                let actor_id = state.actor_id;
                self.timed_effects.time_stop = None;
                self.timed_effects.world_requires_normal_turn[opposing_side] = true;
                if self.record_action_events {
                    self.combat_events.push(CombatEvent::TimeStop {
                        actor_id,
                        remaining: 0,
                    });
                }
            }
        } else {
            self.timed_effects.world_requires_normal_turn[opposing_side] = false;
        }
        let Some(space) = self.timed_effects.subspace.as_mut() else {
            return Ok(());
        };
        // Casting consumes the action. Leave two subsequent turns for entry
        // and movement/return, with a full opposing turn between them.
        if std::mem::take(&mut space.casting_turn)
            || (self.turn != space.owner && space.view.remaining > 0)
        {
            return Ok(());
        }
        space.view.remaining = space.view.remaining.saturating_sub(1);
        if space.view.remaining == 0 {
            self.collapse_subspace()?;
        }
        Ok(())
    }

    fn collapse_subspace(&mut self) -> Result<(), Error> {
        let space = self.timed_effects.subspace.unwrap();
        let actor_id = space.view.actor_id;
        let mut return_move = None;
        if let Some((from, _)) = self
            .piece_position(actor_id)
            .filter(|(at, _)| !base_cell(*at))
        {
            let direction = self.board.direction(space.owner)?;
            let to = self
                .board
                .base_cells()
                .iter()
                .enumerate()
                .filter(|(_, piece)| piece.is_none())
                .filter_map(|(id, _)| battle_position(id))
                .filter(|&at| self.board.contains_base(at))
                .min_by_key(|&at| {
                    let order = -i32::from(direction) * battle_cell(at) as i32;
                    (distance(from, at), order)
                });
            let Some(to) = to else {
                // Retry at the next turn boundary without overwriting an occupant.
                return Ok(());
            };
            self.relocate_for_effect(actor_id, to)?;
            return_move = Some((from, to));
        }
        self.board.set_extra_cells(&[])?;
        self.timed_effects.subspace = None;
        if self.record_action_events {
            self.combat_events.push(CombatEvent::SpaceExpansion {
                actor_id,
                remaining: 0,
                return_move,
            });
        }
        Ok(())
    }
}

pub(crate) mod state;
