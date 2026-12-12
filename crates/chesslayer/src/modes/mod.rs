//! Selects the rules and content for an expedition. Campaign and endless are route formats.
pub(crate) mod avenger;
pub(crate) mod hero;
mod tech_tree;
pub use tech_tree::{UpgradeEdge, UpgradeTree};

use crate::cards::{CardKind, CardTurnRule};
use crate::content::{
    encounters::{EncounterDefinition, FloorPool}, endless::Scaling, pieces::{self, PieceCatalog}, Relic,
};
use crate::game::{CampaignRoute, Game, NodeDefinitions, EventKind, ItemDefinition, Reward, RewardOffer, ShopOffer};
use crate::map::{ActMap, NodeKind};
use crate::{
    Battle, BattleOptions, BattleRules, Encounter, PieceId, PieceType, PlayerMovement, PlayerPiece,
    Position,
};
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
    /// Selects the mode’s campaign encounters from its full encounter catalog.
    pub(crate) campaign_encounter_visible: Option<fn(&EncounterDefinition) -> bool>,
    pub(crate) setup_encounter: Option<usize>,
    pub(crate) archived_simulator_encounter: Option<fn(usize) -> Option<&'static EncounterDefinition>>,
    pub(crate) deploy: Option<EncounterDeployment>,
    pub tech_tree: &'static [UpgradeEdge],
    pub(crate) rest_upgrades: bool,
    pub(crate) combat_only_upgrades: &'static [UpgradeEdge],
    pub(crate) battle_rules: BattleRules,
    pub(crate) configure_battle: Option<fn(&Game, &EncounterDefinition, u32, &mut BattleOptions)>,
    /// Receives the expedition's finished battle before roster cleanup.
    pub(crate) on_battle_finished: Option<fn(&mut Game)>,
    /// Constructs the mode's private expedition state from the recorded run seed.
    pub(crate) starting_mode_state: Option<fn(u32) -> serde_json::Value>,
    /// Projects the mode's custom state into the snapshot in place of its raw persisted state.
    pub(crate) snapshot_view: Option<fn(&Game) -> Option<serde_json::Value>>,
    pub(crate) cards: Option<CardRules>,
    pub(crate) shop: ShopRules,
    pub(crate) nodes: NodeDefinitions,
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

    pub fn campaign_encounters(&self) -> impl Iterator<Item = &'static EncounterDefinition> + '_ {
        self.encounters
            .iter()
            .filter(|encounter| self.is_campaign_encounter(encounter))
    }

    fn is_campaign_encounter(&self, encounter: &EncounterDefinition) -> bool {
        self.campaign_encounter_visible.is_none_or(|visible| visible(encounter))
    }

    pub fn campaign_pool(&self, floor: u8) -> FloorPool {
        FloorPool::for_floor(self.campaign_encounters(), floor)
    }

    pub(crate) fn encounter(&self, index: usize) -> Option<&'static EncounterDefinition> {
        self.encounters.iter().find(|encounter| encounter.index == index)
    }

    pub(crate) fn simulator_encounter(&self, index: usize) -> Option<&'static EncounterDefinition> {
        self.encounter(index)
            .or_else(|| self.archived_simulator_encounter.and_then(|find| find(index)))
    }

    pub fn deploy_encounter_preview(
        &self,
        definition: &EncounterDefinition,
        encounter: &mut Encounter,
        occupied: &[Position],
    ) {
        if let Some(deploy) = self.deploy {
            deploy(definition, encounter, definition.tier.into(), occupied, None);
        }
    }

    pub fn supports_endless(&self) -> bool {
        self.route.endless.is_some()
    }

    pub fn campaign_floors(&self) -> u8 {
        (self.route.last_floor)(self.current_campaign_route())
    }

    pub(crate) fn current_campaign_route(&self) -> CampaignRoute {
        CampaignRoute::Automatic { encounter_count: self.encounters.len() }
    }

    pub(crate) fn campaign_map(&self, route: CampaignRoute, seed: u32, floor: u8) -> Result<ActMap, String> {
        let CampaignRoute::Automatic { encounter_count } = route;
        let encounters = self.encounters.get(..encounter_count)
            .ok_or("저장된 원정의 조우 목록을 불러올 수 없습니다.")?;
        if let Some(generate) = self.route.campaign {
            return generate(encounters, seed, floor);
        }
        let pool = FloorPool::for_floor(
            encounters.iter().filter(|encounter| self.is_campaign_encounter(encounter)),
            floor,
        );
        pool.generate(seed, floor, self.relic_reward_pool())
    }

    pub fn player_movement(&self) -> PlayerMovement {
        self.battle_rules.player_movement
    }

    pub fn piece_catalog(&self) -> &'static PieceCatalog {
        pieces::registry()
    }

    pub fn upgrades(&self) -> UpgradeTree {
        UpgradeTree::new(self.tech_tree, self.combat_only_upgrades)
    }

    pub fn items(&self) -> &'static [ItemDefinition] {
        self.items
    }

    pub fn starting_roster(&self) -> Vec<PlayerPiece> {
        (self.starting_roster)()
    }

    pub fn starting_deck(&self) -> &'static [CardKind] {
        self.cards.as_ref().map_or(&[], |cards| cards.starting_deck)
    }

    pub fn card_reward_pool(&self) -> &'static [CardKind] {
        self.cards.as_ref().map_or(&[], |cards| cards.pool)
    }

    pub(crate) fn supports_saved_relic(&self, relic: Relic) -> bool {
        // Avenger owns the relic definitions, including relics outside its current draws.
        self.character.id == avenger::DEFINITION.character.id || self.character.relic == Some(relic)
    }

    pub fn relic_reward_pool(&self) -> &'static [Relic] {
        self.rewards.relics
    }
}

