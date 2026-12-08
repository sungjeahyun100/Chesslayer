//! Avenger encounters. Indices and deployment order are part of save and replay compatibility.
use crate::content::encounters::{
    EncounterDefinition, EncounterTier, FloorEncounters, Placement, RoyalSelection, StartRule,
};
use crate::{content::Rng, Encounter};

mod final_boss;
mod floor1;
mod floor2;
mod floor3;
mod floor4;
mod legacy_monopiece;
mod monopiece;
mod plain;

pub const MAHARAJA: usize = 4;
pub const HORDE: usize = 5;
pub const STOCKFISH: usize = 6;
pub const LONDON: usize = 7;
pub const HOOK_BOSS: usize = 8;
pub const ELITES: [usize; 3] = [MAHARAJA, STOCKFISH, LONDON];
pub const FLOOR_TWO_NORMALS: [usize; 4] = [9, 10, 11, 12];
pub const FLOOR_TWO_ELITES: [usize; 3] = [13, 14, 15];
pub const FLOOR_TWO_BOSSES: [usize; 2] = [16, 17];
pub const TWO_AMAZON: usize = 9;
pub const TWO_UNICORN: usize = 10;
pub const TWO_LOBSTERS: usize = 11;
pub const TWO_TEMPEST_PAWNS: usize = 12;
pub const TWO_TEMPEST_STOCKFISH: usize = 13;
pub const TWO_EMPEROR: usize = 14;
pub const TWO_MONGOLS: usize = 15;
pub const TWO_HORDE: usize = 16;
pub const TWO_TWINS: usize = 17;

pub const VANGUARD_BOSS: usize = 18;
pub const HERETIC_BOSS: usize = 19;
pub const ARTILLERY_BOSS: usize = 20;
pub const SPECIAL_BOSS: usize = 21;
pub const DICTATOR_BOSS: usize = 22;
pub const THREE_RIFLES: usize = 23;
pub const THREE_DRONES: usize = 24;
pub const THREE_MORTARS: usize = 25;
pub const THREE_TANKS: usize = 26;
pub const THREE_DEPOT: usize = 27;
pub const THREE_MOBILE: usize = 28;
pub const THREE_GUNNERS: usize = 29;
pub const FOUR_SCOUTS: usize = 30;
pub const FOUR_SNIPERS: usize = 31;
pub const FOUR_COMMANDOS: usize = 32;
pub const FOUR_COMMAND: usize = 33;
pub const FOUR_PHANTOMS: usize = 34;
pub const FOUR_MARKSMEN: usize = 35;
pub const FOUR_ELITE: usize = 36;

pub const FLOOR_THREE_NORMALS: [usize; 4] =
    [THREE_RIFLES, THREE_DRONES, THREE_MORTARS, THREE_TANKS];
pub const FLOOR_THREE_ELITES: [usize; 3] = [THREE_DEPOT, THREE_MOBILE, THREE_GUNNERS];
pub const FLOOR_FOUR_NORMALS: [usize; 4] =
    [FOUR_SCOUTS, FOUR_SNIPERS, FOUR_COMMANDOS, FOUR_COMMAND];
pub const FLOOR_FOUR_ELITES: [usize; 3] = [FOUR_PHANTOMS, FOUR_MARKSMEN, FOUR_ELITE];

pub fn floor_normals(floor: u8) -> &'static [usize] {
    match floor {
        1 => &[0, 1, 2, 3],
        2 => &FLOOR_TWO_NORMALS,
        3 => &FLOOR_THREE_NORMALS,
        _ => &FLOOR_FOUR_NORMALS,
    }
}

pub fn floor_elites(floor: u8) -> &'static [usize] {
    match floor {
        1 => &ELITES,
        2 => &FLOOR_TWO_ELITES,
        3 => &FLOOR_THREE_ELITES,
        _ => &FLOOR_FOUR_ELITES,
    }
}

pub(crate) fn revised_floor(floor: u32) -> Option<FloorEncounters> {
    match floor {
        2 => Some(FloorEncounters {
            normals: plain::NORMALS,
            elites: plain::ELITES,
            boss: plain::BOSS,
        }),
        3 => Some(FloorEncounters {
            normals: monopiece::CAMPAIGN_NORMALS,
            elites: monopiece::CAMPAIGN_ELITES,
            boss: monopiece::CAMPAIGN_BOSS,
        }),
        _ => None,
    }
}

