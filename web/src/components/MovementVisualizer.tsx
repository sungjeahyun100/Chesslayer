import { useEffect, useMemo, useState } from "react";
import { squareName } from "../board/ChessBoard";
import {
  mirrorCellVertically,
  queryPieceMovementPreview,
  queryPieceMovementRoutes,
  type MovementRoute,
  type MovementRouteKind,
} from "../game/movementRoutes";
import { PieceImage } from "../PieceImage";

export interface VisualizerPieceData {
  kind: number;
  key: string;
  name: string;
  moves: number[];
  captures: number[];
  shots: { cell: number; chance: number }[];
  sandbox_available?: boolean;
}

function cellCenter(cell: number): { x: number; y: number } {
  return { x: (cell % 8) + 0.5, y: Math.floor(cell / 8) + 0.5 };
}

function jumpArcPath(from: number, to: number): string {
  const a = cellCenter(from);
  const b = cellCenter(to);
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const dist = Math.hypot(dx, dy) || 1;
  // Offset the quadratic control point perpendicular to the leap so it clears intermediate squares.
  const nx = -dy / dist;
  const ny = dx / dist;
  const lift = Math.min(0.85, 0.35 + dist * 0.14);
  const cx = (a.x + b.x) / 2 + nx * lift;
  const cy = (a.y + b.y) / 2 + ny * lift;
  return `M ${a.x} ${a.y} Q ${cx} ${cy} ${b.x} ${b.y}`;
}

function isStepJump(from: number, to: number): boolean {
  const dx = Math.abs((to % 8) - (from % 8));
  const dy = Math.abs(Math.floor(to / 8) - Math.floor(from / 8));
  return Math.max(dx, dy) > 1;
}

function selectBaselineRoutes(routes: MovementRoute[]): MovementRoute[] {
  // Prioritize non-trivial routes (bounce / compound / jump) and keep visual clutter bounded.
  const interesting = routes.filter((route) => route.kind !== "slide" || route.points.length > 2);
  if (!interesting.length) return [];

  // Keep longest representative per initial direction vector + destination uniqueness, max 16 paths.
  const sorted = [...interesting].sort((a, b) => b.points.length - a.points.length);
  const selected: MovementRoute[] = [];
  const seenKeys = new Set<string>();
  for (const route of sorted) {
    if (selected.length >= 16) break;
    const prefix = route.points.slice(0, 2).join("->");
    const key = route.kind === "jump" ? `${route.to}:${route.points.length}` : `${route.kind}:${prefix}:${route.points.length}`;
    if (seenKeys.has(key)) continue;
    seenKeys.add(key);
    selected.push(route);
  }
  return selected;
}

function routeKindLabel(kind: MovementRouteKind): string {
  switch (kind) {
    case "bounce":
      return "반사 경로";
    case "compound":
      return "연속 · 꺾임 경로";
    case "jump":
      return "도약 경로";
    default:
      return "직선 이동";
  }
}

function RouteSvg({
  routes,
  highlighted,
  markerPrefix,
}: {
  routes: MovementRoute[];
  highlighted: boolean;
  markerPrefix: string;
}) {
  if (!routes.length) return null;
  return (
    <svg className={`inspection-routes ${highlighted ? "highlighted" : "baseline"}`} viewBox="0 0 8 8" preserveAspectRatio="none" aria-hidden="true">
      <defs>
        <marker
          id={`${markerPrefix}-arrow`}
          markerWidth="0.34"
          markerHeight="0.34"
          refX="0.28"
          refY="0.17"
          viewBox="0 0 0.34 0.34"
          orient="auto"
          markerUnits="userSpaceOnUse"
        >
          <path d="M 0 0 L 0.34 0.17 L 0 0.34 Z" />
        </marker>
      </defs>
      {routes.map((route, routeIdx) => {
        const key = `${route.kind}-${route.points.join("-")}-${routeIdx}`;
        const segments: { from: number; to: number; jump: boolean; last: boolean }[] = [];
        for (let i = 1; i < route.points.length; i += 1) {
          const from = route.points[i - 1];
          const to = route.points[i];
          segments.push({
            from,
            to,
            jump: isStepJump(from, to),
            last: i === route.points.length - 1,
          });
        }
        return (
          <g key={key} className={`inspection-route route-${route.kind}`}>
            {segments.map((seg, segIdx) => {
              const a = cellCenter(seg.from);
              const b = cellCenter(seg.to);
              const markerEnd = seg.last && highlighted ? `url(#${markerPrefix}-arrow)` : undefined;
              return seg.jump ? (
                <path
                  key={`${segIdx}-jump`}
                  className="route-segment jump"
                  d={jumpArcPath(seg.from, seg.to)}
                  markerEnd={markerEnd}
                />
              ) : (
                <line
                  key={`${segIdx}-line`}
                  className="route-segment"
                  x1={a.x}
                  y1={a.y}
                  x2={b.x}
                  y2={b.y}
                  markerEnd={markerEnd}
                />
              );
            })}
            {highlighted && route.points.slice(1, -1).map((waypoint, idx) => {
              const p = cellCenter(waypoint);
              return <circle key={`wp-${idx}-${waypoint}`} className="route-waypoint" cx={p.x} cy={p.y} r="0.095" />;
            })}
          </g>
        );
      })}
    </svg>
  );
}

