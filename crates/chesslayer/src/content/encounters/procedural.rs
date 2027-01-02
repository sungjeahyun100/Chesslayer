use super::FIRST_ENCOUNTER_PIECE_ID;
use crate::content::{
    pieces::{
        spawn::{self, SpawnMetadata},
        BISHOP, BOUNCING_PAWN, DIMENSIONAL_GUERRILLA, KILLER_QUEEN, KNIGHT, NOVA_PHOENIX, PAWN,
        PREGNANT_GHOST, QUEEN, ROOK, STEALTH_BISHOP, TELEPORTER, TEMPEST_PAWN, THE_HAND,
        THE_WORLD, TRIBAL_DICTATOR, VAMPIRE,
    },
    upgrades::upgrade_tree,
    Rng,
};
use crate::map::{NodeKind, EXPEDITION_FLOORS, MID_BOSS_FLOOR};
use crate::{Encounter, EnemyPiece, PieceType, Position};
use std::cmp::Reverse;
use std::sync::LazyLock;

mod safety;
#[cfg(test)]
mod tests;

pub const EARLY_BOSSES: [PieceType; 4] = [STEALTH_BISHOP, TELEPORTER, PREGNANT_GHOST, VAMPIRE];
pub const MID_BOSS: PieceType = NOVA_PHOENIX;
pub const LATE_BOSSES: [PieceType; 4] = [KILLER_QUEEN, DIMENSIONAL_GUERRILLA, THE_HAND, THE_WORLD];
pub const FINAL_BOSS: PieceType = TRIBAL_DICTATOR;
pub const EXPEDITION_BOSSES: [PieceType; EXPEDITION_FLOORS as usize] = [
    STEALTH_BISHOP,
    TELEPORTER,
    PREGNANT_GHOST,
    VAMPIRE,
    NOVA_PHOENIX,
    KILLER_QUEEN,
    DIMENSIONAL_GUERRILLA,
    THE_HAND,
    THE_WORLD,
    TRIBAL_DICTATOR,
];

pub fn is_expedition_boss(kind: PieceType) -> bool {
    EXPEDITION_BOSSES.contains(&kind)
}

pub fn generate_boss_lineup(seed: u32) -> [PieceType; EXPEDITION_FLOORS as usize] {
    let mut rng = Rng::new(seed ^ 0x51a7_b055);
    let mut early = EARLY_BOSSES;
    let mut late = LATE_BOSSES;
    rng.shuffle(&mut early);
    rng.shuffle(&mut late);
    [
        early[0], early[1], early[2], early[3], MID_BOSS, late[0], late[1], late[2], late[3],
        FINAL_BOSS,
    ]
}

pub fn is_valid_boss_lineup(lineup: &[PieceType]) -> bool {
    if lineup.len() != EXPEDITION_FLOORS as usize {
        return false;
    }
    if lineup[4] != MID_BOSS || lineup[9] != FINAL_BOSS {
        return false;
    }
    let is_permutation = |slice: &[PieceType], expected: &[PieceType; 4]| {
        slice.len() == expected.len() && expected.iter().all(|kind| slice.contains(kind))
    };
    is_permutation(&lineup[0..4], &EARLY_BOSSES) && is_permutation(&lineup[5..9], &LATE_BOSSES)
}

struct FloorLimits {
    pieces: (usize, usize),
    formation: (usize, usize),
    budget: (u16, u16),
    piece_cap: u16,
}

impl FloorLimits {
    const fn new(
        pieces: (usize, usize),
        formation: (usize, usize),
        budget: (u16, u16),
        piece_cap: u16,
    ) -> Self {
        Self {
            pieces,
            formation,
            budget,
            piece_cap,
        }
    }
}

