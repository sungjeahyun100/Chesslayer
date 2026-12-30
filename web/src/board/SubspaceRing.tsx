import type { EnemyInspection, Piece, Snapshot } from "../types";
import type { GameInput } from "../game/useGameInput";
import { movePreview } from "../game/inputState";
import type { BoardDrag } from "../game/useBoardDrag";
import type { BoardMove } from "../game/useGamePresentation";
import type { DebugStatusEdit } from "./RunBoard";
import { cellSquareName, cellTopLeftPercent, SUBSPACE_RING } from "./boardCoords";

export function SubspaceRing({
  state,
  input,
  drag,
  inspectedEnemy,
  enemyInspection,
  previewCells,
  lastEnemyMove,
  opening = false,
  closing = false,
  debugStatusEdit,
}: {
  state: Snapshot;
  input: GameInput;
  drag?: BoardDrag;
  inspectedEnemy: Piece | undefined;
  enemyInspection: EnemyInspection | null;
  previewCells: Set<number>;
  lastEnemyMove: BoardMove | null;
  opening?: boolean;
  closing?: boolean;
  debugStatusEdit?: DebugStatusEdit;
}) {
  const cells = state.subspace?.cells ?? SUBSPACE_RING;
  const enemyMoves = new Set(enemyInspection?.moves.map((move) => move.to) ?? []);
  const enemyCaptures = new Set(enemyInspection?.moves.flatMap((move) => move.captures) ?? []);
  const turn = state.turn === 0;
  const statusEditOn = Boolean(debugStatusEdit?.active && state.phase === "combat");
  const draggedPiece = drag?.drag && !drag.drag.returning ? drag.drag.piece : null;
  const moveFrom = draggedPiece?.cell ?? input.selected;
  return (
    <div
      className={`subspace-ring${opening ? " opening" : ""}${closing ? " closing" : ""}`}
      role="group"
      aria-label="아공간 외곽"
      data-testid="subspace-ring"
    >
      {cells.map((entry) => {
        const piece = state.pieces.find((candidate) => candidate.cell === entry.cell);
        const statusEditable = statusEditOn && Boolean(piece && piece.owner <= 1);
        const statusSelected = statusEditable && debugStatusEdit?.selectedPieceId === piece?.id;
        const { legal, manaCost, ambushLabel } = movePreview(state.moves, input.activeAbility ? null : moveFrom, entry.cell);
        const enemyCapture = !!inspectedEnemy && enemyCaptures.has(entry.cell);
        const enemyMove = !!inspectedEnemy && !piece && enemyMoves.has(entry.cell);
        const itemTarget = input.itemTargetsAt(entry.cell).length > 0;
        const selectedAlly = !inspectedEnemy && input.selected === entry.cell;
        const selectedEnemy = inspectedEnemy?.cell === entry.cell;
        const dropCandidate = !!drag?.drag && drag.drag.cell === entry.cell;
        const dropValid = dropCandidate && !!drag.drag?.valid;
        const lastMove = lastEnemyMove?.from === entry.cell || lastEnemyMove?.to === entry.cell;
        const canInspect = input.policy.board
          && state.phase === "combat"
          && !input.promotion
          && !state.effect_choice
          && (piece?.owner === 1 || (!piece && !!inspectedEnemy) || turn);
        const label = `${cellSquareName(entry.cell, cells)}${piece ? ` ${piece.name}` : " 아공간 빈 칸"}${legal ? " 이동 가능" : ""}${manaCost !== null ? ` 마나 ${manaCost}` : ""}${itemTarget ? " 소모품 대상" : ""}`;
        const pieceTitle = piece
          ? `${piece.name} · 아공간(상대 공격·효과 불가)`
          : "아공간 외곽 칸";
        const cellTitle = [manaCost === null ? "" : `행마 마나 ${manaCost}`, ambushLabel, pieceTitle].filter(Boolean).join("\n");
        return (
          <button
            key={entry.cell}
            type="button"
            className={`subspace-cell ${(entry.file + entry.rank) % 2 ? "dark" : "light"} ${selectedAlly ? "selected" : ""} ${selectedEnemy ? "enemy-selected" : ""} ${legal ? "legal" : ""} ${dropCandidate ? (dropValid ? "drop-valid" : "drop-invalid") : ""} ${previewCells.has(entry.cell) ? "subspace-preview" : ""} ${statusEditable ? "debug-status-pickable" : ""} ${statusSelected ? "debug-status-selected" : ""}`}
            style={cellTopLeftPercent(entry.cell, cells)}
            data-subspace-cell={entry.cell}
            data-inspect={piece && "combat"}
            data-inspect-id={piece?.id}
            data-inspect-selected={selectedAlly || selectedEnemy || undefined}
            data-legal={legal || undefined}
            data-mana-cost={manaCost ?? undefined}
            data-drop={dropCandidate ? (dropValid ? "valid" : "invalid") : undefined}
            data-last-enemy-move={lastMove || undefined}
            data-enemy-move={enemyMove || undefined}
            data-enemy-capture={enemyCapture || undefined}
            data-item-target={itemTarget || undefined}
            aria-label={[label, ambushLabel].filter(Boolean).join(" ")}
            aria-pressed={selectedAlly || selectedEnemy || undefined}
            title={cellTitle}
            disabled={statusEditOn ? !statusEditable : (input.activeItem ? !itemTarget : !canInspect)}
            onPointerDown={(event) => {
              if (!statusEditOn && piece) drag?.startPiece(event, piece);
            }}
            onDragStart={(event) => event.preventDefault()}
            onClick={(event) => {
              if (statusEditOn) {
                if (statusEditable && piece) debugStatusEdit!.onPickPiece(piece, event.currentTarget.getBoundingClientRect());
                return;
              }
              input.clickSquare(entry.cell);
            }}
          >
            {legal && <span className={piece ? "capture-dot" : "move-dot"} />}
            {manaCost !== null && <span className="move-mana-cost" aria-hidden="true">마나 {manaCost}</span>}
            {ambushLabel && <span className="move-mana-cost ambush-mark" aria-hidden="true">기습</span>}
            {enemyMove && <span className="enemy-move-dot" />}
            {enemyCapture && <span className="enemy-capture-ring" />}
          </button>
        );
      })}
    </div>
  );
}
