use super::*;
use pieces::{LayerDefeatReaction, PieceLayer, PieceTurnEndReaction};

impl Battle {
    /// Layer IDs are local to a kind and follow the piece across relocations.
    pub fn active_layer(&self, piece: Piece) -> LayerId {
        self.active_layers
            .get(&piece.id)
            .filter(|(kind, _)| *kind == piece.kind)
            .map(|(_, layer)| *layer)
            .unwrap_or_else(|| {
                self.piece_definition(piece.kind)
                    .map_or(0, |p| p.initial_layer)
            })
    }

    pub(super) fn layer_definition(&self, piece: Piece) -> Option<&'static PieceLayer> {
        self.piece_definition(piece.kind)?
            .layer(self.active_layer(piece))
    }

    pub fn piece_image_key(&self, piece: Piece) -> Option<&'static str> {
        Some(
            self.piece_definition(piece.kind)?
                .image_key(self.active_layer(piece)),
        )
    }

    pub fn active_piece_name(&self, piece: Piece) -> &'static str {
        self.piece_definition(piece.kind)
            .map_or("기물", |p| p.display_name(self.active_layer(piece)))
    }

    pub fn piece_description(&self, piece: Piece) -> Option<&'static str> {
        Some(
            self.piece_definition(piece.kind)?
                .description(self.active_layer(piece)),
        )
    }

    pub fn piece_movement(&self, piece: Piece) -> Option<String> {
        self.piece_definition(piece.kind)?
            .movement_source(self.active_layer(piece))
    }

    pub(super) fn active_capture_condition(&self, piece: Piece) -> CaptureCondition {
        self.layer_definition(piece)
            .and_then(|layer| layer.capture_condition)
            .or_else(|| {
                self.piece_definition(piece.kind)
                    .map(|p| p.capture_condition)
            })
            .unwrap_or(CaptureCondition::Default)
    }

    pub(super) fn layer_defeat_reaction(&self, piece: Piece) -> Option<LayerDefeatReaction> {
        self.layer_definition(piece)?.on_defeat
    }

    fn piece_enemy_turn_end_reaction(&self, piece: Piece) -> Option<PieceTurnEndReaction> {
        self.layer_definition(piece)
            .and_then(|layer| layer.on_enemy_turn_end)
            .or_else(|| self.piece_definition(piece.kind)?.on_enemy_turn_end)
    }

    pub(super) fn enemy_royal_objective_locked(&self) -> bool {
        self.piece_position(self.royal_id)
            .and_then(|(_, piece)| self.piece_definition(piece.kind))
            .is_some_and(|definition| definition.locks_royal_objective)
    }

    pub(super) fn advance_enemy_turn_end_layers(&mut self) -> Result<(), Error> {
        let scheduled: Vec<_> = self
            .living(ENEMY)
            .into_iter()
            .filter(|(_, piece)| self.piece_enemy_turn_end_reaction(*piece).is_some())
            .map(|(_, piece)| piece.id)
            .collect();
        for id in scheduled {
            if let Some((at, piece)) = self
                .piece_position(id)
                .filter(|(_, piece)| piece.owner == ENEMY)
            {
                if let Some(react) = self.piece_enemy_turn_end_reaction(piece) {
                    react(self, piece, at)?;
                }
            }
        }
        Ok(())
    }

    /// Apply a registered form at the same square, preserving the board piece and roster entry.
    /// A form with entry stats resets HP, attack and their transient modifiers.
    pub fn transition_piece_layer(&mut self, at: Position, layer: LayerId) -> Result<(), Error> {
        let piece = self.board.piece_at(at)?.ok_or(Error::IllegalAction)?;
        let definition = self
            .piece_definition(piece.kind)
            .ok_or(Error::IllegalAction)?;
        if !definition.has_layer(layer) {
            return Err(Error::IllegalAction);
        }
        if self.active_layer(piece) == layer {
            return Ok(());
        }
        if layer == definition.initial_layer {
            self.active_layers.remove(&piece.id);
        } else {
            self.active_layers.insert(piece.id, (piece.kind, layer));
        }
        if let Some((health, attack)) = definition
            .layer(layer)
            .and_then(|layer| layer.starting_stats)
        {
            self.apply_layer_entry_stats(piece.id, health, attack);
        }
        Ok(())
    }

    pub(super) fn apply_layer_entry_stats(&mut self, id: PieceId, health: i32, attack: i32) {
        self.set_health(id, health, health);
        let stats = self.stats_mut(id);
        stats.attack = attack;
        stats.temporary_health = 0;
        stats.temporary_attack = 0;
        stats.dies_next_turn = false;
    }

    pub(super) fn initialize_layered_piece(&mut self, piece: Piece) {
        self.active_layers.remove(&piece.id);
        if let Some((health, attack)) = self
            .piece_definition(piece.kind)
            .filter(|definition| !definition.layers.is_empty())
            .and_then(PieceDefinition::initial_stats)
        {
            self.apply_layer_entry_stats(piece.id, health, attack);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;

    const ROOK_LAYER: LayerId = 2;
    static LAYERS: &[PieceLayer] = &[PieceLayer {
        image_key: Some("rook"),
        movement: Some(LayerMovement::Program(pieces::rook::DEFINITION.movement)),
        ..PieceLayer::new(ROOK_LAYER)
    }];
    static DEFINITIONS: &[PieceDefinition] = &[PieceDefinition {
        initial_layer: ROOK_LAYER,
        layers: LAYERS,
        ..pieces::king::DEFINITION
    }];
    static CATALOG: LazyLock<PieceCatalog> = LazyLock::new(|| PieceCatalog::new(DEFINITIONS, &[]));

    #[test]
    fn active_layer_changes_candidates_and_search_state_without_replacing_piece() {
        let from = Position::new(4, 7);
        let to = Position::new(4, 5);
        let mut battle = Battle::with_mode(
            BattleStart {
                players: Battle::standard_roster()
                    .into_iter()
                    .filter(|p| p.kind == KING)
                    .collect(),
                encounter: Encounter {
                    enemies: vec![EnemyPiece {
                        id: 100,
                        kind: KING,
                        position: Position::new(7, 0),
                    }],
                    royal_id: 100,
                    additional_royal_ids: vec![],
                },
            },
            BattleOptions::default(),
            &mut Rng::new(1),
            &CATALOG,
            BattleRules::default(),
        )
        .unwrap();
        let piece = battle.board.piece_at(from).unwrap().unwrap();
        let opening_hash = battle.search_hash();
        let candidate = battle
            .generated_battle_actions(from)
            .unwrap()
            .into_iter()
            .find(|candidate| candidate.action().destination() == to)
            .unwrap();
        let projected = candidate.project(None, None, 0).unwrap();
        assert_eq!(projected.board.piece_at(to).unwrap(), Some(piece));
        assert_eq!(projected.active_layer(piece), ROOK_LAYER);
        let action = candidate.into_action();
        assert_eq!(battle.piece_image_key(piece), Some("rook"));
        assert_eq!(
            battle.transition_piece_layer(from, 1),
            Err(Error::IllegalAction)
        );
        assert_eq!(battle.search_hash(), opening_hash);

        battle.transition_piece_layer(from, 0).unwrap();
        assert_eq!(battle.board.piece_at(from).unwrap(), Some(piece));
        assert_eq!(battle.player_pieces()[0].origin, from);
        assert!(battle.is_royal_piece(piece.id));
        assert_eq!(battle.piece_image_key(piece), Some("king"));
        assert_ne!(battle.search_hash(), opening_hash);
        assert_eq!(
            battle.apply_battle_action(&action),
            Err(Error::IllegalAction)
        );

        battle.transition_piece_layer(from, ROOK_LAYER).unwrap();
        assert_eq!(battle.search_hash(), opening_hash);
        battle.apply_battle_action(&action).unwrap();
        assert_eq!(battle.search_hash(), projected.search_hash());
    }
}
