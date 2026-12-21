//! Piece-defined actions resolved by the Chesslayer battle rules.
use super::specials::monopiece::FloorOneAbility;
use super::*;
use crate::{ActionStep, Effect};

mod effects;
mod execution;
mod selection;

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
    BuildBarrier,
    #[serde(untagged)]
    Custom(CustomActiveAbilityId),
}

/// A content-defined action key with a reserved wire prefix for custom ability IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CustomActiveAbilityId([u8; 32]);

impl CustomActiveAbilityId {
    pub const fn new(key: &str) -> Self {
        match Self::parse(key) {
            Some(id) => id,
            None => panic!(
                "custom ability key must be 1–32 lowercase ASCII letters, digits or underscores"
            ),
        }
    }

    const fn parse(key: &str) -> Option<Self> {
        let bytes = key.as_bytes();
        let mut stored = [0; 32];
        if bytes.is_empty() || bytes.len() > stored.len() {
            return None;
        }
        let mut index = 0;
        while index < bytes.len() {
            if !matches!(bytes[index], b'a'..=b'z' | b'0'..=b'9' | b'_') {
                return None;
            }
            stored[index] = bytes[index];
            index += 1;
        }
        Some(Self(stored))
    }
}

impl serde::Serialize for CustomActiveAbilityId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let length = self
            .0
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(self.0.len());
        let key = std::str::from_utf8(&self.0[..length]).expect("validated custom ability key");
        serializer.collect_str(&format_args!("custom:{key}"))
    }
}

impl<'de> serde::Deserialize<'de> for CustomActiveAbilityId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let key = <std::borrow::Cow<'_, str> as serde::Deserialize>::deserialize(deserializer)?;
        key.strip_prefix("custom:")
            .and_then(Self::parse)
            .ok_or_else(|| serde::de::Error::custom("invalid custom ability key"))
    }
}

