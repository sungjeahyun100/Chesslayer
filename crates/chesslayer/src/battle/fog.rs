//! Observer-relative visibility. The board and its legal actions remain authoritative.
use super::*;

pub(super) fn is_stealth_enemy(catalog: &PieceCatalog, piece: Piece) -> bool {
    piece.owner == ENEMY && conceals_position(catalog, piece)
}

fn conceals_position(catalog: &PieceCatalog, piece: Piece) -> bool {
    catalog.definition(piece.kind).is_some_and(|definition| definition.conceals_position)
}

#[derive(Default)]
pub(crate) struct FogOfWar {
    stealth: Vec<(PieceId, Position)>,
    sight: HashSet<Position>,
}

impl FogOfWar {
    pub(crate) fn has_hidden_enemy(&self) -> bool {
        self.stealth
            .iter()
            .any(|&(_, at)| !self.sight.contains(&at))
    }

    pub(crate) fn hides_piece(&self, id: PieceId) -> bool {
        self.stealth
            .iter()
            .any(|&(piece, at)| piece == id && !self.sight.contains(&at))
    }

    pub(crate) fn hides_cell(&self, at: Position) -> bool {
        !self.sight.contains(&at) && self.stealth.iter().any(|&(_, cell)| cell == at)
    }

    pub(crate) fn hides_index(&self, index: usize) -> bool {
        battle_position(index).is_some_and(|at| self.hides_cell(at))
    }

    pub(crate) fn sees_index(&self, index: usize) -> bool {
        battle_position(index).is_some_and(|at| self.sight.contains(&at))
    }
}

impl Battle {
    /// A piece's capacity for stealth also identifies its position-free enemy command.
    pub(crate) fn is_stealth_enemy(&self, piece: Piece) -> bool {
        is_stealth_enemy(self.piece_catalog, piece)
    }

    pub(crate) fn fog_of_war(&self) -> FogOfWar {
        self.fog_for(PLAYER)
    }

    pub(crate) fn fog_for(&self, observer: PlayerId) -> FogOfWar {
        let stealth: Vec<_> = self
            .board
            .cells()
            .iter()
            .enumerate()
            .filter_map(|(index, piece)| {
                let piece = piece.filter(|&piece| {
                    piece.owner <= ENEMY && piece.owner != observer
                        && conceals_position(self.piece_catalog, piece)
                })?;
                Some((piece.id, self.board.position(index)?))
            })
            .collect();
        if stealth.is_empty() {
            return FogOfWar::default();
        }
        FogOfWar {
            stealth,
            sight: self.side_sight(observer),
        }
    }

    fn side_sight(&self, observer: PlayerId) -> HashSet<Position> {
        let forward = -i32::from(self.board.direction(observer).expect("registered combat side"));
        let mut sight = HashSet::new();
        for (index, piece) in self.board.cells().iter().enumerate() {
            let Some(piece) = piece.filter(|p| p.owner == observer && p.kind != pieces::CORPSE)
            else {
                continue;
            };
            let Some(from) = self.board.position(index) else {
                continue;
            };
            // A friendly blocker is itself visible, even when it stops a ray.
            sight.insert(from);
            if self.piece_catalog.is_pawn(piece.kind) {
                sight.extend(
                    [-1, 1]
                        .map(|dx| Position::new(from.file + dx, from.rank + forward))
                        .into_iter()
                        .filter(|&at| self.board.contains(at)),
                );
            } else if let Ok(actions) = self.piece_actions(piece.kind, from) {
                // The piece's movement generator handles occupied ray endpoints,
                // landing-only jumps and variant-specific paths on this board.
                sight.extend(
                    actions
                        .iter()
                        .flat_map(|action| action.steps().map(|step| step.move_to)),
                );
            }
        }
        sight
    }

    pub(crate) fn redact_combat_events(&mut self, before: &FogOfWar) {
        if self.combat_events.is_empty() {
            return;
        }
        let mut after = self.fog_of_war();
        if after.stealth.is_empty() {
            if before.stealth.is_empty() {
                return;
            }
            after.sight = self.side_sight(PLAYER);
        }
        self.combat_events = std::mem::take(&mut self.combat_events)
            .into_iter()
            .filter_map(|event| before.visible_event(&after, event))
            .collect();
    }
}

impl FogOfWar {
    fn visible_event(&self, after: &Self, mut event: CombatEvent) -> Option<CombatEvent> {
        let seen = |at: Position| self.sight.contains(&at) || after.sight.contains(&at);
        let has_hidden_enemy = self.has_hidden_enemy() || after.has_hidden_enemy();
        let public_path_cell = |at| !has_hidden_enemy || seen(at);
        let private_cell = |at| self.hides_cell(at) || after.hides_cell(at);
        let stealth_actor = |id| {
            self.stealth
                .iter()
                .chain(&after.stealth)
                .any(|&(piece, _)| piece == id)
        };
        let private_piece_at = |id, at| stealth_actor(id) && (private_cell(at) || !seen(at));
        match &mut event {
            CombatEvent::ActionResolved {
                actor_id,
                from,
                targets,
                destination,
                result,
                path,
                area,
                hits,
                relocations,
                corpse_changes,
                removals,
                ..
            } => {
                let visible_actor = !stealth_actor(*actor_id)
                    || (self.sight.contains(from)
                        && destination.is_none_or(|at| after.sight.contains(&at))
                        && path.iter().all(|&at| seen(at)));
                targets.retain(|&(at, id)| {
                    id.map_or_else(|| public_path_cell(at), |id| !private_piece_at(id, at))
                });
                hits.retain(|hit| !private_piece_at(hit.piece_id, hit.at));
                removals.retain(|removed| !private_piece_at(removed.piece_id, removed.at));
                if !visible_actor {
                    targets.retain(|&(_, id)| id.is_some());
                    return (!targets.is_empty() || !hits.is_empty() || !removals.is_empty()).then(
                        || CombatEvent::ConcealedImpact {
                            targets: std::mem::take(targets),
                            result: *result,
                            hits: std::mem::take(hits),
                            removals: std::mem::take(removals),
                        },
                    );
                }
                path.retain(|&at| public_path_cell(at));
                area.retain(|&at| public_path_cell(at));
                relocations.retain(|r| {
                    !stealth_actor(r.piece_id)
                        || (self.sight.contains(&r.from) && after.sight.contains(&r.to))
                });
                corpse_changes.retain(|change| public_path_cell(change.at));
            }
            CombatEvent::StatusTriggered { piece_id, at, .. }
                if private_piece_at(*piece_id, *at) =>
            {
                return None;
            }
            CombatEvent::ChainPull {
                piece_id, from, to, ..
            } if stealth_actor(*piece_id)
                && (!self.sight.contains(from) || !after.sight.contains(to)) =>
            {
                return None;
            }
            CombatEvent::Shotgun {
                toward, rays, hits, ..
            } => {
                if !public_path_cell(*toward) {
                    return None;
                }
                hits.retain(|hit| public_path_cell(hit.at));
                for ray in rays {
                    ray.cells.retain(|&at| public_path_cell(at));
                }
            }
            _ => {}
        }
        Some(event)
    }
}
