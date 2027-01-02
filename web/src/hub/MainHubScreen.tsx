import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type MouseEvent as ReactMouseEvent, type ReactNode } from "react";
import type { CompendiumPiece } from "../Compendium";
import { cellSquareName } from "../board/boardCoords";
import { useAnchoredCellPopover } from "../board/boardDrag";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import { buildSyntheticInspectPiece } from "../expedition/expeditionView";
import { PieceImage } from "../PieceImage";
import type { CraftView, DrawResult, LobbyPieceView, Piece, ProfileSnapshot, StartingSlotView } from "../types";
import { HubAscensionPanel } from "./HubAscensionPanel";
import { HubDialog, HubSettingsPanel } from "./HubControls";
import { HubIcon } from "./HubIcon";
import {
  DRAW_MACHINE_COORD,
  DRAW_SPAWN_SLOTS,
  ENHANCE_ANVIL_SLOT,
  ENHANCE_OFFERING_SLOTS,
  expeditionCoordToBattleCell,
  INVENTORY_STORAGE_SLOTS,
  isFormationZoneCoord,
  ROOM_ORDER,
  roomCellIndex,
  ROOMS,
  SACRIFICE_ALTAR_SLOT,
  SUCCESSION_ALTAR_SLOT,
  WORKSHOP_BENCH_COORD,
  WORKSHOP_PEDESTALS,
  WORKSHOP_SPAWN_SLOTS,
  type Direction,
  type RoomCoord,
  type RoomDoor,
  type RoomId,
  type RoomObject,
} from "./hubRooms";
import {
  LobbyRoomSurface,
  type LobbyActor,
  type LobbyDrawPopMotion,
  type LobbyThrowMotion,
  type RitualSlotTile,
  type WorkshopSilhouetteTile,
} from "./LobbyRoomSurface";
import {
  buildBlockedCellSet,
  findNearestOpenSquare,
  findRandomOpenSquare,
  loadLobbyWorld,
  reconcileLobbyWorld,
  saveLobbyWorld,
  type LobbyPieceEntity,
  type LobbyWorldState,
  type SpawnHint,
} from "./lobbyWorldStore";

type Props = {
  identityKey?: string;
  accountControls?: ReactNode;
  ready: boolean;
  highestFloor: number;
  hasSave: boolean;
  saveNotice: string;
  snapshot: ProfileSnapshot | null;
  notice: string;
  error: string;
  compendiumPieces: CompendiumPiece[];
  developerMode: boolean;
  canUseDeveloperMode: boolean;
  onCraft: (key: string) => Promise<number | null>;
  onPlace: (id: number, cell: number) => Promise<boolean>;
  onSacrifice: (ids: number[]) => Promise<boolean>;
  onEnhance: (id: number, target: string, offerings: number[]) => Promise<boolean>;
  onTransferRoyal: (targetId: number) => Promise<boolean>;
  onDraw: () => Promise<DrawResult | null>;
  onRemove: (cell: number) => Promise<boolean>;
  onDeveloperSetMetaCurrency: (amount: number) => Promise<boolean>;
  onDeveloperAddDiscoveries: (key: string, count: number) => Promise<boolean>;
  onDeveloperAddLobbyPiece: (key: string) => Promise<number | null>;
  onDeveloperRemoveLobbyPieces: (ids: number[]) => Promise<boolean>;
  onResume: () => Promise<void>;
  onStartExpedition: (ascension: number) => Promise<void>;
  onOpenCompendium: () => void;
  onOpenSandbox: () => void;
  onOpenTitle: () => void;
  onToggleDeveloperMode: () => void;
  onRequestFactoryReset?: () => void;
};

const COMPENDIUM_LECTERN_COORD: RoomCoord = { file: 2, rank: 2 };
const ADMIN_STATION_COORD: RoomCoord = { file: 8, rank: 2 };
const RESUME_MAIN_COORD: RoomCoord = { file: 4, rank: 3 };
const ASCENSION_COORD: RoomCoord = { file: 2, rank: 0 };
const RESUME_EXP_COORD: RoomCoord = { file: 6, rank: 0 };
const THROW_DURATION_MS = 420;
const DRAW_POP_DURATION_MS = 560;

const EXPEDITION_OPEN_SLOTS: readonly RoomCoord[] = (() => {
  const slots: RoomCoord[] = [];
  for (let rank = 4; rank <= 5; rank++) {
    for (let file = 0; file < 8; file++) {
      slots.push({ file, rank });
    }
  }
  return slots;
})();

