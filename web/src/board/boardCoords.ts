export interface SubspaceCellCoord {
  cell: number;
  file: number;
  rank: number;
}

const buildSubspaceRing = (): SubspaceCellCoord[] => {
  const cells: SubspaceCellCoord[] = [];
  let index = 64;
  for (let rank = -1; rank <= 8; rank++) {
    for (let file = -1; file <= 8; file++) {
      if (file === -1 || file === 8 || rank === -1 || rank === 8) {
        cells.push({ cell: index++, file, rank });
      }
    }
  }
  return cells;
};

/** 64..99 외곽 아공간 칸의 기본 좌표 매핑 (엔진 `timed_effects::SUBSPACE_CELLS`와 일치). */
export const SUBSPACE_RING: SubspaceCellCoord[] = buildSubspaceRing();

export function isSubspaceCell(cell: number): boolean {
  return cell >= 64 && cell < 100;
}

export function cellCoords(
  cell: number,
  subspaceCells?: SubspaceCellCoord[],
): { file: number; rank: number } {
  if (cell >= 0 && cell < 64) {
    return { file: cell % 8, rank: Math.floor(cell / 8) };
  }
  const matched = subspaceCells?.find((entry) => entry.cell === cell)
    ?? SUBSPACE_RING[cell - 64];
  if (matched) {
    return { file: matched.file, rank: matched.rank };
  }
  return { file: cell % 8, rank: Math.floor(cell / 8) };
}

export function cellSquareName(
  cell: number,
  subspaceCells?: SubspaceCellCoord[],
): string {
  if (cell >= 0 && cell < 64) {
    const { file, rank } = cellCoords(cell);
    return `${"abcdefgh"[file]}${8 - rank}`;
  }
  const { file, rank } = cellCoords(cell, subspaceCells);
  return `아공간(${file},${rank})`;
}

export function cellTopLeftPercent(
  cell: number,
  subspaceCells?: SubspaceCellCoord[],
): { left: string; top: string } {
  const { file, rank } = cellCoords(cell, subspaceCells);
  return { left: `${file * 12.5}%`, top: `${rank * 12.5}%` };
}

export function cellCenterPoint(
  cell: number,
  subspaceCells?: SubspaceCellCoord[],
): { x: number; y: number } {
  const { file, rank } = cellCoords(cell, subspaceCells);
  return { x: file + 0.5, y: rank + 0.5 };
}

export function cellCenterPercent(
  cell: number,
  subspaceCells?: SubspaceCellCoord[],
): { left: string; top: string } {
  const { x, y } = cellCenterPoint(cell, subspaceCells);
  return { left: `${x * 12.5}%`, top: `${y * 12.5}%` };
}
