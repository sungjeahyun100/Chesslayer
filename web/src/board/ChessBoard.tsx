import { Fragment, type ComponentProps, type ReactNode, type RefObject } from "react";

export const squareName = (cell: number) => `${"abcdefgh"[cell % 8]}${8 - Math.floor(cell / 8)}`;

const DEFAULT_RANK_LABELS = ["8", "7", "6", "5", "4", "3", "2", "1"];
const DEFAULT_BOARD_CELLS = Array.from({ length: 64 }, (_, cell) => cell);

type BoardFrameProps = {
  showCoords?: boolean;
  rankLabels?: string[];
  className?: string;
  frameRef?: RefObject<HTMLDivElement | null>;
  children: ReactNode;
};

export function BoardFrame({
  showCoords = true,
  rankLabels = DEFAULT_RANK_LABELS,
  className = "",
  frameRef,
  children,
}: BoardFrameProps) {
  return (
    <div
      ref={frameRef}
      className={`board-frame ${showCoords ? "" : "board-frame-no-coords"} ${className}`.trim()}
    >
      {showCoords && (
        <div className="rank-labels" aria-hidden="true">
          {rankLabels.map((r) => (
            <span key={r}>{r}</span>
          ))}
        </div>
      )}
      <div className="board-stage">{children}</div>
      {showCoords && (
        <div className="file-labels" aria-hidden="true">
          {"abcdefgh".split("").map((f) => (
            <span key={f}>{f}</span>
          ))}
        </div>
      )}
    </div>
  );
}

type ChessBoardProps = Omit<ComponentProps<"div">, "children"> & {
  renderSquare: (cell: number) => ReactNode;
  cells?: number[];
  subspace?: ReactNode;
  paths?: ReactNode;
  pieces?: ReactNode;
  annotations?: ReactNode;
  effects?: ReactNode;
};

// The same board surface serves combat, rest/upgrade and the sandbox. Callers
// supply interaction and presentation; this component never reads an engine.
export function ChessBoard({ renderSquare, cells = DEFAULT_BOARD_CELLS, subspace, paths, pieces, annotations, effects, className = "", ...props }: ChessBoardProps) {
  return <div {...props} className={`board ${className}`}>
    {subspace}
    {cells.map((cell) => <Fragment key={cell}>{renderSquare(cell)}</Fragment>)}
    {paths}
    {pieces}
    {annotations}
    {effects}
  </div>;
}

export function BoardSquare({ cell, className = "", ...props }: ComponentProps<"button"> & { cell: number }) {
  return <button {...props} data-square={squareName(cell)} className={`square ${(cell + Math.floor(cell / 8)) % 2 ? "dark" : "light"} ${className}`} />;
}
