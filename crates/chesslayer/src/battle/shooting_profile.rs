use super::{pieces::PieceCatalog, Board, Piece, PieceType, Position, PLAYER};
use chessembly::Program;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlastShape {
    Cross,
    King,
    Nuclear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotPath {
    Forward,
    Orthogonal,
    Queen,
    Lobbed,
    /// Trace the registered movement of this kind, including its blockers.
    Movement(PieceType),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotObstacles {
    Block,
    Ignore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotImpact {
    Direct,
    Blast(BlastShape),
    Penetration {
        initial: u8,
        decay: u8,
        offsets: &'static [i32],
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShotProfile {
    pub base_accuracy: u8,
    pub falloff: u8,
    /// Distance at which the listed base accuracy first applies.
    pub falloff_start: i32,
    pub min_range: i32,
    pub max_range: i32,
    /// Ammunition per attempt. Ordinary enemy weapons pay no shared ammunition.
    pub ammo_cost: u32,
    pub path: ShotPath,
    pub obstacles: ShotObstacles,
    pub impact: ShotImpact,
}

impl ShotProfile {
    pub const fn new(base_accuracy: u8, falloff: u8, max_range: i32, path: ShotPath) -> Self {
        Self {
            base_accuracy,
            falloff,
            falloff_start: 1,
            min_range: 1,
            max_range,
            ammo_cost: 0,
            path,
            obstacles: ShotObstacles::Block,
            impact: ShotImpact::Direct,
        }
    }

    pub(in crate::battle) fn movement_kind(self) -> Option<PieceType> {
        match self.path {
            ShotPath::Movement(kind) => Some(kind),
            _ => None,
        }
    }

    pub(in crate::battle) fn base_chance(
        self,
        board: &Board,
        actor: Piece,
        from: Position,
        to: Position,
        movement: Option<&Program>,
        extends_range: bool,
    ) -> Option<u8> {
        let dx = to.file - from.file;
        let dy = to.rank - from.rank;
        let distance = super::mechanics::distance(from, to);
        let direction = (dx.signum(), dy.signum());
        let aligned = match self.path {
            ShotPath::Movement(kind) => {
                if !(self.min_range..=self.max_range).contains(&distance) {
                    return None;
                }
                let mut board = board.clone();
                board.set_piece(from, Some(Piece { kind, ..actor })).ok()?;
                movement?
                    .execute(&board, from)
                    .ok()?
                    .iter()
                    .any(|action| action.steps().last().is_some_and(|step| step.move_to == to))
            }
            path => {
                let (dx, dy) = if extends_range && distance == self.max_range + 1 {
                    (dx - direction.0, dy - direction.1)
                } else if (self.min_range..=self.max_range).contains(&distance) {
                    (dx, dy)
                } else {
                    return None;
                };
                let orthogonal = dx == 0 || dy == 0;
                let diagonal = dx.abs() == dy.abs();
                match path {
                    ShotPath::Lobbed => true,
                    ShotPath::Orthogonal => orthogonal,
                    ShotPath::Queen => orthogonal || diagonal,
                    ShotPath::Forward => {
                        dy.signum() == -i32::from(board.direction(actor.owner).ok()?)
                            && (dx == 0 || diagonal)
                    }
                    ShotPath::Movement(_) => unreachable!(),
                }
            }
        };
        if !aligned {
            return None;
        }
        if self.obstacles == ShotObstacles::Block
            && (1..distance).any(|step| {
                let at = Position::new(
                    from.file + direction.0 * step,
                    from.rank + direction.1 * step,
                );
                board.piece_at(at).ok().flatten().is_some()
            })
        {
            return None;
        }
        let falloff = (distance - self.falloff_start).max(0) * i32::from(self.falloff);
        Some((i32::from(self.base_accuracy) - falloff).clamp(0, 100) as u8)
    }
}

pub(crate) const MACHINE_GUN_PROFILE: ShotProfile = ShotProfile {
    ammo_cost: 1,
    ..ShotProfile::new(90, 5, 4, ShotPath::Orthogonal)
};
pub(crate) const GRENADE_PROFILE: ShotProfile = ShotProfile {
    impact: ShotImpact::Blast(BlastShape::Cross),
    ..MACHINE_GUN_PROFILE
};
pub(crate) const DICTATOR_PROFILE: ShotProfile = ShotProfile {
    ammo_cost: 1,
    ..ShotProfile::new(100, 25, 3, ShotPath::Queen)
};

/// Base accuracy on an otherwise empty compendium board.
pub(crate) fn compendium_shots(
    catalog: &PieceCatalog,
    kind: PieceType,
    layer: crate::content::pieces::LayerId,
    from: Position,
) -> Option<Vec<(usize, u8)>> {
    let profile = catalog.definition(kind)?.active_abilities_on_layer(layer)
        .iter().find_map(crate::ActiveAbilityDefinition::shot_profile)?;
    let mut board = Board::new(8, 8).ok()?;
    board
        .set_catalog(
            catalog.catalog(),
            vec!["player".into(), "enemy".into()],
            vec![1, -1],
        )
        .ok()?;
    let actor = Piece {
        id: 1,
        kind,
        owner: PLAYER,
    };
    board.set_piece(from, Some(actor)).ok()?;
    let movement = profile
        .movement_kind()
        .and_then(|kind| catalog.definition(kind))
        .and_then(|definition| Program::parse(&(definition.movement)()).ok());
    Some(
        (0..board.cells().len())
            .filter_map(|index| {
                let to = Position::new(
                    (index % board.width()) as i32,
                    (index / board.width()) as i32,
                );
                profile
                    .base_chance(&board, actor, from, to, movement.as_ref(), false)
                    .map(|chance| (index, chance))
            })
            .collect(),
    )
}
