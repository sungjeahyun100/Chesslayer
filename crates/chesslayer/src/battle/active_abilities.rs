//! Piece-defined actions resolved by the Chesslayer battle rules.
use super::floor_one::FloorOneAbility;
use super::*;
use crate::content::cell_effects::{FALLOUT, PLAGUE};
use crate::{ActionStep, Effect};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BattleAction {
    Move(DefaultAction),
    Ability(AbilityAction),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbilityAction {
    pub from: Position,
    pub id: ActiveAbilityId,
    pub targets: Vec<Position>,
    pub copied_kind: Option<PieceType>,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ActiveAbilityId {
    Shoot,
    SelfDestruct,
    CorpseThrow,
    Feast,
    Sacrifice,
    TyphoonShift,
    KingReposition,
    BossShot,
    BossReload,
    PlantExplosive,
    IgniteExplosives,
    PositionShift,
    UnequalExchange,
    Vampirism,
    Whirlwind,
    Escort,
    SpaceExpansion,
    TimeStop,
    SpaceErasure,
    Annihilation,
}

impl ActiveAbilityId {
    pub(crate) fn is_native_boss_ability(self) -> bool {
        matches!(self, Self::BossShot | Self::BossReload)
    }

    /// The ability's label shared by all actors and copied kinds.
    pub(crate) fn intent_name(self) -> &'static str {
        use ActiveAbilityDefinition as Ability;

        match self {
            Self::Shoot => "사격",
            Self::SelfDestruct => "자폭",
            Self::CorpseThrow => Ability::CORPSE_THROW.name(),
            Self::Feast => Ability::FEAST.name(),
            Self::Sacrifice => "희생",
            Self::TyphoonShift => Ability::TYPHOON_SHIFT.name(),
            Self::KingReposition => "위치 재배치",
            Self::BossShot => "샷건 발사",
            Self::BossReload => Ability::BOSS_RELOAD.name(),
            Self::PlantExplosive => Ability::PLANT_EXPLOSIVE.name(),
            Self::IgniteExplosives => Ability::IGNITE_EXPLOSIVES.name(),
            Self::PositionShift => Ability::POSITION_SHIFT.name(),
            Self::UnequalExchange => Ability::UNEQUAL_EXCHANGE.name(),
            Self::Vampirism => Ability::VAMPIRISM.name(),
            Self::Whirlwind => Ability::WHIRLWIND.name(),
            Self::Escort => Ability::ESCORT.name(),
            Self::SpaceExpansion => Ability::SPACE_EXPANSION.name(),
            Self::TimeStop => Ability::TIME_STOP.name(),
            Self::SpaceErasure => Ability::SPACE_ERASURE.name(),
            Self::Annihilation => Ability::ANNIHILATION.name(),
        }
    }
}

impl BattleAction {
    pub fn from(&self) -> Position {
        match self {
            Self::Move(action) => action.first.from,
            Self::Ability(action) => action.from,
        }
    }

    pub fn destination(&self) -> Position {
        match self {
            Self::Move(action) => action.steps().last().unwrap().move_to,
            Self::Ability(action) if action.moves_on_board() => self.target(),
            Self::Ability(action) => action.from,
        }
    }

    pub fn target(&self) -> Position {
        match self {
            Self::Move(action) => action.first.take,
            Self::Ability(action) => action.targets.first().copied().unwrap_or(action.from),
        }
    }

    /// Maps the old snapshots, commands and positional selections to the new actions.
    pub fn legacy_action(&self) -> Option<DefaultAction> {
        match self {
            Self::Move(action) => Some(action.clone()),
            Self::Ability(action) => {
                let effect = match action.id {
                    ActiveAbilityId::KingReposition
                    | ActiveAbilityId::PlantExplosive
                    | ActiveAbilityId::IgniteExplosives => return None,
                    id if FloorOneAbility::from_id(id).is_some() => return None,
                    ActiveAbilityId::TyphoonShift => Effect::Shift,
                    _ => Effect::Catch,
                };
                let mut step =
                    ActionStep::new(action.from, self.target(), self.destination(), effect);
                let tag = match action.id {
                    ActiveAbilityId::BossShot => Some("boss_shot"),
                    ActiveAbilityId::BossReload => Some("boss_reload"),
                    _ => None,
                };
                step.transition = match action.copied_kind {
                    Some(kind) => Some(format!("boss_copy:{kind}:{}", tag.unwrap_or_default())),
                    None => tag.map(str::to_owned),
                };
                Some(DefaultAction::one(step))
            }
        }
    }
}

impl AbilityAction {
    pub(super) fn moves_on_board(&self) -> bool {
        matches!(
            self.id,
            ActiveAbilityId::TyphoonShift | ActiveAbilityId::PositionShift
        )
    }

    /// The old initiative, disarm and hunger checks inspect the chosen square
    /// even for board effects whose actual impact extends beyond that square.
    pub(super) fn affected_square(&self) -> Option<Position> {
        (!matches!(
            self.id,
            ActiveAbilityId::TyphoonShift
                | ActiveAbilityId::KingReposition
                | ActiveAbilityId::PlantExplosive
                | ActiveAbilityId::IgniteExplosives
                | ActiveAbilityId::PositionShift
                | ActiveAbilityId::Escort
                | ActiveAbilityId::SpaceErasure
        ))
        .then(|| self.targets.first().copied())
        .flatten()
    }
}

pub struct AbilityCandidate {
    pub from: Position,
    pub id: ActiveAbilityId,
    pub copied_kind: Option<PieceType>,
    pub targets: Vec<Position>,
    pub min_targets: usize,
    pub max_targets: usize,
    /// Complete ordered selections when different cells have different roles.
    pub ordered_targets: Vec<Vec<Position>>,
    definition: &'static ActiveAbilityDefinition,
}

impl AbilityCandidate {
    pub fn name(&self) -> &'static str {
        self.definition.name
    }

    pub fn description(&self) -> &'static str {
        self.definition.description
    }

    pub(crate) fn effect_id(&self) -> &'static str {
        self.definition.effect.id()
    }

    pub(crate) fn is_floor_one(&self) -> bool {
        matches!(self.definition.effect, ActiveAbilityEffect::FloorOne(_))
    }

    pub fn action(&self, targets: Vec<Position>) -> AbilityAction {
        AbilityAction {
            from: self.from,
            id: self.id,
            copied_kind: self.copied_kind,
            targets,
        }
    }

    pub(super) fn accepts(&self, action: &AbilityAction) -> bool {
        self.id == action.id
            && self.copied_kind == action.copied_kind
            && (self.min_targets..=self.max_targets).contains(&action.targets.len())
            && (self.ordered_targets.is_empty() || self.ordered_targets.contains(&action.targets))
            && action
                .targets
                .iter()
                .enumerate()
                .all(|(i, at)| self.targets.contains(at) && !action.targets[..i].contains(at))
    }
}

