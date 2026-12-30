import type { CompendiumPiece } from "../Compendium";
import type { ProfileSnapshot } from "../types";
import {
  battleCellToExpeditionCoord,
  INVENTORY_STORAGE_SLOTS,
  roomCellIndex,
  ROOMS,
  type RoomCoord,
  type RoomId,
} from "./hubRooms";

export type LobbyEntityKind = "owned";

export type LobbyPieceEntity = {
  id: string;
  entityKind: LobbyEntityKind;
  lobbyId: number;
  kind: number;
  pieceKey: string;
  name: string;
  royal: boolean;
  bound: boolean;
  roomId: RoomId;
  x: number;
  y: number;
};

export type LobbyWorldState = {
  activeRoomId: RoomId;
  selectedEntityId: string | null;
  carriedBy: { carrierId: string; passengerId: string } | null;
  entities: Record<string, LobbyPieceEntity>;
};

export type SpawnHint = {
  roomId: RoomId;
  preferred: readonly RoomCoord[];
};

const STORAGE_PREFIX = "chesslayer.lobby.world.v2:";
const worldByIdentity = new Map<string, LobbyWorldState>();

function storageKey(identityKey: string): string {
  return `${STORAGE_PREFIX}${identityKey}`;
}

export function loadLobbyWorld(identityKey: string): LobbyWorldState | null {
  const cached = worldByIdentity.get(identityKey);
  if (cached) return cached;
  if (typeof window === "undefined") return null;
  try {
    const raw = window.sessionStorage.getItem(storageKey(identityKey));
    if (!raw) return null;
    const parsed = JSON.parse(raw) as LobbyWorldState;
    if (!parsed || !ROOMS[parsed.activeRoomId] || typeof parsed.entities !== "object") {
      return null;
    }
    const normalized: LobbyWorldState = {
      activeRoomId: parsed.activeRoomId,
      selectedEntityId: parsed.selectedEntityId ?? null,
      carriedBy:
        parsed.carriedBy &&
        parsed.entities[parsed.carriedBy.carrierId] &&
        parsed.entities[parsed.carriedBy.passengerId]
          ? parsed.carriedBy
          : null,
      entities: parsed.entities,
    };
    worldByIdentity.set(identityKey, normalized);
    return normalized;
  } catch {
    return null;
  }
}

export function saveLobbyWorld(identityKey: string, state: LobbyWorldState): void {
  worldByIdentity.set(identityKey, state);
  if (typeof window === "undefined") return;
  try {
    window.sessionStorage.setItem(storageKey(identityKey), JSON.stringify(state));
  } catch {
    // Ignore sessionStorage quota/security errors; in-memory state remains intact.
  }
}

export function resetLobbyWorld(identityKey?: string): void {
  if (identityKey) {
    worldByIdentity.delete(identityKey);
    if (typeof window !== "undefined") {
      try {
        window.sessionStorage.removeItem(storageKey(identityKey));
      } catch {
        // Ignore storage errors.
      }
    }
    return;
  }
  worldByIdentity.clear();
  if (typeof window === "undefined") return;
  try {
    const keys: string[] = [];
    for (let i = 0; i < window.sessionStorage.length; i++) {
      const k = window.sessionStorage.key(i);
      if (k?.startsWith(STORAGE_PREFIX)) keys.push(k);
    }
    for (const k of keys) window.sessionStorage.removeItem(k);
  } catch {
    // Ignore storage errors.
  }
}

/** Build the set of occupied cell indices in a room (doors, props, explicit blocked coords, and existing entities). */
export function buildBlockedCellSet(
  roomId: RoomId,
  entities: Record<string, LobbyPieceEntity>,
  extraBlocked: readonly RoomCoord[] = [],
  ignoreEntityIds?: Iterable<string> | string,
): Set<number> {
  const room = ROOMS[roomId];
  const blocked = new Set<number>();
  const ignored = new Set<string>();
  if (typeof ignoreEntityIds === "string") {
    ignored.add(ignoreEntityIds);
  } else if (ignoreEntityIds) {
    for (const id of ignoreEntityIds) ignored.add(id);
  }
  for (const door of room.doors) {
    blocked.add(roomCellIndex(door.file, door.rank, room.width));
  }
  for (const prop of room.props) {
    blocked.add(roomCellIndex(prop.file, prop.rank, room.width));
  }
  for (const coord of extraBlocked) {
    blocked.add(roomCellIndex(coord.file, coord.rank, room.width));
  }
  for (const entity of Object.values(entities)) {
    if (entity.roomId === roomId && !ignored.has(entity.id)) {
      blocked.add(roomCellIndex(entity.x, entity.y, room.width));
    }
  }
  return blocked;
}