const FLOORS: [FloorLimits; EXPEDITION_FLOORS as usize] = [
    FloorLimits::new((5, 6), (4, 5), (110, 130), 50),
    FloorLimits::new((5, 7), (4, 5), (140, 170), 65),
    FloorLimits::new((6, 8), (5, 6), (180, 210), 75),
    FloorLimits::new((6, 8), (5, 6), (220, 260), 90),
    FloorLimits::new((7, 9), (5, 7), (260, 310), 100),
    FloorLimits::new((7, 9), (5, 7), (310, 360), 110),
    FloorLimits::new((8, 10), (6, 7), (360, 420), 125),
    FloorLimits::new((8, 10), (6, 7), (420, 480), 135),
    FloorLimits::new((9, 11), (6, 8), (480, 550), 150),
    FloorLimits::new((9, 12), (6, 8), (550, 620), 160),
];

const BASIC: [PieceType; 3] = [PAWN, KNIGHT, BISHOP];
const SCREEN: usize = 3;
const BACK_RANK: i32 = 0;
const FRONT_RANK: i32 = 3;
const PDF_ATTEMPTS: usize = 12;
const PAWN_FINISH: std::ops::RangeInclusive<u16> = 15..=25;

#[derive(Clone, Copy)]
struct Parameters {
    floor: usize,
    target: usize,
    formation: usize,
    budget: u16,
    piece_cap: u16,
    screen_threshold: usize,
    boss: Option<(PieceType, u16)>,
}

impl Parameters {
    fn sample(floor: u8, kind: NodeKind, rng: &mut Rng) -> Option<Self> {
        let limits = FLOORS.get(usize::from(floor.checked_sub(1)?))?;
        let (extra, budget_percent, piece_cap) = match kind {
            NodeKind::Combat => (0, 100, limits.piece_cap),
            NodeKind::Elite => (1, 130, limits.piece_cap + 20),
            NodeKind::Boss if u32::from(floor) == MID_BOSS_FLOOR => {
                return Self::sample_boss(floor, MID_BOSS, rng);
            }
            _ => return None,
        };
        let min = (limits.pieces.0 + extra).min(13);
        let max = (limits.pieces.1 + extra).min(13);
        let target = min + rng.index(max - min + 1);
        // Round the ratio to whole pieces and respect the explicit formation range.
        let min = ((7 * target + 5) / 10).clamp(limits.formation.0, limits.formation.1);
        let max = ((8 * target + 5) / 10)
            .clamp(limits.formation.0, limits.formation.1)
            .min(target - 1);
        let formation = min.min(max) + rng.index(max - min.min(max) + 1);
        let budget =
            limits.budget.0 + rng.index(usize::from(limits.budget.1 - limits.budget.0) + 1) as u16;
        Some(Self {
            floor: usize::from(floor),
            target,
            formation,
            budget: (u32::from(budget) * budget_percent / 100) as u16,
            piece_cap,
            screen_threshold: SCREEN,
            boss: None,
        })
    }

    fn sample_boss(floor: u8, boss_kind: PieceType, rng: &mut Rng) -> Option<Self> {
        if u32::from(floor) >= EXPEDITION_FLOORS {
            return None;
        }
        let limits = FLOORS.get(usize::from(floor.checked_sub(1)?))?;
        let boss_meta = spawn::metadata(boss_kind)?;
        let escorts = 2 + rng.index(3);
        let target = 1 + escorts;
        let base_budget =
            limits.budget.0 + rng.index(usize::from(limits.budget.1 - limits.budget.0) + 1) as u16;
        let scaled_budget = (u32::from(base_budget) * 145 / 100) as u16;
        let variant_reserve = cost(BOUNCING_PAWN);
        let can_afford_special = escorts >= 3
            && scaled_budget
                >= boss_meta.spawn_cost + (escorts as u16 - 1) * cost(PAWN) + variant_reserve;
        let (formation, regular_specials) = if can_afford_special {
            (escorts - 1, 1)
        } else {
            (escorts, 0)
        };
        let min_budget = boss_meta.spawn_cost
            + formation as u16 * cost(PAWN)
            + regular_specials as u16 * variant_reserve;
        Some(Self {
            floor: usize::from(floor),
            target,
            formation,
            budget: scaled_budget.max(min_budget),
            piece_cap: limits.piece_cap,
            screen_threshold: formation.min(SCREEN),
            boss: Some((boss_kind, boss_meta.spawn_cost)),
        })
    }
}

