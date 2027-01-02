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
                bounces,
                area,
                penetration_rays,
                hits,
                relocations,
                corpse_changes,
                removals,
                ..
            } => {
                let visible_actor = !stealth_actor(*actor_id)
                    || (self.sight.contains(from)
                        && destination.is_none_or(|at| after.sight.contains(&at))
                        && path.iter().all(|&at| seen(at))
                        && bounces.iter().all(|b| seen(b.at) && b.wall.is_none_or(seen)));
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
                let full_path_visible = path.iter().all(|&at| public_path_cell(at));
                path.retain(|&at| public_path_cell(at));
                if !full_path_visible {
                    bounces.clear();
                } else {
                    bounces.retain(|b| public_path_cell(b.at) && b.wall.is_none_or(public_path_cell));
                }
                area.retain(|&at| public_path_cell(at));
                for ray in penetration_rays.iter_mut() {
                    ray.cells.retain(|&at| public_path_cell(at));
                    ray.contacts.retain(|contact| {
                        public_path_cell(contact.at) && !private_piece_at(contact.piece_id, contact.at)
                    });
                }
                penetration_rays.retain(|ray| !ray.cells.is_empty() || !ray.contacts.is_empty());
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BounceSurface;

    #[test]
    fn redacted_action_clears_or_hides_bounces_when_path_is_concealed() {
        let from = Position::new(0, 2);
        let bounce_at = Position::new(0, 0);
        let wall_at = Position::new(1, 0);
        let to = Position::new(2, 2);
        let event = CombatEvent::ActionResolved {
            action_id: ActionId::Move,
            effect_id: "take_move",
            actor_id: 99,
            from,
            targets: vec![(to, None)],
            destination: Some(to),
            result: ActionResult::None,
            path: vec![from, Position::new(0, 1), bounce_at, Position::new(1, 1), to],
            bounces: vec![BouncePoint {
                at: bounce_at,
                wall: Some(wall_at),
                surface: BounceSurface::WallPiece,
            }],
            area: vec![],
            penetration_rays: vec![],
            hits: vec![],
            relocations: vec![],
            corpse_changes: vec![],
            removals: vec![],
        };

        // Stealth actor with hidden bounce cell is concealed completely.
        let before = FogOfWar {
            stealth: vec![(99, from)],
            sight: [from, to].into_iter().collect(),
        };
        let after = FogOfWar {
            stealth: vec![(99, to)],
            sight: [to].into_iter().collect(),
        };
        assert!(before.visible_event(&after, event.clone()).is_none());

        // Visible actor whose bounce wall cell is hidden must not leak `bounces`.
        let before_public = FogOfWar {
            stealth: vec![(77, Position::new(7, 7))],
            sight: [from, to].into_iter().collect(),
        };
        let after_public = FogOfWar {
            stealth: vec![(77, Position::new(7, 7))],
            sight: [from, to].into_iter().collect(),
        };
        let redacted = before_public
            .visible_event(&after_public, event)
            .expect("visible actor event retained");
        match redacted {
            CombatEvent::ActionResolved { bounces, .. } => {
                assert!(bounces.is_empty(), "hidden path/wall must clear bounces");
            }
            _ => panic!("expected ActionResolved"),
        }
    }

    #[test]
    fn redacted_action_strips_hidden_stealth_penetration_cells_and_contacts() {
        let from = Position::new(3, 6);
        let primary = Position::new(3, 4);
        let visible_rear = Position::new(3, 3);
        let hidden_rear = Position::new(3, 1);
        let event = CombatEvent::ActionResolved {
            action_id: ActionId::Ability(ActiveAbilityId::Shoot),
            effect_id: "penetrating_shot",
            actor_id: 1,
            from,
            targets: vec![(primary, Some(2))],
            destination: Some(from),
            result: ActionResult::Hit,
            path: vec![from, primary],
            bounces: vec![],
            area: vec![visible_rear, hidden_rear],
            penetration_rays: vec![PenetrationRay {
                direction: (0, -1),
                cells: vec![visible_rear, hidden_rear],
                contacts: vec![
                    PenetrationContact {
                        at: visible_rear,
                        piece_id: 3,
                        result: ActionResult::Hit,
                        removed: true,
                    },
                    PenetrationContact {
                        at: hidden_rear,
                        piece_id: 77,
                        result: ActionResult::Miss,
                        removed: false,
                    },
                ],
            }],
            hits: vec![],
            relocations: vec![],
            corpse_changes: vec![],
            removals: vec![],
        };
        let before = FogOfWar {
            stealth: vec![(77, hidden_rear)],
            sight: [from, primary, visible_rear].into_iter().collect(),
        };
        let after = FogOfWar {
            stealth: vec![(77, hidden_rear)],
            sight: [from, primary, visible_rear].into_iter().collect(),
        };
        let redacted = before
            .visible_event(&after, event)
            .expect("visible shooter event retained");
        match redacted {
            CombatEvent::ActionResolved {
                penetration_rays, ..
            } => {
                assert_eq!(penetration_rays.len(), 1);
                assert_eq!(penetration_rays[0].cells, vec![visible_rear]);
                assert_eq!(penetration_rays[0].contacts.len(), 1);
                assert_eq!(penetration_rays[0].contacts[0].piece_id, 3);
            }
            _ => panic!("expected ActionResolved"),
        }
    }
}