/** Find the first open square in `preferred`, falling back to BFS outward across the room. */
export function findNearestOpenSquare(
  roomId: RoomId,
  preferred: readonly RoomCoord[],
  blocked: ReadonlySet<number>,
): RoomCoord {
  const room = ROOMS[roomId];
  const inBounds = (f: number, r: number) => f >= 0 && f < room.width && r >= 0 && r < room.height;

  for (const c of preferred) {
    if (inBounds(c.file, c.rank) && !blocked.has(roomCellIndex(c.file, c.rank, room.width))) {
      return { file: c.file, rank: c.rank };
    }
  }

  const start = preferred[0] ?? room.defaultSpawn;
  const visited = new Set<number>();
  const queue: RoomCoord[] = [{ file: start.file, rank: start.rank }];
  visited.add(roomCellIndex(start.file, start.rank, room.width));
  const dirs = [
    [0, -1],
    [1, 0],
    [0, 1],
    [-1, 0],
  ];

  while (queue.length > 0) {
    const cur = queue.shift()!;
    const idx = roomCellIndex(cur.file, cur.rank, room.width);
    if (!blocked.has(idx)) return cur;
    for (const [df, dr] of dirs) {
      const nf = cur.file + df;
      const nr = cur.rank + dr;
      if (!inBounds(nf, nr)) continue;
      const nIdx = roomCellIndex(nf, nr, room.width);
      if (!visited.has(nIdx)) {
        visited.add(nIdx);
        queue.push({ file: nf, rank: nr });
      }
    }
  }
  return room.defaultSpawn;
}

/** Pick a uniformly random open square inside `roomId`, falling back to nearest open square if full. */
export function findRandomOpenSquare(
  roomId: RoomId,
  blocked: ReadonlySet<number>,
  random: () => number = Math.random,
): RoomCoord {
  const room = ROOMS[roomId];
  const open: RoomCoord[] = [];
  for (let rank = 0; rank < room.height; rank++) {
    for (let file = 0; file < room.width; file++) {
      if (!blocked.has(roomCellIndex(file, rank, room.width))) {
        open.push({ file, rank });
      }
    }
  }
  if (open.length > 0) {
    const idx = Math.min(open.length - 1, Math.floor(random() * open.length));
    return open[idx];
  }
  return findNearestOpenSquare(roomId, [room.defaultSpawn], blocked);
}

/**
 * Reconcile the single-source-of-truth lobby world state with the latest Rust ProfileSnapshot.
 * Existing entities NEVER reset or teleport when screens unmount/remount or snapshots update.
 */