/// Generates a seeded encounter for a combat floor. The enemy deploys on ranks 8 through 5.
pub fn generate_encounter(floor: u8, kind: NodeKind, seed: u32) -> Option<Encounter> {
    generate_scaled_encounter(floor, kind, seed, 0)
}

pub(crate) fn generate_scaled_encounter(
    floor: u8,
    kind: NodeKind,
    seed: u32,
    bonus_percent: u32,
) -> Option<Encounter> {
    if kind == NodeKind::Boss {
        return (u32::from(floor) == MID_BOSS_FLOOR)
            .then(|| generate_boss_encounter(floor, MID_BOSS, seed))
            .flatten();
    }
    let mut rng = Rng::new(seed);
    let mut parameters = Parameters::sample(floor, kind, &mut rng)?;
    parameters.budget = (u32::from(parameters.budget) * (100 + bonus_percent) / 100) as u16;
    generate_with_parameters(parameters, seed, &mut rng)
}

/// Generates a seeded floor 1..=9 boss encounter with 2..=4 escorts.
pub fn generate_boss_encounter(floor: u8, boss_kind: PieceType, seed: u32) -> Option<Encounter> {
    let mut rng = Rng::new(seed);
    let parameters = Parameters::sample_boss(floor, boss_kind, &mut rng)?;
    generate_with_parameters(parameters, seed, &mut rng)
}

fn generate_with_parameters(parameters: Parameters, seed: u32, rng: &mut Rng) -> Option<Encounter> {
    let layouts = (0..PDF_ATTEMPTS)
        .map(|_| Layout::Sampled)
        .chain([Layout::Screen, Layout::Conservative]);
    let mut best = None;
    for layout in layouts {
        let Some((encounter, remaining)) = generate(parameters, layout, rng) else {
            continue;
        };
        if best
            .as_ref()
            .is_some_and(|&(_, previous)| previous <= remaining)
            || !safety::opening_is_safe(&encounter, seed)
        {
            continue;
        }
        if parameters.boss.is_none() || remaining <= *PAWN_FINISH.end() {
            return Some(encounter);
        }
        best = Some((encounter, remaining));
    }
    best.map(|(encounter, _)| encounter)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Sampled,
    Screen,
    Conservative,
}

#[derive(Clone, Copy)]
struct Deployed {
    kind: PieceType,
    position: Position,
    cost: u16,
}

