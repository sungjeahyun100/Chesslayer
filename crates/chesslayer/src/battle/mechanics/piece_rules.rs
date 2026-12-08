//! Setup and side-wide rules provided by piece definitions.
use super::*;
use crate::content::statuses::StatusId;
use pieces::PassiveAbility;

impl Battle {
    pub(in crate::battle) fn has_ingredient_lord(&self) -> bool {
        self.board.cells().iter().flatten().any(|p| {
            self.piece_catalog
                .has_passive(p.kind, PassiveAbility::IngredientAura)
        })
    }

    pub(super) fn side_has_passive(&self, owner: PlayerId, ability: PassiveAbility) -> bool {
        self.board
            .cells()
            .iter()
            .flatten()
            .any(|p| p.owner == owner && self.piece_catalog.has_passive(p.kind, ability))
    }

    pub(in crate::battle) fn refresh_ingredient_aura(&mut self) {
        if !self.has_ingredient_lord() {
            return;
        }
        let recipients: Vec<_> = self
            .board
            .base_cells()
            .iter()
            .flatten()
            .filter(|p| p.kind != pieces::CORPSE && !self.status(p.id).ingredient)
            .map(|p| p.id)
            .collect();
        for id in recipients {
            self.grant_setup_status(id, StatusId::Ingredient, 1);
        }
    }

    pub(super) fn configure_piece_rules(&mut self) {
        let blessing = [PLAYER, ENEMY]
            .map(|owner| self.side_has_passive(owner, PassiveAbility::BlessAlliesAtStart));
        self.mechanics.enemy_actions =
            if self.side_has_passive(ENEMY, PassiveAbility::SecondEnemyAction) {
                2
            } else {
                1
            };
        self.refresh_ingredient_aura();
        let pieces: Vec<_> = self.board.cells().iter().flatten().copied().collect();
        for piece in pieces {
            if piece.kind != pieces::CORPSE {
                self.mechanics.statuses.entry(piece.id).or_default();
                if blessing.get(usize::from(piece.owner)) == Some(&true) {
                    self.grant_setup_status(piece.id, StatusId::Blessing, 1);
                }
            }
            self.apply_kind_passive(piece);
        }
    }

    pub(super) fn grant_setup_status(&mut self, target: PieceId, status: StatusId, n: u8) {
        self.execute_effect_follow_up(EffectCommand::ChangeStatus {
            target,
            change: StatusChange::Grant(status, n),
        })
        .expect("setup bonus targets an occupant");
    }

    pub(in crate::battle) fn apply_kind_passive(&mut self, piece: Piece) {
        if self.kind_passives.contains_key(&piece.id) {
            return;
        }
        let Some(bonus) = self
            .piece_definition(piece.kind)
            .map(|d| d.starting_bonuses)
        else {
            return;
        };
        if bonus.ward {
            self.grant_setup_status(piece.id, StatusId::Ward, 1);
        }
        if bonus.agility > 0 {
            self.grant_setup_status(piece.id, StatusId::Agility, bonus.agility);
        }
        if bonus.ward || bonus.agility > 0 {
            self.kind_passives.insert(piece.id, bonus);
        }
    }

    /// Both guests share one bell per side. Enemy selection consumes randomness first.
    pub(super) fn resolve_banquet_bells(&mut self) -> Result<(), Error> {
        let n = self.mechanics.rounds;
        for guest_owner in [ENEMY, PLAYER] {
            if !self.side_has_passive(guest_owner, pieces::PassiveAbility::EternalBanquet) {
                self.mechanics.bell_targets[usize::from(guest_owner)] = None;
                continue;
            }
            if pieces::eternal_guest::MARK_ROUNDS.contains(&n) {
                let mut targets = self.living(if guest_owner == PLAYER { ENEMY } else { PLAYER });
                targets.retain(|(at, p)| {
                    self.board.contains_base(*at) && !self.is_royal_piece(p.id)
                });
                let highest = targets
                    .iter()
                    .map(|(_, p)| self.status(p.id).hunger)
                    .max()
                    .unwrap_or(0);
                targets.retain(|(_, p)| self.status(p.id).hunger == highest);
                if !targets.is_empty() {
                    let draw = self.mechanics.rng.index(targets.len());
                    let selected = if guest_owner == ENEMY {
                        self.mechanics.search_random_arity = Some(targets.len());
                        self.mechanics.search_random_index.take().unwrap_or(draw) % targets.len()
                    } else {
                        draw
                    };
                    let (_, p) = targets[selected];
                    self.mechanics.bell_targets[usize::from(guest_owner)] = Some(p.id);
                    self.events.push(format!(
                        "만찬의 종소리: 다음 수 {}의 허기가 악화됩니다.",
                        self.piece_name(p.kind)
                    ));
                }
            }
            if pieces::eternal_guest::BELL_ROUNDS.contains(&n) {
                if let Some(id) = self.mechanics.bell_targets[usize::from(guest_owner)].take() {
                    if self.piece_position(id).is_some_and(|(at, _)| self.board.contains_base(at)) {
                        self.execute_effect(EffectCommand::ChangeStatus {
                            target: id,
                            change: StatusChange::Grant(StatusId::Hunger, 1),
                        })?;
                        self.events
                            .push("만찬의 종소리: 표시된 기물의 허기가 악화되었습니다.".into());
                    }
                }
            }
        }
        Ok(())
    }
}
