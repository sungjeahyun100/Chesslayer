use serde::Serialize;

/// Display copy for a passive or triggered ability. The text and icon have no rule semantics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PassivePresentation {
    pub id: &'static str,
    pub icon: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<&'static str>,
    pub allied_only: bool,
    /// Include a separate listing when the compendium description needs more detail.
    pub show_in_compendium: bool,
}

impl PassivePresentation {
    pub const fn new(
        id: &'static str,
        icon: &'static str,
        name: &'static str,
        description: &'static str,
        condition: Option<&'static str>,
    ) -> Self {
        Self { id, icon, name, description, condition, allied_only: false, show_in_compendium: false }
    }

    pub const fn in_compendium(mut self) -> Self {
        self.show_in_compendium = true;
        self
    }
}

/// Authored labels shared by the compendium, inspection screen and battle sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PiecePresentation {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub movement_archetype: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub movement_note: Option<&'static str>,
    /// The piece description belongs to movement rather than the special-ability section.
    pub movement_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quick_movement: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quick_special: Option<&'static str>,
    pub quick_special_from_description: bool,
    /// Supplemental traits shown in authored order before other declared reactions.
    #[serde(skip)]
    pub passive_abilities: &'static [PassivePresentation],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PiecePresentationView {
    #[serde(flatten)]
    pub base: PiecePresentation,
    pub passive_abilities: Vec<PassivePresentation>,
}

impl PiecePresentation {
    pub const EMPTY: Self = Self {
        movement_archetype: None,
        movement_note: None,
        movement_only: false,
        quick_movement: None,
        quick_special: None,
        quick_special_from_description: false,
        passive_abilities: &[],
    };

    pub const fn new(movement_archetype: &'static str) -> Self {
        Self {
            movement_archetype: Some(movement_archetype),
            quick_movement: Some(movement_archetype),
            ..Self::EMPTY
        }
    }
}

pub(super) const SECOND_SIDE_ACTION: PassivePresentation = PassivePresentation::new(
    "second_side_action",
    "»",
    "이중 지휘",
    "행동 횟제로 진행하는 턴에 자신의 진영의 기본 행동 횟수가 최소 2회입니다.",
    Some("자신의 진영 턴마다"),
);

pub(super) const LAST_RANK_REMOVAL: PassivePresentation = PassivePresentation::new(
    "last_rank_removal",
    "✕",
    "종착의 제물",
    "마지막 랭크에 도달하면 승격하지 않고 적 비로얄 기물 하나를 선택해 제거합니다.",
    Some("마지막 랭크 도달 시"),
);

pub(super) const FOLLOWER_JUMP_OVER: PassivePresentation = PassivePresentation::new(
    "follower_jump_over",
    "↷",
    "신도 도약 경유",
    "아군 무희·사제·수레·귀부인·군주가 이 기물을 뛰어넘어 이동할 수 있습니다.",
    Some("상시"),
);

pub(super) const GLUTTON_REWARD: PassivePresentation = PassivePresentation::new(
    "glutton_reward",
    "↪",
    "탐식의 활력",
    "시체를 포획할 때마다 행마권 1을 얻습니다.",
    Some("시체 포획 시"),
);

pub(super) const INVITING_HUNGER: PassivePresentation = PassivePresentation::new(
    "inviting_hunger",
    "◔",
    "허기 전염",
    "전투당 1회 시체 포획 후 2칸 이내 적 비로얄 하나의 허기를 한 단계 악화합니다.",
    Some("전투당 1회"),
);

pub(super) const MEAL_IMMUNITY: PassivePresentation = PassivePresentation::new(
    "meal_immunity",
    "◈",
    "미식의 절제",
    "시체를 섭취할 때 광기·죄책감 등 부정적 효과를 받지 않습니다.",
    Some("시체 포획 시"),
);

