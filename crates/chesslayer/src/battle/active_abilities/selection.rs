//! Ability discovery, target selection, validation and previews.
use super::*;

impl Battle {
    pub(crate) fn enemy_active_ability_name(&self, id: ActiveAbilityId) -> Option<&'static str> {
        let enemy_pieces = self.board.cells().iter().flatten().filter(|piece| piece.owner == ENEMY);
        for &piece in enemy_pieces {
            if let Some(definition) = self.piece_active_abilities(piece).iter().find(|def| def.id == id)
            {
                return Some(definition.name());
            }
            if self.is_boss_actor(piece) {
                for kind in self.absorbed_kinds(piece.id) {
                    if let Some(definition) = self
                        .active_ability_set(piece, Some(kind))
                        .iter()
                        .find(|def| def.id == id)
                    {
                        return Some(definition.name());
                    }
                }
            }
        }
        None
    }

    fn active_ability_set(
        &self,
        actor: Piece,
        copied_kind: Option<PieceType>,
    ) -> &'static [ActiveAbilityDefinition] {
        match copied_kind {
            None => self.piece_active_abilities(actor),
            Some(kind) => self.piece_definition(kind).map_or(&[], |definition| {
                definition.active_abilities_on_layer(definition.initial_layer)
            }),
        }
    }

    pub(super) fn ability_definition(
        &self,
        actor: Piece,
        action: &AbilityAction,
    ) -> Option<&'static ActiveAbilityDefinition> {
        if let Some(kind) = action.copied_kind {
            if !self.is_boss_actor(actor) || !self.absorbed.get(&actor.id)?.contains(&kind) {
                return None;
            }
        }
        self.active_ability_set(actor, action.copied_kind)
            .iter()
            .find(|def| def.id == action.id)
    }

    fn ability_enabled(&self, actor: Piece, definition: &ActiveAbilityDefinition) -> bool {
        if self.turn == ENEMY
            && actor.owner == ENEMY
            && self.mechanics.enemy_bonus_moves > 0
            && self.actions_left <= self.mechanics.enemy_bonus_moves
        {
            return false;
        }
        let condition = match definition.condition {
            Condition::Available => true,
            Condition::OncePerTurn => !self
                .mechanics
                .turn_used
                .contains(&AbilityUse::Active(actor.id, definition.id)),
            Condition::BossActor => self.is_boss_actor(actor),
            Condition::BossEmpty => {
                self.is_boss_actor(actor) && self.bosses.get(&actor.id).is_some_and(|boss| boss.ammo == 0)
            }
        };
        condition
            && (definition.mana_cost == 0
                || self.total_ability_mana_cost(actor, definition)
                    .is_ok_and(|cost| cost.is_none_or(|cost| self.can_afford_mana(cost))))
            && match definition.cost {
                Cost::None => true,
                Cost::BossShell => self.bosses.get(&actor.id).is_some_and(|boss| {
                    u32::from(boss.ammo) >= definition.shot_profile().unwrap().ammo_cost
                }),
                Cost::Ammunition => {
                    actor.owner != PLAYER
                        || self.mechanics.ammo >= definition.shot_profile().unwrap().ammo_cost
                }
                Cost::CorpseBag => self.status(actor.id).corpse_bags > 0,
            }
    }

    pub(super) fn total_ability_mana_cost(
        &self,
        actor: Piece,
        definition: &ActiveAbilityDefinition,
    ) -> Result<Option<u32>, Error> {
        let mode_cost = self.ability_mana_cost(actor, definition.id);
        if actor.owner != PLAYER || definition.mana_cost == 0 {
            Ok(mode_cost)
        } else {
            definition.mana_cost.checked_add(mode_cost.unwrap_or_default())
                .map(Some)
                .ok_or(Error::IllegalAction)
        }
    }

    fn available_ability_targets(
        &self,
        actor: Piece,
        from: Position,
        definition: &ActiveAbilityDefinition,
    ) -> Vec<Position> {
        const CLOCKWISE: [(i32, i32); 8] = [
            (0, -1),
            (1, -1),
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
        ];
        let offset = |dx, dy| Position::new(from.file + dx, from.rank + dy);
        match definition.targeting {
            Targeting::Origin => vec![from],
            Targeting::AdjacentUnmarked => self.explosive_plant_targets(from),
            Targeting::Ignition => {
                if self.explosive_centers().is_empty() {
                    vec![]
                } else {
                    vec![from]
                }
            }
            Targeting::AdjacentDirection => CLOCKWISE
                .into_iter()
                .map(|(dx, dy)| offset(dx, dy))
                .filter(|&at| self.board.contains(at))
                .collect(),
            Targeting::OrthogonalThroughCorpses => {
                let mut targets = vec![];
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    for n in 1.. {
                        let at = offset(dx * n, dy * n);
                        let Ok(occupant) = self.board.piece_at(at) else {
                            break;
                        };
                        targets.push(at);
                        if occupant.is_some_and(|q| q.kind != pieces::CORPSE) {
                            break;
                        }
                    }
                }
                targets
            }
            targeting => self
                .board
                .base_cells()
                .iter()
                .enumerate()
                .filter_map(|(index, piece)| {
                    let piece = (*piece)?;
                    let width = self.board.width();
                    let at = Position::new((index % width) as i32, (index / width) as i32);
                    let adjacent =
                        (at.file - from.file).abs().max((at.rank - from.rank).abs()) == 1;
                    let valid = match targeting {
                        Targeting::Shot => {
                            piece.kind != pieces::CORPSE
                                && piece.owner < 2
                                && piece.owner != actor.owner
                                && self
                                    .shot_hit_chance(from, at, definition.shot_profile().unwrap())
                                    .is_some()
                        }
                        Targeting::AdjacentNonRoyal { pawn_only } => {
                            adjacent
                                && piece.owner < 2
                                && piece.kind != pieces::CORPSE
                                && !self.is_royal_piece(piece.id)
                                && (!pawn_only || self.piece_catalog.is_pawn(piece.kind))
                        }
                        Targeting::NamedTyphoon => {
                            piece.kind != pieces::TYPHOON_PAWN && {
                                // The displayed name is explicitly part of this ability's rules.
                                let name = self
                                    .combat_stats
                                    .get(&piece.id)
                                    .and_then(|stats| stats.name.as_deref())
                                    .unwrap_or_else(|| self.piece_name(piece.kind));
                                name.contains("템페스트") || name.contains("태풍")
                            }
                        }
                        Targeting::Enemies { .. } => piece.owner == 1 - actor.owner,
                        _ => unreachable!(),
                    };
                    valid.then_some(at)
                })
                .collect(),
        }
    }

    fn raw_ability_actions(
        &self,
        actor: Piece,
        from: Position,
        copied_kind: Option<PieceType>,
    ) -> Vec<AbilityAction> {
        let kind = copied_kind.unwrap_or(actor.kind);
        if !timed_effects::base_cell(from) || !self.can_act(Piece { kind, ..actor }) {
            return vec![];
        }
        self.active_ability_set(actor, copied_kind)
            .iter()
            .filter(|definition| self.ability_enabled(actor, definition))
            .flat_map(|definition| {
                if matches!(definition.targeting, Targeting::Enemies { .. }) {
                    return vec![]; // Multi-target reposition has a separate selection pool.
                }
                let selections = match (definition.targeting, definition.effect) {
                    (_, ActiveAbilityEffect::FloorOne(ability)) => {
                        self.floor_one_selections(actor, from, ability)
                    }
                    (Targeting::Custom(find, count), _) => {
                        find(self, actor, from)
                            .into_iter()
                            .filter(|targets| {
                                targets.len() == count
                                    && targets.iter().enumerate().all(|(index, &at)| {
                                        timed_effects::base_cell(at) && !targets[..index].contains(&at)
                                    })
                            })
                            .collect()
                    }
                    _ => self
                        .available_ability_targets(actor, from, definition)
                        .into_iter()
                        .filter(|&at| timed_effects::base_cell(at))
                        .map(|at| vec![at])
                        .collect(),
                };
                selections
                    .into_iter()
                    .map(|targets| AbilityAction {
                        from,
                        id: definition.id,
                        copied_kind,
                        targets,
                    })
                    .collect()
            })
            .collect()
    }

    pub(in crate::battle) fn raw_battle_abilities(
        &self,
        actor: Piece,
        from: Position,
    ) -> impl Iterator<Item = AbilityAction> {
        self.raw_special_actions(actor, from)
            .into_iter()
            .filter_map(|action| match action {
                BattleAction::Ability(action) => Some(action),
                BattleAction::Move(_) => None,
            })
    }

    pub(in crate::battle) fn raw_special_actions(&self, actor: Piece, from: Position) -> Vec<BattleAction> {
        if !self.can_act(actor) {
            return vec![];
        }
        let mut result = self.ordered_special_actions(actor, from, None);
        if self.is_boss_actor(actor) {
            for kind in self.absorbed_kinds(actor.id) {
                result.extend(self.ordered_special_actions(actor, from, Some(kind)));
            }
        }
        result
    }

    fn ordered_special_actions(
        &self,
        actor: Piece,
        from: Position,
        copied_kind: Option<PieceType>,
    ) -> Vec<BattleAction> {
        let mut actions: Vec<_> = self
            .raw_ability_actions(actor, from, copied_kind)
            .into_iter()
            .map(BattleAction::Ability)
            .collect();
        // Dining grants an ordinary capture. It can still spend a move right or promote.
        let kind = copied_kind.unwrap_or(actor.kind);
        if !self.piece_catalog.has_boss_rules(kind)
            && self.can_act(Piece { kind, ..actor })
            && self.status(actor.id).dining
        {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let at = Position::new(from.file + dx, from.rank + dy);
                    if self
                        .board
                        .piece_at(at)
                        .ok()
                        .flatten()
                        .is_some_and(|piece| piece.kind == pieces::CORPSE)
                    {
                        let mut step = ActionStep::new(from, at, at, Effect::Take);
                        step.transition = copied_kind.map(|kind| format!("boss_copy:{kind}:"));
                        actions.push(BattleAction::Move(DefaultAction::one(step)));
                    }
                }
            }
        }
        // Indexed enemy commands use this action order.
        actions.sort_by_key(|action| {
            let at = action.target();
            match action {
                BattleAction::Ability(action) => match action.id {
                    ActiveAbilityId::CorpseThrow
                    | ActiveAbilityId::Feast
                    | ActiveAbilityId::SelfDestruct
                    | ActiveAbilityId::BossShot
                    | ActiveAbilityId::BossReload => (0, 0, 0, 0),
                    ActiveAbilityId::TyphoonShift => (1, at.rank, at.file, 0),
                    _ => (1, at.rank, at.file, 2),
                },
                BattleAction::Move(_) => (1, at.rank, at.file, 1),
            }
        });
        actions
    }

    pub(in crate::battle) fn group_ability_candidates(
        &self,
        actor: Piece,
        from: Position,
        enforce_turn: bool,
    ) -> Vec<AbilityCandidate> {
        if !timed_effects::base_cell(from)
            || (enforce_turn
                && (actor.owner != self.turn
                    || self.pending_choice().is_some()
                    || self.is_time_stopped(self.turn)))
            || (!self.player_uses_mana_movement()
                && self.normal_actions_used >= self.side_actions(actor.owner)
                && !self.limiter.contains_key(&actor.id))
            || self
                .limiter
                .get(&actor.id)
                .is_some_and(|s| s.moves_left == 0)
            || (self.limiter_turn
                && !self.limiter.contains_key(&actor.id)
                && self.normal_actions_used >= self.side_actions(actor.owner))
        {
            return vec![];
        }
        if !self.can_act(actor)
            || (enforce_turn && self.is_boss_actor(actor) && !self.boss_slot_available(actor.id, false))
        {
            return vec![];
        }
        let copied = if self.is_boss_actor(actor) {
            self.absorbed_kinds(actor.id)
        } else {
            vec![]
        };
        std::iter::once(None).chain(copied.into_iter().map(Some))
            .flat_map(|copied_kind| self.active_ability_set(actor, copied_kind).iter()
                .filter_map(move |definition| {
                    let Targeting::Enemies { min, max } = definition.targeting else {
                        return None;
                    };
                    if !self.ability_enabled(actor, definition)
                        || (enforce_turn && !self.can_afford_ability_mana(actor, definition.id))
                    {
                        return None;
                    }
                    let targets = self.available_ability_targets(actor, from, definition);
                    (targets.len() >= min).then_some(AbilityCandidate {
                        from,
                        id: definition.id,
                        copied_kind,
                        targets,
                        min_targets: min,
                        max_targets: max,
                        ordered_targets: vec![],
                        definition,
                    })
                }))
            .collect()
    }

    pub(in crate::battle) fn ability_candidates_from(
        &self,
        from: Position,
        actions: Vec<BattleAction>,
        groups: Vec<AbilityCandidate>,
    ) -> Result<Vec<AbilityCandidate>, Error> {
        let actor = self.board.piece_at(from)?.ok_or(Error::IllegalAction)?;
        let mut candidates = Vec::<AbilityCandidate>::new();
        for action in actions {
            let BattleAction::Ability(action) = action else {
                continue;
            };
            if let Some(candidate) = candidates.iter_mut().find(|candidate| {
                candidate.id == action.id && candidate.copied_kind == action.copied_kind
            }) {
                if candidate.max_targets > 1 {
                    for &at in &action.targets {
                        if !candidate.targets.contains(&at) {
                            candidate.targets.push(at);
                        }
                    }
                    candidate.ordered_targets.push(action.targets);
                } else {
                    candidate.targets.extend(action.targets);
                }
            } else {
                let definition = self
                    .ability_definition(actor, &action)
                    .ok_or(Error::IllegalAction)?;
                let count = action.targets.len();
                candidates.push(AbilityCandidate {
                    from,
                    id: action.id,
                    copied_kind: action.copied_kind,
                    ordered_targets: if count > 1 {
                        vec![action.targets.clone()]
                    } else {
                        vec![]
                    },
                    targets: action.targets,
                    min_targets: count,
                    max_targets: count,
                    definition,
                });
            }
        }
        candidates.extend(groups);
        Ok(candidates)
    }

    pub fn ability_candidates(&self, from: Position) -> Result<Vec<AbilityCandidate>, Error> {
        self.ability_candidates_for_turn(from, true)
    }

    pub(crate) fn ability_candidates_for_turn(
        &self,
        from: Position,
        enforce_turn: bool,
    ) -> Result<Vec<AbilityCandidate>, Error> {
        let (actions, groups) = self.battle_candidates(from, enforce_turn)?;
        self.ability_candidates_from(from, actions, groups)
    }

    pub fn battle_action_hit_chance(&self, action: &BattleAction) -> Option<u8> {
        let BattleAction::Ability(action) = action else {
            return None;
        };
        let actor = self.board.piece_at(action.from).ok().flatten()?;
        let profile = self.ability_definition(actor, action)?.shot_profile()?;
        self.shot_hit_chance(action.from, *action.targets.first()?, profile)
    }

    /// Direct target squares and the hit chance at each one before resolution.
    /// Secondary explosions, penetration and defeat reactions resolve after contact.
    pub(crate) fn action_target_chances(
        &self,
        action: &BattleAction,
    ) -> Vec<(Position, Option<u8>)> {
        match action {
            BattleAction::Move(_) => self
                .action_capture_squares(action)
                .map(|at| (at, None))
                .collect(),
            BattleAction::Ability(ability) => match ability.id {
                ActiveAbilityId::IgniteExplosives => self
                    .ignition_area(&self.explosive_centers())
                    .into_iter()
                    .map(|at| (at, None))
                    .collect(),
                ActiveAbilityId::BossShot => self
                    .boss_battle_shot_area(action)
                    .1
                    .into_iter()
                    .map(|at| (at, self.hit_chance(ability.from, at)))
                    .collect(),
                ActiveAbilityId::BossReload
                | ActiveAbilityId::TyphoonShift
                | ActiveAbilityId::KingReposition => vec![],
                _ => {
                    if let Some(kind) = FloorOneAbility::from_id(ability.id) {
                        return self.floor_one_target_chances(ability, kind);
                    }
                    let chance = self.battle_action_hit_chance(action);
                    ability.targets.iter().map(|&at| (at, chance)).collect()
                }
            },
        }
    }

    pub fn ability_preview(
        &self,
        action: &AbilityAction,
    ) -> (Option<u8>, Vec<Position>, Vec<Vec<Position>>) {
        let Some((actor, definition)) =
            self.board
                .piece_at(action.from)
                .ok()
                .flatten()
                .and_then(|actor| {
                    self.ability_definition(actor, action)
                        .map(|def| (actor, def))
                })
        else {
            return (None, vec![], vec![]);
        };
        let at = action.targets.first().copied().unwrap_or(action.from);
        match definition.effect {
            ActiveAbilityEffect::FloorOne(ability) => {
                (None, self.floor_one_preview(actor, action, ability), vec![])
            }
            ActiveAbilityEffect::IgniteExplosives => {
                (None, self.ignition_area(&self.explosive_centers()), vec![])
            }
            ActiveAbilityEffect::SelfDestruct { shape, .. } => {
                (None, self.blast_cells(at, shape), vec![])
            }
            ActiveAbilityEffect::Shoot(profile) => {
                let (blast, paths) = self.shot_profile_effect_preview(profile, action.from, at);
                (self.shot_hit_chance(action.from, at, profile), blast, paths)
            }
            _ => (None, vec![], vec![]),
        }
    }

    pub(in crate::battle) fn validate_ability_action(&self, action: &AbilityAction) -> Result<(), Error> {
        self.ability_candidates(action.from)?
            .into_iter()
            .any(|candidate| candidate.accepts(action))
            .then_some(())
            .ok_or(Error::IllegalAction)
    }
}