impl ActiveAbilityId {
    pub const fn is_custom(self) -> bool {
        matches!(self, Self::Custom(_))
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
            Self::BuildBarrier => Ability::BUILD_BARRIER.name(),
            Self::Custom(_) => "특수 능력",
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

    /// Projects actions onto the indexed list used by the sandbox and enemy commands.
    pub fn indexed_action(&self) -> Option<DefaultAction> {
        match self {
            Self::Move(action) => Some(action.clone()),
            Self::Ability(action) => {
                let effect = match action.id {
                    ActiveAbilityId::KingReposition
                    | ActiveAbilityId::PlantExplosive
                    | ActiveAbilityId::IgniteExplosives
                    | ActiveAbilityId::Custom(_) => return None,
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
                | ActiveAbilityId::BuildBarrier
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

    pub(crate) fn icon(&self) -> &'static str {
        self.definition.icon()
    }

    pub(crate) fn presentation_condition(&self) -> Option<&'static str> {
        self.definition.presentation_condition()
    }

    pub(crate) fn effect_id(&self) -> &'static str {
        self.definition.effect.id()
    }

    pub(crate) fn definition(&self) -> &'static ActiveAbilityDefinition {
        self.definition
    }

    pub fn mana_cost(&self) -> u32 {
        self.definition.mana_cost()
    }

    pub fn cooldown(&self) -> u8 {
        self.definition.cooldown()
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
    Custom(fn(&Battle, Piece, Position) -> Vec<Vec<Position>>, usize),
}

#[derive(Debug, Clone, Copy)]
enum Cost {
    None,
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
    Sacrifice { hunger: bool },
    Shift,
    Reposition { shuffle: bool },
    BossShot(ShotProfile),
    BossReload,
    FloorOne(FloorOneAbility),
    Custom {
        id: &'static str,
        execute: fn(&mut Battle, Piece, &AbilityAction) -> Result<ActionResult, Error>,
    },
}

impl ActiveAbilityEffect {
    const fn id(self) -> &'static str {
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
            Self::Custom { id, .. } => id,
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
    EndTurnUnlessMoveRights,
}

/// A stationary active action authored by a piece definition. Each candidate is
/// a complete ordered selection with `target_count` distinct base-board cells.
/// Inventory, damage and placement effects reuse the engine's effect APIs.
#[derive(Clone, Copy, Debug)]
pub struct CustomActiveAbility {
    pub id: CustomActiveAbilityId,
    pub name: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    pub presentation_condition: Option<&'static str>,
    pub effect_id: &'static str,
    /// Cost paid from the allied mana pool in addition to any battle-rule surcharge.
    pub mana_cost: u32,
    pub ends_turn: bool,
    pub target_count: usize,
    pub targets: fn(&Battle, Piece, Position) -> Vec<Vec<Position>>,
    pub execute: fn(&mut Battle, Piece, &AbilityAction) -> Result<ActionResult, Error>,
}

#[derive(Debug, Clone, Copy)]
pub struct ActiveAbilityDefinition {
    id: ActiveAbilityId,
    name: &'static str,
    description: &'static str,
    icon: &'static str,
    presentation_condition: Option<&'static str>,
    condition: Condition,
    targeting: Targeting,
    cost: Cost,
    mana_cost: u32,
    cooldown: u8,
    pub(super) effect: ActiveAbilityEffect,
    action_cost: ActionCost,
    turn_rule: TurnRule,
}

impl ActiveAbilityDefinition {
    pub const fn custom(ability: CustomActiveAbility) -> Self {
        Self {
            id: ActiveAbilityId::Custom(ability.id),
            name: ability.name,
            description: ability.description,
            icon: ability.icon,
            presentation_condition: ability.presentation_condition,
            condition: Condition::Available,
            targeting: Targeting::Custom(ability.targets, ability.target_count),
            cost: Cost::None,
            mana_cost: ability.mana_cost,
            cooldown: 0,
            effect: ActiveAbilityEffect::Custom {
                id: ability.effect_id,
                execute: ability.execute,
            },
            action_cost: ActionCost::Nonmovement,
            turn_rule: if ability.ends_turn {
                TurnRule::EndTurn
            } else {
                TurnRule::ActionBudget
            },
        }
    }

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
        "시전 후 자신의 두 번째 턴이 끝날 때까지 외곽 36칸을 엽니다. 아공간에서는 상대의 공격과 효과를 받지 않습니다.",
    );
    pub(crate) const TIME_STOP: Self = Self::floor_one(
        FloorOneAbility::TimeStop,
        "시간정지",
        "상대의 다음 3턴 동안 턴 종료만 허용합니다.",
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

    pub(crate) const BUILD_BARRIER: Self = Self::floor_one(
        FloorOneAbility::BuildBarrier,
        "방벽 설치",
        "인접한 빈 칸 하나에 이동과 포획을 막는 파괴 불가능한 방벽을 설치합니다.",
    );

    const fn floor_one(
        ability: FloorOneAbility,
        name: &'static str,
        description: &'static str,
    ) -> Self {
        use FloorOneAbility::*;
        let (icon, condition) = match ability {
            PositionShift => ("⇄", "턴 종료"),
            UnequalExchange => ("⚖", "시체 전량 소모 · 턴 종료"),
            Vampirism => ("❖", "행마 범위 · 턴 종료"),
            Whirlwind => ("◎", "턴 종료"),
            Escort => ("↦", "턴 종료"),
            SpaceExpansion => ("⬚", "2수 지속 · 턴 종료"),
            TimeStop => ("◷", "3턴 지속 · 턴 종료"),
            SpaceErasure => ("⇥", "턴 종료"),
            BuildBarrier => ("▦", "인접 빈 칸 · 턴 종료"),
            Annihilation => ("✕", "인접 전원 즉시 제거 · 턴 종료"),
        };
        Self {
            id: ability.id(),
            name,
            description,
            icon,
            presentation_condition: Some(condition),
            condition: Condition::Available,
            targeting: Targeting::FloorOne,
            cost: Cost::None,
            mana_cost: 0,
            cooldown: 0,
            effect: ActiveAbilityEffect::FloorOne(ability),
            action_cost: ActionCost::Standard,
            turn_rule: TurnRule::EndTurn,
        }
    }
    pub(crate) const PLANT_EXPLOSIVE: Self = Self {
        id: ActiveAbilityId::PlantExplosive,
        name: "제1의 폭탄",
        description: "인접한 기물 하나에 폭발물을 설치하고 턴을 마칩니다.",
        icon: "✸",
        presentation_condition: Some("턴 종료"),
        condition: Condition::Available,
        targeting: Targeting::AdjacentUnmarked,
        cost: Cost::None,
        mana_cost: 0,
        cooldown: 0,
        effect: ActiveAbilityEffect::PlantExplosive,
        action_cost: ActionCost::Standard,
        turn_rule: TurnRule::EndTurnUnlessMoveRights,
    };

    pub(crate) const IGNITE_EXPLOSIVES: Self = Self {
        id: ActiveAbilityId::IgniteExplosives,
        name: "점화",
        description: "폭발물이 붙은 기물과 그 상하좌우 칸에 피해를 주고 턴을 마칩니다.",
        icon: "✹",
        presentation_condition: Some("턴 종료"),
        condition: Condition::Available,
        targeting: Targeting::Ignition,
        cost: Cost::None,
        mana_cost: 0,
        cooldown: 0,
        effect: ActiveAbilityEffect::IgniteExplosives,
        action_cost: ActionCost::Standard,
        turn_rule: TurnRule::EndTurnUnlessMoveRights,
    };

    pub(crate) const fn named_shot(
        profile: ShotProfile,
        name: &'static str,
        description: &'static str,
    ) -> Self {
        Self {
            id: ActiveAbilityId::Shoot,
            name,
            description,
            icon: "⌖",
            presentation_condition: Some("제자리 사격"),
            condition: Condition::Available,
            targeting: Targeting::Shot,
            cost: Cost::None,
            mana_cost: 0,
            cooldown: 0,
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
            icon: if fallout { "☢" } else { "✸" },
            presentation_condition: Some(match (shape, fallout) {
                (_, true) => "자폭 · 2라운드 낙진",
                (BlastShape::Cross, false) => "자폭 · 직교 인접 4칸",
                _ => "자폭 · 주변 8칸",
            }),
            condition: Condition::Available,
            targeting: Targeting::Origin,
            cost: Cost::None,
            mana_cost: 0,
            cooldown: 0,
            effect: ActiveAbilityEffect::SelfDestruct { shape, fallout },
            action_cost: ActionCost::Standard,
            turn_rule: TurnRule::ActionBudget,
        }
    }

    pub(crate) const CORPSE_THROW: Self = Self {
        id: ActiveAbilityId::CorpseThrow,
        name: "시체 투척",
        description: "시체자루 1을 소모해 직선 경로의 한 칸에 2라운드 역병을 생성합니다.",
        icon: "☣",
        presentation_condition: Some("시체자루 1 소모 · 2라운드 역병"),
        condition: Condition::Available,
        targeting: Targeting::OrthogonalThroughCorpses,
        cost: Cost::CorpseBag,
        mana_cost: 0,
        cooldown: 0,
        effect: ActiveAbilityEffect::CorpseThrow,
        action_cost: ActionCost::Standard,
        turn_rule: TurnRule::ActionBudget,
    };

    pub(crate) const FEAST: Self = Self {
        id: ActiveAbilityId::Feast,
        name: "고기다!",
        description:
            "시체자루 1을 소모해 주변 8칸의 황충의 축복 아군 모두에 행마권 1을 부여합니다.",
        icon: "♜",
        presentation_condition: Some("시체자루 1 소모 · 주변 8칸"),
        condition: Condition::Available,
        targeting: Targeting::Origin,
        cost: Cost::CorpseBag,
        mana_cost: 0,
        cooldown: 0,
        effect: ActiveAbilityEffect::Feast,
        action_cost: ActionCost::Standard,
        turn_rule: TurnRule::ActionBudget,
    };

    pub(crate) const fn sacrifice(pawn_only: bool, hunger: bool) -> Self {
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
            icon: "✝",
            presentation_condition: Some("턴당 1회"),
            condition: Condition::OncePerTurn,
            targeting: Targeting::AdjacentNonRoyal { pawn_only },
            cost: Cost::None,
            mana_cost: 0,
            cooldown: 0,
            effect: ActiveAbilityEffect::Sacrifice { hunger },
            action_cost: ActionCost::Standard,
            turn_rule: TurnRule::ActionBudget,
        }
    }

    pub(crate) const TYPHOON_SHIFT: Self = Self {
        id: ActiveAbilityId::TyphoonShift,
        name: "태풍 조정",
        description: "템페스트나 태풍 이름이 붙은 기물과 위치를 교환합니다.",
        icon: "⇄",
        presentation_condition: Some("위치 교환"),
        condition: Condition::Available,
        targeting: Targeting::NamedTyphoon,
        cost: Cost::None,
        mana_cost: 0,
        cooldown: 0,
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
                "적 기물 2~6기의 위치를 뒤섞습니다."
            } else {
                "적 기물 2기의 위치를 교환합니다."
            },
            icon: "⇄",
            presentation_condition: Some(if shuffle {
                "적 2~6기 선택"
            } else {
                "적 2기 선택"
            }),
            condition: Condition::Available,
            targeting: Targeting::Enemies {
                min: 2,
                max: if shuffle { 6 } else { 2 },
            },
            cost: Cost::None,
            mana_cost: 0,
            cooldown: 0,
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
            icon: "⌖",
            presentation_condition: Some("탄창 1발"),
            condition: Condition::BossActor,
            targeting: Targeting::AdjacentDirection,
            cost: Cost::BossShell,
            mana_cost: 0,
            cooldown: 0,
            effect: ActiveAbilityEffect::BossShot(profile),
            action_cost: ActionCost::Standard,
            turn_rule: TurnRule::ActionBudget,
        }
    }

    pub(crate) const BOSS_RELOAD: Self = Self {
        id: ActiveAbilityId::BossReload,
        name: "샷건 재장전",
        description: "샷건에 2발을 장전합니다.",
        icon: "✦",
        presentation_condition: None,
        condition: Condition::BossEmpty,
        targeting: Targeting::Origin,
        cost: Cost::None,
        mana_cost: 0,
        cooldown: 0,
        effect: ActiveAbilityEffect::BossReload,
        action_cost: ActionCost::Standard,
        turn_rule: TurnRule::ActionBudget,
    };

    pub const fn id(&self) -> ActiveAbilityId {
        self.id
    }

    pub const fn name(&self) -> &'static str {
        self.name
    }

    pub const fn description(&self) -> &'static str {
        self.description
    }

    pub const fn icon(&self) -> &'static str {
        self.icon
    }

    pub const fn presentation_condition(&self) -> Option<&'static str> {
        self.presentation_condition
    }

    pub const fn effect_id(&self) -> &'static str {
        self.effect.id()
    }

    pub const fn mana_cost(&self) -> u32 {
        self.mana_cost
    }

    pub const fn cooldown(&self) -> u8 {
        self.cooldown
    }

    pub(crate) const fn with_cooldown(mut self, cooldown: u8) -> Self {
        self.cooldown = cooldown;
        self
    }

    pub(crate) const fn with_presentation(
        mut self,
        icon: &'static str,
        condition: Option<&'static str>,
    ) -> Self {
        self.icon = icon;
        self.presentation_condition = condition;
        self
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

#[cfg(test)]
mod tests;
