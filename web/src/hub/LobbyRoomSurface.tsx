import { useEffect, useMemo, useRef, useState, type CSSProperties, type MouseEvent as ReactMouseEvent, type RefObject } from "react";
import { BoardFrame, BoardSquare, ChessBoard, squareNameAt } from "../board/ChessBoard";
import { useInspectionShortcut } from "../board/useInspectionShortcut";
import { PieceImage } from "../PieceImage";
import { lobby_movement_preview } from "../wasm/chesslayer_web";
import { HubPropSvg, type PropArtKind } from "./HubPropsSvg";
import { useLobbyDrag } from "./useLobbyDrag";
import {
  directionDelta,
  isFormationZoneCoord,
  isInventoryStorageCoord,
  roomCellIndex,
  roomCoordsFromCell,
  type Direction,
  type RoomCoord,
  type RoomDoor,
  type RoomObject,
  type RoomSpec,
} from "./hubRooms";
import type { LobbyEntityKind } from "./lobbyWorldStore";

type LobbyMovementResult = {
  moves: number[];
  captures: number[];
};

const STRIKE_DURATION_MS = 220;

export type LobbyActor = {
  id: string;
  entityKind: LobbyEntityKind;
  lobbyId?: number;
  kind: number;
  pieceKey: string;
  name: string;
  pos: RoomCoord;
  isKing?: boolean;
  royal?: boolean;
  bound?: boolean;
  badge?: string;
  badgeTone?: "default" | "target" | "carry";
  dimmed?: boolean;
  carried?: { pieceKey: string; name: string } | null;
};

export type RitualSlotTile = {
  kind: "anvil" | "offering" | "sacrifice" | "succession";
  label: string;
  art: PropArtKind;
  ready?: boolean;
  slamming?: boolean;
};

export type WorkshopSilhouetteTile = {
  cell: number;
  key: string;
  name: string;
  cost: number | null;
  unlocked: boolean;
  craftable: boolean;
  count: number;
  required: number | null;
  crafting?: boolean;
};

type StrikeState = {
  targetCell: number;
  dxPercent: number;
  dyPercent: number;
};

export type LobbyThrowMotion = {
  key: number;
  passengerId: string;
  pieceKey: string;
  name: string;
  from: RoomCoord;
  to: RoomCoord;
};

export type LobbyDrawPopMotion = {
  key: number;
  entityId: string;
  pieceKey: string;
  name: string;
  from: RoomCoord;
  to: RoomCoord;
};

export type LobbyRoomSurfaceProps = {
  room: RoomSpec;
  boardRef: RefObject<HTMLDivElement | null>;
  actors: LobbyActor[];
  selectedActorId: string | null;
  locked: boolean;
  objects?: RoomObject[];
  ritualSlots?: ReadonlyMap<number, RitualSlotTile>;
  silhouettes?: ReadonlyMap<number, WorkshopSilhouetteTile>;
  zoneClasses?: (file: number, rank: number) => string;
  bookOpeningCell?: number | null;
  snappedCell?: number | null;
  teleportingCell?: number | null;
  throwMotion?: LobbyThrowMotion | null;
  drawPopMotion?: LobbyDrawPopMotion | null;
  hasActiveCarry?: boolean;
  dropMode?: boolean;
  onSelectActor: (actorId: string | null) => void;
  onMoveActor: (actorId: string, next: RoomCoord) => void;
  onEnterDoor: (door: RoomDoor, actor: LobbyActor) => void;
  onCameraEnterDoor: (door: RoomDoor) => void;
  onStrikeObject: (object: RoomObject, actor?: LobbyActor) => void;
  onStrikeSilhouette?: (tile: WorkshopSilhouetteTile, actor: LobbyActor) => void;
  onActivateRitual?: (cell: number) => void;
  onInspectActor?: (actor: LobbyActor, source: HTMLElement) => void;
  onPickUpActor?: (targetActor: LobbyActor) => void;
  onDropAtCoord?: (coord: RoomCoord) => void;
  onEnterDropMode?: (actor: LobbyActor) => void;
  onCancelDropMode?: () => void;
  onContextMenuActor?: (actor: LobbyActor, event: ReactMouseEvent<HTMLButtonElement>) => void;
  onDoubleClickObject?: (object: RoomObject) => void;
  onDoubleClickSilhouette?: (tile: WorkshopSilhouetteTile) => void;
  onHoverCell?: (cell: number | null) => void;
  onHint?: (message: string) => void;
  onAdjacentCellsChange?: (cells: number[]) => void;
};

