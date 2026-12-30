import type { CraftView } from "../types";
import type { PropArtKind } from "./HubPropsSvg";

export type RoomId =
  | "main"
  | "expedition"
  | "inventory"
  | "enhance"
  | "sacrifice"
  | "succession"
  | "draw"
  | "workshop";

export type Direction = "north" | "south" | "east" | "west";

export type RoomCoord = {
  file: number;
  rank: number;
};

export type RoomDoor = {
  dir: Direction;
  file: number;
  rank: number;
  to: RoomId;
  entryFrom: Direction;
  label: string;
};

export type RoomObject = {
  id: string;
  label: string;
  file: number;
  rank: number;
  art: PropArtKind;
  directClick?: boolean;
};

export type RoomProp = {
  id: string;
  file: number;
  rank: number;
  art: PropArtKind;
};

export type RoomSpec = {
  id: RoomId;
  title: string;
  subtitle: string;
  theme: RoomId;
  width: number;
  height: number;
  gridX: number;
  gridY: number;
  doors: RoomDoor[];
  spawnByEntry: Partial<Record<Direction, RoomCoord>>;
  defaultSpawn: RoomCoord;
  props: RoomProp[];
};

export function roomCellIndex(file: number, rank: number, width: number): number {
  return rank * width + file;
}

export function roomCoordsFromCell(cell: number, width: number): RoomCoord {
  return {
    file: cell % width,
    rank: Math.floor(cell / width),
  };
}

export function isSameCoord(a: RoomCoord, b: RoomCoord): boolean {
  return a.file === b.file && a.rank === b.rank;
}

export function directionDelta(dir: Direction): RoomCoord {
  switch (dir) {
    case "north":
      return { file: 0, rank: -1 };
    case "south":
      return { file: 0, rank: 1 };
    case "east":
      return { file: 1, rank: 0 };
    case "west":
      return { file: -1, rank: 0 };
  }
}

/** The 8x2 expedition formation zone inside the 8x7 expedition room (rows 4..5). */
export function isFormationZoneCoord(file: number, rank: number): boolean {
  return file >= 0 && file < 8 && (rank === 4 || rank === 5);
}

/** Convert visual 8x7 room coord inside rows 4..5 to Rust starting_position battle cell (48..63). */
export function expeditionCoordToBattleCell(file: number, rank: number): number | null {
  if (!isFormationZoneCoord(file, rank)) return null;
  const battleRank = rank === 4 ? 6 : 7;
  return battleRank * 8 + file;
}

/** Convert Rust starting_position battle cell (48..63) to visual 8x7 room coord (rows 4..5). */
export function battleCellToExpeditionCoord(battleCell: number): RoomCoord | null {
  const battleRank = Math.floor(battleCell / 8);
  const file = battleCell % 8;
  if (battleRank === 6) return { file, rank: 4 };
  if (battleRank === 7) return { file, rank: 5 };
  return null;
}

/** Pure 8x8 storage zone (64 intact slots) inside the 9x9 inventory room. */
export function isInventoryStorageCoord(file: number, rank: number): boolean {
  return file >= 1 && file <= 8 && rank >= 0 && rank <= 7;
}

export const INVENTORY_STORAGE_SLOTS: readonly RoomCoord[] = (() => {
  const slots: RoomCoord[] = [];
  for (let rank = 0; rank <= 7; rank++) {
    for (let file = 1; file <= 8; file++) {
      slots.push({ file, rank });
    }
  }
  return slots;
})();

/** Draw room central gacha machine & physical floor spawn candidates for newly drawn pieces. */
export const DRAW_MACHINE_COORD: RoomCoord = { file: 3, rank: 3 };
export const DRAW_SPAWN_SLOTS: readonly RoomCoord[] = [
  { file: 2, rank: 3 },
  { file: 4, rank: 3 },
  { file: 3, rank: 2 },
  { file: 3, rank: 4 },
  { file: 2, rank: 2 },
  { file: 4, rank: 2 },
  { file: 2, rank: 4 },
  { file: 4, rank: 4 },
];

/** Workshop central workbench, 6 silhouette pedestals, and physical floor spawn candidates. */
export const WORKSHOP_BENCH_COORD: RoomCoord = { file: 3, rank: 3 };
export const WORKSHOP_PEDESTALS: readonly RoomCoord[] = [
  { file: 1, rank: 1 },
  { file: 5, rank: 1 },
  { file: 2, rank: 3 },
  { file: 4, rank: 3 },
  { file: 2, rank: 5 },
  { file: 4, rank: 5 },
];
export const WORKSHOP_SPAWN_SLOTS: readonly RoomCoord[] = [
  { file: 3, rank: 2 },
  { file: 3, rank: 4 },
  { file: 2, rank: 2 },
  { file: 4, rank: 2 },
  { file: 2, rank: 4 },
  { file: 4, rank: 4 },
  { file: 1, rank: 2 },
  { file: 5, rank: 2 },
];

