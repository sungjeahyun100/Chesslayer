import type { EnemyInspection, Piece, Snapshot } from "../types";
import type { GameInput } from "../game/useGameInput";
import type { DebugStatusEdit } from "./RunBoard";
import { cellSquareName, cellTopLeftPercent, SUBSPACE_RING } from "./boardCoords";

export function SubspaceRing({
  state,
  input,
  inspectedEnemy,
  enemyInspection,
  previewCells,
  opening = false,
  closing = false,
  debugStatusEdit,
}: {
  state: Snapshot;
  input: GameInput;
  inspectedEnemy: Piece | undefined;
  enemyInspection: EnemyInspection | null;
  previewCells: Set<number>;
  opening?: boolean;
  closing?: boolean;
  debugStatusEdit?: DebugStatusEdit;
}) {
  const cells = state.subspace?.cells ?? SUBSPACE_RING;
  const enemyMoves = new Set(enemyInspection?.moves.map((move) => move.to) ?? []);
  const enemyCaptures = new Set(enemyInspection?.moves.flatMap((move) => move.captures) ?? []);
  const turn = state.turn === 0;
  const statusEditOn = Boolean(debugStatusEdit?.active && state.phase === "combat");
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
        const enemyCapture = !!inspectedEnemy && enemyCaptures.has(entry.cell);
        const enemyMove = !!inspectedEnemy && !piece && enemyMoves.has(entry.cell);
        const itemTarget = input.itemTargetsAt(entry.cell).length > 0;
        const selectedEnemy = inspectedEnemy?.cell === entry.cell;
        const canInspect = input.policy.board
          && state.phase === "combat"
          && !input.promotion
          && !state.effect_choice
          && (piece?.owner === 1 || (!piece && !!inspectedEnemy) || turn);
        const label = `${cellSquareName(entry.cell, cells)}${piece ? ` ${piece.name}` : " 아공간 빈 칸"}${itemTarget ? " 소모품 대상" : ""}`;
        return (
          <button
            key={entry.cell}
            type="button"
            className={`subspace-cell ${(entry.file + entry.rank) % 2 ? "dark" : "light"} ${selectedEnemy ? "enemy-selected" : ""} ${previewCells.has(entry.cell) ? "subspace-preview" : ""} ${statusEditable ? "debug-status-pickable" : ""} ${statusSelected ? "debug-status-selected" : ""}`}
            style={cellTopLeftPercent(entry.cell, cells)}
            data-subspace-cell={entry.cell}
            data-enemy-move={enemyMove || undefined}
            data-enemy-capture={enemyCapture || undefined}
            data-item-target={itemTarget || undefined}
            aria-label={label}
            title={piece ? `${piece.name} · 아공간(플레이어 공격 불가)` : "아공간 외곽 칸"}
            disabled={statusEditOn ? !statusEditable : (input.activeItem ? !itemTarget : !canInspect)}
            onClick={(event) => {
              if (statusEditOn) {
                if (statusEditable && piece) debugStatusEdit!.onPickPiece(piece, event.currentTarget.getBoundingClientRect());
                return;
              }
              input.clickSquare(entry.cell);
            }}
          >
            {enemyMove && <span className="enemy-move-dot" />}
            {enemyCapture && <span className="enemy-capture-ring" />}
          </button>
        );
      })}
    </div>
  );
}