pub(crate) struct CardRules {
    pub starting_deck: &'static [CardKind],
    pub pool: &'static [CardKind],
    pub turn: CardTurnRule,
}

pub(crate) struct ShopRules {
    /// Stock is generated in purchase order with the visit's current reroll count.
    pub offers: fn(&mut Game, u32) -> Vec<ShopOffer>,
    /// Receives the number of cards previously burned at shops.
    pub card_burn_cost: Option<fn(u32) -> u32>,
    pub incinerates_pieces: bool,
    /// Receives the floor and the number of rerolls at this shop.
    pub reroll_cost: Option<fn(u32, u32) -> u32>,
}

impl ShopRules {
    pub(crate) const NONE: Self = Self {
        offers: |_, _| vec![],
        card_burn_cost: None,
        incinerates_pieces: false,
        reroll_cost: None,
    };
}

impl Default for ShopRules {
    fn default() -> Self {
        Self::NONE
    }
}

pub(crate) struct RewardRules {
    pub relics: &'static [Relic],
    pub victory_gold: fn(&Game) -> u32,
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
        relics: &[],
        victory_gold: |_| 0,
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

type CampaignGenerator = fn(&[EncounterDefinition], u32, u8) -> Result<ActMap, String>;

pub(crate) struct RouteRules {
    /// Avenger’s map layout and opening draws. Other modes can use the common generator.
    pub campaign: Option<CampaignGenerator>,
    pub last_floor: fn(CampaignRoute) -> u8,
    pub endless: Option<fn(u32, u32) -> ActMap>,
    pub endless_scaling: Option<fn(u32, u64, NodeKind) -> Scaling>,
    pub finale: Option<Finale>,
    pub event: Option<EventRules>,
}

pub(crate) struct EventRules {
    pub kinds: fn() -> Vec<EventKind>,
    pub enter: fn(&mut Game, Option<EventKind>) -> Result<crate::game::nodes::NodeTransition, String>,
    pub choose: fn(&mut Game, &str, u32) -> Result<bool, String>,
}

pub(crate) struct Finale {
    pub encounter: usize,
    pub victory_message: &'static str,
}

pub const MODES: &[&ModeDefinition] = &[
    &avenger::DEFINITION,
    &hero::DEFINITION,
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

impl ModeDefinition {
    pub(crate) fn encounter_for_key(
        &self, key: &str, simulator: bool, ctx: &crate::save::RestoreContext,
    ) -> Result<&'static EncounterDefinition, crate::save::SaveError> {
        let archived = if simulator && self.character.id == "avenger" {
            avenger::content::encounters::archived_simulator_encounters()
        } else {
            &[]
        };
        ctx.unique(
            self.encounters.iter().chain(archived).filter(|encounter| encounter.id == key),
            key,
            &format!("{}.encounters", self.character.id),
        )
    }
}

pub(crate) fn export_mode_state(mode: &str, state: Option<serde_json::Value>) -> crate::save::ModeSave {
    match mode {
        "avenger" => avenger::export_state(state),
        "hero" => hero::export_state(state),
        _ => unreachable!("registered expedition mode"),
    }
}

pub(crate) fn restore_mode_state(
    state: crate::save::ModeSave,
    ctx: &crate::save::RestoreContext,
) -> Result<Option<serde_json::Value>, crate::save::SaveError> {
    match ctx.mode.character.id {
        "avenger" => avenger::restore_state(state, ctx),
        "hero" => hero::restore_state(state, ctx),
        _ => Err(ctx.invalid("unregistered mode state")),
    }
}
