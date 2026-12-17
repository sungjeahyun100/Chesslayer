import { useEffect, useMemo, useRef, useState, type PointerEvent as ReactPointerEvent, type RefObject } from "react";
import type { CompendiumPiece } from "../Compendium";
import { useAnchoredCellPopover } from "../board/boardDrag";
import { BoardPiece } from "../board/BoardPiece";
import { BoardFrame, BoardSquare, ChessBoard } from "../board/ChessBoard";
import { cellSquareName } from "../board/boardCoords";
import { buildSyntheticInspectPiece } from "../expedition/expeditionView";
import { PieceImage } from "../PieceImage";
import type { OwnedPieceView, Piece, ProfileSnapshot, StartingSlotView } from "../types";
import {
  FORMATION_MIN_RANK,
  FORMATION_RANK_COUNT,
  type FormationDragController,
} from "./useFormationDrag";

const FORMATION_RANK_LABELS = ["2", "1"];
const FORMATION_CELLS = Array.from(
  { length: 8 * FORMATION_RANK_COUNT },
  (_, index) => FORMATION_MIN_RANK * 8 + index,
);

function formationCellStyle(cell: number): { left: string; top: string } {
  const file = cell % 8;
  const localRank = Math.floor(cell / 8) - FORMATION_MIN_RANK;
  return {
    left: `${file * 12.5}%`,
    top: `${(localRank / FORMATION_RANK_COUNT) * 100}%`,
  };
}

export interface HubHoverInfo {
  square?: string;
  slot?: StartingSlotView;
  piece?: Piece;
}

