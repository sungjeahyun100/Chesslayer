import { useEffect, useMemo } from "react";
import { createPortal } from "react-dom";
import { cellSquareName } from "../board/boardCoords";
import { PieceImage } from "../PieceImage";
import type { Piece, Snapshot } from "../types";
import { readLivePieceStacks } from "./statusMetadata";
import { StatusEditorList } from "./StatusEditorList";
import type { DebugStatusEntry } from "./types";

export function LiveStatusPopover({
  piece,
  snapshot,
  anchorRect,
  statusCatalog,
  localDiesNextTurn,
  onSetStatus,
  onClose,
}: {
  piece: Piece;
  snapshot: Snapshot;
  anchorRect: DOMRect | null;
  statusCatalog: DebugStatusEntry[];
  localDiesNextTurn: boolean;
  onSetStatus: (pieceId: number, statusId: string, stacks: number, ignoreCap: boolean) => void;
  onClose: () => void;
}) {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  const positionStyle = useMemo(() => {
    if (!anchorRect || typeof window === "undefined") return undefined;
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    if (vw <= 680) return undefined;
    const cardW = 332;
    const cardH = Math.min(480, vh - 32);
    const placeRight = anchorRect.right + 12 + cardW <= vw - 12;
    const left = placeRight
      ? anchorRect.right + 12
      : Math.max(12, anchorRect.left - cardW - 12);
    const top = Math.max(16, Math.min(vh - cardH - 16, anchorRect.top - 16));
    return { left: `${left}px`, top: `${top}px`, maxHeight: `${cardH}px` };
  }, [anchorRect]);

  const square = cellSquareName(piece.cell, snapshot.subspace?.cells);

  return createPortal(
    <>
      <div className="ed-live-popover-backdrop" onClick={onClose} aria-hidden="true" />
      <div
        className="ed-live-status-popover"
        style={positionStyle}
        role="dialog"
        aria-label={`${piece.name} 상태이상 실시간 편집`}
      >
        <div className="ed-popover-head">
          <div className="ed-popover-title">
            <PieceImage pieceKey={piece.image_key ?? piece.key} owner={piece.owner} name={piece.name} />
            <div>
              <div className="ed-popover-name-row">
                <strong>{piece.name}</strong>
                <span className={`ed-owner-chip${piece.owner === 0 ? " is-ally" : " is-enemy"}`}>
                  {piece.owner === 0 ? "아군" : "적"}
                </span>
                <span className="ed-coord-chip">{square}</span>
              </div>
              {piece.stats && (
                <p>체력 {piece.stats.health}/{piece.stats.max_health} · 공격력 {piece.stats.attack}</p>
              )}
            </div>
          </div>
          <button type="button" className="ed-close-btn" aria-label="상태이상 편집 닫기" onClick={onClose}>✕</button>
        </div>

        <StatusEditorList
          compact
          catalog={statusCatalog}
          getStacks={(statusId) => readLivePieceStacks(piece, statusId, localDiesNextTurn)}
          onChange={(statusId, stacks, ignoreCap) => onSetStatus(piece.id, statusId, stacks, ignoreCap)}
        />
      </div>
    </>,
    document.body,
  );
}
