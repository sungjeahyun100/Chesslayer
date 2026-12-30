import { useInspectionShortcut } from "../board/useInspectionShortcut";
import { useMemo, useRef, useState, type RefObject } from "react";
import { useAnchoredCellPopover } from "../board/boardDrag";
import { BoardPiece } from "../board/BoardPiece";
import { ChessBoard, BoardSquare } from "../board/ChessBoard";
import { cellSquareName } from "../board/boardCoords";
import { PieceImage } from "../PieceImage";
import type { Command, Piece, RestOption, Snapshot } from "../types";
import type { RecruitPlacement, RestHubView } from "./expeditionView";
import type { RecruitDragController } from "./useRecruitDrag";

export interface HoveredBoardInfo {
  square: string;
  piece?: Piece;
  deadOption?: RestOption;
}

export function RestBoard({
  state,
  hub,
  boardRef,
  drag,
  selectedGhostId,
  landingCell,
  revivedCell,
  inspectingPieceId,
  send,
  onSelectLivingPiece,
  onSelectGhost,
  onCloseGhost,
  onInspectLiving,
  onInspectDead,
  onHoverInfo,
  onClearSlot,
  onRevived,
}: {
  state: Snapshot;
  hub: RestHubView;
  boardRef: RefObject<HTMLDivElement | null>;
  drag: RecruitDragController;
  selectedGhostId: number | null;
  landingCell: number | null;
  revivedCell: number | null;
  inspectingPieceId: number | null;
  send: (command: Command) => boolean;
  onSelectLivingPiece: (piece: Piece, rect: DOMRect | null) => void;
  onSelectGhost: (option: RestOption) => void;
  onCloseGhost: () => void;
  onInspectLiving: (piece: Piece, rect: DOMRect | null) => void;
  onInspectDead: (option: RestOption, rect: DOMRect | null) => void;
  onHoverInfo: (info: HoveredBoardInfo | null) => void;
  onClearSlot: () => void;
  onRevived: (cell: number) => void;
}) {
  const popoverRef = useRef<HTMLDivElement>(null);
  const [hoveredCell, setHoveredCell] = useState<number | null>(null);

  const placementByCell = useMemo(
    () => new Map<number, RecruitPlacement>(hub.recruit_placements.map((p) => [p.cell, p])),
    [hub.recruit_placements],
  );
  const reviveCostById = useMemo(
    () => new Map(hub.revive_costs.map((entry) => [entry.piece_id, entry])),
    [hub.revive_costs],
  );

  const livingByCell = useMemo(
    () => new Map(state.next_battle_pieces.map((p) => [p.cell, p])),
    [state.next_battle_pieces],
  );
  const deadGhosts = useMemo(
    () => state.rest_options.filter((p) => p.dead && p.origin !== null),
    [state.rest_options],
  );
  const deadByOrigin = useMemo(
    () => new Map(deadGhosts.map((p) => [p.origin!, p])),
    [deadGhosts],
  );

  const isRecruitActive = drag.isDragging || drag.pendingConfirm !== null;
  const previewCell = drag.previewCell;
  const activeOffer = drag.activeOffer;
  const pendingConfirm = drag.pendingConfirm;

  const selectedGhost = !pendingConfirm && selectedGhostId !== null
    ? deadGhosts.find((p) => p.id === selectedGhostId) ?? null
    : null;
  const selectedGhostCost = selectedGhost ? reviveCostById.get(selectedGhost.id) : undefined;

  const anchoredCell = pendingConfirm?.placement.cell ?? selectedGhost?.origin ?? null;
  const popoverStyle = useAnchoredCellPopover(boardRef, popoverRef, anchoredCell, 280, 160);

  const replacedLiving = pendingConfirm?.placement.replace_id != null
    ? state.next_battle_pieces.find((p) => p.id === pendingConfirm.placement.replace_id)
    : undefined;
  const replacedDead = pendingConfirm?.placement.replace_id != null
    ? deadGhosts.find((p) => p.id === pendingConfirm.placement.replace_id)
    : undefined;
  const replacedSummary = replacedLiving
    ? { key: replacedLiving.image_key ?? replacedLiving.key, name: replacedLiving.name, dead: false }
    : replacedDead
      ? { key: replacedDead.key, name: replacedDead.name, dead: true }
      : null;

  const findPieceRect = (pieceId: number, fallbackCell: number): DOMRect | null => {
    const pieceImg =
      boardRef.current?.querySelector<HTMLElement>(`.piece[data-piece-id="${pieceId}"] .piece-image`)
      ?? boardRef.current?.querySelector<HTMLElement>(`.piece[data-piece-id="${pieceId}"]`)
      ?? boardRef.current?.querySelector<HTMLElement>(`.square[data-cell="${fallbackCell}"]`);
    return pieceImg?.getBoundingClientRect() ?? null;
  };

  useInspectionShortcut("expedition", (source) => {
    const cell = Number(source.dataset.cell);
    const living = livingByCell.get(cell);
    const dead = deadByOrigin.get(cell);
    if (living) onInspectLiving(living, findPieceRect(living.id, cell));
    else if (dead) onInspectDead(dead, findPieceRect(dead.id, cell));
  });

  return (
    <div className="expedition-board-stage-wrap">
      <div
        ref={boardRef}
        className={`board-frame expedition-board-frame ${isRecruitActive ? "is-recruit-active" : ""}`}
      >
        <div className="rank-labels" aria-hidden="true">
          {"87654321".split("").map((r) => (
            <span key={r}>{r}</span>
          ))}
        </div>

        <div className="board-stage">
          <ChessBoard
            role="group"
            aria-label="8x8 배치 보드"
            onContextMenu={(event) => event.preventDefault()}
            renderSquare={(cell) => {
              const square = cellSquareName(cell);
              const living = livingByCell.get(cell);
              const dead = !living ? deadByOrigin.get(cell) : undefined;
              const placement = placementByCell.get(cell);

              const recruitValid = isRecruitActive && Boolean(placement);
              const recruitEmpty = recruitValid && placement?.replace_id === null;
              const recruitReplace = recruitValid && placement?.replace_id !== null;
              const recruitDimmed = isRecruitActive && !placement;
              const isPreviewTarget = previewCell === cell;
              const isRoyalLockedHover =
                drag.blockedHoverCell === cell && Boolean(living?.royal);
              const isSelectedGhost = selectedGhost?.origin === cell;
              const isLanding = landingCell === cell;
              const isReviving = revivedCell === cell;

              const squareClasses = [
                "expedition-board-square",
                living ? "has-living" : dead ? "has-dead" : "is-vacant",
                living?.royal ? "is-royal-square" : "",
                recruitEmpty ? "is-recruit-empty" : "",
                recruitReplace ? "is-recruit-replace" : "",
                recruitDimmed ? "is-recruit-dimmed" : "",
                isPreviewTarget ? "is-recruit-preview-cell" : "",
                isRoyalLockedHover ? "is-royal-locked-hover" : "",
                isSelectedGhost ? "is-ghost-selected" : "",
                isLanding ? "is-landing" : "",
                isReviving ? "is-reviving" : "",
              ]
                .filter(Boolean)
                .join(" ");

              const ariaLabel = living
                ? `${square} ${living.name}${living.royal ? " · 로얄" : ""}`
                : dead
                  ? `${square} ${dead.name} · 전사`
                  : `${square} 빈 칸`;

              return (
                <BoardSquare
                  key={cell}
                  cell={cell}
                  data-cell={cell}
                  data-square={square}
                  data-piece-id={living?.id ?? dead?.id}
                  data-inspect={living || dead ? "expedition" : undefined}
                  data-inspect-selected={isSelectedGhost || undefined}
                  data-royal={living?.royal ? "true" : undefined}
                  data-dead={dead ? "true" : undefined}
                  data-recruit-valid={recruitValid ? (recruitReplace ? "replace" : "empty") : undefined}
                  className={squareClasses}
                  disabled={living ? hub.evolve_done : !dead}
                  aria-label={ariaLabel}
                  onMouseEnter={() => {
                    setHoveredCell(cell);
                    if (living) onHoverInfo({ square, piece: living });
                    else if (dead) onHoverInfo({ square, deadOption: dead });
                    else onHoverInfo(null);
                  }}
                  onMouseLeave={() => {
                    setHoveredCell((cur) => (cur === cell ? null : cur));
                    onHoverInfo(null);
                  }}
                  onFocus={() => {
                    setHoveredCell(cell);
                    if (living) onHoverInfo({ square, piece: living });
                    else if (dead) onHoverInfo({ square, deadOption: dead });
                  }}
                  onBlur={() => {
                    setHoveredCell((cur) => (cur === cell ? null : cur));
                    onHoverInfo(null);
                  }}
                  onClick={() => {
                    if (isRecruitActive) return;
                    if (living) {
                      onCloseGhost();
                      onSelectLivingPiece(living, findPieceRect(living.id, cell));
                    } else if (dead) {
                      onSelectGhost(dead);
                    }
                  }}
                />
              );
            }}
            pieces={
              <div className="piece-layer">
                {state.next_battle_pieces.map((piece) => {
                  const replacedPreview =
                    isRecruitActive && previewCell === piece.cell && Boolean(placementByCell.get(piece.cell));
                  const isHovered = !hub.evolve_done && !isRecruitActive && hoveredCell === piece.cell;
                  return (
                    <div
                      key={piece.id}
                      className={`expedition-board-piece-wrap ${isHovered ? "is-hovered" : ""} ${replacedPreview ? "is-replaced-fade" : ""} ${landingCell === piece.cell ? "is-landing" : ""} ${revivedCell === piece.cell ? "is-reviving" : ""}`}
                    >
                      <BoardPiece
                        piece={piece}
                        usesMoveRights={false}
                        inspectHidden={inspectingPieceId === piece.id}
                      />
                    </div>
                  );
                })}

                {deadGhosts.map((dead) => {
                  const cell = dead.origin!;
                  const replacedPreview =
                    isRecruitActive && previewCell === cell && Boolean(placementByCell.get(cell));
                  const isHovered = !isRecruitActive && hoveredCell === cell;
                  return (
                    <span
                      key={`ghost-${dead.id}`}
                      className={`piece expedition-dead-ghost ${isHovered ? "is-hovered" : ""} ${selectedGhost?.id === dead.id ? "is-selected" : ""} ${replacedPreview ? "is-replaced-fade" : ""} ${inspectingPieceId === dead.id ? "inspect-hidden" : ""}`}
                      data-piece-id={dead.id}
                      data-cell={cell}
                      style={{
                        left: `${(cell % 8) * 12.5}%`,
                        top: `${Math.floor(cell / 8) * 12.5}%`,
                      }}
                      aria-hidden="true"
                    >
                      <PieceImage pieceKey={dead.key} owner={0} />
                      <span className="expedition-dead-tag">전사</span>
                    </span>
                  );
                })}

                {isRecruitActive && activeOffer && previewCell !== null && (() => {
                  const isReplace = placementByCell.get(previewCell)?.replace_id != null;
                  return (
                    <span
                      className={`piece expedition-recruit-preview ${isReplace ? "is-replace" : "is-empty"}`}
                      data-preview-cell={previewCell}
                      style={{
                        left: `${(previewCell % 8) * 12.5}%`,
                        top: `${Math.floor(previewCell / 8) * 12.5}%`,
                      }}
                      aria-hidden="true"
                    >
                      <PieceImage pieceKey={activeOffer.key} owner={0} />
                      {isReplace && (
                        <span className="expedition-board-replace-badge">⇄ 교체</span>
                      )}
                    </span>
                  );
                })()}

                {drag.blockedHoverCell !== null && livingByCell.get(drag.blockedHoverCell)?.royal && (
                  <span
                    className="expedition-board-cell-overlay"
                    style={{
                      left: `${(drag.blockedHoverCell % 8) * 12.5}%`,
                      top: `${Math.floor(drag.blockedHoverCell / 8) * 12.5}%`,
                    }}
                    aria-hidden="true"
                  >
                    <span className="expedition-board-locked-badge">★ 교체 불가</span>
                  </span>
                )}
              </div>
            }
          />
        </div>

        <div className="file-labels" aria-hidden="true">
          {"abcdefgh".split("").map((f) => (
            <span key={f}>{f}</span>
          ))}
        </div>
      </div>

      {pendingConfirm && (
        <div
          ref={popoverRef}
          className={`expedition-board-popover expedition-recruit-confirm-pop ${replacedSummary ? "is-replace" : "is-empty"}`}
          role="dialog"
          aria-label="영입 확인"
          style={{ left: popoverStyle.left, top: popoverStyle.top }}
        >
          <p className="expedition-board-pop-question">
            {replacedSummary
              ? "기존 기물을 이 기물로 교체하시겠습니까?"
              : "이 위치에 해당 기물을 영입하시겠습니까?"}
          </p>

          {replacedSummary ? (
            <div className="expedition-recruit-compare">
              <div className="expedition-recruit-compare-unit is-old">
                <PieceImage pieceKey={replacedSummary.key} owner={0} name={replacedSummary.name} />
                <span>
                  {replacedSummary.name}
                  {replacedSummary.dead ? " (전사)" : ""}
                </span>
              </div>
              <span className="expedition-recruit-compare-arrow" aria-hidden="true">
                ⇄
              </span>
              <div className="expedition-recruit-compare-unit is-new">
                <PieceImage
                  pieceKey={pendingConfirm.offer.key}
                  owner={0}
                  name={pendingConfirm.offer.name}
                />
                <span>{pendingConfirm.offer.name}</span>
              </div>
            </div>
          ) : (
            <div className="expedition-recruit-single-preview">
              <PieceImage
                pieceKey={pendingConfirm.offer.key}
                owner={0}
                name={pendingConfirm.offer.name}
              />
              <span>
                {pendingConfirm.offer.name} · {cellSquareName(pendingConfirm.placement.cell).toUpperCase()}
              </span>
            </div>
          )}

          <div className="expedition-board-pop-actions">
            <button type="button" className="primary" onClick={drag.commitConfirm}>
              결정
            </button>
            <button type="button" className="expedition-board-pop-cancel" onClick={drag.cancelConfirm}>
              취소
            </button>
          </div>
        </div>
      )}

      {selectedGhost && !pendingConfirm && (
        <div
          ref={popoverRef}
          className="expedition-board-popover expedition-ghost-pop"
          role="dialog"
          aria-label="사망 기물 관리"
          style={{ left: popoverStyle.left, top: popoverStyle.top }}
        >
          <div className="expedition-ghost-pop-head">
            <div className="expedition-ghost-pop-thumb">
              <PieceImage pieceKey={selectedGhost.key} owner={0} name={selectedGhost.name} />
            </div>
            <div>
              <strong>
                {selectedGhost.name} · {selectedGhost.square.toUpperCase()} (전사)
              </strong>
              <p>
                {selectedGhost.upgrades.length > 0 ? `강화 ${selectedGhost.upgrades.length}단계 유지 · ` : ""}
                {selectedGhostCost
                  ? `부활 비용 ${selectedGhostCost.revive_cost}G (보유 ${state.gold}G)`
                  : "부활 비용 정보 없음"}
              </p>
            </div>
          </div>

          {hub.revive_done && (
            <p className="expedition-ghost-pop-warn">
              이번 휴식의 기물 부활은 이미 완료했습니다.
            </p>
          )}
          {!hub.revive_done && !selectedGhost.can_revive && (
            <p className="expedition-ghost-pop-warn">
              원래 위치에 다른 기물이 있어 부활할 수 없습니다. 자리를 비워 공간을 정리하세요.
            </p>
          )}
          {!hub.revive_done && selectedGhost.can_revive && selectedGhostCost && state.gold < selectedGhostCost.revive_cost && (
            <p className="expedition-ghost-pop-warn">
              금화가 부족합니다. ({selectedGhostCost.revive_cost}G 필요)
            </p>
          )}

          <div className="expedition-board-pop-actions">
            <button
              type="button"
              className="primary"
              disabled={
                hub.revive_done
                || !selectedGhost.can_revive
                || !selectedGhostCost
                || state.gold < selectedGhostCost.revive_cost
              }
              onClick={() => {
                const originCell = selectedGhost.origin;
                if (send({ type: "rest_revive", id: selectedGhost.id }) && originCell !== null) {
                  onRevived(originCell);
                }
              }}
            >
              {hub.revive_done
                ? "부활 완료 (0/1)"
                : selectedGhostCost
                  ? `부활 (${selectedGhostCost.revive_cost}G)`
                  : "부활"}
            </button>
            <button
              type="button"
              className="expedition-board-pop-cancel"
              onClick={() => {
                if (
                  send({
                     type: "rest_clear_slot", piece_id: selectedGhost.id 
                  })
                ) {
                  onClearSlot();
                }
              }}
            >
              자리 비우기
            </button>
            <button type="button" className="text-button" onClick={onCloseGhost}>
              닫기
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