/** Enhance room (9x7) walkable ritual slots: top-center Anvil + flanking Offering Altars. */
export const ENHANCE_ANVIL_SLOT: RoomCoord = { file: 4, rank: 1 };
export const ENHANCE_OFFERING_SLOTS: readonly [RoomCoord, RoomCoord] = [
  { file: 2, rank: 1 },
  { file: 6, rank: 1 },
];

/** Sacrifice room (7x7) walkable altar slot inside the central sanctum. */
export const SACRIFICE_ALTAR_SLOT: RoomCoord = { file: 3, rank: 2 };

/** Succession room (7x7) walkable royal transfer altar slot. */
export const SUCCESSION_ALTAR_SLOT: RoomCoord = { file: 3, rank: 3 };

export const ROOM_ORDER: readonly RoomId[] = [
  "main",
  "expedition",
  "inventory",
  "enhance",
  "sacrifice",
  "succession",
  "draw",
  "workshop",
];

export const ROOMS: Record<RoomId, RoomSpec> = {
  main: {
    id: "main",
    title: "중앙 메인 로비",
    subtitle: "광장",
    theme: "main",
    width: 11,
    height: 11,
    gridX: 0,
    gridY: 0,
    doors: [
      { dir: "north", file: 5, rank: 0, to: "expedition", entryFrom: "south", label: "원정 편성" },
      { dir: "east", file: 10, rank: 5, to: "inventory", entryFrom: "west", label: "인벤토리" },
      { dir: "west", file: 0, rank: 5, to: "enhance", entryFrom: "east", label: "강화 방" },
      { dir: "south", file: 5, rank: 10, to: "draw", entryFrom: "north", label: "뽑기 방" },
    ],
    spawnByEntry: {
      north: { file: 5, rank: 1 },
      east: { file: 9, rank: 5 },
      west: { file: 1, rank: 5 },
      south: { file: 5, rank: 9 },
    },
    defaultSpawn: { file: 5, rank: 5 },
    props: [
      { id: "pillar-nw", file: 0, rank: 0, art: "pillar" },
      { id: "pillar-ne", file: 10, rank: 0, art: "pillar" },
      { id: "pillar-sw", file: 0, rank: 10, art: "pillar" },
      { id: "pillar-se", file: 10, rank: 10, art: "pillar" },
      { id: "brazier-n", file: 3, rank: 0, art: "brazier" },
      { id: "brazier-n2", file: 7, rank: 0, art: "brazier" },
    ],
  },
  expedition: {
    id: "expedition",
    title: "원정 편성 방",
    subtitle: "출정 진형",
    theme: "expedition",
    width: 8,
    height: 7,
    gridX: 0,
    gridY: -1,
    doors: [
      { dir: "south", file: 4, rank: 6, to: "main", entryFrom: "north", label: "메인 로비" },
    ],
    spawnByEntry: {
      south: { file: 4, rank: 5 },
    },
    defaultSpawn: { file: 4, rank: 5 },
    props: [
      { id: "banner-w", file: 0, rank: 0, art: "banner" },
      { id: "banner-e", file: 7, rank: 0, art: "banner" },
      { id: "brazier-w", file: 0, rank: 2, art: "brazier" },
      { id: "brazier-e", file: 7, rank: 2, art: "brazier" },
      { id: "bal-0", file: 0, rank: 6, art: "balustrade" },
      { id: "bal-1", file: 1, rank: 6, art: "balustrade" },
      { id: "bal-2", file: 2, rank: 6, art: "balustrade" },
      { id: "bal-6", file: 6, rank: 6, art: "balustrade" },
      { id: "bal-7", file: 7, rank: 6, art: "balustrade" },
    ],
  },
  inventory: {
    id: "inventory",
    title: "인벤토리 방",
    subtitle: "보관고",
    theme: "inventory",
    width: 9,
    height: 9,
    gridX: 1,
    gridY: 0,
    doors: [
      { dir: "west", file: 0, rank: 4, to: "main", entryFrom: "east", label: "메인 로비" },
      { dir: "south", file: 4, rank: 8, to: "workshop", entryFrom: "north", label: "제작 방" },
    ],
    spawnByEntry: {
      west: { file: 0, rank: 5 },
      south: { file: 5, rank: 8 },
    },
    defaultSpawn: { file: 0, rank: 5 },
    props: [],
  },
  enhance: {
    id: "enhance",
    title: "강화 방",
    subtitle: "대장간",
    theme: "enhance",
    width: 9,
    height: 7,
    gridX: -1,
    gridY: 0,
    doors: [
      { dir: "east", file: 8, rank: 3, to: "main", entryFrom: "west", label: "메인 로비" },
      { dir: "west", file: 0, rank: 3, to: "sacrifice", entryFrom: "east", label: "제물 방" },
    ],
    spawnByEntry: {
      east: { file: 7, rank: 3 },
      west: { file: 1, rank: 3 },
    },
    defaultSpawn: { file: 7, rank: 3 },
    props: [
      { id: "forge-fire", file: 1, rank: 1, art: "forge_fire" },
      { id: "weapon-rack", file: 7, rank: 1, art: "weapon_rack" },
    ],
  },
  sacrifice: {
    id: "sacrifice",
    title: "제물 방",
    subtitle: "의식 성소",
    theme: "sacrifice",
    width: 7,
    height: 7,
    gridX: -2,
    gridY: 0,
    doors: [
      { dir: "east", file: 6, rank: 3, to: "enhance", entryFrom: "west", label: "강화 방" },
      { dir: "south", file: 3, rank: 6, to: "succession", entryFrom: "north", label: "계승 방" },
    ],
    spawnByEntry: {
      east: { file: 5, rank: 3 },
      south: { file: 3, rank: 5 },
    },
    defaultSpawn: { file: 5, rank: 3 },
    props: [
      { id: "candle-nw", file: 1, rank: 1, art: "candle" },
      { id: "candle-ne", file: 5, rank: 1, art: "candle" },
    ],
  },
  succession: {
    id: "succession",
    title: "계승 방",
    subtitle: "왕위 계승",
    theme: "succession",
    width: 7,
    height: 7,
    gridX: -2,
    gridY: 1,
    doors: [
      { dir: "north", file: 3, rank: 0, to: "sacrifice", entryFrom: "south", label: "제물 방" },
    ],
    spawnByEntry: {
      north: { file: 3, rank: 1 },
    },
    defaultSpawn: { file: 3, rank: 1 },
    props: [
      { id: "banner-sw", file: 1, rank: 5, art: "banner" },
      { id: "banner-se", file: 5, rank: 5, art: "banner" },
    ],
  },
  draw: {
    id: "draw",
    title: "뽑기 방",
    subtitle: "추첨실",
    theme: "draw",
    width: 7,
    height: 7,
    gridX: 0,
    gridY: 1,
    doors: [
      { dir: "north", file: 3, rank: 0, to: "main", entryFrom: "south", label: "메인 로비" },
      { dir: "east", file: 6, rank: 3, to: "workshop", entryFrom: "west", label: "제작 방" },
    ],
    spawnByEntry: {
      north: { file: 3, rank: 1 },
      east: { file: 5, rank: 3 },
    },
    defaultSpawn: { file: 3, rank: 1 },
    props: [
      { id: "rack-nw", file: 0, rank: 0, art: "capsule_rack" },
      { id: "rack-ne", file: 6, rank: 0, art: "capsule_rack" },
      { id: "candle-sw", file: 0, rank: 6, art: "candle" },
      { id: "candle-se", file: 6, rank: 6, art: "candle" },
    ],
  },
  workshop: {
    id: "workshop",
    title: "제작 방",
    subtitle: "공방",
    theme: "workshop",
    width: 7,
    height: 7,
    gridX: 1,
    gridY: 1,
    doors: [
      { dir: "west", file: 0, rank: 3, to: "draw", entryFrom: "east", label: "뽑기 방" },
      { dir: "north", file: 3, rank: 0, to: "inventory", entryFrom: "south", label: "인벤토리" },
    ],
    spawnByEntry: {
      west: { file: 1, rank: 3 },
      north: { file: 3, rank: 1 },
    },
    defaultSpawn: { file: 1, rank: 3 },
    props: [
      { id: "shelf-nw", file: 0, rank: 0, art: "shelf" },
      { id: "crate-ne", file: 6, rank: 0, art: "crate" },
      { id: "shelf-sw", file: 0, rank: 6, art: "shelf" },
      { id: "crate-se", file: 6, rank: 6, art: "crate" },
    ],
  },
};

const tierLabels: Record<number, string> = {
  3: "1~2티어",
  5: "3티어",
  6: "4티어",
  8: "5티어",
  10: "6티어",
};

export function craftTier(entry?: CraftView): string | undefined {
  return entry?.required ? tierLabels[entry.required] : undefined;
}
