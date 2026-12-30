import { isEditingText, isInspectionKey } from "../board/useInspectionShortcut";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { CompendiumPiece } from "../Compendium";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type { EnemyInspection, Piece, Snapshot } from "../types";
import { buildBattleUnitDetail } from "./pieceInspectionData";
import { UnitDetailViewer } from "./UnitDetailViewer";

interface PieceInspectionScreenProps {
  piece: Piece;
  sourceRect: DOMRect | null;
  getSourceRect: (pieceId: number) => DOMRect | null;
  compendiumPieces: CompendiumPiece[];
  encounterStatuses?: StatusCatalogEntry[];
  state?: Snapshot;
  enemyEffects?: EnemyInspection["effects"];
  onClosed: () => void;
}

type TransitionPhase = "entering" | "open" | "closing";

const CLOSE_DURATION_MS = 230;

function computeFlipTransform(fromRect: DOMRect, toRect: DOMRect): string | null {
  if (fromRect.width <= 0 || fromRect.height <= 0 || toRect.width <= 0 || toRect.height <= 0) {
    return null;
  }
  const fromCx = fromRect.left + fromRect.width / 2;
  const fromCy = fromRect.top + fromRect.height / 2;
  const toCx = toRect.left + toRect.width / 2;
  const toCy = toRect.top + toRect.height / 2;
  const dx = fromCx - toCx;
  const dy = fromCy - toCy;
  const scale = Math.min(fromRect.width / toRect.width, fromRect.height / toRect.height);
  return `translate3d(${dx.toFixed(2)}px, ${dy.toFixed(2)}px, 0) scale(${scale.toFixed(4)})`;
}

export function PieceInspectionScreen({
  piece,
  sourceRect,
  getSourceRect,
  compendiumPieces,
  encounterStatuses = [],
  state,
  enemyEffects,
  onClosed,
}: PieceInspectionScreenProps) {
  const [phase, setPhase] = useState<TransitionPhase>("entering");
  const heroWrapRef = useRef<HTMLDivElement | null>(null);
  const closingRef = useRef(false);
  const closeTimerRef = useRef<number | null>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);

  const initiativeRemaining = state
    ? piece.owner === 1
      ? state.enemy_initiative_turns_left ?? 0
      : state.initiative_turns_left ?? 0
    : 0;

  const detail = useMemo(
    () =>
      buildBattleUnitDetail({
        piece,
        compendiumPieces,
        state,
        encounterStatuses,
        enemyEffects,
        initiativeRemaining,
      }),
    [piece, compendiumPieces, state, encounterStatuses, enemyEffects, initiativeRemaining],
  );

  // Enter FLIP shared-element transition.
  useLayoutEffect(() => {
    previousFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const heroEl = heroWrapRef.current;

    if (reducedMotion || !heroEl || !sourceRect) {
      setPhase("open");
      return;
    }

    const targetRect = heroEl.getBoundingClientRect();
    const initialTransform = computeFlipTransform(sourceRect, targetRect);
    if (!initialTransform) {
      setPhase("open");
      return;
    }

    heroEl.style.transition = "none";
    heroEl.style.transform = initialTransform;
    heroEl.style.opacity = "0.96";
    // Force layout flush before transitioning back to identity.
    void heroEl.getBoundingClientRect();

    let raf2 = 0;
    const raf1 = window.requestAnimationFrame(() => {
      raf2 = window.requestAnimationFrame(() => {
        if (!heroWrapRef.current || closingRef.current) return;
        heroWrapRef.current.style.transition = "";
        heroWrapRef.current.style.transform = "";
        heroWrapRef.current.style.opacity = "";
        setPhase("open");
      });
    });

    return () => {
      window.cancelAnimationFrame(raf1);
      window.cancelAnimationFrame(raf2);
    };
    // Only run on initial mount for this inspection instance.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    return () => {
      if (closeTimerRef.current !== null) {
        window.clearTimeout(closeTimerRef.current);
      }
      if (previousFocusRef.current?.isConnected) {
        previousFocusRef.current.focus({ preventScroll: true });
      }
    };
  }, []);

  const requestClose = useCallback(() => {
    if (closingRef.current) return;
    closingRef.current = true;
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (reducedMotion) {
      onClosed();
      return;
    }

    const heroEl = heroWrapRef.current;
    const liveRect = getSourceRect(piece.id) ?? sourceRect;
    if (heroEl && liveRect) {
      const currentRect = heroEl.getBoundingClientRect();
      const reverseTransform = computeFlipTransform(liveRect, currentRect);
      if (reverseTransform) {
        heroEl.style.transform = reverseTransform;
      }
    } else if (heroEl) {
      heroEl.style.transform = "scale(0.84)";
      heroEl.style.opacity = "0";
    }

    setPhase("closing");
    closeTimerRef.current = window.setTimeout(() => {
      onClosed();
    }, CLOSE_DURATION_MS);
  }, [getSourceRect, onClosed, piece.id, sourceRect]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (isEditingText(event) || (event.key !== "Escape" && !isInspectionKey(event))) return;
      event.preventDefault();
      event.stopPropagation();
      requestClose();
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [requestClose]);

  const owner: 0 | 1 = piece.owner === 1 ? 1 : 0;

  return createPortal(
    <div
      className="piece-inspection-overlay"
      role="dialog"
      aria-modal="true"
      aria-label={`${detail.viewModel.name} 상세정보`}
      data-phase={phase}
      data-faction={detail.viewModel.faction}
      onClick={requestClose}
      onContextMenu={(event) => {
        event.preventDefault();
        requestClose();
      }}
    >
      <div className="inspection-backdrop-accent" aria-hidden="true" />

      <button
        type="button"
        className="inspection-close"
        autoFocus
        aria-label="닫기"
        onClick={(event) => {
          event.stopPropagation();
          requestClose();
        }}
      >
        <span>닫기</span>
        <span aria-hidden="true">×</span>
      </button>

      <UnitDetailViewer
        viewModel={detail.viewModel}
        pieceKey={piece.image_key ?? piece.key}
        owner={owner}
        activeBoardPiece={detail.activeBoardPiece}
        baseBoardPiece={detail.baseBoardPiece}
        abilityMetaById={detail.abilityMetaById}
        battleExtras={detail.battleExtras}
        heroWrapRef={heroWrapRef}
      />
    </div>,
    document.body,
  );
}