export function HubFormationBoard({
  snapshot,
  compendiumPieces,
  boardRef,
  drag,
  landingCells,
  inspectingPieceId,
  enableEmptyCellJoinPicker = true,
  onInspectPiece,
  onHoverInfo,
  onHint,
}: {
  snapshot: ProfileSnapshot | null;
  compendiumPieces: CompendiumPiece[];
  boardRef: RefObject<HTMLDivElement | null>;
  drag: FormationDragController;
  landingCells: ReadonlySet<number>;
  inspectingPieceId: number | null;
  enableEmptyCellJoinPicker?: boolean;
  onInspectPiece: (piece: Piece, rect: DOMRect | null, lookupSelector: string) => void;
  onHoverInfo?: (info: HubHoverInfo | null) => void;
  onHint: (message: string) => void;
}) {
  const popoverRef = useRef<HTMLDivElement>(null);
  const joinPickerRef = useRef<HTMLDivElement>(null);
  const [hoveredCell, setHoveredCell] = useState<number | null>(null);
  const [joinPickerCell, setJoinPickerCell] = useState<number | null>(null);

  const compendiumByKind = useMemo(
    () => new Map(compendiumPieces.map((entry) => [entry.kind, entry])),
    [compendiumPieces],
  );

  const slots = snapshot?.starting_position ?? [];
  const slotsByCell = useMemo(() => new Map(slots.map((slot) => [slot.cell, slot])), [slots]);

  const boardPieces = useMemo(
    () =>
      slots.map((slot, idx) => {
        const spec = compendiumByKind.get(slot.kind);
        return {
          slot,
          piece: buildSyntheticInspectPiece({
            id: slot.owned_piece_id ?? 900000 + idx,
            kind: slot.kind,
            key: slot.key,
            name: slot.name,
            description: spec?.description ?? "",
            square: cellSquareName(slot.cell),
            cell: slot.cell,
            spec,
            royal: slot.royal,
            randomAbilities: slot.random_abilities,
          }),
        };
      }),
    [slots, compendiumByKind],
  );

  const pieceByCell = useMemo(
    () => new Map(boardPieces.map((entry) => [entry.slot.cell, entry.piece])),
    [boardPieces],
  );

  const pendingAction = drag.pendingAction;
  const anchoredCell = pendingAction
    ? pendingAction.kind === "join"
      ? pendingAction.targetCell
      : pendingAction.toCell
    : null;
  const popoverStyle = useAnchoredCellPopover(boardRef, popoverRef, anchoredCell, 300, 180);
  const joinPickerStyle = useAnchoredCellPopover(boardRef, joinPickerRef, joinPickerCell, 280, 260);

  const availableInventoryPieces: OwnedPieceView[] = useMemo(
    () => (snapshot?.inventory ?? []).filter((piece) => !piece.deployed),
    [snapshot?.inventory],
  );

  const isModeActive = drag.activeMode !== null;
  const joinContracts = snapshot?.currencies.join_contracts ?? 0;
  const positionSwaps = snapshot?.currencies.position_swaps ?? 0;

  useEffect(() => {
    if (pendingAction || drag.selectedSwapCell !== null || drag.selectedJoinId !== null) {
      setJoinPickerCell(null);
    }
  }, [pendingAction, drag.selectedSwapCell, drag.selectedJoinId]);

  useEffect(() => {
    if (joinPickerCell === null) return;
    const onPointerDown = (event: PointerEvent) => {
      if (joinPickerRef.current && !joinPickerRef.current.contains(event.target as Node)) {
        setJoinPickerCell(null);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        setJoinPickerCell(null);
      }
    };
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [joinPickerCell]);

  const findPieceRect = (pieceId: number, fallbackCell: number): DOMRect | null => {
    const pieceImg =
      boardRef.current?.querySelector<HTMLElement>(`.piece[data-piece-id="${pieceId}"] .piece-image`)
      ?? boardRef.current?.querySelector<HTMLElement>(`.piece[data-piece-id="${pieceId}"]`)
      ?? boardRef.current?.querySelector<HTMLElement>(`.square[data-cell="${fallbackCell}"]`);
    return pieceImg?.getBoundingClientRect() ?? null;
  };

  return (
    <div className="expedition-board-stage-wrap hub-board-stage-wrap">
      <BoardFrame
        showCoords
        rankLabels={FORMATION_RANK_LABELS}
        frameRef={boardRef}
        className={`expedition-board-frame hub-board-frame ${isModeActive ? "is-recruit-active" : ""}`}
      >
        <ChessBoard
          role="group"
          aria-label="시작 포지션 체스보드"
          cells={FORMATION_CELLS}
          onContextMenu={(event) => {
            const bounds = event.currentTarget.getBoundingClientRect();
            const file = Math.floor(((event.clientX - bounds.left) / bounds.width) * 8);
            const localRank = Math.floor(
              ((event.clientY - bounds.top) / bounds.height) * FORMATION_RANK_COUNT,
            );
            if (file < 0 || file >= 8 || localRank < 0 || localRank >= FORMATION_RANK_COUNT) return;
            const cell = (FORMATION_MIN_RANK + localRank) * 8 + file;
            const piece = pieceByCell.get(cell);
            if (!piece) return;
            event.preventDefault();
            onInspectPiece(
              piece,
              findPieceRect(piece.id, cell),
              `.hub-board-frame .piece[data-piece-id="${piece.id}"] .piece-image`,
            );
          }}
          renderSquare={(cell) => {
            const square = cellSquareName(cell);
            const slot = slotsByCell.get(cell);
            const piece = pieceByCell.get(cell);

            const isSwapOrigin = drag.swapOriginCell === cell;
            const isJoinValid = drag.activeMode === "join" && !slot;
            const isJoinBlocked = drag.activeMode === "join" && Boolean(slot);
            const isSwapEmptyValid = drag.activeMode === "swap" && !isSwapOrigin && !slot;
            const isSwapExchangeValid = drag.activeMode === "swap" && !isSwapOrigin && Boolean(slot);
            const isJoinPickerOpen = joinPickerCell === cell;

            const validTargetType = isJoinValid || isSwapEmptyValid
              ? "empty"
              : isSwapExchangeValid
                ? "replace"
                : undefined;

            const isPreviewTarget = drag.previewCell === cell;
            const isBlockedHover = drag.blockedHoverCell === cell;
            const isLanding = landingCells.has(cell);

            const squareClasses = [
              "expedition-board-square",
              "hub-board-square",
              slot ? "has-living" : "is-vacant",
              slot?.royal ? "is-royal-square" : "",
              slot && positionSwaps > 0 && drag.activeMode !== "join" ? "is-draggable-slot" : "",
              isSwapOrigin ? "is-swap-origin" : "",
              isJoinValid || isSwapEmptyValid ? "is-recruit-empty" : "",
              isSwapExchangeValid ? "is-recruit-replace" : "",
              isJoinBlocked || (drag.activeMode === "swap" && isSwapOrigin) ? "is-recruit-dimmed" : "",
              isPreviewTarget || isJoinPickerOpen ? "is-recruit-preview-cell" : "",
              isBlockedHover ? "is-royal-locked-hover" : "",
              isLanding ? "is-landing" : "",
            ]
              .filter(Boolean)
              .join(" ");

            const ariaLabel = slot
              ? `${square} ${slot.name}${slot.royal ? " · 로얄" : ""}`
              : `${square} 빈 칸`;

            const canClick =
              Boolean(slot) ||
              drag.selectedJoinId !== null ||
              drag.selectedSwapCell !== null ||
              (enableEmptyCellJoinPicker && availableInventoryPieces.length > 0);

            return (
              <BoardSquare
                key={cell}
                cell={cell}
                data-cell={cell}
                data-square={square}
                data-piece-id={piece?.id}
                data-royal={slot?.royal ? "true" : undefined}
                data-valid-target={validTargetType}
                className={squareClasses}
                disabled={!canClick}
                aria-label={ariaLabel}
                onPointerDown={(event: ReactPointerEvent<HTMLButtonElement>) => {
                  if (!slot || drag.selectedJoinId !== null) return;
                  drag.startSwapDrag(event, slot);
                }}
                onDragStart={(event) => event.preventDefault()}
                onMouseEnter={() => {
                  setHoveredCell(cell);
                  if (slot && piece) onHoverInfo?.({ square, slot, piece });
                  else onHoverInfo?.(null);
                }}
                onMouseLeave={() => {
                  setHoveredCell((cur) => (cur === cell ? null : cur));
                  onHoverInfo?.(null);
                }}
                onFocus={() => {
                  setHoveredCell(cell);
                  if (slot && piece) onHoverInfo?.({ square, slot, piece });
                }}
                onBlur={() => {
                  setHoveredCell((cur) => (cur === cell ? null : cur));
                  onHoverInfo?.(null);
                }}
                onClick={() => {
                  if (drag.consumeSuppressedClick()) return;
                  if (
                    enableEmptyCellJoinPicker &&
                    !slot &&
                    drag.selectedJoinId === null &&
                    drag.selectedSwapCell === null &&
                    availableInventoryPieces.length > 0
                  ) {
                    setJoinPickerCell((cur) => (cur === cell ? null : cell));
                    return;
                  }
                  setJoinPickerCell(null);
                  drag.clickBoardCell(cell);
                }}
              />
            );
          }}
          pieces={
            <div className="piece-layer">
              {boardPieces
                .filter(({ slot }) => slot.cell >= FORMATION_MIN_RANK * 8)
                .map(({ slot, piece }) => {
                const isOriginDragged =
                  drag.isDragging && drag.draggingSwapCell === slot.cell;
                const replacedPreview =
                  isModeActive && drag.previewCell === slot.cell && drag.previewIsExchange;
                const isHovered = !isModeActive && hoveredCell === slot.cell;
                return (
                  <div
                    key={`${slot.cell}-${piece.id}`}
                    className={[
                      "expedition-board-piece-wrap",
                      isHovered ? "is-hovered" : "",
                      isOriginDragged ? "is-drag-source-fade" : "",
                      replacedPreview ? "is-replaced-fade" : "",
                      landingCells.has(slot.cell) ? "is-landing" : "",
                    ]
                      .filter(Boolean)
                      .join(" ")}
                  >
                    <BoardPiece
                      piece={piece}
                      usesMoveRights={false}
                      inspectHidden={inspectingPieceId === piece.id}
                      positionStyle={formationCellStyle(piece.cell)}
                    />
                  </div>
                );
              })}

              {isModeActive && drag.previewPiece && drag.previewCell !== null && (
                <span
                  className={`piece expedition-recruit-preview ${drag.previewIsExchange ? "is-replace" : "is-empty"}`}
                  data-preview-cell={drag.previewCell}
                  style={formationCellStyle(drag.previewCell)}
                  aria-hidden="true"
                >
                  <PieceImage pieceKey={drag.previewPiece.key} owner={0} />
                  {drag.previewIsExchange && (
                    <span className="expedition-board-replace-badge">⇄ 교환</span>
                  )}
                </span>
              )}

              {drag.blockedHoverCell !== null && drag.activeMode === "join" && slotsByCell.has(drag.blockedHoverCell) && (
                <span
                  className="expedition-board-cell-overlay"
                  style={formationCellStyle(drag.blockedHoverCell)}
                  aria-hidden="true"
                >
                  <span className="expedition-board-locked-badge">이미 배치됨</span>
                </span>
              )}
            </div>
          }
        />
      </BoardFrame>

      {joinPickerCell !== null && (
        <div
          ref={joinPickerRef}
          className="expedition-board-popover hub-join-picker-pop"
          role="dialog"
          aria-label="기물 합류 선택"
          style={{ left: joinPickerStyle.left, top: joinPickerStyle.top }}
        >
          <p className="expedition-board-pop-question">
            {cellSquareName(joinPickerCell).toUpperCase()} 칸에 합류시킬 기물을 선택하세요
          </p>
          {joinContracts <= 0 && (
            <p className="hub-join-picker-shortage" role="status">
              합류 계약서가 부족합니다. (1장 필요)
            </p>
          )}
          <div className="hub-join-picker-list">
            {availableInventoryPieces.map((owned) => {
              const shortage = joinContracts <= 0;
              return (
                <button
                  key={owned.id}
                  type="button"
                  data-owned-piece-id={owned.id}
                  data-shortage={shortage ? "true" : undefined}
                  className={`hub-join-picker-item${shortage ? " is-shortage" : ""}`}
                  onClick={() => {
                    if (shortage) {
                      onHint("합류 계약서가 부족합니다. (1장 필요)");
                      return;
                    }
                    const target = joinPickerCell;
                    setJoinPickerCell(null);
                    drag.stageJoinForCell(owned, target);
                  }}
                >
                  <PieceImage pieceKey={owned.key} owner={0} name={owned.name} />
                  <span>
                    <strong>{owned.name}</strong>
                    <small>
                      {shortage
                        ? "계약서 부족"
                        : owned.random_abilities.length > 0
                          ? owned.random_abilities.map((a) => a.name).join(", ")
                          : "합류 계약서 1장 소모"}
                    </small>
                  </span>
                </button>
              );
            })}
          </div>
          <div className="expedition-board-pop-actions">
            <button
              type="button"
              className="expedition-board-pop-cancel"
              onClick={() => setJoinPickerCell(null)}
            >
              닫기
            </button>
          </div>
        </div>
      )}

      {pendingAction?.kind === "join" && (
        <div
          ref={popoverRef}
          className="expedition-board-popover expedition-recruit-confirm-pop is-empty"
          role="dialog"
          aria-label="합류 계약서 사용 확인"
          style={{ left: popoverStyle.left, top: popoverStyle.top }}
        >
          <p className="expedition-board-pop-question">
            시작 포지션에 이 기물을 합류시키시겠습니까?
          </p>
          <div className="expedition-recruit-single-preview">
            <PieceImage
              pieceKey={pendingAction.piece.key}
              owner={0}
              name={pendingAction.piece.name}
            />
            <div>
              <strong>{pendingAction.piece.name}</strong>
              <span className="hub-confirm-detail">
                배치 위치: {cellSquareName(pendingAction.targetCell).toUpperCase()}
              </span>
            </div>
          </div>
          <p className="hub-confirm-cost">
            합류 계약서 <strong>1장</strong> 소모 · 보유 {joinContracts}장 → {Math.max(0, joinContracts - 1)}장
          </p>
          <div className="expedition-board-pop-actions">
            <button
              type="button"
              className="primary"
              disabled={drag.busy || joinContracts <= 0}
              onClick={drag.commitPending}
            >
              합류 확정
            </button>
            <button
              type="button"
              className="expedition-board-pop-cancel"
              disabled={drag.busy}
              onClick={drag.cancelPending}
            >
              취소
            </button>
          </div>
        </div>
      )}

      {pendingAction?.kind === "swap" && (
        <div
          ref={popoverRef}
          className={`expedition-board-popover expedition-recruit-confirm-pop ${pendingAction.mode === "exchange" ? "is-replace" : "is-empty"}`}
          role="dialog"
          aria-label="위치 교환서 사용 확인"
          style={{ left: popoverStyle.left, top: popoverStyle.top }}
        >
          <p className="expedition-board-pop-question">
            {pendingAction.mode === "exchange"
              ? "두 기물의 시작 위치를 교환하시겠습니까?"
              : "시작 기물을 선택한 빈 칸으로 이동하시겠습니까?"}
          </p>
          {pendingAction.targetSlot ? (
            <div className="expedition-recruit-compare">
              <div className="expedition-recruit-compare-unit">
                <PieceImage
                  pieceKey={pendingAction.fromSlot.key}
                  owner={0}
                  name={pendingAction.fromSlot.name}
                />
                <span>
                  {pendingAction.fromSlot.name} ({cellSquareName(pendingAction.fromSlot.cell).toUpperCase()})
                </span>
              </div>
              <span className="expedition-recruit-compare-arrow" aria-hidden="true">
                ⇄
              </span>
              <div className="expedition-recruit-compare-unit">
                <PieceImage
                  pieceKey={pendingAction.targetSlot.key}
                  owner={0}
                  name={pendingAction.targetSlot.name}
                />
                <span>
                  {pendingAction.targetSlot.name} ({cellSquareName(pendingAction.toCell).toUpperCase()})
                </span>
              </div>
            </div>
          ) : (
            <div className="expedition-recruit-single-preview">
              <PieceImage
                pieceKey={pendingAction.fromSlot.key}
                owner={0}
                name={pendingAction.fromSlot.name}
              />
              <div>
                <strong>{pendingAction.fromSlot.name}</strong>
                <span className="hub-confirm-detail">
                  {cellSquareName(pendingAction.fromSlot.cell).toUpperCase()} → {cellSquareName(pendingAction.toCell).toUpperCase()} 이동
                </span>
              </div>
            </div>
          )}
          <p className="hub-confirm-cost">
            위치 교환서 <strong>1장</strong> 소모 · 보유 {positionSwaps}장 → {Math.max(0, positionSwaps - 1)}장
          </p>
          <div className="expedition-board-pop-actions">
            <button
              type="button"
              className="primary"
              disabled={drag.busy || positionSwaps <= 0}
              onClick={drag.commitPending}
            >
              {pendingAction.mode === "exchange" ? "교환 확정" : "이동 확정"}
            </button>
            <button
              type="button"
              className="expedition-board-pop-cancel"
              disabled={drag.busy}
              onClick={drag.cancelPending}
            >
              취소
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