fn generate(parameters: Parameters, layout: Layout, rng: &mut Rng) -> Option<(Encounter, u16)> {
    let mut deployed = Vec::with_capacity(parameters.target);
    let mut remaining = parameters.budget;
    let boss_cost = parameters.boss.map_or(0, |(_, cost)| cost);
    let regular_specials =
        parameters.target - parameters.formation - usize::from(parameters.boss.is_some());
    // Always leave room for the rest of the formation and one unrestricted variant per open slot.
    let variant_reserve = cost(BOUNCING_PAWN);
    let center = rng.index(8) as i32;
    let width = parameters.formation.min(6) as i32;
    let mut line = Vec::new();
    if layout != Layout::Sampled {
        let start = (center - width / 2).clamp(1, 7 - width);
        let start = if layout == Layout::Conservative {
            start.clamp(1.max(5 - width), 3.min(7 - width))
        } else {
            start
        };
        line.extend((start..start + width).map(|file| Position::new(file, 1)));
        rng.shuffle(&mut line);
    }

    for slot in 0..parameters.formation {
        let reserve = boss_cost
            + regular_specials as u16 * variant_reserve
            + (parameters.formation - slot - 1) as u16 * cost(PAWN);
        let affordable = remaining.checked_sub(reserve)?;
        let kinds = BASIC.into_iter().zip([4, 2, 2]).filter(|&(kind, _)| {
            cost(kind) <= affordable && (layout != Layout::Conservative || kind != BISHOP)
        });
        let kind = weighted(kinds, rng)?;
        let position = if layout == Layout::Sampled || slot >= line.len() {
            weighted(
                cells().filter_map(|at| {
                    if occupied(&deployed, at)
                        || (slot == 0 && at.rank == FRONT_RANK)
                        || (layout != Layout::Sampled && at.rank < 2)
                        || (layout == Layout::Conservative && at.rank == FRONT_RANK)
                    {
                        return None;
                    }
                    Some((at, placement_weight(kind, at, parameters.floor, center)))
                }),
                rng,
            )?
        } else {
            line[slot]
        };
        deploy(&mut deployed, &mut remaining, kind, position, cost(kind));
    }

    let screen_threshold = parameters.screen_threshold;
    if shielded_cells(&deployed, layout, screen_threshold).next().is_none() {
        repair_screen(&mut deployed, screen_threshold)?;
    }
    let boss_slot = if let Some((kind, cost)) = parameters.boss {
        let boss_meta = spawn::metadata(kind)?;
        let position = shielded_cells(&deployed, layout, screen_threshold)
            .filter(|&at| allows_rank(at, boss_meta))
            .max_by_key(|&at| royal_depth(&deployed, at))
            .or_else(|| {
                cells()
                    .filter(|&at| {
                        !occupied(&deployed, at)
                            && at.rank == BACK_RANK
                            && allows_rank(at, boss_meta)
                    })
                    .max_by_key(|&at| royal_depth(&deployed, at))
            })?;
        let slot = deployed.len();
        deploy(&mut deployed, &mut remaining, kind, position, cost);
        Some(slot)
    } else {
        None
    };

    for slots in (1..=regular_specials).rev() {
        let positions: Vec<_> = shielded_cells(&deployed, layout, screen_threshold).collect();
        let max_cost = parameters
            .piece_cap
            .min(remaining - (slots as u16 - 1) * variant_reserve);
        let share = max_cost.min(remaining / slots as u16);
        let choices = spawn::pool().filter_map(|(kind, metadata)| {
            if BASIC.contains(&kind)
                || is_expedition_boss(kind)
                || metadata.spawn_cost > max_cost
                || !allows_duplicate(&deployed, kind, metadata)
                || !positions
                    .iter()
                    .any(|&at| allows_spawn(&deployed, at, kind, metadata, layout))
            {
                return None;
            }
            Some((kind, metadata, metadata.spawn_cost.abs_diff(share)))
        });
        let (kind, metadata) = choose_near(choices, if slots == 1 { 0 } else { 10 }, rng)?;
        let position = weighted(
            positions
                .into_iter()
                .filter(|&at| allows_spawn(&deployed, at, kind, metadata, layout))
                .map(|at| {
                    (
                        at,
                        neighbors_occupied(&deployed, at) + (2 - at.rank) as usize,
                    )
                }),
            rng,
        )?;
        deploy(
            &mut deployed,
            &mut remaining,
            kind,
            position,
            metadata.spawn_cost,
        );
    }

    if layout != Layout::Conservative {
        promote(&mut deployed, &mut remaining, parameters, rng);
    }
    let royal = boss_slot.or_else(|| {
        (parameters.formation..deployed.len())
            .max_by_key(|&slot| royal_depth(&deployed, deployed[slot].position))
    })?;
    let id = |slot| FIRST_ENCOUNTER_PIECE_ID + slot as u32;
    let encounter = Encounter {
        royal_id: id(royal),
        additional_royal_ids: Vec::new(),
        enemies: deployed
            .into_iter()
            .enumerate()
            .map(|(slot, entry)| EnemyPiece {
                id: id(slot),
                kind: entry.kind,
                position: entry.position,
                stats_override: None,
            })
            .collect(),
    };
    Some((encounter, remaining))
}

