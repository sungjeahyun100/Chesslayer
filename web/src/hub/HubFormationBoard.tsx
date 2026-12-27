import { useCallback, useEffect, useMemo, useRef, useState, type MouseEvent as ReactMouseEvent, type PointerEvent as ReactPointerEvent, type RefObject } from "react";
import type { CompendiumPiece } from "../Compendium";
import { useAnchoredCellPopover } from "../board/boardDrag";
import { BoardPiece } from "../board/BoardPiece";
import { BoardFrame, BoardSquare, ChessBoard } from "../board/ChessBoard";
import { cellSquareName } from "../board/boardCoords";
import { buildSyntheticInspectPiece } from "../expedition/expeditionView";
import { PieceImage } from "../PieceImage";
import type { DeveloperFormationAction, OwnedPieceView, Piece, ProfileSnapshot, StartingSlotView } from "../types";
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
  enableJoinPicker = true,
  developerMode = false,
  onDeveloperFormationAction,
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
  enableJoinPicker?: boolean;
  developerMode?: boolean;
  onDeveloperFormationAction?: (action: DeveloperFormationAction) => Promise<boolean>;
  onInspectPiece: (piece: Piece, rect: DOMRect | null, lookupSelector: string) => void;
  onHoverInfo?: (info: HubHoverInfo | null) => void;
  onHint: (message: string) => void;
}) {
  const popoverRef = useRef<HTMLDivElement>(null);
  const joinPickerRef = useRef<HTMLDivElement>(null);
  const resetTimerRef = useRef<number | null>(null);
  const devBusyRef = useRef(false);
  const [hoveredCell, setHoveredCell] = useState<number | null>(null);
  const [joinPickerCell, setJoinPickerCell] = useState<number | null>(null);
  const [devBusy, setDevBusy] = useState(false);
  const [resetConfirm, setResetConfirm] = useState(false);
  const [deleteConfirm, setDeleteConfirm] = useState<
    { kind: "piece"; cell: number; name: string } | { kind: "all" } | null
  >(null);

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
            combatPreview: slot.combat_preview,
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
  const removableSlotCount = slots.filter((slot) => !slot.royal).length;
  const selectedSlot = drag.selectedSwapCell === null ? null : slotsByCell.get(drag.selectedSwapCell);
  const pickerOccupant = joinPickerCell === null ? null : slotsByCell.get(joinPickerCell);

  const focusBoardCell = useCallback((cell: number) => {
    boardRef.current?.querySelector<HTMLButtonElement>(`button[data-cell="${cell}"]`)?.focus();
  }, [boardRef]);

  const clearResetTimer = useCallback(() => {
    if (resetTimerRef.current !== null) {
      window.clearTimeout(resetTimerRef.current);
      resetTimerRef.current = null;
    }
  }, []);

  useEffect(() => {
    return () => clearResetTimer();
  }, [clearResetTimer]);

  useEffect(() => {
    if (developerMode) return;
    clearResetTimer();
    setResetConfirm(false);
    setDeleteConfirm(null);
  }, [developerMode, clearResetTimer]);

  useEffect(() => {
    if (!deleteConfirm) return;
    if (deleteConfirm.kind === "piece" && !slotsByCell.has(deleteConfirm.cell)) {
      setDeleteConfirm(null);
    } else if (deleteConfirm.kind === "all" && removableSlotCount === 0) {
      setDeleteConfirm(null);
    }
  }, [deleteConfirm, slotsByCell, removableSlotCount]);

  const runDeveloperAction = async (action: DeveloperFormationAction): Promise<boolean> => {
    if (!developerMode || !onDeveloperFormationAction) return false;
    if (
      (action.type === "return_piece" || action.type === "remove_piece") &&
      slotsByCell.get(action.cell)?.royal
    ) {
      onHint("로얄 기물은 진영에서 제거할 수 없습니다.");
      return false;
    }
    if (devBusyRef.current) return false;
    devBusyRef.current = true;
    setDevBusy(true);
    drag.resetSelection();
    const targetCell =
      action.type === "return_piece" || action.type === "remove_piece" ? action.cell : null;
    const targetName = targetCell === null ? null : pieceByCell.get(targetCell)?.name ?? null;
    try {
      const ok = await onDeveloperFormationAction(action);
      if (!ok) return false;
      clearResetTimer();
      setResetConfirm(false);
      if (action.type === "return_piece" && targetName) {
        onHint(`${targetName}을(를) 진영에서 제거하고 인벤토리로 반환했습니다.`);
      } else if (action.type === "remove_piece" && targetName) {
        onHint(`${targetName}을(를) 진영에서 완전히 제거했습니다.`);
      } else if (action.type === "clear") {
        onHint("로얄 기물을 제외한 모든 기물을 인벤토리로 반환했습니다.");
      } else if (action.type === "delete_all") {
        onHint("로얄 기물을 제외한 모든 기물을 시작 진영에서 삭제했습니다.");
      } else if (action.type === "reset") {
        onHint("기본 시작 진영으로 복원했습니다. 기존에 배치한 보유 기물은 인벤토리로 반환됩니다.");
      }
      return true;
    } finally {
      devBusyRef.current = false;
      setDevBusy(false);
    }
  };

  const handleConfirmDeveloperDelete = async () => {
    if (!deleteConfirm || devBusy) return;
    const action: DeveloperFormationAction =
      deleteConfirm.kind === "piece"
        ? { type: "remove_piece", cell: deleteConfirm.cell }
        : { type: "delete_all" };
    const ok = await runDeveloperAction(action);
    if (ok) setDeleteConfirm(null);
  };

  const handleResetFormationClick = () => {
    if (devBusy) return;
    if (!resetConfirm) {
      clearResetTimer();
      setResetConfirm(true);
      resetTimerRef.current = window.setTimeout(() => {
        resetTimerRef.current = null;
        setResetConfirm(false);
      }, 3000);
      return;
    }
    clearResetTimer();
    setResetConfirm(false);
    void runDeveloperAction({ type: "reset" });
  };

  useEffect(() => {
    if (pendingAction || drag.selectedSwapCell !== null || drag.selectedJoinId !== null) {
      setJoinPickerCell(null);
    }
  }, [pendingAction, drag.selectedSwapCell, drag.selectedJoinId]);

  useEffect(() => {
    if (joinPickerCell === null) return;
    joinPickerRef.current?.querySelector("button")?.focus({ preventScroll: true });
    const onPointerDown = (event: PointerEvent) => {
      if (joinPickerRef.current && !joinPickerRef.current.contains(event.target as Node)) {
        setJoinPickerCell(null);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        setJoinPickerCell(null);
        focusBoardCell(joinPickerCell);
      }
    };
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [joinPickerCell, focusBoardCell]);

  const findPieceRect = (pieceId: number, fallbackCell: number): DOMRect | null => {
    const pieceImg =
      boardRef.current?.querySelector<HTMLElement>(`.piece[data-piece-id="${pieceId}"] .piece-image`)
      ?? boardRef.current?.querySelector<HTMLElement>(`.piece[data-piece-id="${pieceId}"]`)
      ?? boardRef.current?.querySelector<HTMLElement>(`.square[data-cell="${fallbackCell}"]`);
    return pieceImg?.getBoundingClientRect() ?? null;
  };

  return (
    <div className="expedition-board-stage-wrap hub-board-stage-wrap">
      {developerMode && onDeveloperFormationAction && (
        <div className="dev-board-toolbar" role="region" aria-label="시작 진영 개발자 도구">
          <div className="dev-board-toolbar-main">
            <span className="dev-badge">DEV</span>
            <div className="dev-board-toolbar-actions">
              <button
                type="button"
                className="dev-board-btn"
                disabled={devBusy || !snapshot || removableSlotCount === 0}
                title="로얄 기물을 제외한 모든 기물을 인벤토리로 반환합니다."
                onClick={() => void runDeveloperAction({ type: "clear" })}
              >
                진영 비우기
              </button>
              <button
                type="button"
                className="dev-board-btn is-danger"
                disabled={devBusy || !snapshot || removableSlotCount === 0}
                title="로얄 기물을 제외한 모든 기물을 진영과 인벤토리에서 삭제합니다."
                onClick={() => setDeleteConfirm({ kind: "all" })}
              >
                전체삭제
              </button>
              <button
                type="button"
                className={`dev-board-btn${resetConfirm ? " is-confirming" : ""}`}
                disabled={devBusy || !snapshot}
                onBlur={() => {
                  if (!resetConfirm) return;
                  clearResetTimer();
                  setResetConfirm(false);
                }}
                onClick={handleResetFormationClick}
                title="기본 시작 진영으로 복원합니다. 기존에 배치한 보유 기물은 인벤토리로 반환됩니다."
              >
                {resetConfirm ? "정말 복원? (재클릭)" : "기본 진영 복원"}
              </button>
            </div>
          </div>
          <p className="dev-board-shortcut-hint">
            좌클릭: 삭제 / Shift+좌클릭: 인벤토리 반환 · 로얄 기물 유지
          </p>
          {deleteConfirm && (
            <div
              className="sacrifice-confirm-box"
              role="alertdialog"
              aria-label={
                deleteConfirm.kind === "piece" ? "진영 기물 삭제 확인" : "진영 전체 삭제 확인"
              }
            >
              <p>
                {deleteConfirm.kind === "piece" ? (
                  <>
                    정말 <strong>{deleteConfirm.name}</strong> 기물을 삭제하시겠습니까?
                    진영과 인벤토리에서 완전히 제거되며 되돌릴 수 없습니다.
                  </>
                ) : (
                  <>
                    정말 시작 진영의 모든 비로얄 기물을 삭제하시겠습니까? 시작 진영에 배치된
                    보유 기물은 인벤토리에서도 제거되며 되돌릴 수 없습니다.
                  </>
                )}
              </p>
              <div className="sacrifice-confirm-actions">
                <button
                  type="button"
                  className="secondary"
                  disabled={devBusy}
                  onClick={() => setDeleteConfirm(null)}
                >
                  취소
                </button>
                <button
                  type="button"
                  className="primary danger"
                  disabled={devBusy}
                  onClick={() => void handleConfirmDeveloperDelete()}
                >
                  {devBusy
                    ? "삭제 중..."
                    : deleteConfirm.kind === "piece"
                      ? "삭제 확인"
                      : "전체 삭제 확인"}
                </button>
              </div>
            </div>
          )}
        </div>
      )}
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
            const isJoinEmptyValid = drag.activeMode === "join" && !slot;
            const isJoinReplaceValid = drag.activeMode === "join" && slot && !slot.royal;
            const isJoinBlocked = drag.activeMode === "join" && slot?.royal;
            const isSwapEmptyValid = drag.activeMode === "swap" && !isSwapOrigin && !slot;
            const isSwapExchangeValid = drag.activeMode === "swap" && !isSwapOrigin && Boolean(slot);
            const isJoinPickerOpen = joinPickerCell === cell;

            const validTargetType = isJoinEmptyValid || isSwapEmptyValid
              ? "empty"
              : isJoinReplaceValid || isSwapExchangeValid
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
              slot && drag.activeMode !== "join" ? "is-draggable-slot" : "",
              isSwapOrigin ? "is-swap-origin" : "",
              isJoinEmptyValid || isSwapEmptyValid ? "is-recruit-empty" : "",
              isJoinReplaceValid || isSwapExchangeValid ? "is-recruit-replace" : "",
              isJoinBlocked || (drag.activeMode === "swap" && isSwapOrigin) ? "is-recruit-dimmed" : "",
              isPreviewTarget || isJoinPickerOpen ? "is-recruit-preview-cell" : "",
              isBlockedHover ? "is-royal-locked-hover" : "",
              isLanding ? "is-landing" : "",
            ]
              .filter(Boolean)
              .join(" ");

            const ariaLabel = slot
              ? `${square} ${slot.name}${slot.royal ? (isJoinBlocked ? " · 로얄 교체 불가" : " · 로얄") : ""}`
              : `${square} 빈 칸`;

            const canClick =
              Boolean(slot) ||
              drag.selectedJoinId !== null ||
              drag.selectedSwapCell !== null ||
              (enableJoinPicker && availableInventoryPieces.length > 0);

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
                onClick={(event: ReactMouseEvent<HTMLButtonElement>) => {
                  if (drag.consumeSuppressedClick()) return;
                  if (developerMode && onDeveloperFormationAction && slot && drag.selectedJoinId === null) {
                    setJoinPickerCell(null);
                    if (event.shiftKey) {
                      void runDeveloperAction({ type: "return_piece", cell });
                      return;
                    }
                    if (slot.royal) {
                      onHint("로얄 기물은 진영에서 제거할 수 없습니다.");
                      return;
                    }
                    setDeleteConfirm({
                      kind: "piece",
                      cell,
                      name: piece?.name ?? slot.name,
                    });
                    return;
                  }
                  if (
                    enableJoinPicker &&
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
                      drag.selectedSwapCell === slot.cell ? "is-selected" : "",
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
                    <span className="expedition-board-replace-badge">
                      {drag.activeMode === "join" ? "교체" : "⇄ 교환"}
                    </span>
                  )}
                </span>
              )}

              {drag.blockedHoverCell !== null && drag.activeMode === "join" && slotsByCell.has(drag.blockedHoverCell) && (
                <span
                  className="expedition-board-cell-overlay"
                  style={formationCellStyle(drag.blockedHoverCell)}
                  aria-hidden="true"
                >
                  <span className="expedition-board-locked-badge">로얄 교체 불가</span>
                </span>
              )}
            </div>
          }
        />
      </BoardFrame>

      {selectedSlot && !selectedSlot.royal && (
        <div className="expedition-board-pop-actions hub-formation-actions">
          {enableJoinPicker && availableInventoryPieces.length > 0 && (
            <button
              type="button"
              className="expedition-board-pop-cancel"
              disabled={drag.busy}
              onClick={() => {
                drag.resetSelection();
                setJoinPickerCell(selectedSlot.cell);
              }}
            >
              보유 기물로 교체
            </button>
          )}
          <button
            type="button"
            className="expedition-board-pop-cancel"
            disabled={drag.busy}
            onClick={drag.returnSelectedPiece}
          >
            배치 해제
          </button>
        </div>
      )}

      {joinPickerCell !== null && (
        <div
          ref={joinPickerRef}
          className="expedition-board-popover hub-join-picker-pop"
          role="dialog"
          aria-label={pickerOccupant ? "기물 교체 선택" : "기물 합류 선택"}
          style={{ left: joinPickerStyle.left, top: joinPickerStyle.top }}
        >
          <p className="expedition-board-pop-question">
            <span>{cellSquareName(joinPickerCell).toUpperCase()}</span> 칸에 {pickerOccupant ? "교체할" : "합류시킬"} 기물을 선택하세요
          </p>
          <div className="hub-join-picker-list">
            {availableInventoryPieces.map((owned) => (
              <button
                key={owned.id}
                type="button"
                data-owned-piece-id={owned.id}
                className="hub-join-picker-item"
                onClick={() => {
                  setJoinPickerCell(null);
                  drag.stageJoinForCell(owned, joinPickerCell);
                }}
              >
                <PieceImage pieceKey={owned.key} owner={0} name={owned.name} />
                <span>
                  <strong>{owned.name}</strong>
                  {owned.random_abilities.length > 0 && (
                    <small>{owned.random_abilities.map((ability) => ability.name).join(", ")}</small>
                  )}
                </span>
              </button>
            ))}
          </div>
          <div className="expedition-board-pop-actions">
            <button
              type="button"
              className="expedition-board-pop-cancel"
              onClick={() => {
                setJoinPickerCell(null);
                focusBoardCell(joinPickerCell);
              }}
            >
              닫기
            </button>
          </div>
        </div>
      )}

      {pendingAction?.kind === "join" && (
        <div
          ref={popoverRef}
          className={`expedition-board-popover expedition-recruit-confirm-pop ${pendingAction.targetSlot ? "is-replace" : "is-empty"}`}
          role="dialog"
          aria-label={pendingAction.targetSlot ? "기물 교체 확인" : "기물 합류 확인"}
          style={{ left: popoverStyle.left, top: popoverStyle.top }}
        >
          <p className="expedition-board-pop-question">
            {pendingAction.targetSlot
              ? `${pendingAction.targetSlot.name}을(를) 인벤토리로 돌려보내고 교체하시겠습니까?`
              : "시작 포지션에 이 기물을 합류시키시겠습니까?"}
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
                배치 위치: <span>{cellSquareName(pendingAction.targetCell).toUpperCase()}</span>
              </span>
            </div>
          </div>
          <div className="expedition-board-pop-actions">
            <button
              type="button"
              className="primary"
              disabled={drag.busy}
              onClick={drag.commitPending}
            >
              {pendingAction.targetSlot ? "교체 확정" : "합류 확정"}
            </button>
            <button
              type="button"
              className="expedition-board-pop-cancel"
              disabled={drag.busy}
              autoFocus
              onClick={() => {
                drag.cancelPending();
                focusBoardCell(pendingAction.targetCell);
              }}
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
          aria-label={pendingAction.targetSlot ? "위치 교환 확인" : "위치 이동 확인"}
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
                  {pendingAction.fromSlot.name} (<span>{cellSquareName(pendingAction.fromSlot.cell).toUpperCase()}</span>)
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
                  {pendingAction.targetSlot.name} (<span>{cellSquareName(pendingAction.toCell).toUpperCase()}</span>)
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
                  <span>{cellSquareName(pendingAction.fromSlot.cell).toUpperCase()} → {cellSquareName(pendingAction.toCell).toUpperCase()}</span> 이동
                </span>
              </div>
            </div>
          )}
          <div className="expedition-board-pop-actions">
            <button
              type="button"
              className="primary"
              disabled={drag.busy}
              onClick={drag.commitPending}
            >
              {pendingAction.mode === "exchange" ? "교환 확정" : "이동 확정"}
            </button>
            <button
              type="button"
              className="expedition-board-pop-cancel"
              disabled={drag.busy}
              autoFocus
              onClick={() => {
                drag.cancelPending();
                focusBoardCell(pendingAction.fromSlot.cell);
              }}
            >
              취소
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
