//! An unsaved battle board for trying the real piece rules without an expedition.
use crate::{
    content::{pieces, upgrades},
    game::{AbilityView, CellEffectView},
    AbilityAction, ActiveAbilityId, Battle, BattleAction, CombatStats, Effect,
    PieceId, PieceType, PlayerId, Position, ENEMY, PLAYER,
};
use serde::Serialize;

fn position(cell: usize) -> Result<Position, String> {
    if cell >= 64 {
        return Err("보드 밖의 칸입니다.".into());
    }
    Ok(Position::new((cell % 8) as i32, (cell / 8) as i32))
}
fn cell(pos: Position) -> usize {
    (pos.rank as usize) * 8 + pos.file as usize
}
fn battle_error(error: crate::Error) -> String {
    match error {
        crate::Error::InvalidSetup => "그 칸에 기물을 배치할 수 없습니다.".into(),
        crate::Error::IllegalAction => "현재 기물에 허용되지 않는 행동입니다.".into(),
        crate::Error::Finished => "진행할 수 없는 보드 상태입니다.".into(),
        _ => format!("행동을 수행할 수 없습니다: {error:?}"),
    }
}

#[derive(Serialize)]
pub struct SandboxPiece {
    pub id: u32,
    pub kind: PieceType,
    pub layer: pieces::LayerId,
    pub key: &'static str,
    pub image_key: &'static str,
    pub movement: Option<String>,
    pub can_act: bool,
    pub name: &'static str,
    pub description: &'static str,
    pub owner: PlayerId,
    pub cell: usize,
    pub stats: CombatStats,
    pub statuses: Vec<crate::VisibleStatus>,
    pub dice_roll: Option<u8>,
    pub ward: bool,
}
#[derive(Serialize)]
pub struct SandboxAction {
    pub index: usize,
    pub target: usize,
    pub destination: usize,
    pub capture: bool,
    pub special: bool,
    pub ability_id: Option<ActiveAbilityId>,
    pub ability_name: Option<&'static str>,
    pub promotion: Option<PieceType>,
    pub route: Option<Vec<usize>>,
    pub chance: Option<u8>,
    pub blast: Vec<usize>,
    pub paths: Vec<Vec<usize>>,
}
#[derive(Serialize)]
pub struct SandboxSelfDestruct {
    pub name: &'static str,
    pub blast: Vec<usize>,
}
#[derive(Serialize)]
pub struct SandboxChoice {
    pub name: String,
    pub targets: Vec<u32>,
    pub can_finish: bool,
}
#[derive(Serialize)]
pub struct SandboxSnapshot {
    pub pieces: Vec<SandboxPiece>,
    pub actions: Vec<SandboxAction>,
    pub abilities: Vec<AbilityView>,
    pub self_destruct: Option<SandboxSelfDestruct>,
    pub cell_effects: Vec<CellEffectView>,
    pub fallout: Vec<SandboxFallout>,
    pub turn: PlayerId,
    pub actions_left: u8,
    pub choice: Option<SandboxChoice>,
    pub events: Vec<String>,
    pub mana: u32,
    pub ammo: u32,
    pub relics: Vec<crate::content::Relic>,
    pub dead_pawns: Vec<SandboxDeadPawn>,
}
#[derive(Serialize)]
pub struct SandboxDeadPawn {
    pub id: PieceId,
    pub name: &'static str,
}
#[derive(Serialize)]
pub struct SandboxFallout {
    pub cell: usize,
    pub remaining: u32,
}
#[derive(Clone)]
pub struct Sandbox {
    battle: Battle,
    next_id: u32,
    ammo: u32,
}
impl Sandbox {
    pub fn new() -> Result<Self, String> {
        let mut battle = Battle::sandbox_with_catalog(
            pieces::registry(), upgrades::upgrade_tree(), crate::battle::movement_costs::expedition_rules(),
        ).map_err(battle_error)?;
        battle.set_ammunition(10);
        Ok(Self {
            battle,
            next_id: 1,
            ammo: 10,
        })
    }
    pub fn clear(&mut self) -> Result<(), String> {
        let mana = self.battle.mana().expect("sandbox mana");
        let catalog = self.battle.piece_catalog();
        self.battle = Battle::sandbox_with_catalog(catalog, self.battle.upgrade_tree(), crate::battle::movement_costs::expedition_rules())
            .map_err(battle_error)?;
        self.battle.set_mana(mana).map_err(battle_error)?;
        self.ammo = 10;
        self.battle.set_ammunition(self.ammo);
        Ok(())
    }
    pub fn set_relic(&mut self, relic: crate::content::Relic, enabled: bool) -> Result<(), String> {
        self.battle.sandbox_set_relic(relic, enabled)
    }
    pub fn place(&mut self, kind: PieceType, owner: PlayerId, at: usize) -> Result<(), String> {
        self.battle
            .sandbox_place(self.next_id, kind, owner, position(at)?)
            .map_err(battle_error)?;
        self.next_id += 1;
        Ok(())
    }
    pub fn remove(&mut self, at: usize) -> Result<(), String> {
        self.battle
            .sandbox_remove(position(at)?)
            .map_err(battle_error)
    }
    pub fn change_kind(&mut self, at: usize, kind: PieceType) -> Result<(), String> {
        self.battle
            .sandbox_change_kind(position(at)?, kind)
            .map_err(battle_error)
    }
    pub fn resolve_choice(&mut self, target: u32) -> Result<(), String> {
        let mut next = self.clone();
        let turn = next.battle.turn;
        next.battle.resolve_choice(target)?;
        next.finish_action(turn)?;
        *self = next;
        Ok(())
    }
    pub fn act(&mut self, from: usize, index: usize) -> Result<(), String> {
        let actions = self
            .battle
            .sandbox_battle_actions(position(from)?)
            .map_err(battle_error)?;
        let action = actions.get(index).ok_or("이동할 수 없는 칸입니다.")?;
        self.battle
            .sandbox_apply_battle_action(action)
            .map_err(battle_error)?;
        self.resource_effects();
        Ok(())
    }
    pub fn use_ability(
        &mut self,
        from: usize,
        id: ActiveAbilityId,
        targets: Vec<usize>,
    ) -> Result<(), String> {
        let action = BattleAction::Ability(AbilityAction {
            from: position(from)?,
            id,
            targets: targets
                .into_iter()
                .map(position)
                .collect::<Result<_, _>>()?,
            copied_kind: None,
        });
        self.battle
            .sandbox_apply_battle_action(&action)
            .map_err(battle_error)?;
        self.resource_effects();
        Ok(())
    }
    pub fn detonate(&mut self, from: usize) -> Result<(), String> {
        self.use_ability(from, ActiveAbilityId::SelfDestruct, vec![from])
    }
    pub fn progress_effects(&mut self) -> Result<(), String> {
        self.battle.sandbox_progress_effects().map_err(battle_error)?;
        if let Some(policy) = self.battle.mana_policy() {
            self.battle.recover_mana(policy.turn_start);
        }
        self.resource_effects();
        Ok(())
    }

