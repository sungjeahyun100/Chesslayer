import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
} from "react";
import {
  BoardDragArrowOverlay,
  hitTestBoard,
  type BoardDragArrowTone,
} from "../board/boardDrag";
import { cellSquareName } from "../board/boardCoords";
import type { OwnedPieceView, ProfileSnapshot, StartingSlotView } from "../types";

const DRAG_THRESHOLD_PX = 6;
export const FORMATION_MIN_RANK = 6;
export const FORMATION_RANK_COUNT = 2;

type DragSource =
  | { kind: "join"; piece: OwnedPieceView }
  | { kind: "swap"; slot: StartingSlotView };

interface DragSession {
  source: DragSource;
  pieceKey: string;
  pieceName: string;
  pointerId: number;
  startX: number;
  startY: number;
  originX: number;
  originY: number;
  offsetX: number;
  offsetY: number;
  width: number;
  height: number;
  x: number;
  y: number;
  active: boolean;
  hoverCell: number | null;
  hoverCenter: { x: number; y: number } | null;
  returning: boolean;
}

export type PendingFormationAction =
  | {
      kind: "join";
      piece: OwnedPieceView;
      targetCell: number;
      originX: number;
      originY: number;
      targetCenter: { x: number; y: number };
    }
  | {
      kind: "swap";
      mode: "move" | "exchange";
      fromSlot: StartingSlotView;
      toCell: number;
      targetSlot: StartingSlotView | null;
      originX: number;
      originY: number;
      targetCenter: { x: number; y: number };
    };

function cellCenter(boardEl: HTMLDivElement | null, cell: number): { x: number; y: number } | null {
  const surface = boardEl?.querySelector<HTMLElement>(".board");
  if (!surface) return null;
  const rect = surface.getBoundingClientRect();
  const left = rect.left + surface.clientLeft;
  const top = rect.top + surface.clientTop;
  const width = surface.clientWidth;
  const height = surface.clientHeight;
  if (width <= 0 || height <= 0) return null;
  const file = cell % 8;
  const localRank = Math.floor(cell / 8) - FORMATION_MIN_RANK;
  if (localRank < 0 || localRank >= FORMATION_RANK_COUNT) return null;
  return {
    x: left + ((file + 0.5) / 8) * width,
    y: top + ((localRank + 0.5) / FORMATION_RANK_COUNT) * height,
  };
}