export function MovementMiniBoard({
  piece,
  mode = "movement",
  owner = 0,
  variant = "compendium",
  customRoutes,
  interactiveOrigin = false,
  originCell,
  onOriginChange,
}: {
  piece: VisualizerPieceData;
  mode?: "movement" | "shots";
  owner?: number;
  variant?: "compendium" | "tactical";
  customRoutes?: MovementRoute[];
  interactiveOrigin?: boolean;
  originCell?: number;
  onOriginChange?: (cell: number) => void;
}) {
  const [hoveredCell, setHoveredCell] = useState<number | null>(null);
  const orientedOwner: 0 | 1 = owner === 1 ? 1 : 0;
  const defaultOrigin = variant === "tactical" && orientedOwner === 1 ? 27 : 35;
  const [internalOrigin, setInternalOrigin] = useState<number>(defaultOrigin);

  useEffect(() => {
    setInternalOrigin(defaultOrigin);
    setHoveredCell(null);
  }, [piece.kind, piece.key, defaultOrigin]);

  const origin = interactiveOrigin ? (originCell ?? internalOrigin) : defaultOrigin;

  const setOrigin = (cell: number) => {
    setHoveredCell(null);
    if (onOriginChange) {
      onOriginChange(cell);
    } else {
      setInternalOrigin(cell);
    }
  };

  const { moves, captures, shots, routes } = useMemo(() => {
    const useCustomOrigin = interactiveOrigin && origin !== defaultOrigin;
    const customPreview = useCustomOrigin ? queryPieceMovementPreview(piece.kind, origin, orientedOwner) : null;
    const mapCell = (cell: number) =>
      !useCustomOrigin && variant === "tactical" && orientedOwner === 1 ? mirrorCellVertically(cell) : cell;
    const sourceMoves = customPreview ? customPreview.moves : piece.moves;
    const sourceCaptures = customPreview ? customPreview.captures : piece.captures;
    const sourceShots = customPreview ? customPreview.shots : piece.shots;
    const moveSet = new Set(sourceMoves.map(mapCell));
    const captureSet = new Set(sourceCaptures.map(mapCell));
    const shotMap = new Map(sourceShots.map(({ cell, chance }) => [mapCell(cell), chance]));
    const queriedRoutes =
      variant === "tactical" && mode === "movement"
        ? (customRoutes ??
          queryPieceMovementRoutes(piece.kind, orientedOwner, Boolean(piece.sandbox_available), piece.key, origin))
        : [];
    return { moves: moveSet, captures: captureSet, shots: shotMap, routes: queriedRoutes };
  }, [piece, variant, orientedOwner, mode, customRoutes, interactiveOrigin, origin, defaultOrigin]);

  if (variant === "compendium") {
    if (mode === "shots") {
      return (
        <div className="compendium-board-wrap">
          <div
            className="board compendium-board compendium-shooting-board"
            role="img"
            aria-label={`${piece.name} 사격 범위 예시. 붉은 칸은 사격 가능한 위치이며 숫자는 기본 명중률입니다.`}
          >
            {Array.from({ length: 64 }, (_, cell) => (
              <div
                key={cell}
                className={`square ${(cell + Math.floor(cell / 8)) % 2 ? "dark" : "light"} ${cell === 35 ? "selected" : ""} ${shots.has(cell) ? "shot-range" : ""}`}
              >
                {shots.has(cell) && <span className="shot-chance">{shots.get(cell)}%</span>}
                {cell === 35 && <PieceImage pieceKey={piece.key} name={piece.name} />}
              </div>
            ))}
          </div>
          <p className="muted">붉은 칸은 빈 보드에서의 사격 범위이며, 숫자는 기본 명중률입니다.</p>
          <p className="muted">기물에 막히는 사격과 유물 보너스는 실제 전투에서 적용됩니다.</p>
        </div>
      );
    }
    return (
      <div className="compendium-board-wrap">
        <div
          className="board compendium-board"
          role="img"
          aria-label={`${piece.name} 이동과 포획 예시. 녹색 점은 빈 칸 이동, 주황색 고리는 적이 있을 때 포획 가능한 칸입니다.`}
        >
          {Array.from({ length: 64 }, (_, cell) => (
            <div
              key={cell}
              className={`square ${(cell + Math.floor(cell / 8)) % 2 ? "dark" : "light"} ${cell === 35 ? "selected" : ""}`}
            >
              {moves.has(cell) && <span className="move-dot" />}
              {captures.has(cell) && <span className="capture-dot" />}
              {cell === 35 && <PieceImage pieceKey={piece.key} name={piece.name} />}
            </div>
          ))}
        </div>
        <p className="muted">● 빈 칸 이동 · ◯ 적이 있을 때 포획 · 중앙 기물 기준</p>
        <p className="muted">보드 가장자리, 아군·적군 배치, 첫 이동 조건과 특수 능력에 따라 실제 가능한 수가 달라집니다.</p>
      </div>
    );
  }

  // Tactical inspection board
  const baselineRoutes = useMemo(() => selectBaselineRoutes(routes), [routes]);
  const hoveredRoutes = useMemo(
    () => (hoveredCell !== null ? routes.filter((route) => route.to === hoveredCell) : []),
    [routes, hoveredCell],
  );
  const activeRoute = hoveredRoutes[0] ?? null;

  let hasBoth = false;
  let hasMoveOnly = false;
  let hasCaptureOnly = false;
  for (const c of moves) {
    if (captures.has(c)) hasBoth = true;
    else hasMoveOnly = true;
  }
  for (const c of captures) {
    if (!moves.has(c)) hasCaptureOnly = true;
  }
  const hasAnyPath = routes.some((route) => route.kind !== "slide" || route.points.length > 2);

  return (
    <div className="inspection-board-wrap" onClick={(event) => event.stopPropagation()}>
      <div className="inspection-board-stage">
        <div
          className={`board inspection-mini-board ${mode === "shots" ? "is-shooting" : ""}`}
          role="img"
          aria-label={
            mode === "shots"
              ? `${piece.name} 사격 범위 격자. 중앙 기준 사격 가능 위치와 기본 명중률을 표시합니다.`
              : `${piece.name} 행마법 격자. 기준 위치에서 이동 및 포획 가능 칸을 표시합니다.`
          }
        >
          {Array.from({ length: 64 }, (_, cell) => {
            const isOrigin = cell === origin;
            const isMove = mode === "movement" && moves.has(cell);
            const isCapture = mode === "movement" && captures.has(cell);
            const shotChance = mode === "shots" ? shots.get(cell) : undefined;
            const moveKind = isMove && isCapture ? "both" : isMove ? "move-only" : isCapture ? "capture-only" : undefined;
            const isInteractive = Boolean(moveKind || shotChance !== undefined);
            const isHovered = hoveredCell === cell;

            return (
              <div
                key={cell}
                role={interactiveOrigin ? "button" : undefined}
                tabIndex={interactiveOrigin || isInteractive ? 0 : undefined}
                aria-label={interactiveOrigin ? `${squareName(cell).toUpperCase()} 기준점 이동` : undefined}
                data-cell={cell}
                data-square={squareName(cell)}
                data-origin={isOrigin || undefined}
                data-move-kind={moveKind}
                data-shot-chance={shotChance}
                className={`square ${(cell + Math.floor(cell / 8)) % 2 ? "dark" : "light"}${isOrigin ? " origin-cell" : ""}${interactiveOrigin ? " origin-selectable" : ""}${shotChance !== undefined ? " shot-range" : ""}${isHovered ? " route-focus" : ""}`}
                onClick={interactiveOrigin ? () => setOrigin(cell) : undefined}
                onKeyDown={
                  interactiveOrigin
                    ? (event) => {
                        if (event.key === "Enter" || event.key === " ") {
                          event.preventDefault();
                          setOrigin(cell);
                        }
                      }
                    : undefined
                }
                onMouseEnter={isInteractive ? () => setHoveredCell(cell) : undefined}
                onMouseLeave={isInteractive ? () => setHoveredCell((cur) => (cur === cell ? null : cur)) : undefined}
                onFocus={isInteractive ? () => setHoveredCell(cell) : undefined}
                onBlur={isInteractive ? () => setHoveredCell((cur) => (cur === cell ? null : cur)) : undefined}
              >
                {moveKind === "both" && <span className="tactical-marker both" aria-hidden="true" />}
                {moveKind === "move-only" && <span className="tactical-marker move-only" aria-hidden="true" />}
                {moveKind === "capture-only" && <span className="tactical-marker capture-only" aria-hidden="true" />}
                {shotChance !== undefined && <span className="shot-chance">{shotChance}%</span>}
                {isOrigin && <PieceImage pieceKey={piece.key} owner={owner} name={piece.name} />}
              </div>
            );
          })}
          {mode === "movement" && (
            <>
              <RouteSvg routes={baselineRoutes} highlighted={false} markerPrefix={`base-${piece.kind}`} />
              <RouteSvg routes={hoveredRoutes} highlighted={true} markerPrefix={`focus-${piece.kind}`} />
            </>
          )}
        </div>
      </div>

      <div className="inspection-board-meta">
        {hoveredCell !== null ? (
          <p className="inspection-route-readout">
            {activeRoute ? (
              <>
                <span className="route-tag">{routeKindLabel(activeRoute.kind)}</span>
                <span>{activeRoute.points.map((c) => squareName(c).toUpperCase()).join(activeRoute.kind === "jump" ? " ↷ " : " → ")}</span>
              </>
            ) : mode === "shots" ? (
              <>
                <span className="route-tag">사격</span>
                <span>{squareName(origin).toUpperCase()} → {squareName(hoveredCell).toUpperCase()} · 기본 명중 {shots.get(hoveredCell)}%</span>
              </>
            ) : (
              <>
                <span className="route-tag">
                  {moves.has(hoveredCell) && captures.has(hoveredCell)
                    ? "이동 · 포획"
                    : moves.has(hoveredCell)
                      ? "이동 전용"
                      : "포획 전용"}
                </span>
                <span>{squareName(origin).toUpperCase()} → {squareName(hoveredCell).toUpperCase()}</span>
              </>
            )}
          </p>
        ) : (
          <div className="inspection-legend" aria-label="격자 범례">
            {mode === "shots" ? (
              <span><i className="legend-swatch shot" />사격 범위 · 기본 명중률</span>
            ) : (
              <>
                {hasBoth && <span><i className="legend-swatch both" />이동 · 포획</span>}
                {hasMoveOnly && <span><i className="legend-swatch move-only" />이동 전용</span>}
                {hasCaptureOnly && <span><i className="legend-swatch capture-only" />포획 전용</span>}
                {hasAnyPath && <span><i className="legend-swatch path" />경유 · 도약 · 반사</span>}
                {!hasBoth && !hasMoveOnly && !hasCaptureOnly && <span className="legend-empty">이동 불가</span>}
              </>
            )}
            <span className="legend-origin">기준 {squareName(origin).toUpperCase()}</span>
            {interactiveOrigin && origin !== defaultOrigin && (
              <button
                type="button"
                className="inspection-origin-reset"
                onClick={() => setOrigin(defaultOrigin)}
              >
                {squareName(defaultOrigin).toUpperCase()} 초기화
              </button>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
