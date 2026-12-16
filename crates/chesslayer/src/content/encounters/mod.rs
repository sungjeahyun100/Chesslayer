//! Encounter definitions, pools, and deployment.
use super::pieces::{KNIGHT, PAWN, ROOK};
use super::Relic;
use crate::map::{ActMap, NodeKind};
use crate::{content::Rng, Encounter, EnemyPiece, PieceType, Position};

mod definition;
pub use definition::{EncounterDefinition, EncounterTier, Placement, RoyalSelection, StartRule};

mod final_boss;
mod floor1;
mod floor2;
mod floor3;
mod floor4;
mod monopiece;
mod plain;
mod simulator_monopiece;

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

const ARCHIVED_PREFIX_END: usize = 37;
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

pub(crate) fn is_campaign_encounter(definition: &EncounterDefinition) -> bool {
    let index = definition.index;
    index >= ARCHIVED_PREFIX_END
        || (definition.floor == 1 && !matches!(index, HORDE | HOOK_BOSS))
}

/// Encounters on the current campaign route.
pub fn campaign_definitions() -> impl Iterator<Item = &'static EncounterDefinition> {
    ENCOUNTERS
        .iter()
        .filter(|definition| is_campaign_encounter(definition))
}

pub(crate) fn definition(index: usize) -> Option<&'static EncounterDefinition> {
    ENCOUNTERS.get(index).filter(|definition| definition.index == index)
}

pub(crate) fn extra_simulator_definitions() -> &'static [EncounterDefinition] {
    &simulator_monopiece::DEFINITIONS
}

/// Tools can also open encounters outside the campaign pools.
pub fn simulator_definition(index: usize) -> Option<&'static EncounterDefinition> {
    ENCOUNTERS
        .iter()
        .find(|definition| definition.index == index)
        .or_else(|| simulator_monopiece::definition(index))
}

/// Build a fresh roster without consuming RNG. The first placement retains enemy ID 100.
pub fn encounter(index: usize) -> Encounter {
    ENCOUNTERS[index].encounter()
}

/// Royal lottery remains at battle entry and consumes one draw only for lottery encounters.
pub fn choose_random_royal(index: usize, encounter: &mut Encounter, rng: &mut Rng) {
    ENCOUNTERS[index].choose_random_royal(encounter, rng);
}

pub(crate) const FIRST_ENCOUNTER_PIECE_ID: crate::PieceId = 100;

/// Encounter IDs in catalog order. A separately routed finale is excluded from floor pools.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct FloorPool {
    pub normals: Vec<usize>,
    pub elites: Vec<usize>,
    pub bosses: Vec<usize>,
}

impl FloorPool {
    pub fn from_encounters(encounters: &[EncounterDefinition], floor: u8) -> Self {
        Self::for_floor(encounters.iter(), floor)
    }

    pub(crate) fn for_floor<'a>(
        encounters: impl IntoIterator<Item = &'a EncounterDefinition>,
        floor: u8,
    ) -> Self {
        Self::from_definitions(encounters.into_iter().filter(|encounter| {
            encounter.floor == floor && !encounter.has_start_rule(StartRule::FinalBoss)
        }))
    }

    pub fn campaign_for_floor(floor: u8) -> Self {
        Self::for_floor(campaign_definitions(), floor)
    }

    pub(crate) fn from_definitions<'a>(
        encounters: impl IntoIterator<Item = &'a EncounterDefinition>,
    ) -> Self {
        let mut pool = Self::default();
        for encounter in encounters {
            match encounter.tier {
                EncounterTier::Normal => &mut pool.normals,
                EncounterTier::Elite => &mut pool.elites,
                EncounterTier::Boss => &mut pool.bosses,
            }
            .push(encounter.index);
        }
        pool
    }

    pub(crate) fn validate(&self, floor: u8) -> Result<(), String> {
        if self.normals.is_empty() || self.elites.is_empty() || self.bosses.is_empty() {
            return Err(format!("{floor}층에 일반·엘리트·보스 조우가 모두 필요합니다."));
        }
        Ok(())
    }

    pub(crate) fn generate(&self, seed: u32, floor: u8, relics: &[Relic]) -> Result<ActMap, String> {
        self.validate(floor)?;
        let mut boss_rng = Rng::new(seed ^ 0x3fac_2701 ^ u32::from(floor));
        Ok(ActMap::generate_floor(
            seed,
            floor,
            |kind, _, rng, elite_rng| match kind {
                NodeKind::Combat => Some(self.normals[rng.index(self.normals.len())]),
                NodeKind::Elite => Some(self.elites[elite_rng.index(self.elites.len())]),
                _ => None,
            },
            self.bosses[boss_rng.index(self.bosses.len())],
            relics,
        ))
    }
}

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
