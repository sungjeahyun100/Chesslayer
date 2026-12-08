//! Selects the rules and content for an expedition. Campaign and endless are route formats.
pub(crate) mod avenger;

use crate::cards::{CardKind, CardTurnRule};
use crate::content::{
    encounters::EncounterDefinition, endless::Scaling, pieces::PieceCatalog, Relic,
};
use crate::game::{CampaignRoute, Game, Reward};
use crate::map::{ActMap, NodeKind};
use crate::{Battle, BattleOptions, BattleRules, Encounter, PlayerPiece, Position};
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
    pub(crate) cards: Option<CardRules>,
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
    pub upgrade: fn(NodeKind) -> bool,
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
];

pub fn definition(id: &str) -> Option<&'static ModeDefinition> {
    MODES.iter().copied().find(|mode| mode.character.id == id)
}

#[cfg(test)]
mod tests;