fn cost(kind: PieceType) -> u16 {
    spawn::metadata(kind)
        .expect("registered formation piece")
        .spawn_cost
}

fn deploy(
    deployed: &mut Vec<Deployed>,
    remaining: &mut u16,
    kind: PieceType,
    position: Position,
    cost: u16,
) {
    deployed.push(Deployed {
        kind,
        position,
        cost,
    });
    *remaining -= cost;
}

fn cells() -> impl Iterator<Item = Position> {
    (BACK_RANK..=FRONT_RANK).flat_map(|rank| (0..8).map(move |file| Position::new(file, rank)))
}

fn placement_weight(kind: PieceType, at: Position, floor: usize, center: i32) -> usize {
    let rank = at.rank as usize;
    let pdf = if kind == PAWN {
        [2, 9, 8, 2]
    } else {
        [10, 9, 3, 1]
    };
    let rank_weight = pdf[rank] * 10 + (floor - 1) * [0, 0, 6, 9][rank];
    let file_weight = 2 + (2 - at.file.abs_diff(center).min(2)) as usize;
    rank_weight * file_weight
}

fn weighted<T>(choices: impl Iterator<Item = (T, usize)>, rng: &mut Rng) -> Option<T> {
    let choices: Vec<_> = choices.collect();
    let mut draw = rng.index(choices.iter().map(|&(_, weight)| weight).sum());
    for (choice, weight) in choices {
        if draw < weight {
            return Some(choice);
        }
        draw -= weight;
    }
    None
}

fn choose_near<T, M>(
    choices: impl Iterator<Item = (T, M, u16)>,
    tolerance: u16,
    rng: &mut Rng,
) -> Option<(T, M)> {
    let choices: Vec<_> = choices.collect();
    let best = choices.iter().map(|&(_, _, gap)| gap).min()?;
    weighted(
        choices.into_iter().filter_map(|(kind, metadata, gap)| {
            (gap - best <= tolerance).then_some(((kind, metadata), 1))
        }),
        rng,
    )
}

fn occupied(deployed: &[Deployed], at: Position) -> bool {
    deployed.iter().any(|p| p.position == at)
}

fn neighbors(at: Position) -> impl Iterator<Item = Position> {
    [(0, 1), (-1, 1), (1, 1), (-1, 0), (1, 0)]
        .into_iter()
        .map(move |(file, rank)| Position::new(at.file + file, at.rank + rank))
        .filter(|position| (0..8).contains(&position.file))
}

fn neighbors_occupied(deployed: &[Deployed], at: Position) -> usize {
    neighbors(at)
        .filter(|&position| occupied(deployed, position))
        .count()
}

fn can_screen(at: Position) -> bool {
    at.rank <= 2 && (at.rank != BACK_RANK || (1..7).contains(&at.file))
}

fn shielded_cells(
    deployed: &[Deployed],
    layout: Layout,
    screen_threshold: usize,
) -> impl Iterator<Item = Position> + '_ {
    cells().filter(move |&at| {
        can_screen(at)
            && (layout == Layout::Sampled || at.rank == BACK_RANK)
            && !occupied(deployed, at)
            && neighbors_occupied(deployed, at) >= screen_threshold
    })
}

fn royal_depth(deployed: &[Deployed], at: Position) -> (bool, usize, Reverse<i32>) {
    (
        at.rank <= 1,
        neighbors_occupied(deployed, at),
        Reverse(at.rank),
    )
}

fn repair_screen(deployed: &mut [Deployed], screen_threshold: usize) -> Option<()> {
    let at = cells()
        .filter(|&at| at.rank <= 1 && can_screen(at) && !occupied(deployed, at))
        .max_by_key(|&at| royal_depth(deployed, at))?;
    let count = neighbors_occupied(deployed, at);
    if count == 0 {
        return None;
    }
    let destinations: Vec<_> = neighbors(at)
        .filter(|&position| !occupied(deployed, position))
        .take(screen_threshold.saturating_sub(count))
        .collect();
    for destination in destinations {
        let mover = deployed
            .iter_mut()
            .filter(|p| !neighbors(at).any(|position| position == p.position))
            .max_by_key(|p| {
                at.file.abs_diff(p.position.file) + at.rank.abs_diff(p.position.rank)
            })?;
        mover.position = destination;
    }
    Some(())
}

