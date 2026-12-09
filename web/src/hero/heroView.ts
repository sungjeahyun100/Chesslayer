import type { Snapshot } from "../types";

export const HERO_ITEM_IDS = {
  imperfectEvolution: "imperfect_evolution_stone",
  perfectEvolution: "perfect_evolution_stone",
  philosophers: "philosophers_stone",
  imperfectExtraction: "imperfect_extraction_stone",
  extraction: "extraction_stone",
} as const;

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