pub(crate) const LEGACY_ENCOUNTER_COUNT: usize = 37;
// Append new definitions so previously recorded catalog lengths still identify the same pool.
pub const ENCOUNTERS: &[EncounterDefinition] = &[
    floor1::encounter_00::DEFINITION,
    floor1::encounter_01::DEFINITION,
    floor1::encounter_02::DEFINITION,
    floor1::encounter_03::DEFINITION,
    floor1::encounter_04::DEFINITION,
    floor1::encounter_05::DEFINITION,
    floor1::encounter_06::DEFINITION,
    floor1::encounter_07::DEFINITION,
    floor1::encounter_08::DEFINITION,
    floor2::encounter_09::DEFINITION,
    floor2::encounter_10::DEFINITION,
    floor2::encounter_11::DEFINITION,
    floor2::encounter_12::DEFINITION,
    floor2::encounter_13::DEFINITION,
    floor2::encounter_14::DEFINITION,
    floor2::encounter_15::DEFINITION,
    floor2::encounter_16::DEFINITION,
    floor2::encounter_17::DEFINITION,
    floor1::encounter_18::DEFINITION,
    floor2::encounter_19::DEFINITION,
    floor3::encounter_20::DEFINITION,
    floor4::encounter_21::DEFINITION,
    final_boss::DEFINITION,
    floor3::encounter_23::DEFINITION,
    floor3::encounter_24::DEFINITION,
    floor3::encounter_25::DEFINITION,
    floor3::encounter_26::DEFINITION,
    floor3::encounter_27::DEFINITION,
    floor3::encounter_28::DEFINITION,
    floor3::encounter_29::DEFINITION,
    floor4::encounter_30::DEFINITION,
    floor4::encounter_31::DEFINITION,
    floor4::encounter_32::DEFINITION,
    floor4::encounter_33::DEFINITION,
    floor4::encounter_34::DEFINITION,
    floor4::encounter_35::DEFINITION,
    floor4::encounter_36::DEFINITION,
    plain::ENCOUNTERS[0],
    plain::ENCOUNTERS[1],
    plain::ENCOUNTERS[2],
    plain::ENCOUNTERS[3],
    plain::ENCOUNTERS[4],
    plain::ENCOUNTERS[5],
    plain::ENCOUNTERS[6],
    plain::ENCOUNTERS[7],
    plain::ENCOUNTERS[8],
    plain::ENCOUNTERS[9],
    plain::ENCOUNTERS[10],
    plain::ENCOUNTERS[11],
    plain::ENCOUNTERS[12],
    plain::ENCOUNTERS[13],
    plain::ENCOUNTERS[14],
    plain::ENCOUNTERS[15],
    monopiece::CAMPAIGN[0],
    monopiece::CAMPAIGN[1],
    monopiece::CAMPAIGN[2],
    monopiece::CAMPAIGN[3],
    monopiece::CAMPAIGN[4],
    monopiece::CAMPAIGN[5],
    monopiece::CAMPAIGN[6],
    monopiece::CAMPAIGN[7],
    monopiece::CAMPAIGN[8],
    monopiece::CAMPAIGN[9],
];

/// Encounters on the current campaign route, including the final battle.
pub fn campaign_definitions() -> impl Iterator<Item = &'static EncounterDefinition> {
    ENCOUNTERS.iter().filter(|definition| is_campaign_encounter(definition))
}

pub(in crate::modes::avenger) fn is_campaign_encounter(definition: &EncounterDefinition) -> bool {
    let index = definition.index;
    index >= LEGACY_ENCOUNTER_COUNT
        || (definition.floor == 1 && !matches!(index, HORDE | HOOK_BOSS))
        || definition.has_start_rule(StartRule::FinalBoss)
}

/// Older simulator configurations can still resolve their original opponent.
pub fn simulator_definition(index: usize) -> Option<&'static EncounterDefinition> {
    ENCOUNTERS
        .iter()
        .find(|definition| definition.index == index)
        .or_else(|| archived_simulator_definition(index))
}

pub(in crate::modes::avenger) fn archived_simulator_definition(index: usize) -> Option<&'static EncounterDefinition> {
    legacy_monopiece::definition(index)
}

/// Build a fresh roster without consuming RNG. The first placement retains enemy ID 100.
pub fn encounter(index: usize) -> Encounter {
    ENCOUNTERS[index].encounter()
}

/// Royal lottery remains at battle entry and consumes one draw only for lottery encounters.
pub fn choose_random_royal(index: usize, encounter: &mut Encounter, rng: &mut Rng) {
    ENCOUNTERS[index].choose_random_royal(encounter, rng);
}
