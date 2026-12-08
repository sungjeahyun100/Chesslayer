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
