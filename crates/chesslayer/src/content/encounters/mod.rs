//! Encounter definitions and deployment.
use super::pieces::{KNIGHT, PAWN, ROOK};
use crate::map::NodeKind;
use crate::{content::Rng, Encounter, EnemyPiece, PieceType, Position};

mod definition;
pub use definition::{EncounterDefinition, EncounterTier, Placement, RoyalSelection, StartRule};

pub(crate) mod final_boss;
mod floor1;
mod floor2;
mod floor3;
mod floor4;
pub(crate) mod monopiece;
mod plain;
mod procedural;
pub(crate) use procedural::generate_scaled_encounter;
mod simulator_monopiece;

pub use procedural::{
    generate_boss_encounter, generate_boss_lineup, generate_encounter, is_expedition_boss,
    is_valid_boss_lineup, EXPEDITION_BOSSES,
};

pub(crate) fn is_monopiece_encounter(id: &str) -> bool {
    monopiece::CAMPAIGN.iter().chain(&simulator_monopiece::DEFINITIONS)
        .any(|encounter| encounter.id == id)
}

pub const MAHARAJA: usize = 4;
pub const STOCKFISH: usize = 6;
pub const LONDON: usize = 7;
pub const HOOK_BOSS: usize = 8;
pub const FLOOR_TWO_NORMALS: [usize; 4] = [9, 10, 11, 12];
pub const TWO_EMPEROR: usize = 14;
pub const TWO_TWINS: usize = 17;

pub const VANGUARD_BOSS: usize = 18;
pub const DICTATOR_BOSS: usize = 22;
pub const THREE_RIFLES: usize = 23;
pub const THREE_DRONES: usize = 24;
pub const THREE_MORTARS: usize = 25;
pub const THREE_TANKS: usize = 26;
pub const FOUR_SCOUTS: usize = 30;
pub const FOUR_SNIPERS: usize = 31;
pub const FOUR_COMMANDOS: usize = 32;
pub const FOUR_COMMAND: usize = 33;

pub const FLOOR_THREE_NORMALS: [usize; 4] =
    [THREE_RIFLES, THREE_DRONES, THREE_MORTARS, THREE_TANKS];
pub const FLOOR_FOUR_NORMALS: [usize; 4] =
    [FOUR_SCOUTS, FOUR_SNIPERS, FOUR_COMMANDOS, FOUR_COMMAND];

pub fn floor_normals(floor: u8) -> &'static [usize] {
    match floor {
        1 => &[0, 1, 2, 3],
        2 => &FLOOR_TWO_NORMALS,
        3 => &FLOOR_THREE_NORMALS,
        _ => &FLOOR_FOUR_NORMALS,
    }
}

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
    monopiece::CAMPAIGN[10],
    monopiece::CAMPAIGN[11],
    monopiece::CAMPAIGN[12],
    monopiece::CAMPAIGN[13],
    monopiece::CAMPAIGN[14],
    monopiece::CAMPAIGN[15],
    monopiece::CAMPAIGN[16],
];

/// Encounters registered in the released basic dungeons.
pub fn campaign_definitions() -> impl Iterator<Item = &'static EncounterDefinition> {
    crate::content::dungeons::registry().all_encounters()
}

/// Looks up a stable encounter index. Retired indices are left vacant.
pub fn encounter_definition(index: usize) -> Option<&'static EncounterDefinition> {
    ENCOUNTERS.iter().find(|definition| definition.index == index)
}

pub(crate) fn extra_simulator_definitions() -> &'static [EncounterDefinition] {
    &simulator_monopiece::DEFINITIONS
}

/// Tools can also open encounters outside the campaign pools.
pub fn simulator_definition(index: usize) -> Option<&'static EncounterDefinition> {
    crate::content::dungeons::registry()
        .encounter_by_index(index)
        .or_else(|| encounter_definition(index))
        .or_else(|| simulator_monopiece::definition(index))
}

/// Build a fresh roster without consuming RNG. The first placement retains enemy ID 100.
pub fn encounter(index: usize) -> Encounter {
    encounter_definition(index).expect("registered encounter").encounter()
}

/// Royal lottery remains at battle entry and consumes one draw only for lottery encounters.
pub fn choose_random_royal(index: usize, encounter: &mut Encounter, rng: &mut Rng) {
    encounter_definition(index).expect("registered encounter").choose_random_royal(encounter, rng);
}

pub(crate) const FIRST_ENCOUNTER_PIECE_ID: crate::PieceId = 100;

impl EncounterDefinition {
    pub fn encounter(&self) -> Encounter {
        Encounter {
            enemies: self
                .placements
                .iter()
                .enumerate()
                .map(|(offset, p)| EnemyPiece {
                    id: FIRST_ENCOUNTER_PIECE_ID + offset as u32,
                    kind: p.kind,
                    position: Position::new(p.file, p.rank),
                    stats_override: p.stats_override,
                })
                .collect(),
            royal_id: self.royal_id,
            additional_royal_ids: self.additional_royal_ids.to_vec(),
        }
    }

    pub fn deploy(&self, encounter: &mut Encounter, kind: NodeKind, occupied: &[Position]) {
        if !self.has_start_rule(StartRule::AuthoredFormation) && kind == NodeKind::Combat {
            defend_normal(encounter, occupied);
        }
    }

    pub(crate) fn choose_random_royal(&self, encounter: &mut Encounter, rng: &mut Rng) {
        if self.royal_selection == RoyalSelection::UniformDeployed {
            encounter.royal_id = encounter.enemies[rng.index(encounter.enemies.len())].id;
        }
    }
}

fn add_enemy(
    encounter: &mut Encounter,
    occupied: &[Position],
    kind: PieceType,
    preferred: Option<Position>,
) {
    let candidates = preferred
        .into_iter()
        .chain((0..4).flat_map(|rank| (0..8).map(move |file| Position::new(file, rank))));
    let Some(at) = candidates
        .filter(|p| (0..4).contains(&p.rank) && (0..8).contains(&p.file))
        .find(|p| !occupied.contains(p) && !encounter.enemies.iter().any(|e| e.position == *p))
    else {
        return;
    };
    let id = encounter.enemies.iter().map(|e| e.id).max().unwrap_or(100) + 1;
    encounter.enemies.push(EnemyPiece {
        id,
        kind,
        position: at,
        stats_override: None,
    });
}

/// Preserve each monster's signature pieces; add a pawn screen and a major defender.
pub fn defend_normal(encounter: &mut Encounter, occupied: &[Position]) {
    let Some(royal) = encounter
        .enemies
        .iter()
        .find(|p| p.id == encounter.royal_id)
        .copied()
    else {
        return;
    };
    for dx in [0, -1] {
        let at = Position::new(royal.position.file + dx, royal.position.rank + 1);
        if (0..8).contains(&at.file)
            && at.rank < 4
            && !encounter.enemies.iter().any(|p| p.position == at)
            && !occupied.contains(&at)
        {
            add_enemy(encounter, occupied, PAWN, Some(at));
        }
    }
    if !encounter.enemies.iter().any(|p| {
        p.id != encounter.royal_id
            && crate::battle::classification(p.kind).0 == crate::battle::PieceClass::Major
    }) {
        add_enemy(
            encounter,
            occupied,
            ROOK,
            Some(Position::new(
                (royal.position.file - 1).max(0),
                royal.position.rank,
            )),
        );
    }
    if encounter.enemies.len() < 6 {
        add_enemy(encounter, occupied, KNIGHT, Some(Position::new(2, 0)));
    }
}