function prefersReducedMotion(): boolean {
  return typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function doorArrowSymbol(dir: Direction): string {
  switch (dir) {
    case "north":
      return "▲";
    case "south":
      return "▼";
    case "east":
      return "▶";
    case "west":
      return "◀";
  }
}

export function LobbyRoomSurface({
  room,
  boardRef,
  actors,
  selectedActorId,
  locked,
  objects = [],
  ritualSlots,
  silhouettes,
  zoneClasses,
  bookOpeningCell = null,
  snappedCell = null,
  teleportingCell = null,
  throwMotion = null,
  drawPopMotion = null,
  hasActiveCarry = false,
  dropMode = false,
  onSelectActor,
  onMoveActor,
  onEnterDoor,
  onCameraEnterDoor,
  onStrikeObject,
  onStrikeSilhouette,
  onActivateRitual,
  onInspectActor,
  onPickUpActor,
  onDropAtCoord,
  onEnterDropMode,
  onCancelDropMode,
  onContextMenuActor,
  onDoubleClickObject,
  onDoubleClickSilhouette,
  onHoverCell,
  onHint,
  onAdjacentCellsChange,
}: LobbyRoomSurfaceProps) {
  const [strike, setStrike] = useState<StrikeState | null>(null);
  const strikeTimer = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (strikeTimer.current !== null) window.clearTimeout(strikeTimer.current);
    };
  }, []);

  const selectedActor = useMemo(
    () => actors.find((a) => a.id === selectedActorId) ?? null,
    [actors, selectedActorId],
  );

  useInspectionShortcut("lobby-actor", (source) => {
    if (locked || !onInspectActor) return;
    const cell = Number(source.dataset.cell);
    const actor = actors.find((a) => roomCellIndex(a.pos.file, a.pos.rank, room.width) === cell);
    if (actor) onInspectActor(actor, source);
  });

  const doorByCell = useMemo(() => {
    const map = new Map<number, RoomDoor>();
    for (const door of room.doors) {
      map.set(roomCellIndex(door.file, door.rank, room.width), door);
    }
    return map;
  }, [room]);

  const objectByCell = useMemo(() => {
    const map = new Map<number, RoomObject>();
    for (const obj of objects) {
      map.set(roomCellIndex(obj.file, obj.rank, room.width), obj);
    }
    return map;
  }, [objects, room.width]);

  const propByCell = useMemo(() => {
    const map = new Map<number, RoomSpec["props"][number]>();
    for (const prop of room.props) {
      map.set(roomCellIndex(prop.file, prop.rank, room.width), prop);
    }
    return map;
  }, [room]);

  const actorByCell = useMemo(() => {
    const map = new Map<number, LobbyActor>();
    for (const actor of actors) {
      map.set(roomCellIndex(actor.pos.file, actor.pos.rank, room.width), actor);
    }
    return map;
  }, [actors, room.width]);

  const targetsJson = useMemo(() => {
    const coords: [number, number][] = [];
    const seen = new Set<number>();
    const add = (file: number, rank: number) => {
      const cell = roomCellIndex(file, rank, room.width);
      if (seen.has(cell)) return;
      if (selectedActor && selectedActor.pos.file === file && selectedActor.pos.rank === rank) return;
      seen.add(cell);
      coords.push([file, rank]);
    };
    for (const obj of objects) add(obj.file, obj.rank);
    for (const prop of room.props) add(prop.file, prop.rank);
    if (silhouettes) {
      for (const cell of silhouettes.keys()) {
        const c = roomCoordsFromCell(cell, room.width);
        add(c.file, c.rank);
      }
    }
    for (const actor of actors) {
      if (actor.id !== selectedActor?.id) {
        add(actor.pos.file, actor.pos.rank);
      }
    }
    return JSON.stringify(coords);
  }, [objects, room.props, room.width, silhouettes, actors, selectedActor]);

  const candidates = useMemo<LobbyMovementResult>(() => {
    if (!selectedActor) return { moves: [], captures: [] };
    try {
      const raw = lobby_movement_preview(
        selectedActor.kind,
        room.width,
        room.height,
        selectedActor.pos.file,
        selectedActor.pos.rank,
        targetsJson,
      );
      return JSON.parse(raw) as LobbyMovementResult;
    } catch {
      return { moves: [], captures: [] };
    }
  }, [selectedActor, room.width, room.height, targetsJson]);

  // Union authentic Rust chess moves with 1-step orthogonal walking so Pawns/Bishops
  // can never be permanently trapped in a corner or wrong color parity against doors/altars.
  const moveSet = useMemo(() => {
    const set = new Set(candidates.moves);
    if (selectedActor) {
      for (const [df, dr] of [
        [0, -1],
        [1, 0],
        [0, 1],
        [-1, 0],
      ]) {
        const nf = selectedActor.pos.file + df;
        const nr = selectedActor.pos.rank + dr;
        if (nf < 0 || nf >= room.width || nr < 0 || nr >= room.height) continue;
        const c = roomCellIndex(nf, nr, room.width);
        if (
          !objectByCell.has(c) &&
          !propByCell.has(c) &&
          !silhouettes?.has(c) &&
          !actorByCell.has(c)
        ) {
          set.add(c);
        }
      }
    }
    return set;
  }, [candidates.moves, selectedActor, room.width, room.height, objectByCell, propByCell, silhouettes, actorByCell]);

  const captureSet = useMemo(() => {
    const filtered = new Set<number>();
    for (const cell of candidates.captures) {
      if (objectByCell.has(cell)) {
        filtered.add(cell);
      } else if (silhouettes?.get(cell)?.craftable) {
        filtered.add(cell);
      } else if (ritualSlots?.get(cell)?.ready) {
        filtered.add(cell);
      }
    }
    // Also allow adjacent orthogonal strike on interactive objects/silhouettes/ready rituals
    if (selectedActor) {
      for (const [df, dr] of [
        [0, -1],
        [1, 0],
        [0, 1],
        [-1, 0],
      ]) {
        const nf = selectedActor.pos.file + df;
        const nr = selectedActor.pos.rank + dr;
        if (nf < 0 || nf >= room.width || nr < 0 || nr >= room.height) continue;
        const c = roomCellIndex(nf, nr, room.width);
        if (objectByCell.has(c) || silhouettes?.get(c)?.craftable || ritualSlots?.get(c)?.ready) {
          filtered.add(c);
        }
      }
    }
    return filtered;
  }, [candidates.captures, objectByCell, silhouettes, ritualSlots, selectedActor, room.width, room.height]);

  const carrySet = useMemo(() => {
    const allowed = new Set<number>();
    if (!selectedActor || hasActiveCarry || dropMode) return allowed;
    for (const cell of candidates.captures) {
      const other = actorByCell.get(cell);
      if (other && other.id !== selectedActor.id && !ritualSlots?.get(cell)?.ready) {
        allowed.add(cell);
      }
    }
    return allowed;
  }, [selectedActor, hasActiveCarry, dropMode, candidates.captures, actorByCell, ritualSlots]);

  useEffect(() => {
    if (!onAdjacentCellsChange) return;
    if (!selectedActor) {
      onAdjacentCellsChange([]);
      return;
    }
    const adj: number[] = [];
    for (let dr = -1; dr <= 1; dr++) {
      for (let df = -1; df <= 1; df++) {
        if (dr === 0 && df === 0) continue;
        const nf = selectedActor.pos.file + df;
        const nr = selectedActor.pos.rank + dr;
        if (nf >= 0 && nf < room.width && nr >= 0 && nr < room.height) {
          adj.push(roomCellIndex(nf, nr, room.width));
        }
      }
    }
    onAdjacentCellsChange(adj);
  }, [selectedActor, room.width, room.height, onAdjacentCellsChange]);

  const busy = locked || strike !== null;

  const { drag, overlay: dragOverlay, startActorDrag } = useLobbyDrag({
    room,
    boardRef,
    locked: busy,
    dropMode,
    doorByCell,
    objectByCell,
    propByCell,
    silhouettes,
    actorByCell,
    onSelectActor,
    onMoveActor,
    onEnterDoor,
    onHint,
  });

  function performStrike(targetCell: number, targetCoord: RoomCoord, onDone: () => void) {
    if (!selectedActor || prefersReducedMotion()) {
      onDone();
      return;
    }
    const dxPercent = (targetCoord.file - selectedActor.pos.file) * 72;
    const dyPercent = (targetCoord.rank - selectedActor.pos.rank) * 72;
    setStrike({ targetCell, dxPercent, dyPercent });
    strikeTimer.current = window.setTimeout(() => {
      strikeTimer.current = null;
      setStrike(null);
      onDone();
    }, STRIKE_DURATION_MS);
  }

  function stepSelectedActor(coord: RoomCoord) {
    if (busy || !selectedActor) return;
    if (coord.file < 0 || coord.file >= room.width || coord.rank < 0 || coord.rank >= room.height) return;
    const cell = roomCellIndex(coord.file, coord.rank, room.width);
    const door = doorByCell.get(cell);
    const obj = objectByCell.get(cell);
    const sil = silhouettes?.get(cell);
    const ritual = ritualSlots?.get(cell);
    const otherActor = actorByCell.get(cell);

    if (obj && captureSet.has(cell)) {
      performStrike(cell, coord, () => onStrikeObject(obj, selectedActor));
      return;
    }
    if (sil && sil.craftable && captureSet.has(cell) && onStrikeSilhouette) {
      performStrike(cell, coord, () => onStrikeSilhouette(sil, selectedActor));
      return;
    }
    if (ritual?.ready && otherActor && onActivateRitual) {
      performStrike(cell, coord, () => onActivateRitual(cell));
      return;
    }
    if (otherActor) {
      if (carrySet.has(cell) && onPickUpActor) {
        onHint?.("");
        onPickUpActor(otherActor);
        return;
      }
      onSelectActor(otherActor.id);
      return;
    }
    if (door && moveSet.has(cell)) {
      onHint?.("");
      onEnterDoor(door, selectedActor);
      return;
    }
    if (moveSet.has(cell)) {
      onHint?.("");
      onMoveActor(selectedActor.id, coord);
    }
  }

  const stepRef = useRef(stepSelectedActor);
  stepRef.current = stepSelectedActor;
  const actorRef = useRef(selectedActor);
  actorRef.current = selectedActor;
  const busyRef = useRef(busy);
  busyRef.current = busy;

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (busyRef.current || !actorRef.current || event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey) {
        return;
      }
      const target = event.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT" || target.isContentEditable)) {
        return;
      }
      if (document.querySelector(".piece-inspection-screen")) return;
      let dir: Direction | null = null;
      switch (event.key) {
        case "ArrowUp":
        case "w":
        case "W":
          dir = "north";
          break;
        case "ArrowDown":
        case "s":
        case "S":
          dir = "south";
          break;
        case "ArrowLeft":
        case "a":
        case "A":
          dir = "west";
          break;
        case "ArrowRight":
        case "d":
        case "D":
          dir = "east";
          break;
        default:
          return;
      }
      event.preventDefault();
      const delta = directionDelta(dir);
      stepRef.current({
        file: actorRef.current.pos.file + delta.file,
        rank: actorRef.current.pos.rank + delta.rank,
      });
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  function handleSquareClick(cell: number) {
    if (busy) return;
    const coord = roomCoordsFromCell(cell, room.width);
    const door = doorByCell.get(cell);
    const obj = objectByCell.get(cell);
    const prop = propByCell.get(cell);
    const sil = silhouettes?.get(cell);
    const ritual = ritualSlots?.get(cell);
    const actor = actorByCell.get(cell);

    // 0. Drop mode: place carried passenger on any walkable unoccupied square
    if (dropMode && onDropAtCoord) {
      if (!door && !obj && !prop && !sil && !actor) {
        onHint?.("");
        onDropAtCoord(coord);
        return;
      }
      if (onCancelDropMode) {
        onCancelDropMode();
      } else {
        onSelectActor(null);
      }
      onHint?.("");
      return;
    }

    // 1. Actor on a square
    if (actor) {
      // If ritual is ready and player clicks the ready ritual's piece -> INSTANT SLAM (zero double-confirm!)
      if (ritual?.ready && onActivateRitual) {
        if (actor.id === selectedActorId) {
          onActivateRitual(cell);
          return;
        }
        if (selectedActor && captureSet.has(cell)) {
          performStrike(cell, coord, () => onActivateRitual(cell));
          return;
        }
        onActivateRitual(cell);
        return;
      }
      // Clicking the already-selected actor deselects it (lets player enter doors camera-only)
      if (actor.id === selectedActorId) {
        onSelectActor(null);
        return;
      }
      if (selectedActor && carrySet.has(cell) && onPickUpActor) {
        onHint?.("");
        onPickUpActor(actor);
        return;
      }
      onHint?.("");
      onSelectActor(actor.id);
      return;
    }

    // 2. Workshop silhouette tile
    if (sil) {
      if (selectedActor && sil.craftable && captureSet.has(cell) && onStrikeSilhouette) {
        performStrike(cell, coord, () => onStrikeSilhouette(sil, selectedActor));
      } else if (!sil.unlocked) {
        onHint?.(`${sil.name} · 잠긴 설계도입니다.`);
      } else if (!sil.craftable) {
        onHint?.(`${sil.name} · 재화가 부족합니다.`);
      } else {
        onHint?.(`${sil.name} · 기물을 가까이 이동해 타격하세요.`);
      }
      return;
    }

    // 3. Interactive station object
    if (obj) {
      if (obj.directClick) {
        onHint?.("");
        onStrikeObject(obj, selectedActor ?? undefined);
        return;
      }
      if (selectedActor && captureSet.has(cell)) {
        performStrike(cell, coord, () => onStrikeObject(obj, selectedActor));
      } else {
        onHint?.(`${obj.label} · 기물을 가까이 이동해 타격하세요.`);
      }
      return;
    }

    // 4. Non-walkable prop -> deselect active actor cleanly
    if (prop) {
      if (selectedActor) {
        onSelectActor(null);
        onHint?.("");
      }
      return;
    }

    // 5. Door tile:
    //    - Selected actor can reach it -> move BOTH actor and camera through the door
    //    - Otherwise -> camera-only transition (never moves or clones any piece!)
    if (door) {
      onHint?.("");
      if (selectedActor && moveSet.has(cell)) {
        onEnterDoor(door, selectedActor);
      } else {
        onCameraEnterDoor(door);
      }
      return;
    }

    // 6. Legal move of selected actor
    if (selectedActor && moveSet.has(cell)) {
      onHint?.("");
      onMoveActor(selectedActor.id, coord);
      return;
    }

    // 7. Non-legal empty square -> deselect active actor cleanly
    if (selectedActor) {
      onSelectActor(null);
      onHint?.("");
    }
  }

  const boardAriaLabel = room.id === "main" ? "메인 로비 광장 보드" : `${room.title} 보드`;

  return (
    <>
    <BoardFrame
      showCoords={false}
      frameRef={boardRef}
      className={`lobby-board-shell theme-${room.theme}`}
    >
      <ChessBoard
        cols={room.width}
        rows={room.height}
        role="group"
        aria-label={boardAriaLabel}
        data-room-id={room.id}
        className={`lobby-chess-board theme-${room.theme}`}
        renderSquare={(cell) => {
          const coord = roomCoordsFromCell(cell, room.width);
          const sq = squareNameAt(cell, room.width, room.height);
          const door = doorByCell.get(cell);
          const obj = objectByCell.get(cell);
          const prop = propByCell.get(cell);
          const sil = silhouettes?.get(cell);
          const ritual = ritualSlots?.get(cell);
          const actor = actorByCell.get(cell);
          const isSelectedActor = actor !== undefined && actor.id === selectedActorId;
          const isDropTarget = dropMode && !door && !obj && !prop && !sil && !actor;
          const isCarryTarget = !dropMode && selectedActor !== null && carrySet.has(cell);
          const isMove = !dropMode && selectedActor !== null && moveSet.has(cell) && !actor;
          const isCapture = !dropMode && selectedActor !== null && captureSet.has(cell);
          const isStruck = strike?.targetCell === cell;
          const isDispensing =
            drawPopMotion !== null &&
            coord.file === drawPopMotion.from.file &&
            coord.rank === drawPopMotion.from.rank;
          const isBookOpen = bookOpeningCell === cell;
          const isSnapped = snappedCell === cell;
          const isTeleporting = teleportingCell === cell;
          const isDragHover = drag !== null && !drag.returning && drag.cell === cell;
          const isDragHoverValid = isDragHover && drag.valid;
          const isDragHoverInvalid = isDragHover && !drag.valid && cell !== drag.fromCell;

          const extraZone = zoneClasses?.(coord.file, coord.rank) ?? "";
          const inFormation = room.id === "expedition" && isFormationZoneCoord(coord.file, coord.rank);
          const inInvStorage = room.id === "inventory" && isInventoryStorageCoord(coord.file, coord.rank);

          const classNames = [
            "lobby-cell",
            extraZone,
            inFormation ? "zone-formation" : "",
            inFormation && coord.rank === 4 ? "zone-formation-top" : "",
            inFormation && coord.rank === 5 ? "zone-formation-bottom" : "",
            inFormation && coord.file === 0 ? "zone-formation-left" : "",
            inFormation && coord.file === 7 ? "zone-formation-right" : "",
            inInvStorage ? "zone-storage" : "",
            room.id === "inventory" && !inInvStorage ? "zone-corridor" : "",
            isSelectedActor ? "selected" : "",
            actor ? "has-actor" : "",
            isDropTarget ? "is-drop-target" : "",
            isCarryTarget ? "is-carry-target" : "",
            isMove ? "legal" : "",
            isCapture ? "targetable" : "",
            door ? `is-door is-door-${door.dir}` : "",
            obj ? `has-object${obj.directClick ? " is-direct-click" : ""}` : "",
            prop ? "has-prop" : "",
            ritual ? `has-ritual ritual-${ritual.kind} ${ritual.ready ? "is-ritual-ready" : ""} ${ritual.slamming ? "is-ritual-slamming" : ""}` : "",
            sil ? `has-silhouette ${sil.craftable ? "is-craftable" : "is-locked"} ${sil.crafting ? "is-crafting" : ""}` : "",
            isStruck ? "is-struck" : "",
            isDispensing ? "is-dispensing" : "",
            isBookOpen ? "is-book-opening" : "",
            isSnapped ? "is-snapped" : "",
            isTeleporting ? "is-teleporting" : "",
            isDragHoverValid ? "is-drag-over-valid" : "",
            isDragHoverInvalid ? "is-drag-over-invalid" : "",
          ]
            .filter(Boolean)
            .join(" ");

          const labelParts: string[] = [];
          if (actor) {
            labelParts.push(actor.name);
            if (actor.royal) labelParts.push("로얄");
            if (actor.bound) labelParts.push("귀속 기물");
          }
          if (ritual) {
            labelParts.push(ritual.label);
            if (ritual.ready) labelParts.push("타격 실행 가능");
          }
          if (door) labelParts.push(`${door.label} 문`);
          if (obj) labelParts.push(obj.label);
          if (sil) labelParts.push(`${sil.name} 실루엣`);
          if (isDropTarget) labelParts.push("내려놓기 가능");
          else if (isCarryTarget) labelParts.push("업기 가능");
          else if (isCapture) labelParts.push("타격 가능");
          else if (isMove && !door) labelParts.push("이동 가능");
          if (!labelParts.length) labelParts.push("빈칸");

          return (
            <BoardSquare
              cell={cell}
              cols={room.width}
              rows={room.height}
              className={classNames}
              data-lobby-square={sq}
              data-door-dir={door?.dir}
              data-door-to={door?.to}
              data-object-id={obj?.id}
              data-dispensing={isDispensing || undefined}
              data-prop-id={prop?.id}
              data-ritual-kind={ritual?.kind}
              data-ritual-ready={ritual?.ready || undefined}
              data-silhouette-key={sil?.key}
              data-actor-id={actor?.id}
              data-move={isMove || undefined}
              data-capture={isCapture || undefined}
              data-carry-target={isCarryTarget || undefined}
              data-drag-target={isDragHoverValid ? "valid" : isDragHoverInvalid ? "invalid" : undefined}
              data-inspect={actor ? "lobby-actor" : undefined}
              data-inspect-selected={isSelectedActor || undefined}
              aria-label={labelParts.join(" ")}
              aria-pressed={actor ? isSelectedActor : undefined}
              disabled={busy}
              onPointerDown={(event) => {
                if (actor && !busy && !dropMode) startActorDrag(event, actor, cell);
              }}
              onClick={() => handleSquareClick(cell)}
              onContextMenu={(event) => {
                if (actor && onContextMenuActor) {
                  event.preventDefault();
                  onContextMenuActor(actor, event);
                }
              }}
              onDoubleClick={() => {
                if (busy) return;
                if (actor && actor.carried && onEnterDropMode) {
                  onEnterDropMode(actor);
                  return;
                }
                if (obj && onDoubleClickObject) {
                  onDoubleClickObject(obj);
                } else if (sil && onDoubleClickSilhouette) {
                  onDoubleClickSilhouette(sil);
                }
              }}
              onMouseEnter={() => onHoverCell?.(cell)}
              onMouseLeave={() => onHoverCell?.(null)}
            >
              {door && (
                <span className={`lobby-door-mark dir-${door.dir}`} aria-hidden="true">
                  <span className="lobby-door-arrow">{doorArrowSymbol(door.dir)}</span>
                  <span className="lobby-door-label">{door.label}</span>
                </span>
              )}

              {ritual && (
                <span className="lobby-ritual-pad" aria-hidden="true">
                  <HubPropSvg kind={ritual.art} />
                  {!actor && <span className="lobby-ritual-label">{ritual.label}</span>}
                </span>
              )}

              {prop && (
                <span className="lobby-prop-wrap" aria-hidden="true">
                  <HubPropSvg kind={prop.art} />
                </span>
              )}

              {obj && (
                <span className="lobby-object-wrap" aria-hidden="true">
                  <HubPropSvg kind={obj.art} />
                  <span className="lobby-object-tag">{obj.label}</span>
                </span>
              )}

              {sil && (
                <span className={`lobby-silhouette-wrap ${sil.crafting ? "is-crafting" : ""}`} aria-hidden="true">
                  <PieceImage pieceKey={sil.key} name={sil.name} />
                </span>
              )}

              {isMove && !door && <span className="move-dot" aria-hidden="true" />}
              {isCapture && <span className="capture-dot lobby-capture-dot" aria-hidden="true" />}
              {isCarryTarget && <span className="capture-dot lobby-capture-dot is-carry-dot" aria-hidden="true" />}
            </BoardSquare>
          );
        }}
        pieces={
          <div className="piece-layer" aria-hidden="true">
            {actors.map((actor) => {
              const cell = roomCellIndex(actor.pos.file, actor.pos.rank, room.width);
              const isStriking = strike !== null && actor.id === selectedActorId;
              const isThrowHidden = throwMotion !== null && actor.id === throwMotion.passengerId;
              const isPopHidden = drawPopMotion !== null && actor.id === drawPopMotion.entityId;
              const isDragging = drag !== null && !drag.returning && drag.actor.id === actor.id;
              const style: CSSProperties = {
                left: `${(actor.pos.file / room.width) * 100}%`,
                top: `${(actor.pos.rank / room.height) * 100}%`,
                width: `${100 / room.width}%`,
                height: `${100 / room.height}%`,
                ...(isStriking
                  ? {
                      ["--strike-dx" as string]: `${strike.dxPercent}%`,
                      ["--strike-dy" as string]: `${strike.dyPercent}%`,
                    }
                  : undefined),
              };
              const sq = squareNameAt(cell, room.width, room.height);
              return (
                <span
                  key={actor.id}
                  className={`piece owner-0 lobby-actor-piece ${actor.royal ? "royal-piece" : ""} ${actor.dimmed ? "is-dimmed" : ""} ${isStriking ? "is-striking" : ""} ${isThrowHidden ? "is-throw-hidden" : ""} ${isPopHidden ? "is-pop-hidden" : ""} ${isDragging ? "is-dragging" : ""}`}
                  style={style}
                  data-actor-id={actor.id}
                  data-entity-kind={actor.entityKind}
                  data-piece-key={actor.pieceKey}
                  data-actor-square={sq}
                  data-royal={actor.royal ? "true" : undefined}
                  data-bound={actor.bound ? "true" : undefined}
                  data-king-square={actor.royal ? sq : undefined}
                >
                  <PieceImage pieceKey={actor.pieceKey} owner={0} name={actor.name} />
                  {actor.carried && (
                    <span className="lobby-carried-mini" title={`업고 있음: ${actor.carried.name}`}>
                      <PieceImage pieceKey={actor.carried.pieceKey} owner={0} name={actor.carried.name} />
                    </span>
                  )}
                  {actor.bound && (
                    <span className="bound-mark" title="귀속 기물 · 원정에서 돌아와도 소모되지 않습니다">
                      귀속
                    </span>
                  )}
                  {actor.royal && <span className="royal-mark">★</span>}
                  {actor.badge && (
                    <b className={`lobby-actor-badge tone-${actor.badgeTone ?? "default"}`}>
                      {actor.badge}
                    </b>
                  )}
                </span>
              );
            })}
            {throwMotion && (() => {
              const df = throwMotion.to.file - throwMotion.from.file;
              const dr = throwMotion.to.rank - throwMotion.from.rank;
              const dist = Math.hypot(df, dr);
              const ux = dist > 0 ? df / dist : 0;
              const uy = dist > 0 ? dr / dist : -1;
              const throwStyle: CSSProperties = {
                left: `${(throwMotion.from.file / room.width) * 100}%`,
                top: `${(throwMotion.from.rank / room.height) * 100}%`,
                width: `${100 / room.width}%`,
                height: `${100 / room.height}%`,
                ["--throw-dx" as string]: `${df * 100}%`,
                ["--throw-dy" as string]: `${dr * 100}%`,
                ["--hand-back-x" as string]: `${(-ux * 18).toFixed(1)}%`,
                ["--hand-back-y" as string]: `${(-uy * 18).toFixed(1)}%`,
                ["--hand-push-x" as string]: `${(ux * 34).toFixed(1)}%`,
                ["--hand-push-y" as string]: `${(uy * 34).toFixed(1)}%`,
              };
              return (
                <span
                  key={throwMotion.key}
                  className="lobby-throw-fx"
                  style={throwStyle}
                  data-throw-piece={throwMotion.pieceKey}
                >
                  <span className="lobby-throw-hand" />
                  <span className="lobby-throw-track">
                    <span className="lobby-throw-shadow" />
                    <span className="lobby-throw-arc">
                      <PieceImage pieceKey={throwMotion.pieceKey} owner={0} name={throwMotion.name} />
                    </span>
                  </span>
                </span>
              );
            })()}
            {drawPopMotion && (() => {
              const df = drawPopMotion.to.file - drawPopMotion.from.file;
              const dr = drawPopMotion.to.rank - drawPopMotion.from.rank;
              const targetCell = roomCellIndex(drawPopMotion.to.file, drawPopMotion.to.rank, room.width);
              const targetSq = squareNameAt(targetCell, room.width, room.height);
              const popStyle: CSSProperties = {
                left: `${(drawPopMotion.from.file / room.width) * 100}%`,
                top: `${(drawPopMotion.from.rank / room.height) * 100}%`,
                width: `${100 / room.width}%`,
                height: `${100 / room.height}%`,
                ["--pop-dx" as string]: `${df * 100}%`,
                ["--pop-dy" as string]: `${dr * 100}%`,
              };
              return (
                <span
                  key={drawPopMotion.key}
                  className="lobby-draw-pop-fx"
                  style={popStyle}
                  data-draw-pop-piece={drawPopMotion.pieceKey}
                  data-draw-pop-target={targetSq}
                >
                  <span className="lobby-draw-pop-burst" />
                  <span className="lobby-draw-pop-track">
                    <span className="lobby-draw-pop-shadow" />
                    <span className="lobby-draw-pop-arc">
                      <PieceImage pieceKey={drawPopMotion.pieceKey} owner={0} name={drawPopMotion.name} />
                    </span>
                  </span>
                </span>
              );
            })()}
          </div>
        }
      />
    </BoardFrame>
    {dragOverlay}
    </>
  );
}
