//! Selects the rules and content for an expedition. Campaign and endless are route formats.
pub(crate) mod avenger;

use crate::cards::{CardKind, CardTurnRule};
use crate::content::{
    encounters::EncounterDefinition, endless::Scaling, pieces::PieceCatalog, Relic,
};
use crate::game::{CampaignRoute, Game, ItemDefinition, Reward, RewardOffer};
use crate::map::{ActMap, NodeKind};
use crate::{Battle, BattleOptions, BattleRules, Encounter, PieceId, PieceType, PlayerPiece, Position};
use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
pub struct ModeInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub relic: Option<Relic>,
    pub unlock_floor: u8,
}

pub struct ModeDefinition {
    pub character: ModeInfo,
    pub(crate) starting_roster: fn() -> Vec<PlayerPiece>,
    pub(crate) encounters: &'static [EncounterDefinition],
    pub(crate) legacy_setup_encounter: Option<usize>,
    pub(crate) simulator_encounter: fn(usize) -> Option<&'static EncounterDefinition>,
    pub(crate) deploy: Option<EncounterDeployment>,
    pub(crate) pieces: fn() -> &'static PieceCatalog,
    pub(crate) battle_rules: BattleRules,
    pub(crate) configure_battle: Option<fn(&Game, &EncounterDefinition, &mut BattleOptions)>,
    /// Receives the expedition's finished battle before roster cleanup.
    pub(crate) on_battle_finished: Option<fn(&mut Game)>,
    pub(crate) cards: Option<CardRules>,
    pub(crate) items: &'static [ItemDefinition],
    pub(crate) ammo_capacity: Option<fn(&Battle) -> u32>,
    pub(crate) rewards: RewardRules,
    pub(crate) route: RouteRules,
    pub(crate) dispatch: Option<fn(&mut Game, serde_json::Value) -> Result<(), String>>,
}

type EncounterDeployment =
    fn(&EncounterDefinition, &mut Encounter, NodeKind, &[Position], Option<&Scaling>);

impl ModeDefinition {
    pub fn encounters(&self) -> &'static [EncounterDefinition] {
        self.encounters
    }

    pub fn piece_catalog(&self) -> &'static PieceCatalog {
        (self.pieces)()
    }

    pub fn items(&self) -> &'static [ItemDefinition] {
        self.items
    }
}

pub(crate) struct CardRules {
    pub starting_deck: &'static [CardKind],
    pub pool: fn(legacy_content: bool, legacy_expansion: bool) -> &'static [CardKind],
    pub turn: CardTurnRule,
}

pub(crate) struct RewardRules {
    pub relics: fn(legacy_expansion: bool) -> &'static [Relic],
    pub victory_gold: fn(Option<NodeKind>, bool) -> u32,
    pub offers: fn(&mut Game) -> Vec<Reward>,
    /// Eligibility within this reward stage, also queried for a map revisit.
    pub can_claim: fn(&Game, &RewardOffer) -> bool,
    pub claim: fn(&mut Game, &RewardOffer) -> Result<(), String>,
    pub can_claim_upgrade: fn(&Game) -> bool,
    pub claim_upgrade: fn(&mut Game, PieceId, PieceType) -> Result<(), String>,
    pub can_continue: fn(&Game) -> bool,
}

impl RewardRules {
    pub(crate) const NONE: Self = Self {
        relics: |_| &[],
        victory_gold: |_, _| 0,
        offers: |_| vec![],
        can_claim: |_, _| false,
        claim: |_, _| Err("받을 수 없는 보상입니다.".into()),
        can_claim_upgrade: |_| false,
        claim_upgrade: |_, _, _| Err("받을 수 없는 강화입니다.".into()),
        can_continue: |_| true,
    };
}

impl Default for RewardRules {
    fn default() -> Self {
        Self::NONE
    }
}

pub(crate) struct RouteRules {
    pub campaign: fn(CampaignRoute, u32, u8) -> ActMap,
    pub last_floor: fn(CampaignRoute) -> u8,
    pub endless: Option<fn(u32, u32) -> ActMap>,
    pub endless_scaling: Option<fn(u32, u64, NodeKind) -> Scaling>,
    pub finale: Option<Finale>,
    pub event: Option<fn(&mut Game)>,
}

pub(crate) struct Finale {
    pub encounter: usize,
    pub victory_message: &'static str,
}

pub const MODES: &[&ModeDefinition] = &[
    &avenger::DEFINITION,
    #[cfg(test)]
    &tests::CARDLESS,
    #[cfg(test)]
    &tests::INVENTORY,
    #[cfg(test)]
    &mana_tests::MANA,
];

pub fn definition(id: &str) -> Option<&'static ModeDefinition> {
    MODES.iter().copied().find(|mode| mode.character.id == id)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod mana_tests;
