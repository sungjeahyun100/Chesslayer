import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent, type RefObject } from "react";
import { createPortal } from "react-dom";
import { PieceImage } from "../PieceImage";
import { roomCellIndex, roomCoordsFromCell, type RoomCoord, type RoomDoor, type RoomObject, type RoomSpec } from "./hubRooms";
import type { LobbyActor, WorkshopSilhouetteTile } from "./LobbyRoomSurface";

const DRAG_THRESHOLD_PX = 6;

type PendingLobbyDrag = {
  actor: LobbyActor;
  fromCell: number;
  pointerId: number;
  startX: number;
  startY: number;
  rect: DOMRect;
  active: boolean;
};

export type LobbyDragState = {
  actor: LobbyActor;
  fromCell: number;
  x: number;
  y: number;
  offsetX: number;
  offsetY: number;
  width: number;
  height: number;
  cell: number | null;
  valid: boolean;
  returning?: boolean;
};

export function hitTestRoomCell(
  boardEl: HTMLDivElement | null,
  clientX: number,
  clientY: number,
  cols: number,
  rows: number,
): number | null {
  const surface = boardEl?.querySelector<HTMLElement>(".board");
  if (!surface) return null;
  const rect = surface.getBoundingClientRect();
  const left = rect.left + surface.clientLeft;
  const top = rect.top + surface.clientTop;
  const width = surface.clientWidth;
  const height = surface.clientHeight;
  if (width <= 0 || height <= 0) return null;
  const file = Math.floor(((clientX - left) / width) * cols);
  const rank = Math.floor(((clientY - top) / height) * rows);
  if (file < 0 || file >= cols || rank < 0 || rank >= rows) return null;
  return roomCellIndex(file, rank, cols);
}