pub(super) const MASKED_DANCER_MOVE_RIGHT: PassivePresentation = PassivePresentation::new(
    "masked_dancer_move_right",
    "↪",
    "쾌락의 스텝",
    "시체를 포획하면 행마권 1을 얻습니다.",
    Some("시체 포획 시"),
);

pub(super) const ECSTATIC_DANCER_MOVE_RIGHT: PassivePresentation = PassivePresentation::new(
    "ecstatic_dancer_move_right",
    "↪",
    "열광의 스텝",
    "시체를 포획하면 행마권 2를 얻습니다.",
    Some("시체 포획 시"),
);

pub(super) const TEMPTING_DANCER_MADNESS: PassivePresentation = PassivePresentation::new(
    "tempting_dancer_madness",
    "☷",
    "광기의 유혹",
    "시체 포획 시 적 비로얄 하나를 선택해 광기 2를 부여합니다.",
    Some("시체 포획 시"),
);

pub(super) const INTOXICATED_PRIEST_SHARE: PassivePresentation = PassivePresentation::new(
    "intoxicated_priest_share",
    "↪",
    "도취의 전도",
    "시체 포획 시 무작위 아군 하나에 행마권 1을 부여합니다.",
    Some("시체 포획 시"),
);

pub(super) const FEAST_PRIEST_SHARE: PassivePresentation = PassivePresentation::new(
    "feast_priest_share",
    "↪",
    "향연의 축복",
    "시체 포획 시 직접 선택한 아군 하나에 행마권 1을 부여합니다.",
    Some("시체 포획 시"),
);

pub(super) const LOCUST_HIGH_PRIEST_SHARE: PassivePresentation = PassivePresentation::new(
    "locust_high_priest_share",
    "↪",
    "대사제의 성찬",
    "시체 포획 시 직접 선택한 아군 하나에 행마권 2를 부여합니다.",
    Some("시체 포획 시"),
);

pub(super) const HUNGER_PRIEST_WEAKEN: PassivePresentation = PassivePresentation::new(
    "hunger_priest_weaken",
    "◔",
    "기근의 기도",
    "시체 포획 시 적 비로얄 하나의 허기를 한 단계 악화합니다.",
    Some("시체 포획 시"),
);

pub(super) const BUTCHER_SUPPLIES: PassivePresentation = PassivePresentation::new(
    "butcher_supplies",
    "▣",
    "전장 보급",
    "시체 포획 시 카드 1장을 뽑고 마나 1을 얻습니다.",
    Some("시체 포획 시"),
);

pub(super) const COLLECT_CORPSE_BAG: PassivePresentation = PassivePresentation::new(
    "collect_corpse_bag",
    "▣",
    "시체 수거",
    "시체 포획 시 시체자루 1을 얻습니다.",
    Some("시체 포획 시"),
);

pub(super) const INGREDIENT_AURA: PassivePresentation = PassivePresentation::new(
    "ingredient_aura",
    "◇",
    "만찬의 식재료",
    "전투 중 양 진영의 모든 기물에 식재료를 부여합니다.",
    Some("전투 중 상시"),
);

pub(super) const SMILING_KING_TOAST: PassivePresentation = PassivePresentation::new(
    "smiling_king_toast",
    "▤",
    "미소의 건배",
    "전투당 1회 두 칸 이내 아군의 시체 포획 시 카드 1장을 뽑습니다.",
    Some("전투당 1회"),
);

pub(super) const TOAST_LORD_TOAST: PassivePresentation = PassivePresentation::new(
    "toast_lord_toast",
    "➜",
    "축배의 군주",
    "전투당 1회 세 칸 이내 아군의 시체 포획 시 카드 1장을 얻습니다.",
    Some("전투당 1회"),
);

pub(super) const ECSTATIC_LORD_TOAST: PassivePresentation = PassivePresentation::new(
    "ecstatic_lord_toast",
    "✦",
    "열락의 만찬",
    "전투당 1회 아군의 시체 포획 시 카드 1장과 마나 1을 얻습니다.",
    Some("전투당 1회"),
);
