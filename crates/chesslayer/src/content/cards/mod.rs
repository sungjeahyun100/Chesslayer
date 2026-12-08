//! Card IDs and their execution rules.
pub use crate::modes::avenger::content::cards as avenger;
use crate::{
    cards::{Card, CardEffectContext, CardResourceView},
    Battle, PieceId, PieceType,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    Common,
    Rare,
    Epic,
    Legendary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    PawnOrder,
    MinorOrder,
    MajorOrder,
    Castling,
    EnPassant,
    MindControl,
    Exile,
    Revolution,
    RoyalRevolution,
    Aerobics,
    Anaerobics,
    SwapStats,
    BadHand,
    PotOfGreed,
    Optimize,
    Overestimate,
    Steroids,
    FullArmor,
    AlekhineGun,
    MakeBaby,
    BloodOffering,
    WealthOffering,
    Bounty,
    TacticalMove,
    Rename,
    AvengerLimiter,
    Divinity,
    Scp500,
    ClaudeOptimize,
    AllCharge,
    DisarmAll,
    BabyRank,
    GunBarrage,
    ComeHere,
    Interference,
    AbsoluteAuthority,
    AuthoritarianOrder,
    SpiritBomb,
    AllArmed,
    SupplySupport,
    Gambeson,
    Anarchist,
    Elitist,
    NerveSeverance,
    StandInHeaven,
    Adrenaline,
}
impl CardKind {
    pub fn definition(self) -> CardDefinition {
        avenger::definition(self)
    }
}

pub type CardTargets = fn(&Battle) -> Vec<PieceId>;
pub(crate) type CardRequirement = fn(&Battle, CardResourceView) -> Result<(), &'static str>;
pub(crate) type CardEffect =
    fn(&mut Battle, &CardSelection, &mut CardEffectContext<'_>) -> Result<(), String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionMode {
    None,
    Single,
    Multiple,
    Upgrade,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CardSelection {
    pub target: Option<PieceId>,
    pub targets: Vec<PieceId>,
    pub upgrades: Vec<(PieceId, PieceType)>,
    pub name: Option<String>,
}
impl CardSelection {
    pub fn single(target: Option<PieceId>) -> Self {
        Self {
            target,
            ..Self::default()
        }
    }
}

#[derive(Clone, Serialize)]
pub struct CardDefinition {
    pub rarity: Rarity,
    pub kind: CardKind,
    pub name: &'static str,
    pub cost: u32,
    pub description: &'static str,
    pub targeted: bool,
    pub selection_mode: SelectionMode,
    pub cost_per_target: bool,
    pub exhaust: bool,
    pub retain: bool,
    pub innate: bool,
    pub ethereal: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub requires_name: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expedition_only: Option<&'static str>,
    #[serde(skip)]
    pub(crate) legacy_cost: Option<u32>,
    #[serde(skip)]
    pub(crate) ends_turn: bool,
    #[serde(skip)]
    pub(crate) once_per_turn: bool,
    #[serde(skip)]
    pub(crate) requirement: CardRequirement,
    #[serde(skip)]
    pub(crate) effect: CardEffect,
    #[serde(skip)]
    pub target_candidates: CardTargets,
}
impl CardDefinition {
    /// Keywords default to false; untargeted cards have no target candidates.
    pub(crate) fn new(
        kind: CardKind,
        name: &'static str,
        cost: u32,
        description: &'static str,
        effect: CardEffect,
    ) -> Self {
        Self {
            rarity: Rarity::Common,
            kind,
            name,
            cost,
            description,
            effect,
            targeted: false,
            selection_mode: SelectionMode::None,
            cost_per_target: false,
            exhaust: false,
            retain: false,
            innate: false,
            ethereal: false,
            requires_name: false,
            expedition_only: None,
            legacy_cost: None,
            ends_turn: false,
            once_per_turn: false,
            requirement: |_, _| Ok(()),
            target_candidates: |_| vec![],
        }
    }
    pub fn with_targets(self, targets: CardTargets) -> Self {
        self.with_selection(SelectionMode::Single, targets)
    }
    pub fn with_selection(mut self, mode: SelectionMode, targets: CardTargets) -> Self {
        self.targeted = mode != SelectionMode::None;
        self.selection_mode = mode;
        self.cost_per_target = mode == SelectionMode::Upgrade;
        self.target_candidates = targets;
        self
    }
    pub fn selected_cost(&self, selection: &CardSelection) -> Result<u32, String> {
        if self.cost_per_target {
            let n = u32::try_from(selection.upgrades.len())
                .map_err(|_| "선택한 기물이 너무 많습니다.")?;
            if n == 0 {
                return Err("기물을 한 개 이상 선택하세요.".into());
            }
            Ok(n)
        } else {
            Ok(self.cost)
        }
    }
}

pub fn starter_deck() -> Vec<Card> {
    vec![]
}

pub fn reward_pool(character: &str) -> &'static [CardKind] {
    crate::content::characters::definition(character).map_or(&[], |squad| squad.card_pool)
}

pub fn starting_deck(character: &str) -> Vec<Card> {
    let kinds = crate::content::characters::definition(character)
        .map_or(&[][..], |squad| squad.starting_deck);
    kinds
        .iter()
        .enumerate()
        .map(|(index, &kind)| Card {
            id: index as u32 + 1,
            kind,
        })
        .collect()
}
