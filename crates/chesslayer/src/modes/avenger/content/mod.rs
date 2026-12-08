pub mod cards;
pub mod encounters;
pub mod pieces;

use crate::content::{Character, Relic};
pub const CHARACTER: Character = Character {
    id: "avenger", name: "복수귀 부대", title: "카드로 지휘하는 복수",
    description: "행마권을 카드로 부여하고 같은 기물을 여러 번 움직입니다. 턴 종료 버튼으로 적에게 차례를 넘깁니다.",
    relic: Relic::SelfDefense, unlock_floor: 0,
};

use crate::cards::CardTurnRule;
use crate::content::cards::CardKind;
use crate::content::characters::{ResourceRule, SquadDefinition};
use CardKind::*;

pub const SQUAD: SquadDefinition = SquadDefinition {
    character: CHARACTER,
    formation: None,
    starting_deck: STARTING_DECK,
    card_pool: cards::REWARD_POOL,
    relic_pool: RELIC_POOL,
    turn_rule: CardTurnRule::FreshFive,
    resource: ResourceRule::Mana,
    card_movement: true,
};

pub const STARTING_DECK: &[CardKind] = &[
    PawnOrder, PawnOrder, PawnOrder, PawnOrder, MinorOrder, MinorOrder, MinorOrder, MinorOrder,
    MajorOrder, MajorOrder,
];

pub const RELIC_POOL: &[Relic] = &[
    Relic::Omnipotence,
    Relic::SelfDefense,
    Relic::KingsIndian,
    Relic::QueensIndian,
    Relic::Hedgehog,
    Relic::IceCream,
    Relic::Initiative,
    Relic::DesireBag,
    Relic::GhostBoots,
    Relic::FullyArmed,
    Relic::Pride,
    Relic::AlekhineMuzzle,
    Relic::PalaceFamily,
    Relic::DevilSugar,
    Relic::Sugar,
    Relic::StrawberryIceCream,
    Relic::BlueberryIceCream,
    Relic::PpongttaIceCream,
];
pub(crate) const LEGACY_RELIC_POOL: &[Relic] = RELIC_POOL.split_at(RELIC_POOL.len() - 3).0;
