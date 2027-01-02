import type { AscensionEntry, RandomAbilityView, EventKind, NodeKind } from "../types";

export interface DebugPieceEntry {
  kind: number;
  key: string;
  name: string;
  description: string;
  monster_only: boolean;
  monopiece: boolean;
}

export type DebugStatusScope = "battle_only" | "floor" | "expedition";

export interface DebugStatusEntry {
  id: string;
  scope: DebugStatusScope;
  stacking: {
    type: "unique" | "add" | "refresh";
    cap: number;
  };
}

export interface DebugEvent {
  id: EventKind;
  name: string;
  description: string;
}

export interface DebugItem {
  id: string;
  name: string;
  description: string;
  image: string;
}

export interface DebugRelic {
  kind: string;
  name: string;
  description: string;
}

export interface DebugCatalog {
  ascension_entries: AscensionEntry[];
  random_abilities: RandomAbilityView[];
  max_random_abilities_per_piece: number;
  nodes: NodeKind[];
  events: DebugEvent[];
  items: DebugItem[];
  relics: DebugRelic[];
}

export interface StarterPiece {
  id: number;
  kind: number;
  key: string;
  name: string;
  cell: number;
  royal: boolean;
}

export interface EditorRosterPiece {
  id: number;
  kind: number;
  file: number;
  rank: number;
  alive: boolean;
  random_abilities: string[];
}

export type EditorRewardSpec =
  | { type: "relic"; relic: string }
  | { type: "item"; id: string; quantity: number };

export type EditorShopProduct =
  | { type: "relic"; relic: string }
  | { type: "item"; id: string; quantity: number }
  | { type: "upgrade"; id: number; target: number };

export interface EditorShopOffer {
  product: EditorShopProduct;
  price: number;
}

export interface EditorBattleSpec {
  type: "battle";
  encounter: number | null;
  rewards: EditorRewardSpec[] | null;
  rules_floor: number | null;
  arbiter: boolean | null;
}

export type EditorNodeSpec =
  | EditorBattleSpec
  | { type: "rest" }
  | { type: "shop"; offers: EditorShopOffer[] }
  | { type: "event"; kind: EventKind }
  | { type: "treasure"; relic: string };

export interface EditorMapNode {
  uid: string;
  row: number;
  lane: number;
  kind: NodeKind;
  nextUids: string[];
  spec: EditorNodeSpec | null;
}

export type BossPolicy = "victory" | "follow_edges";

export interface EditorFlags {
  clearedStages: number;
  bossesDefeated: number;
  reinforcementUsed: boolean;
  lastEvent: EventKind | null;
}

export interface ScenarioState {
  ascension: number;
  floor: number;
  seed: number;
  gold: number;
  relics: string[];
  inventory: Record<string, number>;
  roster: EditorRosterPiece[];
  kingId: number;
  statuses: Record<number, Record<string, number>>;
  carriedHealth: Record<number, [number, number]>;
  carriedAttack: Record<number, number>;
  flags: EditorFlags;
  useCustomMap: boolean;
  mapRows: number;
  bossPolicy: BossPolicy;
  mapNodes: EditorMapNode[];
}

export interface ScenarioPreset {
  id: string;
  name: string;
  updatedAt: number;
  state: ScenarioState;
}
