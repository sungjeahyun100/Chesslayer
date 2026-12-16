import { useCallback, useEffect, useMemo, useRef, useState, type PointerEvent as ReactPointerEvent, type RefObject } from "react";
import { BoardDragArrowOverlay, hitTestBoard } from "../board/boardDrag";
import type { Command, Snapshot } from "../types";
import type { RecruitPlacement, RestHubView, RestStarterOffer } from "./expeditionView";

const DRAG_THRESHOLD_PX = 6;

interface DragSession {
  offer: RestStarterOffer;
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

export interface PendingRecruitConfirmation {
  offer: RestStarterOffer;
  placement: RecruitPlacement;
  originX: number;
  originY: number;
  targetCenter: { x: number; y: number };
}

export function useRecruitDrag({
  state,
  hub,
  placements,
  recruitDone,
  buildCommand,
  boardRef,
  send,
  disabled = false,
  onRecruited,
  onSimpleClickOffer,
}: {
  state: Snapshot;
  hub?: RestHubView;
  placements?: RecruitPlacement[];
  recruitDone?: boolean;
  buildCommand?: (offer: RestStarterOffer, placement: RecruitPlacement) => Command;
  boardRef: RefObject<HTMLDivElement | null>;
  send: (command: Command) => boolean;
  disabled?: boolean;
  onRecruited: (cell: number) => void;
  onSimpleClickOffer?: (offer: RestStarterOffer) => void;
}) {
  const [drag, setDrag] = useState<DragSession | null>(null);
  const [pendingConfirm, setPendingConfirm] = useState<PendingRecruitConfirmation | null>(null);

  const sessionRef = useRef<DragSession | null>(null);
  const returnTimerRef = useRef<number | null>(null);
  const committingRef = useRef(false);

  const effectivePlacements = placements ?? hub?.recruit_placements ?? [];
  const effectiveRecruitDone = recruitDone ?? hub?.recruit_done ?? true;

  const placementByCell = useMemo(
    () => new Map<number, RecruitPlacement>(effectivePlacements.map((p) => [p.cell, p])),
    [effectivePlacements],
  );

  const latestRef = useRef({
    state,
    recruitDone: effectiveRecruitDone,
    placementByCell,
    disabled,
    onSimpleClickOffer,
    buildCommand,
  });
  latestRef.current = {
    state,
    recruitDone: effectiveRecruitDone,
    placementByCell,
    disabled,
    onSimpleClickOffer,
    buildCommand,
  };

  useEffect(() => {
    if (effectiveRecruitDone || disabled) {
      sessionRef.current = null;
      setDrag(null);
      setPendingConfirm(null);
    }
  }, [effectiveRecruitDone, disabled]);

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

  const startDrag = useCallback(
    (event: ReactPointerEvent<HTMLElement>, offer: RestStarterOffer) => {
      const { recruitDone: isRecruitDone, disabled: isDisabled } = latestRef.current;
      if (event.button !== 0 || isDisabled || isRecruitDone) return;
      if (sessionRef.current) return;
      clearReturnTimer();
      setPendingConfirm(null);

      const iconEl = event.currentTarget.querySelector<HTMLElement>(".piece-image") ?? event.currentTarget;
      const rect = iconEl.getBoundingClientRect();
      const session: DragSession = {
        offer,
        pointerId: event.pointerId,
        startX: event.clientX,
        startY: event.clientY,
        originX: rect.left + rect.width / 2,
        originY: rect.top + rect.height / 2,
        offsetX: event.clientX - rect.left,
        offsetY: event.clientY - rect.top,
        width: Math.max(48, rect.width),
        height: Math.max(48, rect.height),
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

  useEffect(() => {
    const onPointerMove = (event: globalThis.PointerEvent) => {
      const cur = sessionRef.current;
      if (!cur || cur.pointerId !== event.pointerId || cur.returning) return;
      if (!cur.active) {
        if (Math.hypot(event.clientX - cur.startX, event.clientY - cur.startY) < DRAG_THRESHOLD_PX) {
          return;
        }
        cur.active = true;
      }
      event.preventDefault();
      const hit = hitTestBoard(boardRef.current, event.clientX, event.clientY);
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
        latestRef.current.onSimpleClickOffer?.(cur.offer);
        return;
      }
      const hit = hitTestBoard(boardRef.current, event.clientX, event.clientY);
      const placement =
        hit.cell !== null ? latestRef.current.placementByCell.get(hit.cell) : undefined;
      if (placement && hit.center && !latestRef.current.recruitDone) {
        sessionRef.current = null;
        setDrag(null);
        setPendingConfirm({
          offer: cur.offer,
          placement,
          originX: cur.originX,
          originY: cur.originY,
          targetCenter: hit.center,
        });
        return;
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
  }, [boardRef]);

  const cancelConfirm = useCallback(() => {
    setPendingConfirm(null);
  }, []);

  const commitConfirm = useCallback(() => {
    if (!pendingConfirm || committingRef.current || latestRef.current.recruitDone) return;
    committingRef.current = true;
    const { offer, placement } = pendingConfirm;
    const command: Command = latestRef.current.buildCommand
      ? latestRef.current.buildCommand(offer, placement)
      : {
          
            type: "rest_recruit",
            offer_index: offer.index,
            cell: placement.cell,
            replace_id: placement.replace_id,
          
        };
    const ok = send(command);
    committingRef.current = false;
    if (ok) {
      setPendingConfirm(null);
      onRecruited(placement.cell);
    }
  }, [pendingConfirm, send, onRecruited]);

  const activeOffer = drag?.active && !drag.returning
    ? drag.offer
    : pendingConfirm?.offer ?? null;
  const hoverPlacement =
    drag?.active && !drag.returning && drag.hoverCell !== null
      ? placementByCell.get(drag.hoverCell) ?? null
      : null;
  const previewCell =
    drag?.active && !drag.returning
      ? (hoverPlacement ? hoverPlacement.cell : null)
      : pendingConfirm?.placement.cell ?? null;
  const blockedHoverCell =
    drag?.active && !drag.returning && drag.hoverCell !== null && !hoverPlacement
      ? drag.hoverCell
      : null;

  const arrowTone: "empty" | "replace" | "invalid" = pendingConfirm
    ? pendingConfirm.placement.replace_id !== null
      ? "replace"
      : "empty"
    : hoverPlacement
      ? hoverPlacement.replace_id !== null
        ? "replace"
        : "empty"
      : "invalid";

  const arrowEnd = pendingConfirm
    ? pendingConfirm.targetCenter
    : drag?.hoverCenter ?? (drag ? { x: drag.x, y: drag.y } : null);
  const arrowStart = pendingConfirm
    ? { x: pendingConfirm.originX, y: pendingConfirm.originY }
    : drag
      ? { x: drag.originX, y: drag.originY }
      : null;

  const showArrow = Boolean(
    arrowStart && arrowEnd && (pendingConfirm || (drag?.active && !drag.returning)),
  );

  const overlay = (
    <BoardDragArrowOverlay
      showArrow={showArrow}
      arrowTone={arrowTone}
      arrowStart={arrowStart}
      arrowEnd={arrowEnd}
      ghost={
        drag?.active
          ? {
              pieceKey: drag.offer.key,
              name: drag.offer.name,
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
    isDragging: Boolean(drag?.active && !drag.returning),
    draggingOfferIndex: drag?.active && !drag.returning ? drag.offer.index : null,
    activeOffer,
    previewCell,
    blockedHoverCell,
    pendingConfirm,
    startDrag,
    cancelConfirm,
    commitConfirm,
    overlay,
  };
}

export type RecruitDragController = ReturnType<typeof useRecruitDrag>;