export function useFormationDrag({
  snapshot,
  boardRef,
  disabled = false,
  onUseJoinContract,
  onUsePositionSwap,
  onClearError,
  onHint,
  onApplied,
}: {
  snapshot: ProfileSnapshot | null;
  boardRef: RefObject<HTMLDivElement | null>;
  disabled?: boolean;
  onUseJoinContract: (ownedPieceId: number, cell: number) => Promise<boolean>;
  onUsePositionSwap: (fromCell: number, toCell: number) => Promise<boolean>;
  onClearError: () => void;
  onHint: (message: string) => void;
  onApplied: (cells: number[]) => void;
}) {
  const [drag, setDrag] = useState<DragSession | null>(null);
  const [pendingAction, setPendingAction] = useState<PendingFormationAction | null>(null);
  const [selectedJoinId, setSelectedJoinId] = useState<number | null>(null);
  const [selectedSwapCell, setSelectedSwapCell] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);

  const sessionRef = useRef<DragSession | null>(null);
  const returnTimerRef = useRef<number | null>(null);
  const committingRef = useRef(false);
  const didDragRef = useRef(false);

  const slotsByCell = useMemo(
    () => new Map((snapshot?.starting_position ?? []).map((slot) => [slot.cell, slot])),
    [snapshot?.starting_position],
  );
  const joinContracts = snapshot?.currencies.join_contracts ?? 0;
  const positionSwaps = snapshot?.currencies.position_swaps ?? 0;

  const latestRef = useRef({
    snapshot,
    slotsByCell,
    joinContracts,
    positionSwaps,
    disabled,
    busy,
    onHint,
  });
  latestRef.current = {
    snapshot,
    slotsByCell,
    joinContracts,
    positionSwaps,
    disabled,
    busy,
    onHint,
  };

  useEffect(() => {
    if (disabled) {
      sessionRef.current = null;
      setDrag(null);
      setPendingAction(null);
    }
  }, [disabled]);

  useEffect(() => {
    if (!snapshot) return;
    if (selectedJoinId !== null) {
      const piece = snapshot.inventory.find((item) => item.id === selectedJoinId);
      if (!piece || piece.deployed) {
        setSelectedJoinId(null);
      }
    }
    if (selectedSwapCell !== null && !slotsByCell.has(selectedSwapCell)) {
      setSelectedSwapCell(null);
    }
  }, [snapshot, selectedJoinId, selectedSwapCell, slotsByCell]);

  useEffect(() => {
    return () => {
      if (returnTimerRef.current !== null) window.clearTimeout(returnTimerRef.current);
    };
  }, []);

  const clearReturnTimer = () => {
    if (returnTimerRef.current !== null) {
      window.clearTimeout(returnTimerRef.current);
      returnTimerRef.current = null;
    }
  };

  const resetSelection = useCallback(() => {
    setPendingAction(null);
    setSelectedJoinId(null);
    setSelectedSwapCell(null);
    onClearError();
  }, [onClearError]);

  const consumeSuppressedClick = useCallback((): boolean => {
    if (!didDragRef.current) return false;
    didDragRef.current = false;
    return true;
  }, []);

  const startSession = useCallback(
    (
      event: ReactPointerEvent<HTMLElement>,
      source: DragSource,
      pieceKey: string,
      pieceName: string,
    ) => {
      if (event.button !== 0 || latestRef.current.disabled || latestRef.current.busy) return;
      if (sessionRef.current) return;
      clearReturnTimer();

      const iconEl = event.currentTarget.querySelector<HTMLElement>(".piece-image") ?? event.currentTarget;
      const rect = iconEl.getBoundingClientRect();
      const session: DragSession = {
        source,
        pieceKey,
        pieceName,
        pointerId: event.pointerId,
        startX: event.clientX,
        startY: event.clientY,
        originX: rect.left + rect.width / 2,
        originY: rect.top + rect.height / 2,
        offsetX: event.clientX - rect.left,
        offsetY: event.clientY - rect.top,
        width: Math.max(44, rect.width),
        height: Math.max(44, rect.height),
        x: event.clientX,
        y: event.clientY,
        active: false,
        hoverCell: null,
        hoverCenter: null,
        returning: false,
      };
      sessionRef.current = session;
    },
    [],
  );

  const startJoinDrag = useCallback(
    (event: ReactPointerEvent<HTMLElement>, piece: OwnedPieceView) => {
      if (event.button !== 0 || latestRef.current.disabled || latestRef.current.busy) return;
      if (piece.deployed) return;
      if (latestRef.current.joinContracts <= 0) return;
      startSession(event, { kind: "join", piece }, piece.key, piece.name);
    },
    [startSession],
  );

  const startSwapDrag = useCallback(
    (event: ReactPointerEvent<HTMLElement>, slot: StartingSlotView) => {
      if (event.button !== 0 || latestRef.current.disabled || latestRef.current.busy) return;
      if (latestRef.current.positionSwaps <= 0) return;
      startSession(event, { kind: "swap", slot }, slot.key, slot.name);
    },
    [startSession],
  );

  useEffect(() => {
    const onPointerMove = (event: globalThis.PointerEvent) => {
      const cur = sessionRef.current;
      if (!cur || cur.pointerId !== event.pointerId || cur.returning) return;
      if (!cur.active) {
        if (Math.hypot(event.clientX - cur.startX, event.clientY - cur.startY) < DRAG_THRESHOLD_PX) {
          return;
        }
        cur.active = true;
        onClearError();
        setPendingAction(null);
        setSelectedJoinId(null);
        setSelectedSwapCell(null);
      }
      event.preventDefault();
      const hit = hitTestBoard(boardRef.current, event.clientX, event.clientY, {
        minRank: FORMATION_MIN_RANK,
        rankCount: FORMATION_RANK_COUNT,
      });
      cur.x = event.clientX;
      cur.y = event.clientY;
      cur.hoverCell = hit.cell;
      cur.hoverCenter = hit.center;
      setDrag({ ...cur });
    };

    const finishReturn = (cur: DragSession) => {
      const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
      if (reducedMotion) {
        sessionRef.current = null;
        setDrag(null);
        return;
      }
      const returningSession: DragSession = {
        ...cur,
        returning: true,
        hoverCell: null,
        hoverCenter: null,
        x: cur.originX - cur.width / 2 + cur.offsetX,
        y: cur.originY - cur.height / 2 + cur.offsetY,
      };
      sessionRef.current = returningSession;
      setDrag(returningSession);
      returnTimerRef.current = window.setTimeout(() => {
        sessionRef.current = null;
        setDrag(null);
        returnTimerRef.current = null;
      }, 220);
    };

    const onPointerUp = (event: globalThis.PointerEvent) => {
      const cur = sessionRef.current;
      if (!cur || cur.pointerId !== event.pointerId || cur.returning) return;
      if (!cur.active) {
        sessionRef.current = null;
        return;
      }

      didDragRef.current = true;
      window.setTimeout(() => {
        didDragRef.current = false;
      }, 0);

      const hit = hitTestBoard(boardRef.current, event.clientX, event.clientY, {
        minRank: FORMATION_MIN_RANK,
        rankCount: FORMATION_RANK_COUNT,
      });
      if (hit.cell !== null && hit.center) {
        const { slotsByCell: currentSlots, joinContracts: contracts, positionSwaps: swaps } = latestRef.current;
        if (cur.source.kind === "join") {
          const occupant = currentSlots.get(hit.cell);
          if (contracts <= 0) {
            latestRef.current.onHint("합류 계약서가 부족합니다. (1장 필요)");
            finishReturn(cur);
            return;
          }
          if (!occupant) {
            sessionRef.current = null;
            setDrag(null);
            setPendingAction({
              kind: "join",
              piece: cur.source.piece,
              targetCell: hit.cell,
              originX: cur.originX,
              originY: cur.originY,
              targetCenter: hit.center,
            });
            return;
          }
          latestRef.current.onHint(`${cellSquareName(hit.cell).toUpperCase()}에는 이미 ${occupant.name}이(가) 배치되어 있습니다.`);
          finishReturn(cur);
          return;
        }

        if (cur.source.kind === "swap") {
          if (swaps <= 0) {
            latestRef.current.onHint("위치 교환서가 부족합니다. (1장 필요)");
            finishReturn(cur);
            return;
          }
          if (hit.cell !== cur.source.slot.cell) {
            const targetSlot = currentSlots.get(hit.cell) ?? null;
            sessionRef.current = null;
            setDrag(null);
            setPendingAction({
              kind: "swap",
              mode: targetSlot ? "exchange" : "move",
              fromSlot: cur.source.slot,
              toCell: hit.cell,
              targetSlot,
              originX: cur.originX,
              originY: cur.originY,
              targetCenter: hit.center,
            });
            return;
          }
        }
      }
      finishReturn(cur);
    };

    const onPointerCancel = (event: globalThis.PointerEvent) => {
      const cur = sessionRef.current;
      if (!cur || cur.pointerId !== event.pointerId) return;
      sessionRef.current = null;
      setDrag(null);
    };

    window.addEventListener("pointermove", onPointerMove, { passive: false });
    window.addEventListener("pointerup", onPointerUp);
    window.addEventListener("pointercancel", onPointerCancel);
    return () => {
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerup", onPointerUp);
      window.removeEventListener("pointercancel", onPointerCancel);
    };
  }, [boardRef, onClearError]);

  const selectInventoryPiece = useCallback(
    (piece: OwnedPieceView, sourceEl?: HTMLElement | null) => {
      if (disabled || busy) return;
      onClearError();
      setPendingAction(null);
      setSelectedSwapCell(null);
      if (piece.deployed) {
        onHint(`${piece.name}은(는) 이미 시작 포지션에 배치되어 있습니다.`);
        return;
      }
      if (joinContracts <= 0) {
        onHint("합류 계약서가 부족합니다. (1장 필요)");
        return;
      }
      setSelectedJoinId((cur) => {
        const next = cur === piece.id ? null : piece.id;
        if (next !== null) {
          onHint(`${piece.name}을(를) 배치할 빈 칸을 선택하거나 보드로 드래그하세요.`);
        }
        return next;
      });
      void sourceEl;
    },
    [disabled, busy, onClearError, onHint, joinContracts],
  );

  const clickBoardCell = useCallback(
    (cell: number) => {
      if (disabled || busy) return;
      onClearError();
      const clickedSlot = slotsByCell.get(cell) ?? null;

      if (selectedJoinId !== null) {
        const piece = snapshot?.inventory.find((item) => item.id === selectedJoinId);
        if (!piece || piece.deployed) {
          setSelectedJoinId(null);
          return;
        }
        if (joinContracts <= 0) {
          onHint("합류 계약서가 부족합니다. (1장 필요)");
          setSelectedJoinId(null);
          return;
        }
        if (clickedSlot) {
          onHint(`${cellSquareName(cell).toUpperCase()}에는 이미 ${clickedSlot.name}이(가) 배치되어 있어 합류할 수 없습니다.`);
          return;
        }
        const center = cellCenter(boardRef.current, cell);
        const invEl = document.querySelector<HTMLElement>(
          `[data-owned-piece-id="${piece.id}"] .piece-image`,
        ) ?? document.querySelector<HTMLElement>(`[data-owned-piece-id="${piece.id}"]`);
        const invRect = invEl?.getBoundingClientRect();
        const fallbackCenter = center ?? { x: window.innerWidth / 2, y: window.innerHeight / 2 };
        setPendingAction({
          kind: "join",
          piece,
          targetCell: cell,
          originX: invRect ? invRect.left + invRect.width / 2 : fallbackCenter.x,
          originY: invRect ? invRect.top + invRect.height / 2 : fallbackCenter.y,
          targetCenter: fallbackCenter,
        });
        setSelectedJoinId(null);
        return;
      }

      if (selectedSwapCell !== null) {
        const fromSlot = slotsByCell.get(selectedSwapCell);
        if (!fromSlot) {
          setSelectedSwapCell(null);
          return;
        }
        if (cell === selectedSwapCell) {
          setSelectedSwapCell(null);
          return;
        }
        if (positionSwaps <= 0) {
          onHint("위치 교환서가 부족합니다. (1장 필요)");
          setSelectedSwapCell(null);
          return;
        }
        const fromCenter = cellCenter(boardRef.current, fromSlot.cell);
        const toCenter = cellCenter(boardRef.current, cell);
        const fallback = { x: window.innerWidth / 2, y: window.innerHeight / 2 };
        setPendingAction({
          kind: "swap",
          mode: clickedSlot ? "exchange" : "move",
          fromSlot,
          toCell: cell,
          targetSlot: clickedSlot,
          originX: fromCenter?.x ?? fallback.x,
          originY: fromCenter?.y ?? fallback.y,
          targetCenter: toCenter ?? fallback,
        });
        setSelectedSwapCell(null);
        return;
      }

      if (clickedSlot) {
        setPendingAction(null);
        if (positionSwaps <= 0) {
          onHint("위치 교환서가 부족합니다. (1장 필요)");
          return;
        }
        setSelectedSwapCell(clickedSlot.cell);
        onHint(`${clickedSlot.name}(${cellSquareName(clickedSlot.cell).toUpperCase()})을(를) 이동하거나 교환할 칸을 선택하세요.`);
      }
    },
    [
      disabled,
      busy,
      onClearError,
      slotsByCell,
      selectedJoinId,
      snapshot?.inventory,
      joinContracts,
      onHint,
      boardRef,
      selectedSwapCell,
      positionSwaps,
    ],
  );

  const stageJoinForCell = useCallback(
    (piece: OwnedPieceView, targetCell: number) => {
      if (disabled || busy) return;
      onClearError();
      if (piece.deployed) {
        onHint(`${piece.name}은(는) 이미 시작 포지션에 배치되어 있습니다.`);
        return;
      }
      if (joinContracts <= 0) {
        onHint("합류 계약서가 부족합니다. (1장 필요)");
        return;
      }
      if (slotsByCell.has(targetCell)) {
        const occupied = slotsByCell.get(targetCell)!;
        onHint(`${cellSquareName(targetCell).toUpperCase()}에는 이미 ${occupied.name}이(가) 배치되어 있어 합류할 수 없습니다.`);
        return;
      }
      const center = cellCenter(boardRef.current, targetCell) ?? {
        x: window.innerWidth / 2,
        y: window.innerHeight / 2,
      };
      setSelectedJoinId(null);
      setSelectedSwapCell(null);
      setPendingAction({
        kind: "join",
        piece,
        targetCell,
        originX: center.x,
        originY: center.y,
        targetCenter: center,
      });
    },
    [disabled, busy, onClearError, onHint, joinContracts, slotsByCell, boardRef],
  );

  const cancelPending = useCallback(() => {
    setPendingAction(null);
  }, []);

  const commitPending = useCallback(async () => {
    if (!pendingAction || committingRef.current || busy) return;
    committingRef.current = true;
    setBusy(true);
    try {
      if (pendingAction.kind === "join") {
        const ok = await onUseJoinContract(pendingAction.piece.id, pendingAction.targetCell);
        if (ok) {
          const landed = pendingAction.targetCell;
          setPendingAction(null);
          onApplied([landed]);
        } else {
          setPendingAction(null);
        }
      } else {
        const ok = await onUsePositionSwap(pendingAction.fromSlot.cell, pendingAction.toCell);
        if (ok) {
          const cells = pendingAction.targetSlot
            ? [pendingAction.fromSlot.cell, pendingAction.toCell]
            : [pendingAction.toCell];
          setPendingAction(null);
          onApplied(cells);
        } else {
          setPendingAction(null);
        }
      }
    } finally {
      committingRef.current = false;
      setBusy(false);
    }
  }, [pendingAction, busy, onUseJoinContract, onUsePositionSwap, onApplied]);

  const isDragging = Boolean(drag?.active && !drag.returning);
  const activeMode: "join" | "swap" | null = isDragging
    ? drag!.source.kind
    : pendingAction
      ? pendingAction.kind
      : selectedJoinId !== null
        ? "join"
        : selectedSwapCell !== null
          ? "swap"
          : null;

  const swapOriginCell =
    isDragging && drag?.source.kind === "swap"
      ? drag.source.slot.cell
      : pendingAction?.kind === "swap"
        ? pendingAction.fromSlot.cell
        : selectedSwapCell;

  const hoverCell = isDragging ? drag?.hoverCell ?? null : null;
  let previewCell: number | null = null;
  let blockedHoverCell: number | null = null;
  let previewPiece: { key: string; name: string } | null = null;
  let previewIsExchange = false;

  if (isDragging && drag) {
    if (drag.source.kind === "join") {
      if (hoverCell !== null) {
        if (slotsByCell.has(hoverCell)) {
          blockedHoverCell = hoverCell;
        } else {
          previewCell = hoverCell;
          previewPiece = { key: drag.pieceKey, name: drag.pieceName };
        }
      }
    } else if (drag.source.kind === "swap") {
      if (hoverCell !== null) {
        if (hoverCell === drag.source.slot.cell) {
          blockedHoverCell = hoverCell;
        } else {
          previewCell = hoverCell;
          previewPiece = { key: drag.pieceKey, name: drag.pieceName };
          previewIsExchange = slotsByCell.has(hoverCell);
        }
      }
    }
  } else if (pendingAction) {
    if (pendingAction.kind === "join") {
      previewCell = pendingAction.targetCell;
      previewPiece = { key: pendingAction.piece.key, name: pendingAction.piece.name };
    } else {
      previewCell = pendingAction.toCell;
      previewPiece = { key: pendingAction.fromSlot.key, name: pendingAction.fromSlot.name };
      previewIsExchange = pendingAction.mode === "exchange";
    }
  }

  let arrowTone: BoardDragArrowTone = "invalid";
  if (pendingAction) {
    arrowTone =
      pendingAction.kind === "swap" && pendingAction.mode === "exchange" ? "replace" : "empty";
  } else if (isDragging && drag) {
    if (previewCell !== null) {
      arrowTone = previewIsExchange ? "replace" : "empty";
    } else {
      arrowTone = "invalid";
    }
  }

  const arrowStart = pendingAction
    ? { x: pendingAction.originX, y: pendingAction.originY }
    : drag
      ? { x: drag.originX, y: drag.originY }
      : null;
  const arrowEnd = pendingAction
    ? pendingAction.targetCenter
    : drag?.hoverCenter ?? (drag ? { x: drag.x, y: drag.y } : null);
  const showArrow = Boolean(arrowStart && arrowEnd && (pendingAction || isDragging));

  const overlay = (
    <BoardDragArrowOverlay
      showArrow={showArrow}
      arrowTone={arrowTone}
      arrowStart={arrowStart}
      arrowEnd={arrowEnd}
      markerId="hub-formation-arrowhead"
      ghost={
        drag?.active
          ? {
              pieceKey: drag.pieceKey,
              name: drag.pieceName,
              left: drag.x - drag.offsetX,
              top: drag.y - drag.offsetY,
              width: drag.width,
              height: drag.height,
              returning: drag.returning,
            }
          : null
      }
    />
  );

  return {
    isDragging,
    activeMode,
    draggingOwnedId: isDragging && drag?.source.kind === "join" ? drag.source.piece.id : null,
    draggingSwapCell: isDragging && drag?.source.kind === "swap" ? drag.source.slot.cell : null,
    selectedJoinId,
    selectedSwapCell,
    swapOriginCell,
    previewCell,
    blockedHoverCell,
    previewPiece,
    previewIsExchange,
    pendingAction,
    busy,
    startJoinDrag,
    startSwapDrag,
    selectInventoryPiece,
    stageJoinForCell,
    clickBoardCell,
    consumeSuppressedClick,
    cancelPending,
    commitPending,
    resetSelection,
    overlay,
  };
}

export type FormationDragController = ReturnType<typeof useFormationDrag>;