export function reconcileLobbyWorld(
  prev: LobbyWorldState | null,
  snapshot: ProfileSnapshot,
  specs: Map<string, CompendiumPiece>,
  pendingSpawn: SpawnHint | null,
  staticBlockedByRoom: Partial<Record<RoomId, readonly RoomCoord[]>>,
): { state: LobbyWorldState; newlySpawnedId: string | null } {
  const nextEntities: Record<string, LobbyPieceEntity> = {};
  let changed = !prev;
  let newlySpawnedId: string | null = null;

  // 1. Preserve existing owned entities still in snapshot (sync kind/name/royal/bound in place!)
  const inventoryById = new Map(snapshot.lobby_inventory.map((p) => [p.id, p]));
  if (prev) {
    for (const [id, entity] of Object.entries(prev.entities)) {
      if (entity.entityKind !== "owned" || entity.lobbyId === undefined) continue;
      const live = inventoryById.get(entity.lobbyId);
      if (!live) {
        changed = true;
        continue;
      }
      if (
        live.key !== entity.pieceKey ||
        live.name !== entity.name ||
        live.royal !== entity.royal ||
        live.bound !== entity.bound
      ) {
        const sp = specs.get(live.key);
        nextEntities[id] = {
          ...entity,
          kind: sp?.kind ?? entity.kind,
          pieceKey: live.key,
          name: live.name,
          royal: live.royal,
          bound: live.bound,
        };
        changed = true;
      } else {
        nextEntities[id] = entity;
      }
    }
  }

  // 2. Add newly created owned entities (spawn physically in hinted room, expedition if placed, main if bound, else inventory)
  for (const piece of snapshot.lobby_inventory) {
    const id = `owned:${piece.id}`;
    if (nextEntities[id]) continue;
    const sp = specs.get(piece.key);
    if (!sp) continue;

    changed = true;
    if (pendingSpawn) {
      const blocked = buildBlockedCellSet(pendingSpawn.roomId, nextEntities, staticBlockedByRoom[pendingSpawn.roomId]);
      const pos = findNearestOpenSquare(pendingSpawn.roomId, pendingSpawn.preferred, blocked);
      nextEntities[id] = {
        id,
        entityKind: "owned",
        lobbyId: piece.id,
        kind: sp.kind,
        pieceKey: piece.key,
        name: piece.name,
        royal: piece.royal,
        bound: piece.bound,
        roomId: pendingSpawn.roomId,
        x: pos.file,
        y: pos.rank,
      };
      newlySpawnedId = id;
      continue;
    }

    if (piece.cell !== null) {
      const expCoord = battleCellToExpeditionCoord(piece.cell);
      const blocked = buildBlockedCellSet("expedition", nextEntities, staticBlockedByRoom.expedition);
      const pos = findNearestOpenSquare("expedition", expCoord ? [expCoord] : [{ file: 0, rank: 4 }], blocked);
      nextEntities[id] = {
        id,
        entityKind: "owned",
        lobbyId: piece.id,
        kind: sp.kind,
        pieceKey: piece.key,
        name: piece.name,
        royal: piece.royal,
        bound: piece.bound,
        roomId: "expedition",
        x: pos.file,
        y: pos.rank,
      };
    } else if (piece.bound) {
      const blocked = buildBlockedCellSet("main", nextEntities, staticBlockedByRoom.main);
      const preferred = piece.royal
        ? [{ file: 5, rank: 5 }, { file: 4, rank: 6 }]
        : [{ file: 4, rank: 6 }, { file: 5, rank: 5 }];
      const pos = findNearestOpenSquare("main", preferred, blocked);
      nextEntities[id] = {
        id,
        entityKind: "owned",
        lobbyId: piece.id,
        kind: sp.kind,
        pieceKey: piece.key,
        name: piece.name,
        royal: piece.royal,
        bound: piece.bound,
        roomId: "main",
        x: pos.file,
        y: pos.rank,
      };
    } else {
      const blocked = buildBlockedCellSet("inventory", nextEntities, staticBlockedByRoom.inventory);
      const pos = findNearestOpenSquare("inventory", INVENTORY_STORAGE_SLOTS, blocked);
      nextEntities[id] = {
        id,
        entityKind: "owned",
        lobbyId: piece.id,
        kind: sp.kind,
        pieceKey: piece.key,
        name: piece.name,
        royal: piece.royal,
        bound: piece.bound,
        roomId: "inventory",
        x: pos.file,
        y: pos.rank,
      };
    }
  }

  const activeRoomId: RoomId = prev && ROOMS[prev.activeRoomId] ? prev.activeRoomId : "main";
  const royalPiece = snapshot.lobby_inventory.find((p) => p.royal);
  const royalEntityId = royalPiece ? `owned:${royalPiece.id}` : null;
  let selectedEntityId: string | null = prev
    ? prev.selectedEntityId
    : (royalEntityId && nextEntities[royalEntityId]?.roomId === activeRoomId
      ? royalEntityId
      : Object.values(nextEntities).find((e) => e.roomId === activeRoomId)?.id ?? null);
  if (newlySpawnedId && nextEntities[newlySpawnedId].roomId === activeRoomId) {
    selectedEntityId = newlySpawnedId;
  } else if (selectedEntityId !== null) {
    const sel = nextEntities[selectedEntityId];
    if (!sel || sel.roomId !== activeRoomId) {
      selectedEntityId = null;
      changed = true;
    }
  }

  let carriedBy = prev?.carriedBy ?? null;
  if (carriedBy && (!nextEntities[carriedBy.carrierId] || !nextEntities[carriedBy.passengerId])) {
    carriedBy = null;
    changed = true;
  }

  if (!changed && prev) {
    return { state: prev, newlySpawnedId: null };
  }
  return {
    state: { activeRoomId, selectedEntityId, carriedBy, entities: nextEntities },
    newlySpawnedId,
  };
}
