import { useLayoutEffect, useState, type RefObject } from "react";
import { createPortal } from "react-dom";
import { PieceImage } from "../PieceImage";

export function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value));
}

export function hitTestBoard(
  boardEl: HTMLDivElement | null,
  clientX: number,
  clientY: number,
  options?: { minRank?: number; rankCount?: number },
): { cell: number | null; center: { x: number; y: number } | null } {
  const surface = boardEl?.querySelector<HTMLElement>(".board");
  if (!surface) return { cell: null, center: null };
  const rect = surface.getBoundingClientRect();
  const left = rect.left + surface.clientLeft;
  const top = rect.top + surface.clientTop;
  const width = surface.clientWidth;
  const height = surface.clientHeight;
  if (width <= 0 || height <= 0) return { cell: null, center: null };
  const minRank = options?.minRank ?? 0;
  const rankCount = options?.rankCount ?? 8;
  const file = Math.floor(((clientX - left) / width) * 8);
  const localRank = Math.floor(((clientY - top) / height) * rankCount);
  if (file < 0 || file >= 8 || localRank < 0 || localRank >= rankCount) {
    return { cell: null, center: null };
  }
  const rank = minRank + localRank;
  const cell = rank * 8 + file;
  return {
    cell,
    center: {
      x: left + ((file + 0.5) / 8) * width,
      y: top + ((localRank + 0.5) / rankCount) * height,
    },
  };
}

export function computeBoardArrowPath(ax: number, ay: number, bx: number, by: number): string {
  const dx = bx - ax;
  const dy = by - ay;
  const dist = Math.hypot(dx, dy) || 1;
  const lift = Math.min(86, Math.max(24, dist * 0.16));
  const cx1 = ax + dx * 0.32;
  const cy1 = Math.min(ay, by) - lift * 0.65;
  const cx2 = ax + dx * 0.72;
  const cy2 = Math.min(ay, by) - lift * 0.45;
  return `M ${ax.toFixed(1)} ${ay.toFixed(1)} C ${cx1.toFixed(1)} ${cy1.toFixed(1)}, ${cx2.toFixed(1)} ${cy2.toFixed(1)}, ${bx.toFixed(1)} ${by.toFixed(1)}`;
}

export type BoardDragArrowTone = "empty" | "replace" | "invalid";

export function BoardDragArrowOverlay({
  showArrow,
  arrowTone,
  arrowStart,
  arrowEnd,
  markerId = "expedition-recruit-arrowhead",
  ghost,
}: {
  showArrow: boolean;
  arrowTone: BoardDragArrowTone;
  arrowStart: { x: number; y: number } | null;
  arrowEnd: { x: number; y: number } | null;
  markerId?: string;
  ghost: {
    pieceKey: string;
    name: string;
    left: number;
    top: number;
    width: number;
    height: number;
    returning?: boolean;
  } | null;
}) {
  if (!showArrow && !ghost) return null;

  return createPortal(
    <>
      {showArrow && arrowStart && arrowEnd && (
        <svg
          className={`expedition-recruit-arrow is-${arrowTone}`}
          viewBox={`0 0 ${window.innerWidth} ${window.innerHeight}`}
          preserveAspectRatio="none"
          aria-hidden="true"
        >
          <defs>
            <marker
              id={markerId}
              markerWidth="12"
              markerHeight="12"
              refX="9.5"
              refY="6"
              viewBox="0 0 12 12"
              orient="auto"
              markerUnits="userSpaceOnUse"
            >
              <path d="M 0 0 L 12 6 L 0 12 Z" />
            </marker>
          </defs>
          <path
            className="expedition-recruit-arrow-glow"
            d={computeBoardArrowPath(arrowStart.x, arrowStart.y, arrowEnd.x, arrowEnd.y)}
          />
          <path
            className="expedition-recruit-arrow-stroke"
            d={computeBoardArrowPath(arrowStart.x, arrowStart.y, arrowEnd.x, arrowEnd.y)}
            markerEnd={`url(#${markerId})`}
          />
        </svg>
      )}
      {ghost && (
        <div
          className={`expedition-recruit-drag-ghost ${ghost.returning ? "is-returning" : ""} is-${arrowTone}`}
          style={{
            left: ghost.left,
            top: ghost.top,
            width: ghost.width,
            height: ghost.height,
          }}
          aria-hidden="true"
        >
          <PieceImage pieceKey={ghost.pieceKey} owner={0} name={ghost.name} />
        </div>
      )}
    </>,
    document.body,
  );
}

export function useAnchoredCellPopover(
  boardRef: RefObject<HTMLDivElement | null>,
  popoverRef: RefObject<HTMLDivElement | null>,
  anchoredCell: number | null,
  defaultWidth = 280,
  defaultHeight = 160,
): { left: number; top: number } {
  const [popoverStyle, setPopoverStyle] = useState<{ left: number; top: number }>({ left: 0, top: 0 });

  useLayoutEffect(() => {
    if (anchoredCell === null || !boardRef.current) return;
    const position = () => {
      const squareEl = boardRef.current?.querySelector<HTMLElement>(`.square[data-cell="${anchoredCell}"]`);
      const pop = popoverRef.current;
      if (!squareEl || !pop) return;
      const sq = squareEl.getBoundingClientRect();
      const popW = pop.offsetWidth || defaultWidth;
      const popH = pop.offsetHeight || defaultHeight;
      const margin = 12;

      const left = clamp(
        sq.left + sq.width / 2 - popW / 2,
        margin,
        Math.max(margin, window.innerWidth - popW - margin),
      );
      const aboveTop = sq.top - popH - 12;
      const belowTop = sq.bottom + 12;
      const top =
        aboveTop >= margin
          ? aboveTop
          : clamp(belowTop, margin, Math.max(margin, window.innerHeight - popH - margin));
      setPopoverStyle({ left, top });
    };
    position();
    const raf = window.requestAnimationFrame(position);
    window.addEventListener("resize", position);
    window.addEventListener("scroll", position, true);
    return () => {
      window.cancelAnimationFrame(raf);
      window.removeEventListener("resize", position);
      window.removeEventListener("scroll", position, true);
    };
  }, [anchoredCell, boardRef, popoverRef, defaultWidth, defaultHeight]);

  return popoverStyle;
}
