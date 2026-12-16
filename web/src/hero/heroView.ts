import type { CompendiumPiece } from "../Compendium";
import type { Command, EventView, HeroEventAction, HeroEventCommand, HeroEventView, HeroGrowthAction, Piece, PieceStatus, Snapshot, UpgradePath } from "../types";

export type HeroEvent = Extract<EventView, { hero: HeroEventView }>;

export function heroEventCommand(event: HeroEvent, action: HeroEventAction): HeroEventCommand {
  return {
    type: "mode", game_mode: "hero",
    command: { type: "event", instance_id: event.instance_id, revision: event.hero.revision, action },
  };
}

export function heroGrowthCommand(state: Snapshot, action: HeroGrowthAction): Command {
  if (state.phase === "event" && state.event?.hero) return heroEventCommand(state.event, action);
  return action.type === "use_item" ? action : { type: "mode", game_mode: state.game_mode, command: action };
}

export const HERO_ITEM_IDS = {
  imperfectEvolution: "imperfect_evolution_stone",
  perfectEvolution: "perfect_evolution_stone",
  philosophers: "philosophers_stone",
  imperfectExtraction: "imperfect_extraction_stone",
  extraction: "extraction_stone",
} as const;

export const HERO_ALL_STONE_IDS = [
  HERO_ITEM_IDS.imperfectEvolution,
  HERO_ITEM_IDS.perfectEvolution,
  HERO_ITEM_IDS.philosophers,
  HERO_ITEM_IDS.imperfectExtraction,
  HERO_ITEM_IDS.extraction,
] as const;

export const HERO_ITEM_FALLBACK_NAMES: Record<string, string> = {
  [HERO_ITEM_IDS.imperfectEvolution]: "불완전한 진화석",
  [HERO_ITEM_IDS.perfectEvolution]: "완전한 진화석",
  [HERO_ITEM_IDS.philosophers]: "현자의 돌",
  [HERO_ITEM_IDS.imperfectExtraction]: "불완전한 경험 추출석",
  [HERO_ITEM_IDS.extraction]: "경험 추출석",
};

export interface HeroExtractionEntry {
  piece_id: number;
  root_name: string;
  acquired: number[];
  imperfect: number;
  perfect: number;
}

export interface HeroGrowthView {
  evolution_costs: {
    stone: "imperfect" | "perfect";
    item_id: string;
    count: number;
    chance: number;
  }[];
  conversion_cost: number;
  conversion_output: number;
  extractions: HeroExtractionEntry[];
}

export interface HeroRecruitPlacement {
  cell: number;
  replace_id: number | null;
}

export interface HeroRestStarterOffer {
  index: number;
  kind: number;
  key: string;
  name: string;
  description: string;
}

export interface HeroRestReviveCost {
  piece_id: number;
  shop_price: number;
  revive_cost: number;
}

export interface HeroRestHubView {
  recruit_done: boolean;
  recruit_skipped: boolean;
  recruited_kind: number | null;
  has_free_slot: boolean;
  skip_gold: number;
  recruit_offers: HeroRestStarterOffer[];
  recruit_placements: HeroRecruitPlacement[];
  revive_costs: HeroRestReviveCost[];
  enhancement_stones_total: number;
}

export function getHeroGrowthView(state: Snapshot): HeroGrowthView | null {
  const custom = state.mode_state?.custom;
  if (!custom || typeof custom !== "object") return null;
  const candidate = custom as Partial<HeroGrowthView>;
  if (!Array.isArray(candidate.evolution_costs) || typeof candidate.conversion_cost !== "number"
      || typeof candidate.conversion_output !== "number" || !Array.isArray(candidate.extractions)) {
    return null;
  }
  return candidate as HeroGrowthView;
}

export function getHeroRecruitPlacements(state: Snapshot): HeroRecruitPlacement[] {
  const custom = state.mode_state?.custom;
  if (!custom || typeof custom !== "object") return [];
  const candidate = custom as { recruit_placements?: unknown };
  return Array.isArray(candidate.recruit_placements)
    ? candidate.recruit_placements as HeroRecruitPlacement[]
    : [];
}

export function getHeroRestHubView(state: Snapshot): HeroRestHubView | null {
  const custom = state.mode_state?.custom;
  if (!custom || typeof custom !== "object") return null;
  const hub = (custom as { rest_hub?: unknown }).rest_hub;
  if (!hub || typeof hub !== "object") return null;
  const candidate = hub as Partial<HeroRestHubView>;
  if (
    typeof candidate.recruit_done !== "boolean"
    || typeof candidate.has_free_slot !== "boolean"
    || !Array.isArray(candidate.recruit_offers)
    || !Array.isArray(candidate.recruit_placements)
    || !Array.isArray(candidate.revive_costs)
    || typeof candidate.enhancement_stones_total !== "number"
  ) {
    return null;
  }
  return candidate as HeroRestHubView;
}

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
}): Piece {
  const { id, kind, key, name, description, square, cell = 35, spec, statuses = [], royal = false } = params;
  const stats = spec?.starting_stats
    ? {
        health: spec.starting_stats[0],
        max_health: spec.starting_stats[0],
        attack: spec.starting_stats[1],
        move_rights: 0,
        disarmed: false,
        name: null,
      }
    : undefined;

  return {
    id,
    kind,
    move_mana_cost: spec?.move_mana_cost,
    layer: spec?.initial_layer,
    name: spec?.name ?? name,
    key: spec?.key ?? key,
    image_key: spec?.key ?? key,
    movement: spec?.movement ?? null,
    presentation: spec?.presentation,
    active_ability_info: spec?.abilities,
    can_act: false,
    description: spec?.description ?? description,
    owner: 0,
    cell,
    square,
    royal,
    ward: false,
    self_defense: false,
    temporary_upgrade: false,
    limiter: null,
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
