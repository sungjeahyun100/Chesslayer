import { Fragment, type ComponentProps, type CSSProperties, type ReactNode, type RefObject } from "react";

const FILE_LETTERS = "abcdefghijkl";

export const squareName = (cell: number) => `${"abcdefgh"[cell % 8]}${8 - Math.floor(cell / 8)}`;

export const squareNameAt = (cell: number, cols = 8, rows = 8) =>
  `${FILE_LETTERS[cell % cols] ?? ""}${rows - Math.floor(cell / cols)}`;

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
  cols?: number;
  rows?: number;
  subspace?: ReactNode;
  paths?: ReactNode;
  pieces?: ReactNode;
  annotations?: ReactNode;
  effects?: ReactNode;
};

// The same board surface serves combat, rest/upgrade, the lobby and the sandbox. Callers
// supply interaction and presentation; this component never reads an engine.
export function ChessBoard({
  renderSquare,
  cells,
  cols = 8,
  rows = 8,
  subspace,
  paths,
  pieces,
  annotations,
  effects,
  className = "",
  style,
  ...props
}: ChessBoardProps) {
  const isStandard = cols === 8 && rows === 8;
  const boardCells = cells ?? (isStandard ? DEFAULT_BOARD_CELLS : Array.from({ length: cols * rows }, (_, cell) => cell));
  const mergedStyle: CSSProperties | undefined = isStandard
    ? style
    : {
        gridTemplateColumns: `repeat(${cols}, 1fr)`,
        gridTemplateRows: `repeat(${rows}, 1fr)`,
        aspectRatio: `${cols} / ${rows}`,
        ...style,
      };
  return (
    <div {...props} className={`board ${className}`} style={mergedStyle}>
      {subspace}
      {boardCells.map((cell) => (
        <Fragment key={cell}>{renderSquare(cell)}</Fragment>
      ))}
      {paths}
      {pieces}
      {annotations}
      {effects}
    </div>
  );
}

export function BoardSquare({
  cell,
  cols = 8,
  rows = 8,
  className = "",
  ...props
}: ComponentProps<"button"> & { cell: number; cols?: number; rows?: number }) {
  const isDark = ((cell % cols) + Math.floor(cell / cols)) % 2 === 1;
  return (
    <button
      {...props}
      data-cell={cell}
      data-square={squareNameAt(cell, cols, rows)}
      className={`square ${isDark ? "dark" : "light"} ${className}`}
    />
  );
}
