pub mod cards;
pub mod encounters;
pub(crate) use crate::content::pieces;

use crate::content::cards::CardKind;
use crate::content::Relic;
use CardKind::*;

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