    fn resource_effects(&mut self) {
        let (mana, ammo) = self.battle.take_resource_effects();
        self.battle.adjust_mana(mana).expect("sandbox mana");
        self.ammo = self.ammo.saturating_add_signed(ammo).min(10);
        self.battle.set_ammunition(self.ammo);
    }

    pub fn set_mana(&mut self, amount: u32) {
        self.battle.set_mana(amount).expect("sandbox mana");
    }

    fn finish_action(&mut self, previous_turn: PlayerId) -> Result<(), String> {
        self.resource_effects();
        // The editor has no enemy AI. A forced turn still advances both sides' effects.
        let mut begin_player_turn = previous_turn == ENEMY && self.battle.turn == PLAYER;
        if self.battle.turn == ENEMY && self.battle.pending_choice().is_none() {
            self.battle.end_turn().map_err(battle_error)?;
            begin_player_turn = self.battle.turn == PLAYER;
        }
        if begin_player_turn {
            if let Some(policy) = self.battle.mana_policy() {
                self.battle.recover_mana(policy.turn_start);
            }
            self.resource_effects();
        }
        Ok(())
    }
    pub fn snapshot(&self, selected: Option<usize>) -> SandboxSnapshot {
        let pieces = self
            .battle
            .board
            .cells()
            .iter()
            .enumerate()
            .filter_map(|(at, piece)| {
                let piece = (*piece)?;
                let definition = self.battle.piece_definition(piece.kind)?;
                Some(SandboxPiece {
                    id: piece.id,
                    kind: piece.kind,
                    layer: self.battle.active_layer(piece),
                    key: definition.key,
                    image_key: self.battle.piece_image_key(piece).unwrap_or(definition.key),
                    movement: self.battle.piece_movement(piece),
                    can_act: self.battle.can_act(piece),
                    name: self.battle.active_piece_name(piece),
                    description: self
                        .battle
                        .piece_description(piece)
                        .unwrap_or(definition.description),
                    owner: piece.owner,
                    cell: at,
                    stats: self.battle.stats(piece.id),
                    statuses: self.battle.visible_statuses(piece.id),
                    dice_roll: self.battle.gambler_die(piece.id),
                    ward: self.battle.has_ward(piece.id),
                })
            })
            .collect();
        let selected = selected.and_then(|at| position(at).ok()).and_then(|from| {
            let piece = self.battle.board.piece_at(from).ok().flatten()?;
            Some((from, piece.id))
        });
        let candidates = selected
            .and_then(|(from, _)| self.battle.sandbox_ability_candidates(from).ok())
            .unwrap_or_default();
        let abilities = selected.map_or_else(Vec::new, |(_, id)| {
            AbilityView::for_piece(&self.battle, id, &candidates)
        });
        let self_destruct = abilities.iter().find_map(|ability| {
            let target = ability.targets.first()?;
            (ability.id == ActiveAbilityId::SelfDestruct).then(|| SandboxSelfDestruct {
                name: ability.name,
                blast: target.blast.clone(),
            })
        });
        let actions = selected
            .and_then(|(from, _)| self.battle.sandbox_battle_actions(from).ok())
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .filter_map(|(index, action)| {
                let occupied = |at| self.battle.board.piece_at(at).ok().flatten().is_some();
                let from = action.from();
                let destination = action.destination();
                let mut view = SandboxAction {
                    index,
                    target: cell(destination),
                    destination: cell(destination),
                    capture: false,
                    special: false,
                    ability_id: None,
                    ability_name: None,
                    promotion: None,
                    route: None,
                    chance: None,
                    blast: vec![],
                    paths: vec![],
                };
                match action {
                    BattleAction::Move(movement) => {
                        let last = movement.steps().last().expect("actions have a step");
                        view.capture = movement.steps().any(|step| {
                            !matches!(step.effect, Effect::Move | Effect::Shift)
                                && occupied(step.take)
                        });
                        if destination == from && movement.first.take != from {
                            view.target = cell(movement.first.take);
                        }
                        view.promotion = last.transition.as_deref().and_then(|key| {
                            self.battle
                                .piece_catalog()
                                .definition_for_key(key)
                                .map(|definition| definition.kind)
                        });
                        view.route = movement
                            .route
                            .map(|route| route.into_iter().map(cell).collect());
                    }
                    BattleAction::Ability(ability) => {
                        if matches!(
                            ability.id,
                            ActiveAbilityId::SelfDestruct
                                | ActiveAbilityId::Feast
                                | ActiveAbilityId::BossReload
                                | ActiveAbilityId::KingReposition
                        ) {
                            return None;
                        }
                        let target = ability.targets[0];
                        let (chance, blast, paths) = self.battle.ability_preview(&ability);
                        view.target = cell(target);
                        view.capture =
                            ability.id != ActiveAbilityId::TyphoonShift && occupied(target);
                        view.special = true;
                        view.ability_id = Some(ability.id);
                        view.ability_name = candidates
                            .iter()
                            .find(|candidate| {
                                candidate.id == ability.id
                                    && candidate.copied_kind == ability.copied_kind
                            })
                            .map(|candidate| candidate.name());
                        view.chance = chance;
                        view.blast = blast.into_iter().map(cell).collect();
                        view.paths = paths
                            .into_iter()
                            .map(|path| path.into_iter().map(cell).collect())
                            .collect();
                    }
                }
                Some(view)
            })
            .collect();
        let choice = self.battle.pending_choice().map(|view| SandboxChoice {
            name: view.name,
            targets: view.targets,
            can_finish: view.can_finish,
        });
        SandboxSnapshot {
            pieces,
            actions,
            abilities,
            self_destruct,
            cell_effects: CellEffectView::for_battle(&self.battle),
            fallout: self
                .battle
                .fallout_cells()
                .into_iter()
                .map(|(pos, remaining)| SandboxFallout {
                    cell: cell(pos),
                    remaining,
                })
                .collect(),
            turn: self.battle.turn,
            actions_left: self.battle.actions_left,
            choice,
            events: self.battle.events.clone(),
            mana: self.battle.mana().expect("sandbox mana"),
            ammo: self.ammo,
            relics: self.battle.sandbox_relics().to_vec(),
            dead_pawns: self
                .battle
                .player_pieces()
                .iter()
                .filter(|p| p.position.is_none() && self.battle.piece_catalog().is_pawn(p.kind))
                .map(|p| SandboxDeadPawn {
                    id: p.id,
                    name: self.battle.piece_name(p.kind),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_preserves_the_global_registry_and_upgrade_tree_on_clear() {
        let mut sandbox = Sandbox::new().unwrap();
        for _ in 0..2 {
            assert!(std::ptr::eq(sandbox.battle.piece_catalog(), pieces::registry()));
            sandbox.place(pieces::ROOK, PLAYER, 36).unwrap();
            sandbox.place(pieces::PAWN, PLAYER, 35).unwrap();
            let view = sandbox.snapshot(Some(35));
            assert_eq!(sandbox.battle.upgrade_tree().edges().map(|edge| edge.key).collect::<Vec<_>>(), upgrades::upgrade_tree().edges().map(|edge| edge.key).collect::<Vec<_>>());
            assert!(!view.actions.is_empty());
            sandbox.clear().unwrap();
        }
    }

    #[test]
    fn fallout_snapshot_shares_the_overlay_cells_and_tracks_the_creator() {
        let mut sandbox = Sandbox::new().unwrap();
        let center = 27;
        sandbox
            .place(pieces::TACTICAL_NUKE_DRONE, PLAYER, center)
            .unwrap();
        sandbox.detonate(center).unwrap();

        let snapshot = sandbox.snapshot(None);
        let effects: Vec<_> = snapshot
            .cell_effects
            .iter()
            .map(|effect| (effect.cell, effect.remaining))
            .collect();
        let overlay: Vec<_> = snapshot
            .fallout
            .iter()
            .map(|effect| (effect.cell, effect.remaining))
            .collect();
        assert_eq!(effects, overlay);
        let effect = snapshot
            .cell_effects
            .iter()
            .find(|effect| effect.cell == center)
            .unwrap();
        let view = serde_json::to_value(effect).unwrap();
        assert_eq!(view["id"], "fallout");
        assert_eq!(
            view["source"],
            serde_json::json!({"owner": PLAYER, "piece_id": 1})
        );

        sandbox.progress_effects().unwrap();
        let next = sandbox.snapshot(None);
        let next_effect = next
            .cell_effects
            .iter()
            .find(|effect| effect.cell == center)
            .unwrap();
        assert_eq!(next_effect.expires_at_round, effect.expires_at_round);
        assert_eq!(next_effect.remaining, effect.remaining - 1);
    }

    #[test]
    fn sandbox_uses_the_advertised_group_targets_for_repositioning() {
        let mut sandbox = Sandbox::new().unwrap();
        let from = 60;
        let first = 8;
        let second = 15;
        sandbox.place(pieces::TEMPEST_KING, PLAYER, from).unwrap();
        sandbox.place(pieces::PAWN, ENEMY, first).unwrap();
        sandbox.place(pieces::ROOK, ENEMY, second).unwrap();

        let snapshot = sandbox.snapshot(Some(from));
        let ability = snapshot
            .abilities
            .iter()
            .find(|ability| ability.id == ActiveAbilityId::KingReposition)
            .unwrap();
        assert_eq!((ability.min_targets, ability.max_targets), (2, 2));
        assert_eq!(
            ability
                .targets
                .iter()
                .map(|target| target.cell)
                .collect::<Vec<_>>(),
            vec![first, second]
        );
        assert!(sandbox
            .use_ability(from, ability.id, vec![first, first])
            .is_err());
        assert_eq!(
            sandbox.battle.piece_position(2).unwrap().0,
            position(first).unwrap()
        );
        sandbox
            .use_ability(from, ability.id, vec![first, second])
            .unwrap();
        assert_eq!(
            sandbox.battle.piece_position(2).unwrap().0,
            position(second).unwrap()
        );
        assert_eq!(
            sandbox.battle.piece_position(3).unwrap().0,
            position(first).unwrap()
        );
    }

    #[test]
    fn captures_and_royal_removal_do_not_end_the_sandbox() {
        let mut sandbox = Sandbox::new().unwrap();
        sandbox.place(pieces::KNIGHT, 0, 35).unwrap(); // d4
        sandbox.place(pieces::KING, 1, 20).unwrap(); // e6
        let action = sandbox
            .snapshot(Some(35))
            .actions
            .into_iter()
            .find(|action| action.target == 20)
            .unwrap();
        sandbox.act(35, action.index).unwrap();
        assert_eq!(sandbox.snapshot(None).pieces[0].cell, 20);
        assert!(!sandbox.snapshot(Some(20)).actions.is_empty());
        sandbox.place(pieces::ROOK, 1, 56).unwrap();
        assert!(!sandbox.snapshot(Some(56)).actions.is_empty());
    }

}
