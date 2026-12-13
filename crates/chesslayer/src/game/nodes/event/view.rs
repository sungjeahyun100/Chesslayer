//! Stages, candidates, and committed effects exposed through Snapshot::event.
use super::*;
use crate::content::cards::Rarity;
use crate::modes::{HeroEventKind, HeroEventView};
use content::pieces::PieceCatalog;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Ambush,
    Roulette,
    LuckyDay,
    UnluckyDay,
    Hidden,
    Supplies,
    Disposal,
    RandomBurn,
    DoubleBurn,
    Restaurant,
    #[serde(untagged)]
    Hero(HeroEventKind),
}

impl EventKind {
    pub const ALL: &'static [Self] = &[
        Self::Ambush,
        Self::Roulette,
        Self::LuckyDay,
        Self::UnluckyDay,
        Self::Hidden,
        Self::Supplies,
        Self::Disposal,
        Self::RandomBurn,
        Self::DoubleBurn,
        Self::Restaurant,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HiddenSubtype {
    HiddenWarehouse,
    SuspiciousContract,
    SecretWeapon,
    TwistOfFate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventStage {
    Choosing,
    Resolved,
    Completed,
}

#[derive(Clone, Serialize)]
pub struct EventView {
    pub instance_id: u32,
    pub kind: EventKind,
    pub subtype: Option<HiddenSubtype>,
    pub stage: EventStage,
    pub title: String,
    pub description: String,
    pub grade: &'static str,
    pub choices: Vec<EventChoiceView>,
    pub entry_draw: Option<EventEntryDraw>,
    pub burn: Option<EventBurnProgress>,
    pub battle: Option<EventBattleView>,
    pub result: Option<EventResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hero: Option<HeroEventView>,
}

impl EventView {
    pub(crate) fn new(instance_id: u32, kind: EventKind) -> Self {
        Self {
            instance_id,
            kind,
            subtype: None,
            stage: EventStage::Choosing,
            title: String::new(),
            description: String::new(),
            grade: "common",
            choices: vec![],
            entry_draw: None,
            burn: None,
            battle: None,
            result: None,
            hero: None,
        }
    }
}

#[derive(Clone, Serialize)]
pub struct EventChoiceView {
    pub id: String,
    pub label: String,
    pub disabled: bool,
    pub card: Option<CardDefinition>,
    pub card_id: Option<u32>,
    pub offers: Vec<EventOffer>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventEntryDraw {
    Cards {
        candidates: Vec<CardDefinition>,
        selected: Vec<CardDefinition>,
    },
    HiddenSubtype {
        candidates: Vec<HiddenSubtype>,
        selected: HiddenSubtype,
    },
    CardBurn {
        candidates: Vec<PileCardView>,
        selected: Option<PileCardView>,
    },
}

#[derive(Clone, Serialize)]
pub struct EventBurnProgress {
    pub selected: Vec<PileCardView>,
    pub remaining: usize,
}

#[derive(Clone, Serialize)]
pub struct EventBattleView {
    pub id: &'static str,
    pub index: usize,
    pub name: &'static str,
    pub description: &'static str,
    pub floor: u8,
    pub tier: &'static str,
    pub victory_gold: u32,
    pub card_min_rarity: Rarity,
    pub max_card_offers: usize,
}

#[derive(Clone, Serialize)]
pub struct EventOffer {
    /// Whether the effect itself depends on a random branch, regardless of its target.
    pub conditional: bool,
    #[serde(flatten)]
    pub effect: EventOfferKind,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventOfferKind {
    Battle,
    Gold {
        delta: i64,
    },
    CardGain {
        cards: Vec<CardDefinition>,
    },
    CardBurn {
        cards: Vec<PileCardView>,
    },
    RelicGain {
        relics: Vec<RelicView>,
    },
    PieceLoss {
        pieces: Vec<EventPiece>,
    },
    PieceUpgrade {
        pieces: Vec<EventUpgradeCandidate>,
    },
    PieceStatus {
        status: StatusId,
        pieces: Vec<EventPiece>,
        stacks: i32,
    },
    NextBattlePenalty {
        mana_delta: i32,
        hand_delta: i32,
    },
    HungerClear {
        pieces: Vec<EventPiece>,
    },
}

#[derive(Clone, Serialize)]
pub struct EventPieceKind {
    pub kind: PieceType,
    pub key: &'static str,
    pub name: &'static str,
}

impl From<PieceType> for EventPieceKind {
    fn from(kind: PieceType) -> Self {
        Self::with_catalog(kind, content::pieces::registry())
    }
}

impl EventPieceKind {
    pub(crate) fn with_catalog(kind: PieceType, catalog: &PieceCatalog) -> Self {
        let definition = catalog
            .definition(kind)
            .expect("event piece has a definition");
        Self {
            kind,
            key: definition.key,
            name: definition.name,
        }
    }
}

#[derive(Clone, Serialize)]
pub struct EventPiece {
    pub id: PieceId,
    #[serde(flatten)]
    pub definition: EventPieceKind,
    pub cell: Option<usize>,
}

impl From<&PlayerPiece> for EventPiece {
    fn from(piece: &PlayerPiece) -> Self {
        Self::with_catalog(piece, content::pieces::registry())
    }
}

impl EventPiece {
    pub(crate) fn with_catalog(piece: &PlayerPiece, catalog: &PieceCatalog) -> Self {
        Self {
            id: piece.id,
            definition: EventPieceKind::with_catalog(piece.kind, catalog),
            cell: piece.position.map(cell),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct EventUpgradeCandidate {
    pub piece: EventPiece,
    pub upgrades: Vec<EventPieceKind>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouletteOutcome {
    Success,
    Failure,
}

#[derive(Clone, Serialize)]
pub struct EventResult {
    pub choice_id: Option<String>,
    pub message: String,
    pub roulette: Option<RouletteOutcome>,
    pub offers: Vec<EventOffer>,
    pub effects: Vec<EventEffect>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventEffect {
    BattleStarted {
        encounter_id: &'static str,
    },
    Gold {
        before: u32,
        after: u32,
        requested_delta: i64,
    },
    CardGain {
        card: PileCardView,
    },
    CardBurn {
        card: PileCardView,
    },
    RelicGain {
        relic: RelicView,
    },
    PieceLoss {
        before: EventPiece,
        after: EventPiece,
    },
    PieceUpgrade {
        before: EventPiece,
        after: EventPiece,
    },
    PieceStatus {
        status: StatusId,
        piece: EventPiece,
        before: i32,
        after: i32,
    },
    NextBattlePenalty {
        before: bool,
        after: bool,
        mana_delta: i32,
        hand_delta: i32,
    },
}

pub(crate) fn event_relic_view(relic: Relic) -> RelicView {
    RelicView {
        id: relic,
        rarity: relic.rarity(),
        name: relic.name(),
        description: relic.description(),
        status: None,
    }
}

pub(crate) fn event_card_view(card: &Card) -> PileCardView {
    PileCardView {
        id: card.id,
        definition: card.kind.definition(),
    }
}
