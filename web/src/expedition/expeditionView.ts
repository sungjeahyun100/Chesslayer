import type { CompendiumPiece } from "../Compendium";
import type {
  Command,
  EventView,
  EventAction,
  EventCommand,
  GrowthAction,
  Piece,
  PieceCombatPreview,
  PieceStatus,
  RandomAbilityView,
  RestOption,
  Snapshot,
  UpgradePath,
} from "../types";

export type { EventView } from "../types";

export function eventCommand(event: EventView, action: EventAction): EventCommand {
  return { type: "event_action", instance_id: event.instance_id, revision: event.revision, action };
}

export function growthCommand(state: Snapshot, action: GrowthAction): Command {
  if (state.phase === "event" && state.event) return eventCommand(state.event, action);
  return action;
}

export const ITEM_IDS = {
  imperfectEvolution: "imperfect_evolution_stone",
  perfectEvolution: "perfect_evolution_stone",
  philosophers: "philosophers_stone",
  imperfectExtraction: "imperfect_extraction_stone",
  extraction: "extraction_stone",
} as const;

export const ALL_STONE_IDS = [
  ITEM_IDS.imperfectEvolution,
  ITEM_IDS.perfectEvolution,
  ITEM_IDS.philosophers,
  ITEM_IDS.imperfectExtraction,
  ITEM_IDS.extraction,
] as const;

export const ITEM_FALLBACK_NAMES: Record<string, string> = {
  [ITEM_IDS.imperfectEvolution]: "불완전한 진화석",
  [ITEM_IDS.perfectEvolution]: "완전한 진화석",
  [ITEM_IDS.philosophers]: "현자의 돌",
  [ITEM_IDS.imperfectExtraction]: "불완전한 경험 추출석",
  [ITEM_IDS.extraction]: "경험 추출석",
};

export interface ExtractionEntry {
  piece_id: number;
  root_name: string;
  acquired: number[];
  imperfect: number;
  perfect: number;
}

export interface GrowthView {
  evolution_costs: {
    stone: "imperfect" | "perfect";
    item_id: string;
    count: number;
    chance: number;
  }[];
  conversion_cost: number;
  conversion_output: number;
  extractions: ExtractionEntry[];
}

export interface RecruitPlacement {
  cell: number;
  replace_id: number | null;
}

export interface RestStarterOffer {
  index: number;
  kind: number;
  key: string;
  name: string;
  description: string;
}

export interface RestReviveCost {
  piece_id: number;
  shop_price: number;
  revive_cost: number;
}

export interface RestHubView {
  recruit_done: boolean;
  recruit_skipped: boolean;
  recruited_kind: number | null;
  revive_done: boolean;
  evolve_done: boolean;
  has_free_slot: boolean;
  skip_gold: number;
  recruit_offers: RestStarterOffer[];
  recruit_placements: RecruitPlacement[];
  revive_costs: RestReviveCost[];
  enhancement_stones_total: number;
}

export const getGrowthView = (state: Snapshot) => state.growth;
export const getRecruitPlacements = (state: Snapshot) => state.recruit_placements;
export const getRestHubView = (state: Snapshot) => state.rest;

export function buildSyntheticInspectPiece(params: {
  id: number;
  kind: number;
  key: string;
  name: string;
  description: string;
  square: string;
  cell?: number;
  spec?: CompendiumPiece;
  statuses?: PieceStatus[];
  royal?: boolean;
  randomAbilities?: RandomAbilityView[];
  combatPreview?: PieceCombatPreview;
}): Piece {
  const {
    id, kind, key, name, description, square, cell = 35, spec, statuses = [],
    royal = false, randomAbilities, combatPreview,
  } = params;
  const stats = combatPreview?.stats ?? (spec?.starting_stats
    ? {
        health: spec.starting_stats[0],
        max_health: spec.starting_stats[0],
        attack: spec.starting_stats[1],
        move_rights: 0,
        disarmed: false,
        name: null,
      }
    : undefined);

  return {
    id,
    kind,
    move_mana_cost: combatPreview?.move_mana_cost ?? spec?.move_mana_cost,
    layer: spec?.initial_layer,
    name: spec?.name ?? name,
    key: spec?.key ?? key,
    image_key: spec?.key ?? key,
    movement: spec?.movement ?? null,
    presentation: spec?.presentation,
    active_ability_info: spec?.abilities,
    random_abilities: randomAbilities,
    can_act: false,
    description: spec?.description ?? description,
    owner: 0,
    cell,
    square,
    royal,
    ward: false,
    self_defense: false,
    absorbed_moves: [],
    statuses,
    dice_roll: null,
    stats,
  };
}

export interface StatDeltaItem {
  label: string;
  before: number;
  after: number;
  diff: number;
}

export interface PieceDiffSummary {
  statsBefore: [number, number] | null;
  statsAfter: [number, number] | null;
  statDeltas: StatDeltaItem[];
  movementBefore: string | null;
  movementAfter: string | null;
  movementChanged: boolean;
  addedAbilities: string[];
  retainedAbilities: string[];
  effectText: string;
}

function collectSpecAbilities(spec?: CompendiumPiece): string[] {
  if (!spec) return [];
  return [
    ...(spec.abilities ?? []).map((entry) => entry.name),
    ...(spec.presentation?.passive_abilities ?? []).map((entry) => entry.name),
  ];
}

export function summarizePieceDiff(
  currentSpec: CompendiumPiece | undefined,
  nextSpec: CompendiumPiece | undefined,
  edge?: UpgradePath,
): PieceDiffSummary {
  const statsBefore = currentSpec?.starting_stats ?? null;
  const statsAfter = nextSpec?.starting_stats ?? null;
  const statDeltas: StatDeltaItem[] = [];
  if (statsBefore && statsAfter) {
    const hpDiff = statsAfter[0] - statsBefore[0];
    if (hpDiff !== 0) {
      statDeltas.push({ label: "체력", before: statsBefore[0], after: statsAfter[0], diff: hpDiff });
    }
    const atkDiff = statsAfter[1] - statsBefore[1];
    if (atkDiff !== 0) {
      statDeltas.push({ label: "공격력", before: statsBefore[1], after: statsAfter[1], diff: atkDiff });
    }
  }

  const movementBefore = currentSpec?.presentation?.quick_movement ?? currentSpec?.presentation?.movement_archetype ?? null;
  const movementAfter = nextSpec?.presentation?.quick_movement ?? nextSpec?.presentation?.movement_archetype ?? null;
  const movementChanged = Boolean(movementAfter && movementAfter !== movementBefore);

  const beforeSet = new Set(collectSpecAbilities(currentSpec));
  const afterList = collectSpecAbilities(nextSpec);
  const addedAbilities = afterList.filter((name) => !beforeSet.has(name));
  const retainedAbilities = afterList.filter((name) => beforeSet.has(name));

  return {
    statsBefore,
    statsAfter,
    statDeltas,
    movementBefore,
    movementAfter,
    movementChanged,
    addedAbilities,
    retainedAbilities,
    effectText: edge?.effect ?? nextSpec?.description ?? "",
  };
}
