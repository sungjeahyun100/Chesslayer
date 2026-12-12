//! Stable handles for simulator histories recorded before the monopiece campaign floor.
use super::{monopiece::CAMPAIGN, EncounterDefinition};

const FIRST_INDEX: usize = 1_000;

const fn simulator_encounter(
    offset: usize,
    id: &'static str,
    lineup: EncounterDefinition,
) -> EncounterDefinition {
    EncounterDefinition {
        index: FIRST_INDEX + offset,
        id,
        floor: 1,
        ..lineup
    }
}

pub(super) const DEFINITIONS: [EncounterDefinition; 10] = [
    simulator_encounter(0, "beta-1F-N02", CAMPAIGN[1]),
    simulator_encounter(1, "beta-1F-B01", CAMPAIGN[9]),
    simulator_encounter(2, "beta-1F-N01", CAMPAIGN[0]),
    simulator_encounter(3, "beta-1F-N03", CAMPAIGN[2]),
    simulator_encounter(4, "beta-1F-N04", CAMPAIGN[3]),
    simulator_encounter(5, "beta-1F-N05", CAMPAIGN[4]),
    simulator_encounter(6, "beta-1F-E01", CAMPAIGN[5]),
    simulator_encounter(7, "beta-1F-E02", CAMPAIGN[6]),
    simulator_encounter(8, "beta-1F-E03", CAMPAIGN[7]),
    simulator_encounter(9, "beta-1F-E04", CAMPAIGN[8]),
];

pub(super) fn definition(index: usize) -> Option<&'static EncounterDefinition> {
    DEFINITIONS.get(index.checked_sub(FIRST_INDEX)?)
}