function prefersReducedMotion(): boolean {
  return typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function useLobbyDrag({
  room,
  boardRef,
  locked,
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
}: {
  room: RoomSpec;
  boardRef: RefObject<HTMLDivElement | null>;
  locked: boolean;
  dropMode: boolean;
  doorByCell: ReadonlyMap<number, RoomDoor>;
  objectByCell: ReadonlyMap<number, RoomObject>;
  propByCell: ReadonlyMap<number, RoomSpec["props"][number]>;
  silhouettes?: ReadonlyMap<number, WorkshopSilhouetteTile>;
  actorByCell: ReadonlyMap<number, LobbyActor>;
  onSelectActor: (actorId: string | null) => void;
  onMoveActor: (actorId: string, next: RoomCoord) => void;
  onEnterDoor: (door: RoomDoor, actor: LobbyActor) => void;
  onHint?: (message: string) => void;
}) {
  const [drag, setDrag] = useState<LobbyDragState | null>(null);
  const pendingRef = useRef<PendingLobbyDrag | null>(null);
  const returnTimerRef = useRef<number | null>(null);
  const suppressClickRef = useRef(false);
  const cancelledPointerRef = useRef<number | null>(null);

  const isValidDropCell = (_actor: LobbyActor, fromCell: number, cell: number | null): boolean => {
    if (cell === null || cell === fromCell) return false;
    if (doorByCell.has(cell)) return true;
    if (objectByCell.has(cell) || propByCell.has(cell) || silhouettes?.has(cell) || actorByCell.has(cell)) {
      return false;
    }
    return true;
  };

  const latestRef = useRef({
    room,
    locked,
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
    isValidDropCell,
  });
  latestRef.current = {
    room,
    locked,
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
    isValidDropCell,
  };

  function cancel(animate = false) {
    const prior = pendingRef.current;
    pendingRef.current = null;
    if (returnTimerRef.current !== null) {
      window.clearTimeout(returnTimerRef.current);
      returnTimerRef.current = null;
    }
    if (animate && prior?.active && !prefersReducedMotion()) {
      setDrag((current) =>
        current
          ? {
              ...current,
              returning: true,
              x: prior.rect.left + current.offsetX,
              y: prior.rect.top + current.offsetY,
              cell: null,
              valid: false,
            }
          : null,
      );
      returnTimerRef.current = window.setTimeout(() => {
        returnTimerRef.current = null;
        setDrag(null);
      }, 210);
    } else {
      setDrag(null);
    }
  }

  function startActorDrag(event: ReactPointerEvent<HTMLElement>, actor: LobbyActor, fromCell: number) {
    if (event.button !== 0 || latestRef.current.locked || latestRef.current.dropMode || pendingRef.current) {
      return;
    }
    cancelledPointerRef.current = null;
    const rect = event.currentTarget.getBoundingClientRect();
    pendingRef.current = {
      actor,
      fromCell,
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      rect,
      active: false,
    };
  }

  useEffect(() => {
    const onPointerMove = (event: globalThis.PointerEvent) => {
      const candidate = pendingRef.current;
      if (!candidate || event.pointerId !== candidate.pointerId) return;
      if (!candidate.active) {
        if (Math.hypot(event.clientX - candidate.startX, event.clientY - candidate.startY) < DRAG_THRESHOLD_PX) {
          return;
        }
        candidate.active = true;
        latestRef.current.onSelectActor(candidate.actor.id);
      }
      event.preventDefault();
      const { room: curRoom, isValidDropCell: checkValid } = latestRef.current;
      const cell = hitTestRoomCell(boardRef.current, event.clientX, event.clientY, curRoom.width, curRoom.height);
      setDrag({
        actor: candidate.actor,
        fromCell: candidate.fromCell,
        x: event.clientX,
        y: event.clientY,
        offsetX: candidate.startX - candidate.rect.left,
        offsetY: candidate.startY - candidate.rect.top,
        width: candidate.rect.width,
        height: candidate.rect.height,
        cell,
        valid: checkValid(candidate.actor, candidate.fromCell, cell),
      });
    };

    const onPointerUp = (event: globalThis.PointerEvent) => {
      if (cancelledPointerRef.current === event.pointerId) {
        cancelledPointerRef.current = null;
        suppressClickRef.current = true;
        window.setTimeout(() => {
          suppressClickRef.current = false;
        }, 0);
        return;
      }
      const candidate = pendingRef.current;
      if (!candidate || event.pointerId !== candidate.pointerId) return;
      if (!candidate.active) {
        pendingRef.current = null;
        return;
      }
      suppressClickRef.current = true;
      window.setTimeout(() => {
        suppressClickRef.current = false;
      }, 0);

      const {
        room: curRoom,
        doorByCell: curDoors,
        isValidDropCell: checkValid,
        onEnterDoor: enterDoor,
        onMoveActor: moveActor,
        onHint: hint,
      } = latestRef.current;

      const cell = hitTestRoomCell(boardRef.current, event.clientX, event.clientY, curRoom.width, curRoom.height);
      if (cell !== null && cell !== candidate.fromCell) {
        const door = curDoors.get(cell);
        if (door) {
          cancel(false);
          hint?.("");
          enterDoor(door, candidate.actor);
          return;
        }
        const coord = roomCoordsFromCell(cell, curRoom.width);
        if (checkValid(candidate.actor, candidate.fromCell, cell)) {
          cancel(false);
          hint?.("");
          moveActor(candidate.actor.id, coord);
          return;
        }
      }
      cancel(true);
    };

    const onPointerCancel = (event: globalThis.PointerEvent) => {
      if (pendingRef.current?.pointerId === event.pointerId) {
        cancel(true);
      }
    };

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && pendingRef.current) {
        event.preventDefault();
        cancelledPointerRef.current = pendingRef.current.pointerId;
        cancel(true);
      }
    };

    const onClick = (event: MouseEvent) => {
      if (!suppressClickRef.current && !pendingRef.current?.active) return;
      suppressClickRef.current = false;
      event.preventDefault();
      event.stopImmediatePropagation();
    };

    window.addEventListener("pointermove", onPointerMove, { passive: false });
    window.addEventListener("pointerup", onPointerUp);
    window.addEventListener("pointercancel", onPointerCancel);
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("click", onClick, true);
    return () => {
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerup", onPointerUp);
      window.removeEventListener("pointercancel", onPointerCancel);
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("click", onClick, true);
    };
  }, [boardRef]);

  useEffect(() => {
    cancel(false);
  }, [room.id, locked, dropMode]);

  useEffect(() => {
    return () => {
      if (returnTimerRef.current !== null) window.clearTimeout(returnTimerRef.current);
    };
  }, []);

  const overlay =
    drag &&
    createPortal(
      <div
        className={`board-drag-visual piece lobby-drag-ghost ${drag.valid ? "valid" : "invalid"} ${drag.returning ? "returning" : ""}`}
        style={{
          left: drag.x - drag.offsetX,
          top: drag.y - drag.offsetY,
          width: drag.width,
          height: drag.height,
        }}
        aria-hidden="true"
      >
        <PieceImage pieceKey={drag.actor.pieceKey} owner={0} name={drag.actor.name} />
        {drag.actor.carried && (
          <span className="lobby-carried-mini">
            <PieceImage pieceKey={drag.actor.carried.pieceKey} owner={0} name={drag.actor.carried.name} />
          </span>
        )}
      </div>,
      document.body,
    );

  return { drag, overlay, startActorDrag };
}