#[derive(Debug, Clone, Copy)]
enum Condition {
    Available,
    OncePerTurn,
    BossActor,
    BossEmpty,
}

#[derive(Debug, Clone, Copy)]
enum Targeting {
    Origin,
    AdjacentUnmarked,
    Ignition,
    Shot,
    OrthogonalThroughCorpses,
    AdjacentNonRoyal { pawn_only: bool },
    NamedTyphoon,
    AdjacentDirection,
    Enemies { min: usize, max: usize },
    FloorOne,
}

#[derive(Debug, Clone, Copy)]
enum Cost {
    None,
    Ammunition,
    CorpseBag,
    BossShell,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum ActiveAbilityEffect {
    PlantExplosive,
    IgniteExplosives,
    Shoot(ShotProfile),
    SelfDestruct { shape: BlastShape, fallout: bool },
    CorpseThrow,
    Feast,
    Sacrifice { draw: bool, hunger: bool },
    Shift,
    Reposition { shuffle: bool },
    BossShot(ShotProfile),
    BossReload,
    FloorOne(FloorOneAbility),
}

impl ActiveAbilityEffect {
    fn id(self) -> &'static str {
        match self {
            Self::PlantExplosive => "plant_explosive",
            Self::IgniteExplosives => "ignite_explosives",
            Self::Shoot(profile) => match profile.impact {
                ShotImpact::Direct => "direct_shot",
                ShotImpact::Blast(_) => "blast_shot",
                ShotImpact::Penetration { .. } => "penetrating_shot",
            },
            Self::SelfDestruct { fallout: true, .. } => "nuclear_explosion",
            Self::SelfDestruct { .. } => "explosion",
            Self::CorpseThrow => "plague",
            Self::Feast => "grant_move_rights",
            Self::Sacrifice { .. } => "sacrifice",
            Self::Shift => "shift",
            Self::Reposition { shuffle: true } => "shuffle",
            Self::Reposition { .. } => "reposition",
            Self::BossShot(_) => "shotgun",
            Self::BossReload => "reload",
            Self::FloorOne(ability) => ability.effect_id(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum ActionCost {
    Standard,
    Nonmovement,
}

#[derive(Debug, Clone, Copy)]
enum TurnRule {
    ActionBudget,
    EndAfterShot,
    EndTurn,
}

#[derive(Debug, Clone, Copy)]
pub struct ActiveAbilityDefinition {
    id: ActiveAbilityId,
    name: &'static str,
    description: &'static str,
    condition: Condition,
    targeting: Targeting,
    cost: Cost,
    pub(super) effect: ActiveAbilityEffect,
    action_cost: ActionCost,
    turn_rule: TurnRule,
}

impl ActiveAbilityDefinition {
    pub(crate) const POSITION_SHIFT: Self = Self::floor_one(
        FloorOneAbility::PositionShift,
        "위치 쉬프트",
        "다른 기물 하나와 서로의 위치를 교환합니다.",
    );
    pub(crate) const UNEQUAL_EXCHANGE: Self = Self::floor_one(
        FloorOneAbility::UnequalExchange,
        "불평등 교환",
        "모든 시체를 소모해 그 수만큼 무작위 상대 비로얄 기물에 피해 1을 줍니다.",
    );
    pub(crate) const VAMPIRISM: Self = Self::floor_one(
        FloorOneAbility::Vampirism,
        "흡혈",
        "행마 범위의 기물에 피해 2를 주고 자신의 체력을 2 높입니다.",
    );
    pub(crate) const WHIRLWIND: Self = Self::floor_one(
        FloorOneAbility::Whirlwind,
        "소용돌이",
        "자신과 상대 로얄을 제외한 기물의 위치를 뒤섞습니다.",
    );
    pub(crate) const ESCORT: Self = Self::floor_one(
        FloorOneAbility::Escort,
        "연행",
        "상대 비로얄 기물 하나를 인접한 빈 칸으로 끌어옵니다.",
    );
    pub(crate) const SPACE_EXPANSION: Self = Self::floor_one(
        FloorOneAbility::SpaceExpansion,
        "공간 팽창",
        "이후 2수 동안 보드 외곽에 아공간을 엽니다.",
    );
    pub(crate) const TIME_STOP: Self = Self::floor_one(
        FloorOneAbility::TimeStop,
        "시간정지",
        "플레이어가 3턴 동안 턴 종료만 할 수 있게 합니다.",
    );
    pub(crate) const SPACE_ERASURE: Self = Self::floor_one(
        FloorOneAbility::SpaceErasure,
        "공간 삭제",
        "다른 기물 하나를 인접한 빈 칸으로 끌어옵니다.",
    );
    pub(crate) const ANNIHILATION: Self = Self::floor_one(
        FloorOneAbility::Annihilation,
        "소멸",
        "인접한 모든 기물을 체력과 무관하게 제거합니다.",
    );

    const fn floor_one(
        ability: FloorOneAbility,
        name: &'static str,
        description: &'static str,
    ) -> Self {
        Self {
            id: ability.id(),
            name,
            description,
            condition: Condition::Available,
            targeting: Targeting::FloorOne,
            cost: Cost::None,
            effect: ActiveAbilityEffect::FloorOne(ability),
            action_cost: ActionCost::Standard,
            turn_rule: TurnRule::EndTurn,
        }
    }
    pub(crate) const PLANT_EXPLOSIVE: Self = Self {
        id: ActiveAbilityId::PlantExplosive,
        name: "제1의 폭탄",
        description: "인접한 기물 하나에 폭발물을 설치하고 턴을 마칩니다.",
        condition: Condition::Available,
        targeting: Targeting::AdjacentUnmarked,
        cost: Cost::None,
        effect: ActiveAbilityEffect::PlantExplosive,
        action_cost: ActionCost::Standard,
        turn_rule: TurnRule::EndTurn,
    };

    pub(crate) const IGNITE_EXPLOSIVES: Self = Self {
        id: ActiveAbilityId::IgniteExplosives,
        name: "점화",
        description: "폭발물이 붙은 기물과 그 상하좌우 칸에 피해를 주고 턴을 마칩니다.",
        condition: Condition::Available,
        targeting: Targeting::Ignition,
        cost: Cost::None,
        effect: ActiveAbilityEffect::IgniteExplosives,
        action_cost: ActionCost::Standard,
        turn_rule: TurnRule::EndTurn,
    };

    pub(crate) const fn shot(profile: ShotProfile) -> Self {
        Self::named_shot(
            profile,
            "사격",
            "대상을 제자리에서 사격합니다. 기물 행동 1회를 소모합니다.",
        )
    }

    pub(crate) const fn named_shot(
        profile: ShotProfile,
        name: &'static str,
        description: &'static str,
    ) -> Self {
        Self {
            id: ActiveAbilityId::Shoot,
            name,
            description,
            condition: Condition::Available,
            targeting: Targeting::Shot,
            cost: Cost::Ammunition,
            effect: ActiveAbilityEffect::Shoot(profile),
            action_cost: ActionCost::Standard,
            turn_rule: TurnRule::EndAfterShot,
        }
    }

    pub(crate) const fn self_destruct(
        shape: BlastShape,
        fallout: bool,
        name: &'static str,
    ) -> Self {
        Self {
            id: ActiveAbilityId::SelfDestruct,
            name,
            description:
                "자신을 포함한 폭발 범위의 모든 기물을 확정 제거합니다. 아군도 피해를 받습니다.",
            condition: Condition::Available,
            targeting: Targeting::Origin,
            cost: Cost::None,
            effect: ActiveAbilityEffect::SelfDestruct { shape, fallout },
            action_cost: ActionCost::Standard,
            turn_rule: TurnRule::ActionBudget,
        }
    }

    pub(crate) const CORPSE_THROW: Self = Self {
        id: ActiveAbilityId::CorpseThrow,
        name: "시체 투척",
        description: "시체자루 1을 소모해 직선 경로의 한 칸에 2라운드 역병을 생성합니다.",
        condition: Condition::Available,
        targeting: Targeting::OrthogonalThroughCorpses,
        cost: Cost::CorpseBag,
        effect: ActiveAbilityEffect::CorpseThrow,
        action_cost: ActionCost::Standard,
        turn_rule: TurnRule::ActionBudget,
    };

    pub(crate) const FEAST: Self = Self {
        id: ActiveAbilityId::Feast,
        name: "고기다!",
        description:
            "시체자루 1을 소모해 주변 8칸의 황충의 축복 아군 모두에 행마권 1을 부여합니다.",
        condition: Condition::Available,
        targeting: Targeting::Origin,
        cost: Cost::CorpseBag,
        effect: ActiveAbilityEffect::Feast,
        action_cost: ActionCost::Standard,
        turn_rule: TurnRule::ActionBudget,
    };

    pub(crate) const fn sacrifice(pawn_only: bool, draw: bool, hunger: bool) -> Self {
        Self {
            id: ActiveAbilityId::Sacrifice,
            name: if pawn_only {
                "약자 살해"
            } else {
                "묻지마 살해"
            },
            description: if pawn_only {
                "턴당 1회 주변 8칸의 양측 폰 하나를 시체로 만듭니다."
            } else {
                "턴당 1회 주변 8칸의 양측 비로얄 하나를 시체로 만듭니다."
            },
            condition: Condition::OncePerTurn,
            targeting: Targeting::AdjacentNonRoyal { pawn_only },
            cost: Cost::None,
            effect: ActiveAbilityEffect::Sacrifice { draw, hunger },
            action_cost: ActionCost::Standard,
            turn_rule: TurnRule::ActionBudget,
        }
    }

    pub(crate) const TYPHOON_SHIFT: Self = Self {
        id: ActiveAbilityId::TyphoonShift,
        name: "태풍 조정",
        description: "템페스트나 태풍 이름이 붙은 기물과 위치를 교환합니다. 행동 1회를 소모합니다.",
        condition: Condition::Available,
        targeting: Targeting::NamedTyphoon,
        cost: Cost::None,
        effect: ActiveAbilityEffect::Shift,
        action_cost: ActionCost::Standard,
        turn_rule: TurnRule::ActionBudget,
    };

    pub(crate) const fn reposition(shuffle: bool) -> Self {
        Self {
            id: ActiveAbilityId::KingReposition,
            name: if shuffle {
                "위치 뒤섞기"
            } else {
                "위치 교환"
            },
            description: if shuffle {
                "적 기물 2~6기의 위치를 뒤섞습니다. 행동 1회를 소모합니다."
            } else {
                "적 기물 2기의 위치를 교환합니다. 행동 1회를 소모합니다."
            },
            condition: Condition::Available,
            targeting: Targeting::Enemies {
                min: 2,
                max: if shuffle { 6 } else { 2 },
            },
            cost: Cost::None,
            effect: ActiveAbilityEffect::Reposition { shuffle },
            action_cost: ActionCost::Nonmovement,
            turn_rule: TurnRule::ActionBudget,
        }
    }

    pub(crate) const fn boss_shot(profile: ShotProfile) -> Self {
        Self {
            id: ActiveAbilityId::BossShot,
            name: "샷건 발사",
            description: "선택한 방향으로 3갈래 샷건을 발사합니다.",
            condition: Condition::BossActor,
            targeting: Targeting::AdjacentDirection,
            cost: Cost::BossShell,
            effect: ActiveAbilityEffect::BossShot(profile),
            action_cost: ActionCost::Standard,
            turn_rule: TurnRule::ActionBudget,
        }
    }

    pub(crate) const BOSS_RELOAD: Self = Self {
        id: ActiveAbilityId::BossReload,
        name: "샷건 재장전",
        description: "샷건에 2발을 장전합니다.",
        condition: Condition::BossEmpty,
        targeting: Targeting::Origin,
        cost: Cost::None,
        effect: ActiveAbilityEffect::BossReload,
        action_cost: ActionCost::Standard,
        turn_rule: TurnRule::ActionBudget,
    };

    pub(crate) const fn name(&self) -> &'static str {
        self.name
    }

    pub(crate) const fn description(&self) -> &'static str {
        self.description
    }

    pub(crate) const fn shot_profile(&self) -> Option<ShotProfile> {
        match self.effect {
            ActiveAbilityEffect::Shoot(profile) | ActiveAbilityEffect::BossShot(profile) => {
                Some(profile)
            }
            _ => None,
        }
    }
}

impl Battle {
    fn ability_definition(
        &self,
        actor: Piece,
        action: &AbilityAction,
    ) -> Option<&'static ActiveAbilityDefinition> {
        let kind = match action.copied_kind {
            None => actor.kind,
            Some(kind) => {
                if !self.is_boss_actor(actor) || !self.absorbed.get(&actor.id)?.contains(&kind) {
                    return None;
                }
                kind
            }
        };
        self.piece_definition(kind)?
            .active_abilities
            .iter()
            .find(|def| def.id == action.id)
    }

