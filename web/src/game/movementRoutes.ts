import { piece_movement_preview, WebSandbox } from "../wasm/chesslayer_web";

export type MovementRouteKind = "slide" | "jump" | "compound" | "bounce";

export interface MovementRoute {
  to: number;
  points: number[];
  kind: MovementRouteKind;
  capture: boolean;
}

export interface PieceMovementPreview {
  moves: number[];
  captures: number[];
  shots: { cell: number; chance: number }[];
}

interface SandboxRouteAction {
  target: number;
  destination: number;
  capture: boolean;
  special: boolean;
  route: number[] | null;
}

interface SandboxRouteSnapshot {
  actions: SandboxRouteAction[];
}

const BOUNCE_KEYS = new Set([
  "cardinal",
  "bouncing_pawn",
  "elastic_body",
  "bouncing_rook",
  "bouncing_bishop",
  "bouncing_queen",
  "bouncing_knightrider",
  "bouncing_tempest_rook",
  "bouncing_tempest_bishop",
  "bouncing_tempest_queen",
]);

const DICE_ROLLED_KEYS = new Set(["gambler", "jockey"]);

const routeCache = new Map<string, MovementRoute[]>();
const previewCache = new Map<string, PieceMovementPreview>();
let sharedSandbox: WebSandbox | null = null;
let sandboxUnavailable = false;

export function mirrorCellVertically(cell: number): number {
  const rank = Math.floor(cell / 8);
  const file = cell % 8;
  return (7 - rank) * 8 + file;
}

function classifyRoute(points: number[], pieceKey?: string): MovementRouteKind {
  let hasJump = false;
  let hasDirectionChange = false;
  let prevDx: number | null = null;
  let prevDy: number | null = null;

  for (let i = 1; i < points.length; i += 1) {
    const a = points[i - 1];
    const b = points[i];
    const dx = (b % 8) - (a % 8);
    const dy = Math.floor(b / 8) - Math.floor(a / 8);
    if (Math.max(Math.abs(dx), Math.abs(dy)) > 1) {
      hasJump = true;
    }
    if (prevDx !== null && prevDy !== null) {
      const cross = prevDx * dy - prevDy * dx;
      const dot = prevDx * dx + prevDy * dy;
      if (cross !== 0 || dot <= 0) {
        hasDirectionChange = true;
      }
    }
    prevDx = dx;
    prevDy = dy;
  }

  if (hasDirectionChange) {
    return pieceKey && BOUNCE_KEYS.has(pieceKey) ? "bounce" : "compound";
  }
  if (hasJump) {
    return "jump";
  }
  return "slide";
}

/**
 * Queries real movement routes from the Rust sandbox engine on an empty 8x8 board.
 * Never re-implements Chessembly rules in TypeScript; returns [] when unavailable.
 */
export function queryPieceMovementRoutes(
  kind: number,
  owner: 0 | 1,
  sandboxAvailable: boolean,
  pieceKey?: string,
  origin?: number,
): MovementRoute[] {
  if (!sandboxAvailable || sandboxUnavailable) return [];
  if (pieceKey && DICE_ROLLED_KEYS.has(pieceKey)) return [];

  const resolvedOrigin = origin ?? (owner === 1 ? 27 : 35);
  const cacheKey = `${kind}:${owner}:${resolvedOrigin}`;
  const cached = routeCache.get(cacheKey);
  if (cached) return cached;

  try {
    if (!sharedSandbox) {
      sharedSandbox = new WebSandbox();
    }
    sharedSandbox.clear();
    sharedSandbox.place(kind, owner, resolvedOrigin);
    const snapshot = JSON.parse(sharedSandbox.snapshot(resolvedOrigin)) as SandboxRouteSnapshot;
    const seen = new Set<string>();
    const routes: MovementRoute[] = [];

    for (const action of snapshot.actions) {
      if (action.special || !action.route || action.route.length < 2) continue;
      const points = action.route;
      const dedupeKey = `${action.destination}:${points.join(",")}`;
      if (seen.has(dedupeKey)) continue;
      seen.add(dedupeKey);
      routes.push({
        to: action.destination,
        points,
        kind: classifyRoute(points, pieceKey),
        capture: action.capture,
      });
    }

    routeCache.set(cacheKey, routes);
    return routes;
  } catch {
    sandboxUnavailable = true;
    return [];
  } finally {
    try {
      sharedSandbox?.clear();
    } catch {
      sharedSandbox = null;
    }
  }
}

/**
 * Queries moves, captures, and shots for a piece placed at an arbitrary 8x8 cell via Rust WASM.
 */
export function queryPieceMovementPreview(
  kind: number,
  origin: number,
  owner: 0 | 1,
): PieceMovementPreview | null {
  if (origin < 0 || origin >= 64) return null;
  const cacheKey = `${kind}:${owner}:${origin}`;
  const cached = previewCache.get(cacheKey);
  if (cached) return cached;

  try {
    const parsed = JSON.parse(piece_movement_preview(kind, origin, owner)) as PieceMovementPreview;
    previewCache.set(cacheKey, parsed);
    return parsed;
  } catch {
    return null;
  }
}
