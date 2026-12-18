import type { CompendiumPiece } from "../Compendium";
import type { Piece, RandomAbilityView } from "../types";

export type DetailMode = "battle" | "codex";

export interface UnitDetailViewModel {
  mode: DetailMode;
  id: string;
  codexNo: string;
  unlocked: boolean;
  faction: "ally" | "enemy" | "neutral";
  name: string;
  categoryLabel: string;
  manaCost: number;
  tier: "base" | "upgraded" | "special";
  availableTiers?: ("base" | "upgraded")[];
  battleContext?: {
    coord: string;
    activeStatuses: { id: string; name: string; turns: number }[];
  };
  movement: {
    defaultOrigin: string;
    summary: string;
    footnote: string;
    patternId: string;
  };
  abilities: {
    id: string;
    name: string;
    desc: string;
    keywords: string[];
    statusBadges?: { type: "inflict" | "immune"; label: string }[];
  }[];
  codexMeta?: {
    unlockCondition: string;
    synergyIds: string[];
    lore?: string;
  };
}

export interface AbilityDisplayMeta {
  kind: "active" | "passive";
  icon: string;
  condition?: string;
  manaCost?: number;
  cooldownTurns?: number;
  remainingCooldown?: number;
  availability?: string;
}

export interface BattleStatusDisplayMeta {
  id: string;
  icon: string;
  name: string;
  description: string;
  stackLabel?: string;
  remaining?: string;
  permanent: boolean;
  harmful: boolean;
}

export interface BattleDetailExtras {
  inSubspace: boolean;
  royal: boolean;
  upgradeTierLabel: string | null;
  baseName: string | null;
  score: number | undefined;
  stats: Piece["stats"];
  moveManaForRecruit: boolean;
  showMoveManaCost: boolean;
  bossStats: {
    hp: number;
    ammo: number;
    maxAmmo: number;
    hookName: string | null;
  } | null;
  auxiliaryNote: string | null;
  diceLabel: string | null;
  absorbedPieces: { name: string; piece: CompendiumPiece | null }[];
  randomAbilities: RandomAbilityView[];
  statuses: BattleStatusDisplayMeta[];
  hatchLocked: boolean;
}

export interface CodexUpgradeLink {
  direction: "from" | "to";
  kind: number;
  codexNo: string;
  name: string;
  unlocked: boolean;
  requirement: string;
  effect: string;
}

export interface CodexSynergyItem {
  id: string;
  kind: number;
  codexNo: string;
  name: string;
  pieceKey: string;
  unlocked: boolean;
  relationLabel: string;
}

export interface CodexDetailExtras {
  startingStats: [number, number] | null;
  hasManaCost: boolean;
  upgradeLinks: CodexUpgradeLink[];
  synergyItems: CodexSynergyItem[];
  keywordDescriptions: Record<string, { title: string; summary: string; targetTab?: "abilities" | "statuses"; targetKey?: string }>;
}
