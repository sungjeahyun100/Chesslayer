import { useLayoutEffect, useMemo, useRef, useState, type RefObject } from "react";
import { BoardPiece } from "../board/BoardPiece";
import { BoardSquare, ChessBoard } from "../board/ChessBoard";
import { cellSquareName } from "../board/boardCoords";
import { PieceImage } from "../PieceImage";
import type { Piece, RestOption } from "../types";
import type { RecruitPlacement } from "./expeditionView";
import type { RecruitDragController } from "./useRecruitDrag";

export interface EventHoverInfo {
  square: string;
  piece?: Piece;
  deadOption?: RestOption;
}

export interface EventReviveConfirm {
  ghost: RestOption;
  cost: number;
  remaining: number;
  canAfford: boolean;
  busy: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

export type EventBoardMode = "recruit" | "enhance" | "revive" | "sacrifice" | "readonly";

function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value));
}

export function EventBoard({
  pieces,
  deadGhosts,
  mode,
  boardRef,
  targetIds,
  selectedIds,
  selectedGhostId = null,
  drag,
  placements = [],
  reviveConfirm = null,
  landingCell = null,
  revivedCell = null,
  rouletteCell = null,
  lockedCell = null,
  explodingCell = null,
  dyingCell = null,
  markedCells,
  incineratingCells,
  hiddenPieceIds,
  highlightCell = null,
  highlightTone = "neutral",
  inspectingPieceId,
  onClickLiving,
  onClickGhost,
  onInspectLiving,
  onInspectDead,
  onHoverInfo,
}: {
  pieces: Piece[];
  deadGhosts: RestOption[];
  mode: EventBoardMode;
  boardRef: RefObject<HTMLDivElement | null>;
  targetIds?: ReadonlySet<number>;
  selectedIds?: ReadonlySet<number>;
  selectedGhostId?: number | null;
  drag?: RecruitDragController;
  placements?: RecruitPlacement[];
  reviveConfirm?: EventReviveConfirm | null;
  landingCell?: number | null;
  revivedCell?: number | null;
  rouletteCell?: number | null;
  lockedCell?: number | null;
  explodingCell?: number | null;
  dyingCell?: number | null;
  markedCells?: ReadonlySet<number>;
  incineratingCells?: ReadonlySet<number>;
  hiddenPieceIds?: ReadonlySet<number>;
  highlightCell?: number | null;
  highlightTone?: "good" | "bad" | "neutral";
  inspectingPieceId: number | null;
  onClickLiving?: (piece: Piece, rect: DOMRect | null) => void;
  onClickGhost?: (option: RestOption) => void;
  onInspectLiving: (piece: Piece, rect: DOMRect | null) => void;
  onInspectDead: (option: RestOption, rect: DOMRect | null) => void;
  onHoverInfo: (info: EventHoverInfo | null) => void;
}) {
  const popoverRef = useRef<HTMLDivElement>(null);
  const [popoverStyle, setPopoverStyle] = useState<{ left: number; top: number }>({ left: 0, top: 0 });
  const [hoveredCell, setHoveredCell] = useState<number | null>(null);

  const placementByCell = useMemo(
    () => new Map<number, RecruitPlacement>(placements.map((p) => [p.cell, p])),
    [placements],
  );

  const visiblePieces = useMemo(
    () => (hiddenPieceIds ? pieces.filter((p) => !hiddenPieceIds.has(p.id)) : pieces),
    [pieces, hiddenPieceIds],
  );

  const livingByCell = useMemo(
    () => new Map(visiblePieces.map((p) => [p.cell, p])),
    [visiblePieces],
  );

  const deadByOrigin = useMemo(() => {
    const map = new Map<number, RestOption>();
    for (const dead of deadGhosts) {
      if (dead.origin !== null && (!hiddenPieceIds || !hiddenPieceIds.has(dead.id))) {
        map.set(dead.origin, dead);
      }
    }
    return map;
  }, [deadGhosts, hiddenPieceIds]);

  const isRecruitActive = Boolean(drag && (drag.isDragging || drag.pendingConfirm !== null));
  const previewCell = drag?.previewCell ?? null;
  const activeOffer = drag?.activeOffer ?? null;
  const pendingConfirm = drag?.pendingConfirm ?? null;

  const anchoredCell =
    pendingConfirm?.placement.cell ?? reviveConfirm?.ghost.origin ?? null;

  useLayoutEffect(() => {
    if (anchoredCell === null || !boardRef.current) return;
    const position = () => {
      const squareEl = boardRef.current?.querySelector<HTMLElement>(`.square[data-cell="${anchoredCell}"]`);
      const pop = popoverRef.current;
      if (!squareEl || !pop) return;
      const sq = squareEl.getBoundingClientRect();
      const popW = pop.offsetWidth || 290;
      const popH = pop.offsetHeight || 165;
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
  }, [anchoredCell, boardRef, pendingConfirm, reviveConfirm]);

  const replacedLiving =
    pendingConfirm?.placement.replace_id != null
      ? visiblePieces.find((p) => p.id === pendingConfirm.placement.replace_id)
      : undefined;
  const replacedDead =
    pendingConfirm?.placement.replace_id != null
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

  return (
    <div className="expedition-board-stage-wrap expedition-event-board-wrap">
      <div
        ref={boardRef}
        className={`board-frame expedition-board-frame expedition-event-board-frame is-mode-${mode} ${isRecruitActive ? "is-recruit-active" : ""}`}
      >
        <div className="rank-labels" aria-hidden="true">
          {"87654321".split("").map((r) => (
            <span key={r}>{r}</span>
          ))}
        </div>

        <div className="board-stage">
          <ChessBoard
            role="group"
            aria-label="이벤트 보드"
            onContextMenu={(event) => {
              const bounds = event.currentTarget.getBoundingClientRect();
              const file = Math.floor(((event.clientX - bounds.left) / bounds.width) * 8);
              const rank = Math.floor(((event.clientY - bounds.top) / bounds.height) * 8);
              if (file < 0 || file >= 8 || rank < 0 || rank >= 8) return;
              const cell = rank * 8 + file;
              const living = livingByCell.get(cell);
              if (living) {
                event.preventDefault();
                onInspectLiving(living, findPieceRect(living.id, cell));
                return;
              }
              const dead = deadByOrigin.get(cell);
              if (dead) {
                event.preventDefault();
                onInspectDead(dead, findPieceRect(dead.id, cell));
              }
            }}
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
                Boolean(drag && drag.blockedHoverCell === cell && living?.royal);

              const isLivingTarget = Boolean(
                living && (mode === "enhance" || mode === "sacrifice") && targetIds?.has(living.id),
              );
              const isLivingNonTarget = Boolean(
                living && (mode === "enhance" || mode === "sacrifice") && !targetIds?.has(living.id),
              );
              const isGhostTarget = Boolean(
                dead && mode === "revive" && targetIds?.has(dead.id),
              );
              const isGhostNonTarget = Boolean(
                dead && mode === "revive" && !targetIds?.has(dead.id),
              );
              const isSacrificeSelected = Boolean(
                living && mode === "sacrifice" && selectedIds?.has(living.id),
              );
              const isSelectedGhost = Boolean(dead && selectedGhostId === dead.id);
              const isTarget = isLivingTarget || isGhostTarget;

              const squareClasses = [
                "expedition-board-square",
                living ? "has-living" : dead ? "has-dead" : "is-vacant",
                living?.royal ? "is-royal-square" : "",
                recruitEmpty ? "is-recruit-empty" : "",
                recruitReplace ? "is-recruit-replace" : "",
                recruitDimmed ? "is-recruit-dimmed" : "",
                isPreviewTarget ? "is-recruit-preview-cell" : "",
                isRoyalLockedHover ? "is-royal-locked-hover" : "",
                isLivingTarget ? "is-event-target is-enhance-or-sacrifice-target" : "",
                isLivingNonTarget || isGhostNonTarget ? "is-event-non-target" : "",
                isGhostTarget ? "is-revive-target" : "",
                isSacrificeSelected ? "is-sacrifice-selected" : "",
                isSelectedGhost ? "is-ghost-selected" : "",
                landingCell === cell ? "is-landing" : "",
                revivedCell === cell ? "is-reviving is-revived-burst" : "",
                rouletteCell === cell ? "is-roulette-active" : "",
                lockedCell === cell ? "is-roulette-locked" : "",
                explodingCell === cell ? "is-mine-exploding" : "",
                dyingCell === cell ? "is-dying-cell" : "",
                markedCells?.has(cell) ? "is-sacrifice-marked" : "",
                incineratingCells?.has(cell) ? "is-sacrifice-incinerating" : "",
                highlightCell === cell ? `is-event-highlight is-tone-${highlightTone}` : "",
              ]
                .filter(Boolean)
                .join(" ");

              const ariaLabel = living
                ? `${square} ${living.name}${living.royal ? " · 로얄" : ""}${isSacrificeSelected ? " · 제물 선택됨" : isLivingTarget ? " · 선택 가능" : ""}`
                : dead
                  ? `${square} ${dead.name} · 전사${isGhostTarget ? " · 부활 가능" : ""}`
                  : `${square} 빈 칸`;

              return (
                <BoardSquare
                  key={cell}
                  cell={cell}
                  data-cell={cell}
                  data-square={square}
                  data-piece-id={living?.id ?? dead?.id}
                  data-royal={living?.royal ? "true" : undefined}
                  data-dead={dead ? "true" : undefined}
                  data-target={isTarget ? "true" : undefined}
                  data-selected={isSacrificeSelected || isSelectedGhost ? "true" : undefined}
                  data-recruit-valid={recruitValid ? (recruitReplace ? "replace" : "empty") : undefined}
                  className={squareClasses}
                  disabled={!living && !dead}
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
                    if (living && isLivingTarget && onClickLiving) {
                      onClickLiving(living, findPieceRect(living.id, cell));
                    } else if (dead && isGhostTarget && onClickGhost) {
                      onClickGhost(dead);
                    }
                  }}
                />
              );
            }}
            pieces={
              <div className="piece-layer">
                {visiblePieces.map((piece) => {
                  const replacedPreview =
                    isRecruitActive && previewCell === piece.cell && Boolean(placementByCell.get(piece.cell));
                  const isHovered = !isRecruitActive && hoveredCell === piece.cell;
                  const isSacrificeSelected = mode === "sacrifice" && Boolean(selectedIds?.has(piece.id));
                  const isMarked = Boolean(markedCells?.has(piece.cell));
                  const isIncinerating = Boolean(incineratingCells?.has(piece.cell));
                  const isDying = dyingCell === piece.cell;
                  const isRoulette = rouletteCell === piece.cell || lockedCell === piece.cell;

                  return (
                    <div
                      key={piece.id}
                      className={[
                        "expedition-board-piece-wrap",
                        isHovered ? "is-hovered" : "",
                        replacedPreview ? "is-replaced-fade" : "",
                        landingCell === piece.cell ? "is-landing" : "",
                        revivedCell === piece.cell ? "is-reviving" : "",
                        isSacrificeSelected ? "is-sacrifice-selected" : "",
                        isMarked ? "is-sacrifice-marked" : "",
                        isIncinerating ? "is-sacrifice-incinerating" : "",
                        isDying ? "is-dying-piece" : "",
                        isRoulette ? "is-roulette-piece" : "",
                      ]
                        .filter(Boolean)
                        .join(" ")}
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
                  if (dead.origin === null || (hiddenPieceIds && hiddenPieceIds.has(dead.id))) return null;
                  const cell = dead.origin;
                  const replacedPreview =
                    isRecruitActive && previewCell === cell && Boolean(placementByCell.get(cell));
                  const isHovered = !isRecruitActive && hoveredCell === cell;
                  const isReviveTarget = mode === "revive" && Boolean(targetIds?.has(dead.id));
                  return (
                    <span
                      key={`ghost-${dead.id}`}
                      className={[
                        "piece expedition-dead-ghost",
                        isHovered ? "is-hovered" : "",
                        selectedGhostId === dead.id ? "is-selected" : "",
                        isReviveTarget ? "is-revive-target" : "",
                        replacedPreview ? "is-replaced-fade" : "",
                        inspectingPieceId === dead.id ? "inspect-hidden" : "",
                      ]
                        .filter(Boolean)
                        .join(" ")}
                      data-piece-id={dead.id}
                      data-cell={cell}
                      style={{
                        left: `${(cell % 8) * 12.5}%`,
                        top: `${Math.floor(cell / 8) * 12.5}%`,
                      }}
                      aria-hidden="true"
                    >
                      <PieceImage pieceKey={dead.key} owner={0} />
                      <span className="expedition-dead-tag">
                        {isReviveTarget ? "영혼 · 부활 가능" : "전사"}
                      </span>
                    </span>
                  );
                })}

                {mode === "sacrifice" &&
                  visiblePieces
                    .filter((p) => selectedIds?.has(p.id) || markedCells?.has(p.cell))
                    .map((p) => (
                      <span
                        key={`sac-badge-${p.id}`}
                        className="expedition-board-cell-overlay"
                        style={{
                          left: `${(p.cell % 8) * 12.5}%`,
                          top: `${Math.floor(p.cell / 8) * 12.5}%`,
                        }}
                        aria-hidden="true"
                      >
                        <span className="expedition-sacrifice-badge">제물</span>
                      </span>
                    ))}

                {incineratingCells &&
                  Array.from(incineratingCells).map((cell) => (
                    <span
                      key={`incin-${cell}`}
                      className="expedition-board-cell-overlay expedition-incinerate-vfx"
                      style={{
                        left: `${(cell % 8) * 12.5}%`,
                        top: `${Math.floor(cell / 8) * 12.5}%`,
                      }}
                      aria-hidden="true"
                    />
                  ))}

                {explodingCell !== null && (
                  <span
                    className="expedition-board-cell-overlay expedition-mine-blast-vfx"
                    style={{
                      left: `${(explodingCell % 8) * 12.5}%`,
                      top: `${Math.floor(explodingCell / 8) * 12.5}%`,
                    }}
                    aria-hidden="true"
                  />
                )}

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

                {drag && drag.blockedHoverCell !== null && livingByCell.get(drag.blockedHoverCell)?.royal && (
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

      {pendingConfirm && drag && (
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
              : "이 위치에 구조한 기물을 영입하시겠습니까?"}
          </p>

          {replacedSummary ? (
            <>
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
              <p className="expedition-board-pop-subwarn">
                교체 시 {replacedSummary.name}은(는) 로스터에서 제외됩니다.
              </p>
            </>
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
              {replacedSummary ? "교체 확정" : "영입 확정"}
            </button>
            <button type="button" className="expedition-board-pop-cancel" onClick={drag.cancelConfirm}>
              취소
            </button>
          </div>
        </div>
      )}

      {reviveConfirm && !pendingConfirm && (
        <div
          ref={popoverRef}
          className="expedition-board-popover expedition-ghost-pop expedition-event-revive-pop"
          role="dialog"
          aria-label="부활 확인"
          style={{ left: popoverStyle.left, top: popoverStyle.top }}
        >
          <div className="expedition-ghost-pop-head">
            <div className="expedition-ghost-pop-thumb">
              <PieceImage pieceKey={reviveConfirm.ghost.key} owner={0} name={reviveConfirm.ghost.name} />
            </div>
            <div>
              <strong>
                {reviveConfirm.ghost.name} · {reviveConfirm.ghost.square.toUpperCase()} (전사)
              </strong>
              <p>
                {reviveConfirm.ghost.upgrades.length > 0
                  ? `강화 ${reviveConfirm.ghost.upgrades.length}단계 유지 · `
                  : ""}
                {reviveConfirm.cost === 0
                  ? `무료 부활 (남은 횟수 ${reviveConfirm.remaining}회)`
                  : `비용 ${reviveConfirm.cost}G (남은 횟수 ${reviveConfirm.remaining}회)`}
              </p>
            </div>
          </div>

          {!reviveConfirm.canAfford && (
            <p className="expedition-ghost-pop-warn">
              금화가 부족합니다. ({reviveConfirm.cost}G 필요)
            </p>
          )}

          <div className="expedition-board-pop-actions">
            <button
              type="button"
              className="primary"
              disabled={reviveConfirm.busy || !reviveConfirm.canAfford || reviveConfirm.remaining <= 0}
              onClick={reviveConfirm.onConfirm}
            >
              {reviveConfirm.cost === 0 ? "무료 부활 확정" : `부활 확정 (${reviveConfirm.cost}G)`}
            </button>
            <button
              type="button"
              className="expedition-board-pop-cancel"
              onClick={reviveConfirm.onCancel}
            >
              취소
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