function prefersReducedMotion(): boolean {
  return typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function MainHubScreen({
  identityKey = "guest",
  accountControls,
  ready,
  hasSave,
  saveNotice,
  snapshot,
  highestFloor,
  notice,
  error,
  compendiumPieces,
  developerMode,
  canUseDeveloperMode,
  onCraft,
  onDraw,
  onPlace,
  onRemove,
  onSacrifice,
  onEnhance,
  onTransferRoyal,
  onDeveloperSetMetaCurrency,
  onDeveloperAddDiscoveries,
  onDeveloperAddLobbyPiece,
  onDeveloperRemoveLobbyPieces,
  onResume,
  onStartExpedition,
  onOpenCompendium,
  onOpenSandbox,
  onOpenTitle,
  onToggleDeveloperMode,
  onRequestFactoryReset,
}: Props) {
  const specs = useMemo(() => new Map(compendiumPieces.map((piece) => [piece.key, piece])), [compendiumPieces]);
  const pendingSpawnRef = useRef<SpawnHint | null>(null);

  // Persistent Single Source of Truth for every piece's physical { roomId, x, y } location
  const [world, setWorld] = useState<LobbyWorldState | null>(() => loadLobbyWorld(identityKey));
  const [transition, setTransition] = useState<{ key: number; dir: Direction } | null>(null);
  const [busy, setBusy] = useState(false);
  const [roomToast, setRoomToast] = useState("");
  const [hint, setHint] = useState("");
  const [inspection, setInspection] = useState<{ piece: Piece; source: HTMLElement; rect: DOMRect } | null>(null);

  // Anchored UI & visual effect states
  const [adminAnchor, setAdminAnchor] = useState<"tile" | "hud" | null>(null);
  const [bookOpeningCell, setBookOpeningCell] = useState<number | null>(null);
  const [hoveredCell, setHoveredCell] = useState<number | null>(null);
  const [adjacentCells, setAdjacentCells] = useState<number[]>([]);
  const [snappedCell, setSnappedCell] = useState<number | null>(null);
  const [teleportingCell, setTeleportingCell] = useState<number | null>(null);
  const [slammingCells, setSlammingCells] = useState<Set<number>>(new Set());

  // Carry & teleport UX states
  const [dropMode, setDropMode] = useState(false);
  const [throwMotion, setThrowMotion] = useState<(LobbyThrowMotion & { roomId: RoomId }) | null>(null);
  const [drawPopMotion, setDrawPopMotion] = useState<(LobbyDrawPopMotion & { roomId: RoomId }) | null>(null);
  const [contextMenu, setContextMenu] = useState<{ actorId: string; x: number; y: number } | null>(null);

  // Workshop quick search modal
  const [workshopSearchOpen, setWorkshopSearchOpen] = useState(false);
  const [workshopSearchQuery, setWorkshopSearchQuery] = useState("");
  const [workshopSearchScope, setWorkshopSearchScope] = useState<"all" | "craftable">("all");

  // Developer quick add modal (Inventory room)
  const [devAddOpen, setDevAddOpen] = useState(false);
  const [devAddQuery, setDevAddQuery] = useState("");

  // Expedition ascension level
  const [ascension, setAscension] = useState(0);

  // Enhance branch choice (auto-defaults to first upgrade branch)
  const [enhanceUpgradeKey, setEnhanceUpgradeKey] = useState<string | null>(null);

  // Workshop recipe display
  const [workshopMode, setWorkshopMode] = useState<"craftable" | "all">("craftable");
  const [workshopPage, setWorkshopPage] = useState(0);
  const [craftingCell, setCraftingCell] = useState<number | null>(null);

  const boardRef = useRef<HTMLDivElement | null>(null);
  const adminPopRef = useRef<HTMLDivElement | null>(null);
  const silPopRef = useRef<HTMLDivElement | null>(null);
  const contextMenuRef = useRef<HTMLDivElement | null>(null);
  const inFlight = useRef(false);
  const returnFocus = useRef<HTMLElement | null>(null);
  const toastTimer = useRef<number | null>(null);
  const hintTimer = useRef<number | null>(null);
  const snapTimer = useRef<number | null>(null);
  const teleportTimer = useRef<number | null>(null);
  const bookTimer = useRef<number | null>(null);
  const craftTimer = useRef<number | null>(null);
  const slamTimer = useRef<number | null>(null);
  const throwTimer = useRef<number | null>(null);
  const throwKey = useRef(0);
  const drawPopTimer = useRef<number | null>(null);
  const drawPopKey = useRef(0);

  useEffect(() => {
    return () => {
      if (toastTimer.current !== null) window.clearTimeout(toastTimer.current);
      if (hintTimer.current !== null) window.clearTimeout(hintTimer.current);
      if (snapTimer.current !== null) window.clearTimeout(snapTimer.current);
      if (teleportTimer.current !== null) window.clearTimeout(teleportTimer.current);
      if (bookTimer.current !== null) window.clearTimeout(bookTimer.current);
      if (craftTimer.current !== null) window.clearTimeout(craftTimer.current);
      if (slamTimer.current !== null) window.clearTimeout(slamTimer.current);
      if (throwTimer.current !== null) window.clearTimeout(throwTimer.current);
      if (drawPopTimer.current !== null) window.clearTimeout(drawPopTimer.current);
    };
  }, []);

  const staticBlockedByRoom = useMemo<Partial<Record<RoomId, readonly RoomCoord[]>>>(() => {
    const mainBlocked: RoomCoord[] = [COMPENDIUM_LECTERN_COORD, ADMIN_STATION_COORD];
    if (hasSave) mainBlocked.push(RESUME_MAIN_COORD);
    const expBlocked: RoomCoord[] = [ASCENSION_COORD];
    if (hasSave) expBlocked.push(RESUME_EXP_COORD);
    return {
      main: mainBlocked,
      expedition: expBlocked,
      draw: [DRAW_MACHINE_COORD],
      workshop: [WORKSHOP_BENCH_COORD, ...WORKSHOP_PEDESTALS],
    };
  }, [hasSave]);

  // Reconcile snapshot into the persistent world store WITHOUT resetting any existing positions
  useEffect(() => {
    if (!snapshot || specs.size === 0) return;
    setWorld((prev) => {
      const base = prev ?? loadLobbyWorld(identityKey);
      const { state } = reconcileLobbyWorld(base, snapshot, specs, pendingSpawnRef.current, staticBlockedByRoom);
      if (state !== prev) {
        saveLobbyWorld(identityKey, state);
      }
      return state;
    });
  }, [snapshot, specs, identityKey, staticBlockedByRoom]);

  const commitWorld = useCallback(
    (updater: (prev: LobbyWorldState) => LobbyWorldState) => {
      setWorld((prev) => {
        if (!prev) return prev;
        const next = updater(prev);
        if (next !== prev) saveLobbyWorld(identityKey, next);
        return next;
      });
    },
    [identityKey],
  );

  const showToast = useCallback((message: string) => {
    setRoomToast(message);
    if (toastTimer.current !== null) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setRoomToast(""), 2600);
  }, []);

  const showHint = useCallback((message: string) => {
    setHint(message);
    if (hintTimer.current !== null) window.clearTimeout(hintTimer.current);
    if (message) {
      hintTimer.current = window.setTimeout(() => setHint(""), 2200);
    }
  }, []);

  const flashSnap = useCallback((cell: number) => {
    setSnappedCell(cell);
    if (snapTimer.current !== null) window.clearTimeout(snapTimer.current);
    snapTimer.current = window.setTimeout(() => {
      snapTimer.current = null;
      setSnappedCell(null);
    }, 240);
  }, []);

  const flashTeleport = useCallback((cell: number) => {
    if (prefersReducedMotion()) return;
    setTeleportingCell(cell);
    if (teleportTimer.current !== null) window.clearTimeout(teleportTimer.current);
    teleportTimer.current = window.setTimeout(() => {
      teleportTimer.current = null;
      setTeleportingCell(null);
    }, 260);
  }, []);

  useEffect(() => {
    if (!contextMenu) return;
    contextMenuRef.current?.focus({ preventScroll: true });
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as HTMLElement | null;
      if (!target) return;
      if (target.closest(".hub-context-menu")) return;
      if (event.button === 2 && target.closest("[data-actor-id]")) return;
      setContextMenu(null);
    };
    window.addEventListener("pointerdown", onPointerDown, true);
    return () => window.removeEventListener("pointerdown", onPointerDown, true);
  }, [contextMenu]);

  const inventory = snapshot?.lobby_inventory ?? [];
  const inventoryById = useMemo(() => new Map(inventory.map((p) => [p.id, p])), [inventory]);
  const slots = useMemo(
    () => new Map(snapshot?.starting_position.map((slot) => [slot.cell, slot]) ?? []),
    [snapshot?.starting_position],
  );

  const activeRoomId: RoomId = world?.activeRoomId ?? "main";
  const room = ROOMS[activeRoomId];
  const selectedEntityId = world?.selectedEntityId ?? null;
  const carriedBy = world?.carriedBy ?? null;
  const carriedPassenger = carriedBy && world ? world.entities[carriedBy.passengerId] ?? null : null;
  const carriedCarrier = carriedBy && world ? world.entities[carriedBy.carrierId] ?? null : null;
  const locked = !ready || !snapshot || !world || busy;
  const level = developerMode || ascension <= (snapshot?.max_ascension_unlocked ?? 0) ? ascension : 0;

  // All entities physically present in activeRoomId (including a carried passenger)
  const allRoomEntities = useMemo<LobbyPieceEntity[]>(() => {
    if (!world) return [];
    return Object.values(world.entities).filter((e) => e.roomId === activeRoomId);
  }, [world, activeRoomId]);

  // Visible board entities (excluding a passenger currently carried on another piece's back)
  const roomEntities = useMemo<LobbyPieceEntity[]>(() => {
    return allRoomEntities.filter((e) => e.id !== carriedBy?.passengerId);
  }, [allRoomEntities, carriedBy?.passengerId]);

  const entityAt = useCallback(
    (targetRoom: RoomId, file: number, rank: number): LobbyPieceEntity | undefined => {
      if (!world) return undefined;
      return Object.values(world.entities).find(
        (e) =>
          e.roomId === targetRoom &&
          e.x === file &&
          e.y === rank &&
          e.id !== world.carriedBy?.passengerId,
      );
    },
    [world],
  );

  // Expedition start rule: enabled when at least ONE royal piece stands inside the 8x2 zone
  const formationCount = useMemo(
    () =>
      activeRoomId === "expedition"
        ? roomEntities.filter((e) => isFormationZoneCoord(e.x, e.y)).length
        : 0,
    [activeRoomId, roomEntities],
  );
  const royalInFormation = useMemo(
    () => activeRoomId === "expedition" && roomEntities.some((e) => e.royal && isFormationZoneCoord(e.x, e.y)),
    [activeRoomId, roomEntities],
  );
  const showAscensionPanel =
    activeRoomId === "expedition" && (snapshot?.ascension_entries.length ?? 0) > 0;

  // Enhance ritual slot detection (strictly physical pieces standing on the 3 top slots!)
  const enhanceAnvilEntity = entityAt("enhance", ENHANCE_ANVIL_SLOT.file, ENHANCE_ANVIL_SLOT.rank);
  const enhanceLeftEntity = entityAt("enhance", ENHANCE_OFFERING_SLOTS[0].file, ENHANCE_OFFERING_SLOTS[0].rank);
  const enhanceRightEntity = entityAt("enhance", ENHANCE_OFFERING_SLOTS[1].file, ENHANCE_OFFERING_SLOTS[1].rank);

  const enhanceAnvilTarget = useMemo(() => {
    if (!enhanceAnvilEntity || !snapshot) return null;
    const owned = inventoryById.get(enhanceAnvilEntity.lobbyId);
    if (!owned) return null;
    return {
      kind: "owned" as const,
      id: owned.id,
      name: owned.name,
      canEnhance: owned.can_enhance,
      upgrades: owned.upgrades,
    };
  }, [enhanceAnvilEntity, snapshot, inventoryById]);

  const enhanceLeftPiece = enhanceLeftEntity ? inventoryById.get(enhanceLeftEntity.lobbyId) : undefined;
  const enhanceRightPiece = enhanceRightEntity ? inventoryById.get(enhanceRightEntity.lobbyId) : undefined;

  const hasProtectedOffering = useMemo(() => {
    if (enhanceLeftPiece && !enhanceLeftPiece.can_sacrifice) return true;
    if (enhanceRightPiece && !enhanceRightPiece.can_sacrifice) return true;
    return false;
  }, [enhanceLeftPiece, enhanceRightPiece]);

  const effectiveEnhanceUpgrade = useMemo(() => {
    if (!enhanceAnvilTarget || !enhanceAnvilTarget.upgrades.length) return null;
    if (enhanceUpgradeKey && enhanceAnvilTarget.upgrades.includes(enhanceUpgradeKey)) return enhanceUpgradeKey;
    return enhanceAnvilTarget.upgrades[0];
  }, [enhanceAnvilTarget, enhanceUpgradeKey]);

  const enhanceReady = Boolean(
    enhanceAnvilTarget &&
      enhanceAnvilTarget.canEnhance &&
      enhanceLeftPiece &&
      enhanceRightPiece &&
      enhanceLeftPiece.can_sacrifice &&
      enhanceRightPiece.can_sacrifice &&
      enhanceLeftPiece.id !== enhanceAnvilTarget.id &&
      enhanceRightPiece.id !== enhanceAnvilTarget.id &&
      enhanceLeftPiece.id !== enhanceRightPiece.id &&
      effectiveEnhanceUpgrade,
  );

  // Sacrifice ritual slot detection (strictly physical piece standing on the altar!)
  const sacrificeEntity = entityAt("sacrifice", SACRIFICE_ALTAR_SLOT.file, SACRIFICE_ALTAR_SLOT.rank);
  const sacrificePiece = sacrificeEntity ? inventoryById.get(sacrificeEntity.lobbyId) : undefined;
  const sacrificeProtected = Boolean(sacrificePiece && !sacrificePiece.can_sacrifice);
  const sacrificeReady = Boolean(sacrificePiece && sacrificePiece.can_sacrifice);

  // Succession ritual slot detection (free unlimited royal transfer to any non-royal piece)
  const successionEntity = entityAt("succession", SUCCESSION_ALTAR_SLOT.file, SUCCESSION_ALTAR_SLOT.rank);
  const successionPiece = successionEntity ? inventoryById.get(successionEntity.lobbyId) : undefined;
  const currentRoyalPiece = useMemo(() => inventory.find((p) => p.royal), [inventory]);
  const successionAlreadyRoyal = Boolean(successionPiece?.royal);
  const successionReady = Boolean(successionPiece && !successionPiece.royal);

  const lockedRef = useRef(locked);
  lockedRef.current = locked;

  const act = useCallback(async (action: () => Promise<void>) => {
    if (lockedRef.current || inFlight.current) return;
    inFlight.current = true;
    setBusy(true);
    try {
      await action();
    } finally {
      inFlight.current = false;
      setBusy(false);
    }
  }, []);

  // Interactive blocking room objects
  const roomObjects = useMemo<RoomObject[]>(() => {
    if (activeRoomId === "main") {
      const list: RoomObject[] = [
        { id: "compendium", label: "도감", file: COMPENDIUM_LECTERN_COORD.file, rank: COMPENDIUM_LECTERN_COORD.rank, art: "lectern" },
        { id: "system", label: "설정", file: ADMIN_STATION_COORD.file, rank: ADMIN_STATION_COORD.rank, art: "admin", directClick: true },
      ];
      if (hasSave) {
        list.push({ id: "resume", label: "이어하기", file: RESUME_MAIN_COORD.file, rank: RESUME_MAIN_COORD.rank, art: "resume" });
      }
      return list;
    }
    if (activeRoomId === "expedition") {
      const list: RoomObject[] = [
        { id: "ascension", label: `승천 ${level}`, file: ASCENSION_COORD.file, rank: ASCENSION_COORD.rank, art: "ascension" },
      ];
      if (hasSave) {
        list.push({ id: "resume", label: "이어하기", file: RESUME_EXP_COORD.file, rank: RESUME_EXP_COORD.rank, art: "resume" });
      }
      return list;
    }
    if (activeRoomId === "draw") {
      return [
        {
          id: "draw_machine",
          label: snapshot ? `${snapshot.next_draw_price}C` : "뽑기",
          file: DRAW_MACHINE_COORD.file,
          rank: DRAW_MACHINE_COORD.rank,
          art: "gacha",
        },
      ];
    }
    if (activeRoomId === "workshop") {
      return [
        {
          id: "workbench",
          label: workshopMode === "craftable" ? "제작대" : "전체 목록",
          file: WORKSHOP_BENCH_COORD.file,
          rank: WORKSHOP_BENCH_COORD.rank,
          art: "workbench",
        },
      ];
    }
    return [];
  }, [activeRoomId, hasSave, level, snapshot, workshopMode]);

  // Walkable ritual floor slots in Enhance & Sacrifice rooms
  const ritualSlots = useMemo<ReadonlyMap<number, RitualSlotTile> | undefined>(() => {
    if (activeRoomId === "enhance") {
      const w = ROOMS.enhance.width;
      const map = new Map<number, RitualSlotTile>();
      const anvilCell = roomCellIndex(ENHANCE_ANVIL_SLOT.file, ENHANCE_ANVIL_SLOT.rank, w);
      const leftCell = roomCellIndex(ENHANCE_OFFERING_SLOTS[0].file, ENHANCE_OFFERING_SLOTS[0].rank, w);
      const rightCell = roomCellIndex(ENHANCE_OFFERING_SLOTS[1].file, ENHANCE_OFFERING_SLOTS[1].rank, w);
      map.set(anvilCell, { kind: "anvil", label: "강화 모루", art: "anvil", ready: enhanceReady, slamming: slammingCells.has(anvilCell) });
      map.set(leftCell, { kind: "offering", label: "제물 제단", art: "altar", ready: enhanceReady, slamming: slammingCells.has(leftCell) });
      map.set(rightCell, { kind: "offering", label: "제물 제단", art: "altar", ready: enhanceReady, slamming: slammingCells.has(rightCell) });
      return map;
    }
    if (activeRoomId === "sacrifice") {
      const w = ROOMS.sacrifice.width;
      const map = new Map<number, RitualSlotTile>();
      const altarCell = roomCellIndex(SACRIFICE_ALTAR_SLOT.file, SACRIFICE_ALTAR_SLOT.rank, w);
      map.set(altarCell, { kind: "sacrifice", label: "희생 제단", art: "altar", ready: sacrificeReady, slamming: slammingCells.has(altarCell) });
      return map;
    }
    if (activeRoomId === "succession") {
      const w = ROOMS.succession.width;
      const map = new Map<number, RitualSlotTile>();
      const altarCell = roomCellIndex(SUCCESSION_ALTAR_SLOT.file, SUCCESSION_ALTAR_SLOT.rank, w);
      map.set(altarCell, { kind: "succession", label: "계승 제단", art: "crown_altar", ready: successionReady, slamming: slammingCells.has(altarCell) });
      return map;
    }
    return undefined;
  }, [activeRoomId, enhanceReady, sacrificeReady, successionReady, slammingCells]);

  // Workshop silhouettes (craftable only by default)
  const workshopFiltered = useMemo<CraftView[]>(() => {
    if (!snapshot) return [];
    if (workshopMode === "craftable") {
      return snapshot.workshop.filter(
        (entry) => entry.unlocked && entry.cost != null && entry.cost <= snapshot.meta_currency,
      );
    }
    return snapshot.workshop.filter((entry) => entry.required !== null);
  }, [snapshot, workshopMode]);

  const workshopMaxPage = Math.max(0, Math.ceil(workshopFiltered.length / WORKSHOP_PEDESTALS.length) - 1);
  const currentWorkshopPage = Math.min(workshopPage, workshopMaxPage);

  const workshopSilhouettes = useMemo<ReadonlyMap<number, WorkshopSilhouetteTile> | undefined>(() => {
    if (activeRoomId !== "workshop" || !snapshot) return undefined;
    const map = new Map<number, WorkshopSilhouetteTile>();
    const slice = workshopFiltered.slice(
      currentWorkshopPage * WORKSHOP_PEDESTALS.length,
      (currentWorkshopPage + 1) * WORKSHOP_PEDESTALS.length,
    );
    slice.forEach((entry, index) => {
      const ped = WORKSHOP_PEDESTALS[index];
      const cell = roomCellIndex(ped.file, ped.rank, ROOMS.workshop.width);
      const spec = specs.get(entry.key);
      map.set(cell, {
        cell,
        key: entry.key,
        name: spec?.name ?? entry.key,
        cost: entry.cost,
        unlocked: entry.unlocked,
        craftable: entry.unlocked && entry.cost != null && entry.cost <= snapshot.meta_currency,
        count: entry.count,
        required: entry.required,
        crafting: craftingCell === cell,
      });
    });
    return map;
  }, [activeRoomId, snapshot, workshopFiltered, currentWorkshopPage, specs, craftingCell]);

  // Convert roomEntities directly into LobbyActor[] (zero duplication!)
  const actors = useMemo<LobbyActor[]>(() => {
    return roomEntities.map((e) => {
      let badge: string | undefined;
      let badgeTone: LobbyActor["badgeTone"];
      const isCarrier = carriedBy?.carrierId === e.id && carriedPassenger !== null;
      if (activeRoomId === "enhance") {
        if (e.x === ENHANCE_ANVIL_SLOT.file && e.y === ENHANCE_ANVIL_SLOT.rank) {
          badge = "대상";
          badgeTone = "target";
        } else if (
          (e.x === ENHANCE_OFFERING_SLOTS[0].file && e.y === ENHANCE_OFFERING_SLOTS[0].rank) ||
          (e.x === ENHANCE_OFFERING_SLOTS[1].file && e.y === ENHANCE_OFFERING_SLOTS[1].rank)
        ) {
          badge = "제물";
          badgeTone = "carry";
        }
      } else if (activeRoomId === "sacrifice" && e.x === SACRIFICE_ALTAR_SLOT.file && e.y === SACRIFICE_ALTAR_SLOT.rank) {
        const piece = inventoryById.get(e.lobbyId);
        badge = piece ? (piece.can_sacrifice ? `+${piece.refund}C` : "로얄 보호") : "제물";
        badgeTone = piece?.can_sacrifice ? "target" : "default";
      } else if (activeRoomId === "succession" && e.x === SUCCESSION_ALTAR_SLOT.file && e.y === SUCCESSION_ALTAR_SLOT.rank) {
        const piece = inventoryById.get(e.lobbyId);
        badge = piece?.royal ? "현재 로얄" : "계승 후보";
        badgeTone = piece?.royal ? "default" : "target";
      }
      if (!badge && isCarrier) {
        badge = "업음";
        badgeTone = "carry";
      }
      return {
        id: e.id,
        entityKind: e.entityKind,
        lobbyId: e.lobbyId,
        kind: e.kind,
        pieceKey: e.pieceKey,
        name: e.name,
        pos: { file: e.x, rank: e.y },
        isKing: e.royal,
        royal: e.royal,
        bound: e.bound,
        badge,
        badgeTone,
        carried: isCarrier ? { pieceKey: carriedPassenger!.pieceKey, name: carriedPassenger!.name } : null,
      };
    });
  }, [roomEntities, activeRoomId, inventoryById, carriedBy?.carrierId, carriedPassenger]);

  // Anchored popovers
  const adminCell = activeRoomId === "main" && adminAnchor === "tile"
    ? roomCellIndex(ADMIN_STATION_COORD.file, ADMIN_STATION_COORD.rank, ROOMS.main.width)
    : null;
  const adminPopStyle = useAnchoredCellPopover(boardRef, adminPopRef, adminCell, 290, 260);

  const activeSilCell = useMemo(() => {
    if (activeRoomId !== "workshop" || !workshopSilhouettes) return null;
    if (hoveredCell !== null && workshopSilhouettes.has(hoveredCell)) return hoveredCell;
    for (const c of adjacentCells) {
      if (workshopSilhouettes.has(c)) return c;
    }
    return null;
  }, [activeRoomId, workshopSilhouettes, hoveredCell, adjacentCells]);
  const activeSilhouette = activeSilCell !== null ? workshopSilhouettes?.get(activeSilCell) ?? null : null;
  const silPopStyle = useAnchoredCellPopover(boardRef, silPopRef, activeSilCell, 190, 72);

  const enterDropMode = useCallback(
    (carrierId?: string) => {
      if (!world?.carriedBy) return;
      const targetCarrierId = carrierId ?? world.carriedBy.carrierId;
      const carrier = world.entities[targetCarrierId];
      if (!carrier || carrier.roomId !== activeRoomId) return;
      setContextMenu(null);
      setDropMode(true);
      commitWorld((prev) => ({
        ...prev,
        selectedEntityId: targetCarrierId,
      }));
    },
    [world, activeRoomId, commitWorld],
  );

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || inspection) return;
      if (event.key === "Escape") {
        if (contextMenu) {
          setContextMenu(null);
          return;
        }
        if (workshopSearchOpen) {
          setWorkshopSearchOpen(false);
          return;
        }
        if (devAddOpen) {
          setDevAddOpen(false);
          return;
        }
        if (adminAnchor) {
          setAdminAnchor(null);
          return;
        }
        if (dropMode) {
          setDropMode(false);
          return;
        }
        if (selectedEntityId) {
          commitWorld((prev) => ({ ...prev, selectedEntityId: null }));
        }
        return;
      }
      if (event.metaKey || event.ctrlKey || event.altKey) return;
      const target = event.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT" || target.isContentEditable)) {
        return;
      }
      if (locked || workshopSearchOpen || devAddOpen || adminAnchor !== null) return;
      if (
        (event.key === "q" || event.key === "Q" || event.code === "KeyQ") &&
        carriedPassenger &&
        carriedCarrier &&
        carriedCarrier.roomId === activeRoomId
      ) {
        event.preventDefault();
        if (dropMode) {
          setDropMode(false);
        } else {
          enterDropMode(carriedCarrier.id);
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    inspection,
    contextMenu,
    workshopSearchOpen,
    devAddOpen,
    adminAnchor,
    dropMode,
    selectedEntityId,
    commitWorld,
    locked,
    carriedPassenger,
    carriedCarrier,
    activeRoomId,
    enterDropMode,
  ]);

  function inspect(spec: CompendiumPiece, source: HTMLElement, slot?: StartingSlotView, owned?: LobbyPieceView) {
    const piece = buildSyntheticInspectPiece({
      id: owned?.id ?? spec.kind,
      randomAbilities: owned?.random_abilities,
      kind: spec.kind,
      key: spec.key,
      name: spec.name,
      description: spec.description,
      spec,
      square: slot ? cellSquareName(slot.cell) : room.title,
      cell: slot?.cell,
      royal: slot?.royal,
    });
    returnFocus.current = source;
    setInspection({
      piece,
      source,
      rect: (source.querySelector(".piece-image") ?? source).getBoundingClientRect(),
    });
  }

  useLayoutEffect(() => {
    if (!inspection && returnFocus.current) {
      returnFocus.current.focus({ preventScroll: true });
      returnFocus.current = null;
    }
  }, [inspection]);

  function handleInspectActor(actor: LobbyActor, source: HTMLElement) {
    const spec = specs.get(actor.pieceKey);
    if (!spec) return;
    const owned = actor.lobbyId !== undefined ? inventoryById.get(actor.lobbyId) : undefined;
    const slot = owned?.cell != null ? slots.get(owned.cell) : undefined;
    inspect(spec, source, slot, owned);
  }

  // Move an entity physically through a Door into the adjacent room (NO cloning, NO auto-follow!)
  const handleEnterDoor = useCallback(
    (door: RoomDoor, actor: LobbyActor) => {
      if (!world) return;
      const entity = world.entities[actor.id];
      if (!entity) return;

      const nextRoom = ROOMS[door.to];
      const baseSpawn = nextRoom.spawnByEntry[door.entryFrom] ?? nextRoom.defaultSpawn;
      const passengerId = world.carriedBy?.carrierId === entity.id ? world.carriedBy.passengerId : null;
      const ignoreIds = passengerId ? [entity.id, passengerId] : [entity.id];
      const blocked = buildBlockedCellSet(door.to, world.entities, staticBlockedByRoom[door.to], ignoreIds);
      const spawn = findNearestOpenSquare(door.to, [baseSpawn], blocked);

      // Sync Rust starting_position if an owned piece enters/leaves expedition's 8x2 zone
      const syncFormation = async () => {
        if (entity.lobbyId !== undefined) {
          const owned = inventoryById.get(entity.lobbyId);
          // Leaving expedition (remove from starting_position if placed)
          if (entity.roomId === "expedition" && owned?.cell != null) {
            await onRemove(owned.cell);
          }
          // Entering expedition inside 8x2
          if (door.to === "expedition" && isFormationZoneCoord(spawn.file, spawn.rank)) {
            const targetCell = expeditionCoordToBattleCell(spawn.file, spawn.rank);
            if (targetCell !== null) {
              await onPlace(entity.lobbyId, targetCell);
            }
          }
        }
        commitWorld((prev) => {
          const cur = prev.entities[entity.id];
          if (!cur) return prev;
          const nextEntities = {
            ...prev.entities,
            [entity.id]: { ...cur, roomId: door.to, x: spawn.file, y: spawn.rank },
          };
          if (prev.carriedBy?.carrierId === entity.id) {
            const passenger = prev.entities[prev.carriedBy.passengerId];
            if (passenger) {
              nextEntities[passenger.id] = {
                ...passenger,
                roomId: door.to,
                x: spawn.file,
                y: spawn.rank,
              };
            }
          }
          return {
            ...prev,
            activeRoomId: door.to,
            selectedEntityId: entity.id,
            entities: nextEntities,
          };
        });
        setTransition((prev) => ({ key: (prev?.key ?? 0) + 1, dir: door.dir }));
        setAdminAnchor(null);
        setContextMenu(null);
        setDropMode(false);
        setThrowMotion(null);
        if (throwTimer.current !== null) {
          window.clearTimeout(throwTimer.current);
          throwTimer.current = null;
        }
        setDrawPopMotion(null);
        if (drawPopTimer.current !== null) {
          window.clearTimeout(drawPopTimer.current);
          drawPopTimer.current = null;
        }
        setBookOpeningCell(null);
        setHoveredCell(null);
        setTeleportingCell(null);
        if (teleportTimer.current !== null) {
          window.clearTimeout(teleportTimer.current);
          teleportTimer.current = null;
        }
        setRoomToast("");
        setHint("");
      };

      void syncFormation();
    },
    [world, staticBlockedByRoom, inventoryById, onRemove, onPlace, commitWorld],
  );

  // Camera-only door transition (leaves ALL entities right where they are!)
  const handleCameraEnterDoor = useCallback(
    (door: RoomDoor) => {
      commitWorld((prev) => {
        const firstInNext = Object.values(prev.entities).find(
          (e) => e.roomId === door.to && e.id !== prev.carriedBy?.passengerId,
        );
        return {
          ...prev,
          activeRoomId: door.to,
          selectedEntityId: firstInNext?.id ?? null,
        };
      });
      setTransition((prev) => ({ key: (prev?.key ?? 0) + 1, dir: door.dir }));
      setAdminAnchor(null);
      setContextMenu(null);
      setDropMode(false);
      setThrowMotion(null);
      if (throwTimer.current !== null) {
        window.clearTimeout(throwTimer.current);
        throwTimer.current = null;
      }
      setDrawPopMotion(null);
      if (drawPopTimer.current !== null) {
        window.clearTimeout(drawPopTimer.current);
        drawPopTimer.current = null;
      }
      setBookOpeningCell(null);
      setHoveredCell(null);
      setTeleportingCell(null);
      if (teleportTimer.current !== null) {
        window.clearTimeout(teleportTimer.current);
        teleportTimer.current = null;
      }
      setRoomToast("");
      setHint("");
    },
    [commitWorld],
  );

  // Physical movement of ANY entity inside the current room
  const handleMoveActor = useCallback(
    (actorId: string, next: RoomCoord) => {
      if (!world) return;
      const entity = world.entities[actorId];
      if (!entity) return;
      setContextMenu(null);

      const moveWithPassenger = (prev: LobbyWorldState): LobbyWorldState => {
        const cur = prev.entities[actorId];
        if (!cur) return prev;
        const nextEntities = {
          ...prev.entities,
          [actorId]: { ...cur, x: next.file, y: next.rank },
        };
        if (prev.carriedBy?.carrierId === actorId) {
          const passenger = prev.entities[prev.carriedBy.passengerId];
          if (passenger) {
            nextEntities[passenger.id] = { ...passenger, x: next.file, y: next.rank };
          }
        }
        return { ...prev, entities: nextEntities };
      };

      // Sync Rust starting_position when an owned piece moves within/into/out of expedition 8x2 zone
      if (activeRoomId === "expedition" && entity.lobbyId !== undefined) {
        const owned = inventoryById.get(entity.lobbyId);
        const nowInZone = isFormationZoneCoord(next.file, next.rank);
        const targetBattleCell = nowInZone ? expeditionCoordToBattleCell(next.file, next.rank) : null;

        void act(async () => {
          if (nowInZone && targetBattleCell !== null) {
            const previousCell = owned?.cell ?? null;
            if (previousCell !== null && previousCell !== targetBattleCell) {
              await onRemove(previousCell);
            }
            if (previousCell === targetBattleCell || (await onPlace(entity.lobbyId, targetBattleCell))) {
              commitWorld(moveWithPassenger);
              flashSnap(roomCellIndex(next.file, next.rank, ROOMS.expedition.width));
            } else if (previousCell !== null) {
              await onPlace(entity.lobbyId, previousCell);
            }
          } else {
            if (owned?.cell != null) {
              await onRemove(owned.cell);
            }
            commitWorld(moveWithPassenger);
          }
        });
        return;
      }

      commitWorld(moveWithPassenger);
    },
    [world, activeRoomId, inventoryById, onPlace, onRemove, commitWorld, flashSnap],
  );

  // Carry (Pick up) a piece onto another piece's back
  const handlePickUp = useCallback(
    (carrierId: string, passengerId: string, options?: { moveCarrierToTarget?: boolean }) => {
      if (!world || carrierId === passengerId || world.carriedBy) return;
      const carrier = world.entities[carrierId];
      const passenger = world.entities[passengerId];
      if (!carrier || !passenger) return;

      const moveCarrier = Boolean(options?.moveCarrierToTarget);
      const nextX = moveCarrier ? passenger.x : carrier.x;
      const nextY = moveCarrier ? passenger.y : carrier.y;

      void act(async () => {
        if (passenger.lobbyId !== undefined) {
          const owned = inventoryById.get(passenger.lobbyId);
          if (owned?.cell != null) {
            await onRemove(owned.cell);
          }
        }
        if (moveCarrier && activeRoomId === "expedition" && carrier.lobbyId !== undefined) {
          const ownedCarrier = inventoryById.get(carrier.lobbyId);
          const nowInZone = isFormationZoneCoord(nextX, nextY);
          const targetBattleCell = nowInZone ? expeditionCoordToBattleCell(nextX, nextY) : null;
          if (nowInZone && targetBattleCell !== null) {
            const previousCell = ownedCarrier?.cell ?? null;
            if (previousCell !== null && previousCell !== targetBattleCell) {
              await onRemove(previousCell);
            }
            if (previousCell !== targetBattleCell && !(await onPlace(carrier.lobbyId, targetBattleCell))) {
              if (previousCell !== null) await onPlace(carrier.lobbyId, previousCell);
              return;
            }
            flashSnap(roomCellIndex(nextX, nextY, ROOMS.expedition.width));
          } else if (ownedCarrier?.cell != null) {
            await onRemove(ownedCarrier.cell);
          }
        }
        commitWorld((prev) => {
          const curCarrier = prev.entities[carrierId];
          const curPassenger = prev.entities[passengerId];
          if (!curCarrier || !curPassenger || prev.carriedBy) return prev;
          return {
            ...prev,
            selectedEntityId: carrierId,
            carriedBy: { carrierId, passengerId },
            entities: {
              ...prev.entities,
              [carrierId]: moveCarrier
                ? { ...curCarrier, x: nextX, y: nextY }
                : curCarrier,
              [passengerId]: {
                ...curPassenger,
                roomId: curCarrier.roomId,
                x: nextX,
                y: nextY,
              },
            },
          };
        });
        setDropMode(false);
        setContextMenu(null);
        showToast(`${carrier.name}이(가) ${passenger.name}을(를) 업었습니다`);
      });
    },
    [world, activeRoomId, inventoryById, onRemove, onPlace, commitWorld, flashSnap, showHint, showToast],
  );

  const triggerThrowMotion = useCallback(
    (roomId: RoomId, passenger: LobbyPieceEntity, from: RoomCoord, to: RoomCoord) => {
      if (typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
        return;
      }
      if (throwTimer.current !== null) window.clearTimeout(throwTimer.current);
      throwKey.current += 1;
      setThrowMotion({
        key: throwKey.current,
        roomId,
        passengerId: passenger.id,
        pieceKey: passenger.pieceKey,
        name: passenger.name,
        from,
        to,
      });
      throwTimer.current = window.setTimeout(() => {
        throwTimer.current = null;
        setThrowMotion(null);
      }, THROW_DURATION_MS);
    },
    [],
  );

  const triggerDrawPopMotion = useCallback(
    (entityId: string, pieceKey: string, name: string, to: RoomCoord) => {
      const destCell = roomCellIndex(to.file, to.rank, ROOMS.draw.width);
      if (prefersReducedMotion()) {
        flashSnap(destCell);
        return;
      }
      if (drawPopTimer.current !== null) window.clearTimeout(drawPopTimer.current);
      drawPopKey.current += 1;
      setDrawPopMotion({
        key: drawPopKey.current,
        roomId: "draw",
        entityId,
        pieceKey,
        name,
        from: DRAW_MACHINE_COORD,
        to,
      });
      drawPopTimer.current = window.setTimeout(() => {
        drawPopTimer.current = null;
        setDrawPopMotion(null);
        flashSnap(destCell);
      }, DRAW_POP_DURATION_MS);
    },
    [flashSnap],
  );

  // Drop carried passenger either on an explicit coord or smartly at carrier's current ritual/formation tile
  const handleDrop = useCallback(
    (targetCoord?: RoomCoord) => {
      if (!world || !world.carriedBy) return;
      const { carrierId, passengerId } = world.carriedBy;
      const carrier = world.entities[carrierId];
      const passenger = world.entities[passengerId];
      if (!carrier || !passenger) {
        commitWorld((prev) => ({ ...prev, carriedBy: null }));
        setDropMode(false);
        return;
      }
      if (carrier.roomId !== activeRoomId) return;

      const isSpecialSlot =
        (activeRoomId === "enhance" &&
          ((carrier.x === ENHANCE_ANVIL_SLOT.file && carrier.y === ENHANCE_ANVIL_SLOT.rank) ||
            (carrier.x === ENHANCE_OFFERING_SLOTS[0].file && carrier.y === ENHANCE_OFFERING_SLOTS[0].rank) ||
            (carrier.x === ENHANCE_OFFERING_SLOTS[1].file && carrier.y === ENHANCE_OFFERING_SLOTS[1].rank))) ||
        (activeRoomId === "sacrifice" &&
          carrier.x === SACRIFICE_ALTAR_SLOT.file &&
          carrier.y === SACRIFICE_ALTAR_SLOT.rank) ||
        (activeRoomId === "succession" &&
          carrier.x === SUCCESSION_ALTAR_SLOT.file &&
          carrier.y === SUCCESSION_ALTAR_SLOT.rank) ||
        (activeRoomId === "expedition" && isFormationZoneCoord(carrier.x, carrier.y));

      let dropCoord: RoomCoord;
      let carrierNextCoord: RoomCoord = { file: carrier.x, rank: carrier.y };

      if (targetCoord) {
        dropCoord = targetCoord;
      } else if (isSpecialSlot) {
        // Place passenger right on the ritual/formation tile and step carrier to the nearest open adjacent tile
        dropCoord = { file: carrier.x, rank: carrier.y };
        const blocked = buildBlockedCellSet(
          activeRoomId,
          world.entities,
          staticBlockedByRoom[activeRoomId],
          [carrierId, passengerId],
        );
        blocked.add(roomCellIndex(dropCoord.file, dropCoord.rank, room.width));
        carrierNextCoord = findNearestOpenSquare(
          activeRoomId,
          [
            { file: carrier.x, rank: carrier.y + 1 },
            { file: carrier.x + 1, rank: carrier.y },
            { file: carrier.x - 1, rank: carrier.y },
            { file: carrier.x, rank: carrier.y - 1 },
          ],
          blocked,
        );
      } else {
        const blocked = buildBlockedCellSet(
          activeRoomId,
          world.entities,
          staticBlockedByRoom[activeRoomId],
          [passengerId],
        );
        dropCoord = findNearestOpenSquare(
          activeRoomId,
          [
            { file: carrier.x + 1, rank: carrier.y },
            { file: carrier.x - 1, rank: carrier.y },
            { file: carrier.x, rank: carrier.y + 1 },
            { file: carrier.x, rank: carrier.y - 1 },
          ],
          blocked,
        );
      }

      void act(async () => {
        const carrierMoved = carrierNextCoord.file !== carrier.x || carrierNextCoord.rank !== carrier.y;
        // If carrier vacates its expedition slot for passenger, remove carrier first
        if (carrierMoved && activeRoomId === "expedition" && carrier.lobbyId !== undefined) {
          const ownedCarrier = inventoryById.get(carrier.lobbyId);
          if (ownedCarrier?.cell != null) {
            await onRemove(ownedCarrier.cell);
          }
          if (isFormationZoneCoord(carrierNextCoord.file, carrierNextCoord.rank)) {
            const carrierCell = expeditionCoordToBattleCell(carrierNextCoord.file, carrierNextCoord.rank);
            if (carrierCell !== null) {
              await onPlace(carrier.lobbyId, carrierCell);
            }
          }
        }
        // Sync passenger placement if dropped in expedition 8x2
        if (activeRoomId === "expedition" && passenger.lobbyId !== undefined && isFormationZoneCoord(dropCoord.file, dropCoord.rank)) {
          const battleCell = expeditionCoordToBattleCell(dropCoord.file, dropCoord.rank);
          if (battleCell !== null) {
            if (!(await onPlace(passenger.lobbyId, battleCell))) {
              return;
            }
            flashSnap(roomCellIndex(dropCoord.file, dropCoord.rank, ROOMS.expedition.width));
          }
        }
        commitWorld((prev) => {
          const curCarrier = prev.entities[carrierId];
          const curPassenger = prev.entities[passengerId];
          if (!curCarrier || !curPassenger) return { ...prev, carriedBy: null };
          return {
            ...prev,
            carriedBy: null,
            entities: {
              ...prev.entities,
              [carrierId]: {
                ...curCarrier,
                roomId: activeRoomId,
                x: carrierNextCoord.file,
                y: carrierNextCoord.rank,
              },
              [passengerId]: {
                ...curPassenger,
                roomId: activeRoomId,
                x: dropCoord.file,
                y: dropCoord.rank,
              },
            },
          };
        });
        triggerThrowMotion(activeRoomId, passenger, { file: carrier.x, rank: carrier.y }, dropCoord);
        setDropMode(false);
        setContextMenu(null);
        showToast(`${passenger.name}을(를) 내려놓았습니다`);
      });
    },
    [world, activeRoomId, room.width, staticBlockedByRoom, inventoryById, onRemove, onPlace, commitWorld, triggerThrowMotion, flashSnap, showHint, showToast],
  );

  // Right-click quick teleport to any room without leaving the camera's current room
  const handleTeleportEntity = useCallback(
    (entityId: string, targetRoomId: RoomId) => {
      if (!world) return;
      const entity = world.entities[entityId];
      if (!entity || entity.roomId === targetRoomId) {
        setContextMenu(null);
        return;
      }

      const preferredMap: Record<RoomId, readonly RoomCoord[]> = {
        inventory: INVENTORY_STORAGE_SLOTS,
        expedition: entity.royal
          ? [{ file: 4, rank: 5 }, ...EXPEDITION_OPEN_SLOTS]
          : EXPEDITION_OPEN_SLOTS,
        enhance: [{ file: 4, rank: 3 }, { file: 4, rank: 2 }, { file: 4, rank: 1 }],
        sacrifice: [{ file: 3, rank: 3 }, { file: 3, rank: 2 }],
        succession: [{ file: 3, rank: 3 }, { file: 3, rank: 2 }, { file: 3, rank: 1 }],
        main: [{ file: 5, rank: 5 }, { file: 5, rank: 4 }, { file: 4, rank: 5 }],
        draw: DRAW_SPAWN_SLOTS,
        workshop: WORKSHOP_SPAWN_SLOTS,
      };

      const vacatedCell =
        entity.roomId === activeRoomId
          ? roomCellIndex(entity.x, entity.y, ROOMS[activeRoomId].width)
          : null;
      const passengerId = world.carriedBy?.carrierId === entityId ? world.carriedBy.passengerId : null;
      const ignoreIds = passengerId ? [entityId, passengerId] : [entityId];
      const blocked = buildBlockedCellSet(targetRoomId, world.entities, staticBlockedByRoom[targetRoomId], ignoreIds);
      const dest = findNearestOpenSquare(targetRoomId, preferredMap[targetRoomId], blocked);

      void act(async () => {
        if (entity.lobbyId !== undefined) {
          const owned = inventoryById.get(entity.lobbyId);
          if (entity.roomId === "expedition" && owned?.cell != null) {
            await onRemove(owned.cell);
          }
          if (targetRoomId === "expedition" && isFormationZoneCoord(dest.file, dest.rank)) {
            const battleCell = expeditionCoordToBattleCell(dest.file, dest.rank);
            if (battleCell !== null) {
              if (!(await onPlace(entity.lobbyId, battleCell))) {
                return;
              }
            }
          }
        }
        commitWorld((prev) => {
          const cur = prev.entities[entityId];
          if (!cur) return prev;
          const nextEntities = {
            ...prev.entities,
            [entityId]: { ...cur, roomId: targetRoomId, x: dest.file, y: dest.rank },
          };
          let nextCarried = prev.carriedBy;
          if (prev.carriedBy?.carrierId === entityId) {
            const passenger = prev.entities[prev.carriedBy.passengerId];
            if (passenger) {
              nextEntities[passenger.id] = {
                ...passenger,
                roomId: targetRoomId,
                x: dest.file,
                y: dest.rank,
              };
            }
          } else if (prev.carriedBy?.passengerId === entityId) {
            nextCarried = null;
          }
          const nextSelected =
            prev.selectedEntityId === entityId || prev.selectedEntityId === passengerId
              ? null
              : prev.selectedEntityId;
          return {
            ...prev,
            selectedEntityId: nextSelected,
            carriedBy: nextCarried,
            entities: nextEntities,
          };
        });
        if (vacatedCell !== null) {
          flashTeleport(vacatedCell);
        }
        setContextMenu(null);
        setDropMode(false);
        showToast(`${entity.name} → ${ROOMS[targetRoomId].title}`);
      });
    },
    [world, activeRoomId, staticBlockedByRoom, inventoryById, onRemove, onPlace, commitWorld, flashTeleport, showToast],
  );

  const handleContextMenuActor = useCallback((actor: LobbyActor, event: ReactMouseEvent<HTMLButtonElement>) => {
    const menuWidth = 176;
    const menuHeight = 290;
    const x = Math.min(event.clientX, Math.max(8, window.innerWidth - menuWidth - 8));
    const y = Math.min(event.clientY, Math.max(8, window.innerHeight - menuHeight - 8));
    setContextMenu({ actorId: actor.id, x, y });
  }, []);

  // Instant Enhance Slam — ZERO confirmation popup / double-confirm!
  const executeEnhanceSlam = useCallback(() => {
    if (!enhanceReady || !enhanceAnvilTarget || !enhanceLeftPiece || !enhanceRightPiece || !effectiveEnhanceUpgrade || locked) {
      return;
    }
    const w = ROOMS.enhance.width;
    const cells = [
      roomCellIndex(ENHANCE_ANVIL_SLOT.file, ENHANCE_ANVIL_SLOT.rank, w),
      roomCellIndex(ENHANCE_OFFERING_SLOTS[0].file, ENHANCE_OFFERING_SLOTS[0].rank, w),
      roomCellIndex(ENHANCE_OFFERING_SLOTS[1].file, ENHANCE_OFFERING_SLOTS[1].rank, w),
    ];
    const targetName = specs.get(effectiveEnhanceUpgrade)?.name ?? effectiveEnhanceUpgrade;
    const beforeName = enhanceAnvilTarget.name;
    const run = () => {
      void act(async () => {
        const ok = await onEnhance(enhanceAnvilTarget.id, effectiveEnhanceUpgrade, [enhanceLeftPiece.id, enhanceRightPiece.id]);
        if (ok) {
          showToast(`강화 완료 · ${beforeName} → ${targetName}`);
          setEnhanceUpgradeKey(null);
        }
      });
    };
    if (prefersReducedMotion()) {
      run();
      return;
    }
    setSlammingCells(new Set(cells));
    slamTimer.current = window.setTimeout(() => {
      slamTimer.current = null;
      setSlammingCells(new Set());
      run();
    }, 260);
  }, [enhanceReady, enhanceAnvilTarget, enhanceLeftPiece, enhanceRightPiece, effectiveEnhanceUpgrade, locked, onEnhance, specs, showToast]);

  // Instant Sacrifice Slam — ZERO confirmation popup / double-confirm!
  const executeSacrificeSlam = useCallback(() => {
    if (!sacrificeReady || !sacrificePiece || locked) return;
    const w = ROOMS.sacrifice.width;
    const altarCell = roomCellIndex(SACRIFICE_ALTAR_SLOT.file, SACRIFICE_ALTAR_SLOT.rank, w);
    const refund = sacrificePiece.refund;
    const pieceName = sacrificePiece.name;
    const run = () => {
      void act(async () => {
        if (await onSacrifice([sacrificePiece.id])) {
          showToast(`희생 완료 · ${pieceName} (+${refund.toLocaleString()} C)`);
        }
      });
    };
    if (prefersReducedMotion()) {
      run();
      return;
    }
    setSlammingCells(new Set([altarCell]));
    slamTimer.current = window.setTimeout(() => {
      slamTimer.current = null;
      setSlammingCells(new Set());
      run();
    }, 260);
  }, [sacrificeReady, sacrificePiece, locked, onSacrifice, showToast]);

  // Instant Royal Succession Slam — free & unlimited transfer to candidate on the crown altar
  const executeSuccessionSlam = useCallback(() => {
    if (!successionReady || !successionPiece || locked) return;
    const w = ROOMS.succession.width;
    const altarCell = roomCellIndex(SUCCESSION_ALTAR_SLOT.file, SUCCESSION_ALTAR_SLOT.rank, w);
    const prevRoyalName = currentRoyalPiece?.name ?? "기존 로얄";
    const nextRoyalName = successionPiece.name;
    const run = () => {
      void act(async () => {
        if (await onTransferRoyal(successionPiece.id)) {
          showToast(`로얄 계승 완료 · ${prevRoyalName} → ${nextRoyalName}`);
        }
      });
    };
    if (prefersReducedMotion()) {
      run();
      return;
    }
    setSlammingCells(new Set([altarCell]));
    slamTimer.current = window.setTimeout(() => {
      slamTimer.current = null;
      setSlammingCells(new Set());
      run();
    }, 260);
  }, [successionReady, successionPiece, currentRoyalPiece, locked, onTransferRoyal, showToast]);

  const handleActivateRitual = useCallback(() => {
    if (activeRoomId === "enhance") executeEnhanceSlam();
    else if (activeRoomId === "sacrifice") executeSacrificeSlam();
    else if (activeRoomId === "succession") executeSuccessionSlam();
  }, [activeRoomId, executeEnhanceSlam, executeSacrificeSlam, executeSuccessionSlam]);

  function handleStrikeObject(obj: RoomObject) {
    if (obj.id === "compendium") {
      const cell = roomCellIndex(COMPENDIUM_LECTERN_COORD.file, COMPENDIUM_LECTERN_COORD.rank, ROOMS.main.width);
      if (prefersReducedMotion()) {
        onOpenCompendium();
        return;
      }
      setBookOpeningCell(cell);
      bookTimer.current = window.setTimeout(() => {
        bookTimer.current = null;
        setBookOpeningCell(null);
        onOpenCompendium();
      }, 260);
      return;
    }
    if (obj.id === "system") {
      setAdminAnchor((cur) => (cur === "tile" ? null : "tile"));
      return;
    }
    if (obj.id === "resume") {
      void act(onResume);
      return;
    }
    if (obj.id === "ascension") {
      const maxUnlocked = developerMode
        ? (snapshot?.ascension_entries.length ?? 1) - 1
        : (snapshot?.max_ascension_unlocked ?? 0);
      const next = maxUnlocked > 0 ? (level + 1) % (maxUnlocked + 1) : 0;
      setAscension(next);
      showToast(maxUnlocked > 0 ? `승천 ${next}단계` : "해금된 추가 승천 단계가 없습니다.");
      return;
    }
    if (obj.id === "draw_machine") {
      if (!snapshot || !world) return;
      if (snapshot.meta_currency < snapshot.next_draw_price) {
        showHint("뽑기에 필요한 C가 부족합니다.");
        return;
      }
      void act(async () => {
        // Pick a random open square inside the draw room and set pending spawn BEFORE awaiting.
        const blocked = buildBlockedCellSet("draw", world.entities, staticBlockedByRoom.draw);
        const dest = findRandomOpenSquare("draw", blocked);
        pendingSpawnRef.current = { roomId: "draw", preferred: [dest] };
        try {
          const prize = await onDraw();
          if (prize) {
            const id = `owned:${prize.id}`;
            const sp = specs.get(prize.key);
            commitWorld((prev) => {
              const existing = prev.entities[id];
              if (existing && existing.roomId === "draw") {
                return { ...prev, selectedEntityId: id };
              }
              if (!sp) return prev;
              return {
                ...prev,
                selectedEntityId: id,
                entities: {
                  ...prev.entities,
                  [id]: {
                    id,
                    entityKind: "owned",
                    lobbyId: prize.id,
                    kind: sp.kind,
                    pieceKey: prize.key,
                    name: prize.name,
                    royal: false,
                    bound: false,
                    roomId: "draw",
                    x: dest.file,
                    y: dest.rank,
                  },
                },
              };
            });
            triggerDrawPopMotion(id, prize.key, prize.name, dest);
            showToast(`배출 · ${prize.name}`);
          }
        } finally {
          pendingSpawnRef.current = null;
        }
      });
      return;
    }
    if (obj.id === "workbench") {
      if (workshopMaxPage > 0 && currentWorkshopPage < workshopMaxPage) {
        setWorkshopPage(currentWorkshopPage + 1);
        showToast(`페이지 ${currentWorkshopPage + 2}/${workshopMaxPage + 1}`);
      } else if (workshopMode === "craftable") {
        setWorkshopMode("all");
        setWorkshopPage(0);
        showToast("전체 레시피 목록");
      } else {
        setWorkshopMode("craftable");
        setWorkshopPage(0);
        showToast("제작 가능 실루엣만 표시");
      }
    }
  }

  function handleStrikeSilhouette(tile: WorkshopSilhouetteTile) {
    if (!tile.craftable || locked) return;
    const finishCraft = () => {
      void act(async () => {
        // Set pending spawn BEFORE awaiting so snapshot reconciliation spawns physically in WORKSHOP room!
        pendingSpawnRef.current = { roomId: "workshop", preferred: WORKSHOP_SPAWN_SLOTS };
        try {
          const newId = await onCraft(tile.key);
          if (newId !== null) {
            showToast(`제작 완료 · ${tile.name}`);
          }
        } finally {
          window.setTimeout(() => { pendingSpawnRef.current = null; }, 0);
        }
      });
    };
    if (prefersReducedMotion()) {
      finishCraft();
      return;
    }
    setCraftingCell(tile.cell);
    craftTimer.current = window.setTimeout(() => {
      craftTimer.current = null;
      setCraftingCell(null);
      finishCraft();
    }, 260);
  }

  const zoneClasses = useCallback(
    (file: number, rank: number): string => {
      if (activeRoomId === "draw") {
        if ((file === 3 && rank <= 3) || (rank === 3 && file >= 3)) return "zone-carpet";
      }
      if (activeRoomId === "sacrifice") {
        if (file >= 2 && file <= 4 && rank >= 1 && rank <= 3) return "zone-sanctum";
      }
      if (activeRoomId === "succession") {
        if (file >= 2 && file <= 4 && rank >= 2 && rank <= 4) return "zone-throne";
      }
      if (activeRoomId === "enhance") {
        if (file >= 1 && file <= 7 && rank >= 0 && rank <= 2) return "zone-forge";
      }
      if (activeRoomId === "workshop") {
        if (WORKSHOP_PEDESTALS.some((p) => p.file === file && p.rank === rank)) return "zone-pedestal";
      }
      return "";
    },
    [activeRoomId],
  );

  const handleDeveloperAddLobbyPiece = useCallback(
    (key: string) => {
      void act(async () => {
        pendingSpawnRef.current = { roomId: "inventory", preferred: INVENTORY_STORAGE_SLOTS };
        try {
          const newId = await onDeveloperAddLobbyPiece(key);
          if (newId !== null) {
            const name = specs.get(key)?.name ?? key;
            showToast(`인벤토리 추가 · ${name}`);
          }
        } finally {
          window.setTimeout(() => { pendingSpawnRef.current = null; }, 0);
        }
      });
    },
    [onDeveloperAddLobbyPiece, specs, showToast],
  );

  const handleWorkshopSearchJump = useCallback(
    (entry: CraftView) => {
      if (!snapshot) return;
      const isCraftable = entry.unlocked && entry.cost != null && entry.cost <= snapshot.meta_currency;
      const targetMode: "craftable" | "all" = isCraftable ? "craftable" : "all";
      const list =
        targetMode === "craftable"
          ? snapshot.workshop.filter((e) => e.unlocked && e.cost != null && e.cost <= snapshot.meta_currency)
          : snapshot.workshop.filter((e) => e.required !== null);
      const idx = list.findIndex((e) => e.key === entry.key);
      setWorkshopMode(targetMode);
      setWorkshopPage(idx >= 0 ? Math.floor(idx / WORKSHOP_PEDESTALS.length) : 0);
      setWorkshopSearchOpen(false);
      showToast(`${specs.get(entry.key)?.name ?? entry.key} 선택됨`);
    },
    [snapshot, specs, showToast],
  );

  const workshopSearchResults = useMemo(() => {
    if (!snapshot) return [];
    const base =
      workshopSearchScope === "craftable"
        ? snapshot.workshop.filter((e) => e.unlocked && e.cost != null && e.cost <= snapshot.meta_currency)
        : snapshot.workshop.filter((e) => e.required !== null);
    const q = workshopSearchQuery.trim().toLowerCase();
    if (!q) return base;
    return base.filter((e) => {
      const name = specs.get(e.key)?.name ?? "";
      return name.toLowerCase().includes(q) || e.key.toLowerCase().includes(q);
    });
  }, [snapshot, workshopSearchScope, workshopSearchQuery, specs]);

  const devAddResults = useMemo(() => {
    const base = compendiumPieces.filter((p) => !p.monster_only && p.key !== "corpse");
    const q = devAddQuery.trim().toLowerCase();
    if (!q) return base;
    return base.filter((p) => p.name.toLowerCase().includes(q) || p.key.toLowerCase().includes(q));
  }, [compendiumPieces, devAddQuery]);

  const settingsProps = {
    developerMode,
    canUseDeveloperMode,
    pieces: compendiumPieces,
    locked,
    onOpenSandbox,
    onOpenTitle,
    onToggleDeveloperMode,
    onSetCurrency: (amount: number) => void act(async () => { await onDeveloperSetMetaCurrency(amount); }),
    onAddDiscoveries: (key: string, count: number) => void act(async () => { await onDeveloperAddDiscoveries(key, count); }),
    onAddLobbyPiece: handleDeveloperAddLobbyPiece,
    onRequestFactoryReset,
  };

  const selectedEntity = selectedEntityId && world ? world.entities[selectedEntityId] ?? null : null;
  const selectedOwned = selectedEntity?.lobbyId !== undefined ? inventoryById.get(selectedEntity.lobbyId) : undefined;
  const contextEntity = contextMenu && world ? world.entities[contextMenu.actorId] ?? null : null;

  return (
    <>
      <main
        className="main-hub-screen room-hub"
        aria-label="메인 허브"
        data-room-id={activeRoomId}
        data-room-theme={room.theme}
        inert={!!inspection}
      >
        <header className="hub-hud-overlay">
          <div className="hub-room-badge" data-room-badge={activeRoomId}>
            <div className="hub-minimap" aria-hidden="true">
              {ROOM_ORDER.map((id) => {
                const spec = ROOMS[id];
                return (
                  <span
                    key={id}
                    className={`hub-minimap-dot ${id === activeRoomId ? "is-active" : ""}`}
                    style={{ gridColumn: spec.gridX + 3, gridRow: spec.gridY + 2 }}
                  />
                );
              })}
            </div>
            <strong>{room.title}</strong>
          </div>

          <div className="hub-hud-right">
            {accountControls}
            <div className="hub-stats">
              <strong aria-label="메타 재화">
                <HubIcon name="coin" size={18} />
                {snapshot?.meta_currency.toLocaleString() ?? "–"} C
              </strong>
              <span aria-label="최고 도달 층수">
                <HubIcon name="trophy" size={16} />
                <b>{highestFloor ? `${highestFloor}층` : "—"}</b>
              </span>
            </div>
            <button
              type="button"
              className="hub-settings-btn"
              aria-label="설정"
              title="설정"
              aria-expanded={adminAnchor === "hud"}
              onClick={() => setAdminAnchor((cur) => (cur === "hud" ? null : "hud"))}
            >
              <HubIcon name="gear" size={18} />
            </button>
          </div>
        </header>

        {(notice || saveNotice || error || roomToast || (dropMode && carriedPassenger)) && (
          <div className="hub-room-alerts">
            {dropMode && carriedPassenger && (
              <p className="hub-room-toast is-drop-guide" role="status">
                {carriedPassenger.name}을(를) 내려놓을 칸을 선택하세요 (다른 곳 클릭·Q·ESC로 취소)
              </p>
            )}
            {roomToast && <p className="hub-room-toast" role="status">{roomToast}</p>}
            {notice && <p className="save-notice" role="status">{notice}</p>}
            {saveNotice && <p className="save-notice" role="status">{saveNotice}</p>}
            {error && <p className="error" role="alert">{error}</p>}
          </div>
        )}

        <div
          className={`hub-room-viewport${showAscensionPanel ? " has-side-panel" : ""}`}
          onClick={(event) => {
            const target = event.target as HTMLElement | null;
            if (!target) return;
            if (target.closest(".lobby-chess-board, .hub-ascension-panel, .hub-anchored-popover, .hub-context-menu, button")) return;
            setContextMenu(null);
            setDropMode(false);
            if (selectedEntityId) {
              commitWorld((prev) => ({ ...prev, selectedEntityId: null }));
            }
          }}
        >
          <div
            key={transition ? `${activeRoomId}-${transition.key}` : activeRoomId}
            className={`hub-room-stage${showAscensionPanel ? " has-side-panel" : ""}`}
            data-slide-dir={transition?.dir}
          >
            <LobbyRoomSurface
              room={room}
              boardRef={boardRef}
              actors={actors}
              selectedActorId={selectedEntityId}
              locked={locked}
              objects={roomObjects}
              ritualSlots={ritualSlots}
              silhouettes={workshopSilhouettes}
              zoneClasses={zoneClasses}
              bookOpeningCell={bookOpeningCell}
              snappedCell={snappedCell}
              teleportingCell={teleportingCell}
              throwMotion={throwMotion && throwMotion.roomId === activeRoomId ? throwMotion : null}
              drawPopMotion={drawPopMotion && drawPopMotion.roomId === activeRoomId ? drawPopMotion : null}
              hasActiveCarry={Boolean(carriedBy)}
              dropMode={dropMode}
              onSelectActor={(id) => {
                setContextMenu(null);
                setDropMode(false);
                commitWorld((prev) => ({ ...prev, selectedEntityId: id }));
              }}
              onMoveActor={handleMoveActor}
              onEnterDoor={handleEnterDoor}
              onCameraEnterDoor={handleCameraEnterDoor}
              onStrikeObject={handleStrikeObject}
              onStrikeSilhouette={handleStrikeSilhouette}
              onActivateRitual={handleActivateRitual}
              onInspectActor={handleInspectActor}
              onPickUpActor={(targetActor) => {
                if (selectedEntityId && targetActor.id !== selectedEntityId && !carriedBy) {
                  handlePickUp(selectedEntityId, targetActor.id, { moveCarrierToTarget: true });
                }
              }}
              onDropAtCoord={(coord) => handleDrop(coord)}
              onEnterDropMode={(actor) => enterDropMode(actor.id)}
              onCancelDropMode={() => setDropMode(false)}
              onContextMenuActor={handleContextMenuActor}
              onDoubleClickObject={(obj) => {
                if (obj.id === "workbench") {
                  setWorkshopSearchOpen(true);
                }
              }}
              onDoubleClickSilhouette={() => {
                if (activeRoomId === "workshop") {
                  setWorkshopSearchOpen(true);
                }
              }}
              onHoverCell={setHoveredCell}
              onHint={showHint}
              onAdjacentCellsChange={setAdjacentCells}
            />
            {showAscensionPanel && snapshot && (
              <HubAscensionPanel
                entries={snapshot.ascension_entries}
                selectedLevel={level}
                maxUnlocked={snapshot.max_ascension_unlocked}
                developerMode={developerMode}
                locked={locked}
                formationCount={formationCount}
                formationCapacity={16}
                royalInFormation={royalInFormation}
                onSelectLevel={(next) => {
                  setAscension(next);
                  showToast(`승천 ${next}단계`);
                }}
              />
            )}
          </div>
        </div>

        {/* Settings panel: anchored beside (8,2) tile or top-right HUD button */}
        {adminAnchor !== null && (
          <div
            ref={adminPopRef}
            className={`hub-anchored-popover hub-admin-popover${adminAnchor === "hud" ? " is-hud-anchored" : ""}`}
            role="region"
            aria-label="설정"
            style={adminAnchor === "tile" ? { left: adminPopStyle.left, top: adminPopStyle.top } : undefined}
          >
            <div className="hub-anchored-head">
              <strong>설정</strong>
              <button type="button" className="text-button" onClick={() => setAdminAnchor(null)}>닫기</button>
            </div>
            <HubSettingsPanel {...settingsProps} onClose={() => setAdminAnchor(null)} />
          </div>
        )}

        {/* Right-click teleport & carry context menu */}
        {contextMenu && contextEntity && (
          <div
            ref={contextMenuRef}
            tabIndex={-1}
            className="hub-context-menu"
            role="menu"
            aria-label={`${contextEntity.name} 빠른 이동 메뉴`}
            style={{ left: contextMenu.x, top: contextMenu.y }}
          >
            <div className="hub-context-head">
              <strong>{contextEntity.name}</strong>
              <button type="button" className="hub-mini-clear" aria-label="닫기" onClick={() => setContextMenu(null)}>×</button>
            </div>
            {(contextEntity.bound || contextEntity.royal) && (
              <div className="hub-context-meta">
                {contextEntity.royal && <span className="hub-context-pill is-royal">★ 로얄 · 희생 불가</span>}
                {contextEntity.bound && <span className="hub-context-pill is-bound">귀속 · 원정 후 유지</span>}
              </div>
            )}
            <div className="hub-context-section-label">구역 빠른 이동</div>
            {ROOM_ORDER.map((rid) => (
              <button
                key={rid}
                type="button"
                role="menuitem"
                className="hub-context-item"
                disabled={locked || contextEntity.roomId === rid}
                onClick={() => handleTeleportEntity(contextEntity.id, rid)}
              >
                {ROOMS[rid].title}
                {contextEntity.roomId === rid && <span className="hub-context-tag">현재</span>}
              </button>
            ))}
            <div className="hub-context-divider" />
            {carriedBy?.carrierId === contextEntity.id ? (
              <button
                type="button"
                role="menuitem"
                className="hub-context-item"
                disabled={locked}
                onClick={() => handleDrop()}
              >
                업은 기물 내려놓기
              </button>
            ) : (
              <button
                type="button"
                role="menuitem"
                className="hub-context-item"
                disabled={
                  locked ||
                  Boolean(carriedBy) ||
                  !roomEntities.some((e) => e.id !== contextEntity.id)
                }
                onClick={() => {
                  const carrierId =
                    selectedEntityId && selectedEntityId !== contextEntity.id && world?.entities[selectedEntityId]?.roomId === activeRoomId
                      ? selectedEntityId
                      : roomEntities.find((e) => e.id !== contextEntity.id)?.id;
                  if (carrierId) {
                    handlePickUp(carrierId, contextEntity.id);
                  }
                }}
              >
                업고 이동
              </button>
            )}
          </div>
        )}

        {/* Anchored Workshop silhouette tooltip */}
        {activeRoomId === "workshop" && activeSilhouette && (
          <div
            ref={silPopRef}
            className="hub-anchored-popover hub-silhouette-popover"
            role="status"
            style={{ left: silPopStyle.left, top: silPopStyle.top }}
          >
            <strong>{activeSilhouette.name}</strong>
            <span>
              {activeSilhouette.cost != null ? `${activeSilhouette.cost.toLocaleString()} C` : "제작 제외"}
              {!activeSilhouette.unlocked && activeSilhouette.required != null
                ? ` · 잠김 ${activeSilhouette.count}/${activeSilhouette.required}`
                : activeSilhouette.craftable
                  ? " · 타격해 제작"
                  : " · 재화 부족"}
            </span>
          </div>
        )}

        <footer className="hub-room-footer" data-room-footer={activeRoomId}>
          <div className="hub-footer-pill-bar">
            {carriedPassenger && carriedCarrier && carriedCarrier.roomId === activeRoomId && (
              <span className="hub-carry-pill">
                <PieceImage pieceKey={carriedPassenger.pieceKey} owner={0} name={carriedPassenger.name} />
                <span>{carriedPassenger.name}</span>
                <button
                  type="button"
                  className="hub-drop-btn"
                  aria-pressed={dropMode}
                  aria-keyshortcuts="Q"
                  disabled={locked}
                  onClick={() => {
                    if (dropMode) {
                      setDropMode(false);
                    } else {
                      enterDropMode(carriedCarrier.id);
                    }
                  }}
                >
                  <HubIcon name="drop" size={18} />
                  <span>{dropMode ? "내려놓기 취소" : "내려놓기"}</span>
                  <kbd className="hub-kbd" aria-hidden="true">Q</kbd>
                </button>
              </span>
            )}

            {selectedOwned?.bound && (
              <span
                className="hub-footer-pill is-bound"
                title="귀속 기물은 원정에 출정해도 소모되지 않고 로비에 유지됩니다."
              >
                귀속 기물 · 원정 후 유지
              </span>
            )}

            {activeRoomId === "main" && hint && (
              <span className="hub-footer-hint">{hint}</span>
            )}

            {activeRoomId === "expedition" && (
              <>
                <span className="hub-footer-pill">편성 {formationCount}/16</span>
                <span className="hub-footer-pill">승천 {level}</span>
                <button
                  type="button"
                  className="hub-action hub-start"
                  disabled={locked || !royalInFormation}
                  onClick={() => void act(() => onStartExpedition(level))}
                >
                  <HubIcon name="flag" size={18} />
                  원정 시작
                  <HubIcon name="arrow" size={18} />
                </button>
                {!royalInFormation && (
                  <span className="hub-footer-hint">8×2 구역에 로얄 기물을 배치하세요</span>
                )}
                {hint && <span className="hub-footer-hint">{hint}</span>}
              </>
            )}

            {activeRoomId === "inventory" && (
              <>
                <span className="hub-footer-pill">보관 {allRoomEntities.length}기</span>
                {developerMode && (
                  <button
                    type="button"
                    className="hub-chip-btn"
                    disabled={locked}
                    onClick={() => setDevAddOpen(true)}
                  >
                    + 기물 추가 (DEV)
                  </button>
                )}
                {developerMode && selectedOwned && (
                  <button
                    type="button"
                    className="hub-chip-btn is-danger"
                    disabled={locked || !selectedOwned.can_delete}
                    title={!selectedOwned.can_delete ? "로얄 기물은 최소 1기 이상 보호됩니다." : undefined}
                    onClick={() => {
                      const pid = selectedOwned.id;
                      void act(async () => {
                        if (await onDeveloperRemoveLobbyPieces([pid])) {
                          showToast("기물 삭제 완료");
                        }
                      });
                    }}
                  >
                    선택 삭제 (DEV)
                  </button>
                )}
                {hint && <span className="hub-footer-hint">{hint}</span>}
              </>
            )}

            {activeRoomId === "enhance" && (
              <>
                {enhanceAnvilTarget && enhanceAnvilTarget.upgrades.length > 1 && enhanceAnvilTarget.upgrades.map((key) => (
                  <button
                    key={key}
                    type="button"
                    className="hub-chip-btn"
                    aria-pressed={effectiveEnhanceUpgrade === key}
                    disabled={locked}
                    onClick={() => setEnhanceUpgradeKey(key)}
                  >
                    → {specs.get(key)?.name ?? key}
                  </button>
                ))}
                {enhanceReady ? (
                  <button
                    type="button"
                    className="hub-action hub-action-sm"
                    disabled={locked}
                    onClick={executeEnhanceSlam}
                  >
                    강화 타격
                  </button>
                ) : (
                  <span className="hub-footer-hint">
                    {hint ||
                      (hasProtectedOffering
                        ? "로얄 기물은 제물로 사용할 수 없습니다"
                        : enhanceAnvilEntity && !enhanceAnvilTarget?.canEnhance
                          ? "강화할 수 없는 기물입니다"
                          : "모루에 대상, 양옆 제단에 제물 2기를 올리세요")}
                  </span>
                )}
              </>
            )}

            {activeRoomId === "sacrifice" && (
              <>
                {sacrificeReady && sacrificePiece ? (
                  <button
                    type="button"
                    className="hub-action hub-action-sm"
                    disabled={locked}
                    onClick={executeSacrificeSlam}
                  >
                    희생 타격 (+{sacrificePiece.refund.toLocaleString()} C)
                  </button>
                ) : (
                  <span className="hub-footer-hint">
                    {hint ||
                      (sacrificeProtected
                        ? "로얄 기물은 희생할 수 없습니다 (계승 방에서 로얄을 이전하세요)"
                        : "희생할 기물을 제단 위에 올리세요")}
                  </span>
                )}
              </>
            )}

            {activeRoomId === "succession" && (
              <>
                {currentRoyalPiece && (
                  <span className="hub-footer-pill is-gold">현재 로얄 · {currentRoyalPiece.name}</span>
                )}
                {successionReady && successionPiece ? (
                  <button
                    type="button"
                    className="hub-action hub-action-sm"
                    disabled={locked}
                    onClick={executeSuccessionSlam}
                  >
                    로얄 계승 ({successionPiece.name})
                  </button>
                ) : (
                  <span className="hub-footer-hint">
                    {hint ||
                      (successionAlreadyRoyal
                        ? "이미 로얄 판정을 가진 기물입니다"
                        : "로얄 판정을 넘겨받을 기물을 계승 제단 위에 올리세요")}
                  </span>
                )}
              </>
            )}

            {activeRoomId === "draw" && snapshot && (
              <>
                <span className="hub-footer-pill is-gold">{snapshot.next_draw_price.toLocaleString()} C</span>
                <span className="hub-footer-pill">뽑기 {snapshot.draw_count}회</span>
                {hint && <span className="hub-footer-hint">{hint}</span>}
              </>
            )}

            {activeRoomId === "workshop" && (
              <>
                <span className="hub-footer-pill is-accent">
                  {workshopMode === "craftable" ? `제작 가능 ${workshopFiltered.length}` : `전체 레시피 ${workshopFiltered.length}`}
                </span>
                {workshopMaxPage > 0 && (
                  <span className="hub-footer-pill">{currentWorkshopPage + 1}/{workshopMaxPage + 1}</span>
                )}
                <button
                  type="button"
                  className="hub-chip-btn"
                  disabled={locked}
                  onClick={() => setWorkshopSearchOpen(true)}
                >
                  검색
                </button>
                {hint && <span className="hub-footer-hint">{hint}</span>}
              </>
            )}
          </div>
        </footer>
      </main>

      {workshopSearchOpen && snapshot && (
        <HubDialog title="제작 기물 검색" onClose={() => setWorkshopSearchOpen(false)}>
          <div className="hub-search-dialog">
            <div className="hub-search-controls">
              <input
                type="search"
                aria-label="제작 기물 이름 검색"
                placeholder="기물 이름 또는 키 검색..."
                value={workshopSearchQuery}
                autoFocus
                onChange={(event) => setWorkshopSearchQuery(event.target.value)}
              />
              <button
                type="button"
                className="hub-chip-btn"
                aria-pressed={workshopSearchScope === "all"}
                onClick={() => setWorkshopSearchScope("all")}
              >
                전체
              </button>
              <button
                type="button"
                className="hub-chip-btn"
                aria-pressed={workshopSearchScope === "craftable"}
                onClick={() => setWorkshopSearchScope("craftable")}
              >
                제작 가능
              </button>
            </div>
            <ul className="hub-search-dialog-list">
              {workshopSearchResults.map((entry) => {
                const spec = specs.get(entry.key);
                const craftable = entry.unlocked && entry.cost != null && entry.cost <= snapshot.meta_currency;
                return (
                  <li key={entry.key}>
                    <button
                      type="button"
                      className="hub-search-row"
                      onClick={() => handleWorkshopSearchJump(entry)}
                    >
                      <PieceImage pieceKey={entry.key} owner={0} name={spec?.name ?? entry.key} />
                      <span className="hub-search-name">{spec?.name ?? entry.key}</span>
                      <span className="hub-search-meta">
                        {entry.cost != null ? `${entry.cost.toLocaleString()} C` : "제작 제외"}
                        {!entry.unlocked && entry.required != null ? ` · 잠김 ${entry.count}/${entry.required}` : ""}
                      </span>
                    </button>
                    {craftable && (
                      <button
                        type="button"
                        className="hub-chip-btn"
                        disabled={locked}
                        onClick={() => {
                          setWorkshopSearchOpen(false);
                          void act(async () => {
                            pendingSpawnRef.current = { roomId: "workshop", preferred: WORKSHOP_SPAWN_SLOTS };
                            try {
                              const newId = await onCraft(entry.key);
                              if (newId !== null) {
                                showToast(`제작 완료 · ${spec?.name ?? entry.key}`);
                              }
                            } finally {
                              window.setTimeout(() => { pendingSpawnRef.current = null; }, 0);
                            }
                          });
                        }}
                      >
                        제작
                      </button>
                    )}
                  </li>
                );
              })}
              {workshopSearchResults.length === 0 && (
                <li className="hub-search-empty">일치하는 기물이 없습니다.</li>
              )}
            </ul>
          </div>
        </HubDialog>
      )}

      {devAddOpen && developerMode && (
        <HubDialog title="인벤토리 기물 추가 (DEV)" onClose={() => setDevAddOpen(false)}>
          <div className="hub-search-dialog">
            <div className="hub-search-controls">
              <input
                type="search"
                aria-label="추가할 기물 이름 검색"
                placeholder="기물 이름 또는 키 검색..."
                value={devAddQuery}
                autoFocus
                onChange={(event) => setDevAddQuery(event.target.value)}
              />
            </div>
            <ul className="hub-search-dialog-list">
              {devAddResults.map((piece) => (
                <li key={piece.key}>
                  <button
                    type="button"
                    className="hub-search-row"
                    disabled={locked}
                    onClick={() => handleDeveloperAddLobbyPiece(piece.key)}
                  >
                    <PieceImage pieceKey={piece.key} owner={0} name={piece.name} />
                    <span className="hub-search-name">{piece.name}</span>
                    <span className="hub-search-meta">{piece.key}</span>
                  </button>
                </li>
              ))}
              {devAddResults.length === 0 && (
                <li className="hub-search-empty">일치하는 기물이 없습니다.</li>
              )}
            </ul>
          </div>
        </HubDialog>
      )}

      {inspection && (
        <PieceInspectionScreen
          piece={inspection.piece}
          compendiumPieces={compendiumPieces}
          sourceRect={inspection.rect}
          onClosed={() => setInspection(null)}
          getSourceRect={() => (inspection.source.querySelector(".piece-image") ?? inspection.source).getBoundingClientRect()}
        />
      )}
    </>
  );
}