    fn ability_enabled(&self, actor: Piece, definition: &ActiveAbilityDefinition) -> bool {
        let condition = match definition.condition {
            Condition::Available => true,
            Condition::OncePerTurn => !self
                .mechanics
                .turn_used
                .contains(&AbilityUse::Active(actor.id, definition.id)),
            Condition::BossActor => self.is_boss_actor(actor),
            Condition::BossEmpty => {
                self.is_boss_actor(actor) && self.boss.as_ref().is_some_and(|boss| boss.ammo == 0)
            }
        };
        condition
            && match definition.cost {
                Cost::None => true,
                Cost::BossShell => self.boss.as_ref().is_some_and(|boss| {
                    u32::from(boss.ammo) >= definition.shot_profile().unwrap().ammo_cost
                }),
                Cost::Ammunition => {
                    actor.owner != PLAYER
                        || self.mechanics.ammo >= definition.shot_profile().unwrap().ammo_cost
                }
                Cost::CorpseBag => self.status(actor.id).corpse_bags > 0,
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
                .cells()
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
                        Targeting::Enemies { .. } => piece.owner != actor.owner && piece.owner != 2,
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
        let Some(piece) = self.piece_definition(kind) else {
            return vec![];
        };
        if !timed_effects::base_cell(from) || !self.can_act(Piece { kind, ..actor }) {
            return vec![];
        }
        piece
            .active_abilities
            .iter()
            .filter(|definition| self.ability_enabled(actor, definition))
            .flat_map(|definition| {
                if matches!(definition.targeting, Targeting::Enemies { .. }) {
                    return vec![]; // Multi-target reposition has a separate selection pool.
                }
                let selections = match definition.effect {
                    ActiveAbilityEffect::FloorOne(ability) => {
                        self.floor_one_selections(actor, from, ability)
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

    pub(super) fn raw_battle_abilities(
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

    pub(super) fn raw_special_actions(&self, actor: Piece, from: Position) -> Vec<BattleAction> {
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
        // Historical enemy commands identify actions by index in this order.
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

    pub(super) fn group_ability_candidates(
        &self,
        actor: Piece,
        from: Position,
        enforce_turn: bool,
    ) -> Vec<AbilityCandidate> {
        if !timed_effects::base_cell(from)
            || (enforce_turn
                && (actor.owner != self.turn
                    || self.pending_choice().is_some()
                    || (self.turn == PLAYER && self.time_stop().is_some())))
            || (self.normal_actions_used >= self.side_actions(actor.owner)
                && self.agility(actor.id) == 0
                && !self.limiter.contains_key(&actor.id))
            || self
                .limiter
                .get(&actor.id)
                .is_some_and(|s| s.moves_left == 0)
            || (self.limiter_turn
                && !self.limiter.contains_key(&actor.id)
                && self.agility(actor.id) == 0
                && self.normal_actions_used >= self.actions_per_turn)
        {
            return vec![];
        }
        let Some(definition) = self.piece_definition(actor.kind).and_then(|piece| {
            piece
                .active_abilities
                .iter()
                .find(|def| matches!(def.targeting, Targeting::Enemies { .. }))
        }) else {
            return vec![];
        };
        if !self.can_act(actor) || !self.ability_enabled(actor, definition) {
            return vec![];
        }
        let Targeting::Enemies { min, max } = definition.targeting else {
            unreachable!()
        };
        let targets: Vec<_> = self
            .available_ability_targets(actor, from, definition)
            .into_iter()
            .filter(|&at| timed_effects::base_cell(at))
            .collect();
        if targets.len() < min {
            return vec![];
        }
        vec![AbilityCandidate {
            from,
            id: definition.id,
            copied_kind: None,
            targets,
            min_targets: min,
            max_targets: max,
            ordered_targets: vec![],
            definition,
        }]
    }

    pub(super) fn ability_candidates_from(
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

    pub(super) fn validate_ability_action(&self, action: &AbilityAction) -> Result<(), Error> {
        self.ability_candidates(action.from)?
            .into_iter()
            .any(|candidate| candidate.accepts(action))
            .then_some(())
            .ok_or(Error::IllegalAction)
    }

    pub(super) fn apply_active_ability(
        &mut self,
        actor: Piece,
        action: &AbilityAction,
    ) -> Result<(), Error> {
        let definition = self
            .ability_definition(actor, action)
            .ok_or(Error::IllegalAction)?;
        let from = action.from;
        let at = action.targets.first().copied().unwrap_or(from);
        let boss_actor = self.is_boss_actor(actor);
        let target_piece = self.board.piece_at(at)?;
        let record = self.record_action_events
            && !matches!(definition.effect, ActiveAbilityEffect::BossShot(_));
        let targets = if record {
            action
                .targets
                .iter()
                .map(|&at| (at, self.board.piece_at(at).ok().flatten().map(|p| p.id)))
                .collect()
        } else {
            vec![]
        };
        let swapped = if action.moves_on_board() {
            target_piece
        } else {
            None
        };
        let blocked = !matches!(
            definition.effect,
            ActiveAbilityEffect::Shoot(_) | ActiveAbilityEffect::BossShot(_)
        ) && action.affected_square().is_some()
            && self.consume_capture_ward(at, target_piece.filter(|p| p.owner != actor.owner))?;
        let impact = if blocked {
            ActionImpact::new(ActionResult::Ward)
        } else {
            let impact = self.apply_active_ability_effect(actor, action, definition)?;
            if !matches!(definition.effect, ActiveAbilityEffect::Reposition { .. }) {
                self.resolve_piece_action(actor, from, swapped.map(|piece| (piece, at)))?;
            }
            impact
        };
        if record {
            let path = if from != at
                && matches!(
                    definition.effect,
                    ActiveAbilityEffect::Shoot(_)
                        | ActiveAbilityEffect::Shift
                        | ActiveAbilityEffect::CorpseThrow
                ) {
                vec![from, at]
            } else {
                vec![from]
            };
            self.combat_events.push(CombatEvent::ActionResolved {
                action_id: ActionId::Ability(action.id),
                effect_id: definition.effect.id(),
                actor_id: actor.id,
                from,
                targets: impact.targets.unwrap_or(targets),
                destination: self.piece_position(actor.id).map(|(at, _)| at),
                result: impact.result,
                path,
                area: impact.area,
                hits: impact.hits,
                relocations: impact.relocations,
                corpse_changes: impact.corpse_changes,
                removals: impact.removals,
            });
        }
        if boss_actor {
            self.spend_boss_slot(action.moves_on_board());
        }
        if actor.owner == ENEMY
            && !matches!(definition.effect, ActiveAbilityEffect::Reposition { .. })
        {
            self.en_passant = None;
        }
        self.forced_turn_end |= match definition.turn_rule {
            TurnRule::ActionBudget => false,
            TurnRule::EndAfterShot => !boss_actor && !self.uses_move_rights(),
            TurnRule::EndTurn => true,
        };
        let spend_as_movement = matches!(definition.action_cost, ActionCost::Standard)
            && !(self.uses_move_rights() && self.turn == PLAYER);
        self.complete_action(actor, spend_as_movement, spend_as_movement, false, false)
    }

    pub(super) fn apply_battle_action_effect_only(
        &mut self,
        action: &BattleAction,
    ) -> Result<(), Error> {
        let origin = CaptureOrigin::unattributed(CaptureCause::FollowUp);
        self.with_capture_origin(origin, |battle| battle.apply_follow_up_action(action))
    }

    fn apply_follow_up_action(&mut self, action: &BattleAction) -> Result<(), Error> {
        let actor = self.board.piece_at(action.from())?.ok_or(Error::IllegalAction)?;
        if !self.can_act(actor) {
            return Err(Error::IllegalAction);
        }
        match action {
            BattleAction::Move(action) if self.legacy_cell_effects => self
                .apply_effect(action, ActionSource::PieceMove)
                .map(|_| ()),
            BattleAction::Move(action) => self.apply_movement_with_cell_effects(action).map(|_| ()),
            BattleAction::Ability(action) => {
                let definition = self
                    .ability_definition(actor, action)
                    .ok_or(Error::IllegalAction)?;
                if self.legacy_cell_effects {
                    self.execute_active_effect(actor, action, definition)?;
                } else {
                    self.apply_active_ability_effect(actor, action, definition)?;
                }
                Ok(())
            }
        }
    }

    fn apply_active_ability_effect(
        &mut self,
        actor: Piece,
        action: &AbilityAction,
        definition: &ActiveAbilityDefinition,
    ) -> Result<ActionImpact, Error> {
        if matches!(definition.effect, ActiveAbilityEffect::Reposition { .. }) {
            // Reposition uses the target order for its own cell checkpoint.
            self.execute_active_effect(actor, action, definition)
        } else {
            self.resolve_action_cell_effects(|battle| {
                battle.execute_active_effect(actor, action, definition)
            })
        }
    }

    fn execute_active_effect(
        &mut self,
        actor: Piece,
        action: &AbilityAction,
        definition: &ActiveAbilityDefinition,
    ) -> Result<ActionImpact, Error> {
        let cause = if matches!(definition.effect, ActiveAbilityEffect::SelfDestruct { .. }) {
            CaptureCause::SelfDestruct
        } else {
            self.capture_origin_or(CaptureCause::Ability).cause
        };
        let origin = CaptureOrigin::from_piece(cause, actor);
        let impact = self.with_capture_origin(origin, |battle| {
            if let Some(kind) = action.copied_kind {
                battle.with_copied_kind(action.from, actor, kind, |battle, effective_actor| {
                    battle.resolve_active_effect(effective_actor, action, definition.effect)
                })
            } else {
                battle.resolve_active_effect(actor, action, definition.effect)
            }
        })?;
        if matches!(definition.condition, Condition::OncePerTurn) {
            self.mechanics
                .turn_used
                .insert(AbilityUse::Active(actor.id, definition.id));
        }
        if matches!(definition.cost, Cost::CorpseBag) {
            self.execute_effect_follow_up(EffectCommand::ChangeSelectedStatus {
                target: actor.id,
                change: StatusChange::Reduce(StatusId::CorpseBags, 1),
            })?;
        }
        Ok(impact)
    }

    fn resolve_active_effect(
        &mut self,
        actor: Piece,
        action: &AbilityAction,
        effect: ActiveAbilityEffect,
    ) -> Result<ActionImpact, Error> {
        let from = action.from;
        let at = action.targets.first().copied().unwrap_or(from);
        let mut impact = ActionImpact::new(ActionResult::None);
        match effect {
            ActiveAbilityEffect::FloorOne(ability) => {
                return self.resolve_floor_one_ability(actor, action, ability);
            }
            ActiveAbilityEffect::PlantExplosive => self.plant_explosive(at)?,
            ActiveAbilityEffect::IgniteExplosives => {
                let centers = self.explosive_centers();
                impact.area = self.ignition_area(&centers);
                impact.hits = self.ignite_explosives(&centers, &impact.area)?;
                impact.targets = Some(centers.into_iter().map(|(at, id)| (at, Some(id))).collect());
                impact.result = ActionResult::Hit;
                self.sync_players();
                self.update_result(ResultReason::RoyalCaptured);
            }
            ActiveAbilityEffect::Shoot(profile) => {
                return self.execute_shot(actor, from, at, profile)
            }
            ActiveAbilityEffect::SelfDestruct { shape, fallout } => {
                impact.result = ActionResult::Hit;
                impact.area = self.explode(
                    from,
                    shape,
                    actor,
                    fallout.then_some((FALLOUT, " · 방사성 낙진 2라운드")),
                    true,
                )?;
                self.sync_players();
                self.update_result(ResultReason::RoyalCaptured);
            }
            ActiveAbilityEffect::CorpseThrow => {
                let hidden_target = self.record_action_events && self.fog_of_war().hides_cell(at);
                self.execute_effect(EffectCommand::ApplyCellEffect {
                    at,
                    id: PLAGUE,
                    source: actor.into(),
                })?;
                impact.area.push(at);
                if hidden_target {
                    self.events.push("시체 투척: 시야 밖에 역병 생성.".into());
                } else {
                    self.events.push(format!("시체 투척: {}에 역병 생성.", square(at)));
                }
            }
            ActiveAbilityEffect::Feast => {
                let ids: Vec<_> = self
                    .living(actor.owner)
                    .into_iter()
                    .filter(|(pos, q)| {
                        q.id != actor.id
                            && (pos.file - from.file)
                                .abs()
                                .max((pos.rank - from.rank).abs())
                                == 1
                            && self.status(q.id).blessing
                    })
                    .map(|(at, q)| (at, q.id))
                    .collect();
                for (at, id) in ids {
                    impact.area.push(at);
                    self.execute_effect(EffectCommand::GrantMoveRights {
                        target: id,
                        count: 1,
                    })?;
                }
                self.events
                    .push("고기다!: 주변 황충의 축복 아군에 행마권 1.".into());
            }
            ActiveAbilityEffect::Sacrifice { draw, hunger } => {
                if self.execute_effect(EffectCommand::MakeCorpse { at })? == EffectOutcome::Prevented {
                    return Ok(ActionImpact::new(ActionResult::Hit));
                }
                impact.result = ActionResult::Corpse;
                impact.area.push(at);
                if draw && actor.owner == PLAYER {
                    self.execute_effect(EffectCommand::GrantResources {
                        draw: 1,
                        mana: 0,
                        ammo: 0,
                    })?;
                }
                if hunger {
                    self.hunger_near(from, actor.owner, 8)?;
                }
                self.events.push(format!(
                    "{}: 아군을 제물로 삼아 시체를 남겼습니다.",
                    self.piece_name(actor.kind)
                ));
                self.sync_players();
                self.update_result(ResultReason::RoyalCaptured);
            }
            ActiveAbilityEffect::Shift => {
                self.apply_effect(
                    &DefaultAction::one(ActionStep::new(from, at, at, Effect::Shift)),
                    ActionSource::PieceMove,
                )?;
            }
            ActiveAbilityEffect::Reposition { shuffle } => {
                self.execute_reposition(actor, &action.targets, shuffle)?;
                impact.area.clone_from(&action.targets);
            }
            ActiveAbilityEffect::BossShot(profile) => {
                self.fire_boss_shot(actor, from, at, profile)?
            }
            ActiveAbilityEffect::BossReload => self.reload_boss()?,
        }
        Ok(impact)
    }
}