fn allows_rank(at: Position, metadata: SpawnMetadata) -> bool {
    !metadata.back_rank_only || at.rank == BACK_RANK
}

fn allows_spawn(
    deployed: &[Deployed],
    at: Position,
    kind: PieceType,
    metadata: SpawnMetadata,
    layout: Layout,
) -> bool {
    if !allows_rank(at, metadata) {
        return false;
    }
    if layout != Layout::Conservative {
        return true;
    }
    match kind {
        BOUNCING_PAWN | TEMPEST_PAWN => true,
        // The conservative line keeps long-range guards behind a full pawn/minor
        // screen and off the starting queen and king's files.
        ROOK | QUEEN => {
            !matches!(at.file, 3 | 4)
                && (-1..=1).all(|delta| occupied(deployed, Position::new(at.file + delta, 1)))
        }
        _ => false,
    }
}

fn allows_duplicate(deployed: &[Deployed], kind: PieceType, metadata: SpawnMetadata) -> bool {
    metadata.max_duplicates.is_none_or(|max| {
        deployed.iter().filter(|entry| entry.kind == kind).count() < usize::from(max)
    })
}

static VARIANTS: LazyLock<[Vec<PieceType>; BASIC.len()]> = LazyLock::new(|| {
    BASIC.map(|base| {
        let mut kinds = vec![base];
        let mut index = 0;
        while let Some(&kind) = kinds.get(index) {
            for edge in upgrade_tree().permanent_from(kind) {
                if !kinds.contains(&edge.to) {
                    kinds.push(edge.to);
                }
            }
            index += 1;
        }
        kinds.remove(0);
        kinds
    })
});

fn promote(deployed: &mut [Deployed], remaining: &mut u16, parameters: Parameters, rng: &mut Rng) {
    let bases: Vec<_> = deployed[..parameters.formation]
        .iter()
        .map(|piece| piece.kind)
        .collect();
    loop {
        let pawn_finish = PAWN_FINISH.contains(remaining);
        let mut choices = Vec::new();
        for (slot, &base) in bases.iter().enumerate() {
            let entry = deployed[slot];
            if entry.kind != base
                || !can_screen(entry.position)
                || neighbors_occupied(deployed, entry.position) < parameters.screen_threshold
            {
                continue;
            }
            let variants: &[PieceType] = if pawn_finish {
                if base != PAWN {
                    continue;
                }
                &[TEMPEST_PAWN, BOUNCING_PAWN]
            } else {
                let base_index = BASIC
                    .iter()
                    .position(|&kind| kind == base)
                    .expect("basic kind");
                &VARIANTS[base_index]
            };
            for &kind in variants {
                if is_expedition_boss(kind) {
                    continue;
                }
                let Some(metadata) = spawn::metadata(kind) else {
                    continue;
                };
                let Some(delta) = metadata.spawn_cost.checked_sub(entry.cost) else {
                    continue;
                };
                if delta > 0
                    && delta <= *remaining
                    && metadata.spawn_cost <= parameters.piece_cap
                    && allows_rank(entry.position, metadata)
                    && allows_duplicate(deployed, kind, metadata)
                {
                    choices.push((slot, (kind, delta), *remaining - delta));
                }
            }
        }
        let Some((slot, (kind, delta))) = choose_near(choices.into_iter(), 0, rng) else {
            break;
        };
        deployed[slot].kind = kind;
        deployed[slot].cost += delta;
        *remaining -= delta;
        if pawn_finish {
            break;
        }
    }
}
