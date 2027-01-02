import {
  cellCoords,
  cellCenterPoint,
  cellSquareName,
  isSubspaceCell,
  SUBSPACE_RING,
  type SubspaceCellCoord,
} from "../board/boardCoords";
import { resolveRangedVfxProfile, type RangedVfxProfile } from "./rangedVfxProfile";
import type {
  BouncePoint,
  BounceSurface,
  CombatEvent,
  CorpseChange,
  EffectHit,
  ImpactResult,
  Piece,
  PieceRemoval,
  Snapshot,
} from "../types";

export const REFLECTION_MIN_MOVE_MS = 240;
export const REFLECTION_MAX_MOVE_MS = 580;
export const REFLECTION_TRAIL_FADE_MS = 180;
export const BOUNCE_RING_MS = 220;
export const BOUNCE_DWELL_MS = 68;
export const BOUNCE_DWELL_MULTI_MS = 52;

export type ReflectionSegment = {
  from: number;
  to: number;
  startT: number;
  endT: number;
  length: number;
  freeTinted: boolean;
  startsAtBounce: boolean;
  endsAtBounce: boolean;
};

export type ScheduledBounce = {
  cell: number;
  wall?: number;
  surface: BounceSurface;
  waypointIndex: number;
  dwellStartT: number;
  dwellEndT: number;
  triggerProgress: number;
  triggerMs: number;
  wallNormal: { x: number; y: number };
  contactPoint: { x: number; y: number };
};

export type ReflectionMotion = {
  waypoints: number[];
  segments: ReflectionSegment[];
  bounces: ScheduledBounce[];
  totalDistance: number;
  moveDuration: number;
};

export const combatTiming = {
  move: 110,
  return: 140,
  projectile: 160,
  mortar: 400,
  impactFlash: 180,
  burst: 115,
  machineGun: 40,
  blast: 300,
  nuke: 800,
  shotgunReady: 75,
  shotgunFlight: 240,
  chainExtend: 180,
  chainCatch: 90,
  chainPull: 300,
  chainFade: 90,
  plantExplosive: 170,
  igniteWindup: 130,
  igniteBlast: 360,
  formChangeMid: 210,
  formChangeTotal: 500,
  positionShiftMid: 230,
  positionShiftTotal: 460,
  corpseSpawnHold: 240,
  unequalExchangeGather: 280,
  unequalExchangeTotal: 560,
  vampirismDrain: 300,
  vampirismTotal: 580,
  vampirismWard: 180,
  concealedImpact: 160,
  concealedTotal: 380,
  concealedShift: 260,
  stealthRevealImpact: 160,
  stealthRevealTotal: 360,
  stealthHideImpact: 180,
  stealthHideTotal: 340,
  spaceExpansionOpenImpact: 160,
  spaceExpansionOpenTotal: 420,
  spaceExpansionCloseImpact: 320,
  spaceExpansionCloseTotal: 440,
  timeStopStartImpact: 220,
  timeStopStartTotal: 520,
  timeStopEndImpact: 140,
  timeStopEndTotal: 340,
  spaceErasureTear: 220,
  spaceErasureTotal: 460,
  annihilationCrack: 200,
  annihilationTotal: 520,
  penetrationFlightMin: 75,
  penetrationFlightMax: 105,
  penetrationHitstop: 40,
  penetrationRayDelay: 40,
  penetrationCellStep: 60,
  penetrationShatter: 220,
  penetrationExplosion: 260,
  penetrationTrailFade: 200,
  penetrationScorch: 720,
  penetrationTailFade: 85,
  penetrationMaxTotal: 1050,
  blastFlightMin: 75,
  blastFlightMax: 105,
  blastHitstop: 40,
  blastCrossDelay: 70,
  blastShatter: 220,
  blastExplosion: 260,
  blastScorch: 730,
  blastDirectMaxTotal: 960,
  blastArcFlightMin: 170,
  blastArcFlightMax: 210,
  blastArcMaxTotal: 1060,
  blastDoubleArcFirstMin: 170,
  blastDoubleArcFirstMax: 195,
  blastDoubleArcStagger: 40,
  blastDoubleArcImpactGap: 50,
  blastDoubleArcHitstop: 50,
  blastDoubleArcShatter: 230,
  blastDoubleArcScorch: 740,
  blastDoubleArcMaxTotal: 1120,
} as const;

export type ScheduledPenetrationContact = {
  cell: number;
  pieceId: number;
  result: ImpactResult;
  removed: boolean;
  piece?: Piece;
  hitAtMs: number;
  stepIndex: number;
};

export type ScheduledPenetrationRay = {
  direction: [number, number];
  cells: number[];
  contacts: ScheduledPenetrationContact[];
  startAtMs: number;
  endAtMs: number;
  stepMs: number;
};

export type PenetrationPlanData = {
  flightEndMs: number;
  breachAtMs: number;
  hitstopMs: number;
  rayStartMs: number;
  shatterMs: number;
  explosionMs: number;
  scorchMs: number;
  trailFadeMs: number;
  tailFadeMs: number;
  rays: ScheduledPenetrationRay[];
};

export type ScheduledBlastCell = {
  cell: number;
  dir: { x: number; y: number };
  piece?: Piece;
  warded?: boolean;
};

export type BlastShotPlanData = {
  mode: "direct" | "arc" | "double_arc";
  firstHitAtMs: number;
  centerHitAtMs: number;
  shell2LaunchMs: number;
  hitstopMs: number;
  crossAtMs: number;
  shatterMs: number;
  explosionMs: number;
  scorchMs: number;
  armCells: ScheduledBlastCell[];
};

export type CombatPlan = {
  dragged?: boolean;
  sequence?: number;
  kind: "move" | "return" | "tracer" | "penetrating_shot" | "blast_shot" | "plague" | "blast" | "nuke" | "shotgun" | "chain"
    | "plant_explosive" | "ignite_explosives" | "form_change"
    | "position_shift" | "unequal_exchange" | "vampirism" | "concealed_impact" | "concealed_shift"
    | "stealth_reveal" | "stealth_hide"
    | "space_expansion_open" | "space_expansion_close"
    | "time_stop_start" | "time_stop_end" | "space_erasure" | "annihilation";
  effectId?: string;
  vfxProfile?: RangedVfxProfile;
  actor?: Piece;
  victim?: Piece;
  origin: number;
  target: number;
  result: ImpactResult;
  impactCell?: number;
  blast: number[];
  centers?: number[];
  hits?: EffectHit[];
  toPiece?: Piece;
  count: number;
  interval: number;
  impact: number;
  duration: number;
  impactDone: boolean;
  shotgun?: Extract<CombatEvent, { kind: "shotgun" }>;
  victims?: Piece[];
  stealthPieces?: Piece[];
  chain?: { piece: Piece; from: number; to: number };
  relocations?: { piece: Piece; from: number; to: number }[];
  corpseChanges?: CorpseChange[];
  removals?: PieceRemoval[];
  path?: number[];
  waypoints?: number[];
  bounces?: ScheduledBounce[];
  reflectionSegments?: ReflectionSegment[];
  penetration?: PenetrationPlanData;
  blastShot?: BlastShotPlanData;
  subspaceTransition?: "enter" | "exit";
  subspaceRemaining?: number;
  timeStopRemaining?: number;
  subspaceCells?: SubspaceCellCoord[];
};

export type CombatPresentationStep = { plan: CombatPlan; before: Snapshot; after: Snapshot };

type ActionEvent = Extract<CombatEvent, { kind: "action_resolved" }>;
type ShotgunEvent = Extract<CombatEvent, { kind: "shotgun" }>;
type ConcealedImpactEvent = Extract<CombatEvent, { kind: "concealed_impact" }>;
type SpaceExpansionEvent = Extract<CombatEvent, { kind: "space_expansion" }>;
type TimeStopEvent = Extract<CombatEvent, { kind: "time_stop" }>;

function unitVector(dx: number, dy: number): { x: number; y: number } {
  const len = Math.hypot(dx, dy);
  if (len < 1e-6) return { x: 0, y: -1 };
  return { x: dx / len, y: dy / len };
}

function edgeWallNormal(
  atCoord: { file: number; rank: number },
  inStep: { x: number; y: number } | null,
  outStep: { x: number; y: number } | null,
): { x: number; y: number } {
  // Check the cell reached if the incoming vector continued (handles knightrider jumps 1 square off-edge).
  if (inStep) {
    const nextFile = atCoord.file + inStep.x;
    const nextRank = atCoord.rank + inStep.y;
    const hitLeft = nextFile < 0;
    const hitRight = nextFile > 7;
    const hitTop = nextRank < 0;
    const hitBottom = nextRank > 7;
    const nx = hitLeft ? -1 : hitRight ? 1 : 0;
    const ny = hitTop ? -1 : hitBottom ? 1 : 0;
    if (nx !== 0 || ny !== 0) {
      return unitVector(nx, ny);
    }
  }
  // Check outgoing reflection vector if incoming vector stayed on-board or this is an origin bounce.
  if (outStep && inStep) {
    const diffX = inStep.x - outStep.x;
    const diffY = inStep.y - outStep.y;
    if (diffX !== 0 || diffY !== 0) {
      const nx = Math.abs(diffX) >= Math.abs(diffY) ? Math.sign(diffX) : 0;
      const ny = Math.abs(diffY) >= Math.abs(diffX) ? Math.sign(diffY) : 0;
      if (nx !== 0 || ny !== 0) return unitVector(nx, ny);
    }
  }
  // Origin or fallback: infer from actual board border adjacency.
  const nx = atCoord.file === 0 ? -1 : atCoord.file === 7 ? 1 : 0;
  const ny = atCoord.rank === 0 ? -1 : atCoord.rank === 7 ? 1 : 0;
  if (nx !== 0 || ny !== 0) return unitVector(nx, ny);
  if (outStep) return unitVector(-outStep.x, -outStep.y);
  return { x: 0, y: -1 };
}

export function computeCombatBoardShake(
  plan: CombatPlan,
  elapsed: number,
): { x: number; y: number; phase: "primary" | "secondary" | null } {
  const fromPt = cellCenterPoint(plan.origin, plan.subspaceCells);
  const toPt = cellCenterPoint(plan.target, plan.subspaceCells);
  const shotDir = unitVector(toPt.x - fromPt.x, toPt.y - fromPt.y);

  const impulses: { at: number; amp: number; dir: { x: number; y: number }; phase: "primary" | "secondary" }[] = [];

  if (plan.kind === "penetrating_shot" && plan.penetration) {
    const data = plan.penetration;
    if (plan.result === "hit") {
      impulses.push({ at: data.breachAtMs, amp: 5.5, dir: shotDir, phase: "primary" });
    }
    const seenSecondary = new Set<number>();
    for (const ray of data.rays) {
      for (const contact of ray.contacts) {
        if (contact.result === "hit" && !seenSecondary.has(contact.hitAtMs)) {
          seenSecondary.add(contact.hitAtMs);
          impulses.push({ at: contact.hitAtMs, amp: 4.5, dir: shotDir, phase: "secondary" });
        }
      }
    }
  } else if (plan.kind === "blast_shot" && plan.blastShot && plan.result === "hit") {
    const data = plan.blastShot;
    if (data.mode === "double_arc") {
      impulses.push({ at: data.firstHitAtMs, amp: 3.5, dir: { x: 0, y: 1 }, phase: "primary" });
      impulses.push({
        at: data.centerHitAtMs,
        amp: 6.5,
        dir: unitVector(shotDir.x * 0.28, 1),
        phase: "primary",
      });
      if (data.armCells.length > 0) {
        impulses.push({ at: data.crossAtMs, amp: 8.0, dir: { x: 0, y: 1 }, phase: "secondary" });
      }
    } else if (data.mode === "arc") {
      impulses.push({
        at: data.centerHitAtMs,
        amp: 5.5,
        dir: unitVector(shotDir.x * 0.25, 1),
        phase: "primary",
      });
      if (data.armCells.length > 0) {
        impulses.push({ at: data.crossAtMs, amp: 7.0, dir: { x: 0, y: 1 }, phase: "secondary" });
      }
    } else {
      impulses.push({ at: data.centerHitAtMs, amp: 5.5, dir: shotDir, phase: "primary" });
      if (data.armCells.length > 0) {
        impulses.push({ at: data.crossAtMs, amp: 7.0, dir: shotDir, phase: "secondary" });
      }
    }
  } else {
    return { x: 0, y: 0, phase: null };
  }

  let x = 0;
  let y = 0;
  let phase: "primary" | "secondary" | null = null;
  const impulseDur = 90;
  for (const impulse of impulses) {
    const dt = elapsed - impulse.at;
    if (dt >= 0 && dt < impulseDur) {
      const u = dt / impulseDur;
      const offset = impulse.amp * Math.sin(u * Math.PI * 2.5) * Math.pow(1 - u, 1.4);
      x += impulse.dir.x * offset;
      y += impulse.dir.y * offset;
      phase = impulse.phase;
    }
  }
  return { x, y, phase };
}

export function buildReflectionMotion(
  path: number[],
  bounces: BouncePoint[],
  subspaceCells?: SubspaceCellCoord[],
): ReflectionMotion | null {
  if (path.length < 2 || bounces.length === 0) return null;
  const prefixLen = path.length - 1;
  const matchedByPathIndex = new Map<number, BouncePoint[]>();
  const matchedOrder: { pathIndex: number; bounce: BouncePoint }[] = [];
  let cursor = 0;
  for (const bounce of bounces) {
    let found = -1;
    for (let i = cursor; i < prefixLen; i++) {
      if (path[i] === bounce.cell) {
        found = i;
        break;
      }
    }
    if (found < 0) continue;
    cursor = found;
    matchedOrder.push({ pathIndex: found, bounce });
    const list = matchedByPathIndex.get(found);
    if (list) list.push(bounce);
    else matchedByPathIndex.set(found, [bounce]);
  }
  if (matchedOrder.length === 0) return null;

  const coords = path.map((cell) => cellCoords(cell, subspaceCells));
  const waypointPathIndices: number[] = [0];
  for (let i = 1; i < path.length - 1; i++) {
    if (matchedByPathIndex.has(i)) {
      waypointPathIndices.push(i);
      continue;
    }
    const v1x = coords[i].file - coords[i - 1].file;
    const v1y = coords[i].rank - coords[i - 1].rank;
    const v2x = coords[i + 1].file - coords[i].file;
    const v2y = coords[i + 1].rank - coords[i].rank;
    const collinearSameDir = v1x * v2y === v1y * v2x && v1x * v2x + v1y * v2y > 0;
    if (!collinearSameDir) {
      waypointPathIndices.push(i);
    }
  }
  waypointPathIndices.push(path.length - 1);

  const waypoints = waypointPathIndices.map((idx) => path[idx]);
  const pathToWaypointIndex = new Map<number, number>();
  waypointPathIndices.forEach((pathIdx, wpIdx) => {
    pathToWaypointIndex.set(pathIdx, wpIdx);
  });

  const segmentLengths: number[] = [];
  let totalDistance = 0;
  for (let i = 0; i < waypoints.length - 1; i++) {
    const a = cellCenterPoint(waypoints[i], subspaceCells);
    const b = cellCenterPoint(waypoints[i + 1], subspaceCells);
    const length = Math.hypot(b.x - a.x, b.y - a.y);
    segmentLengths.push(length);
    totalDistance += length;
  }
  const safeTotal = totalDistance > 1e-6 ? totalDistance : 1;

  const bounceWaypoints = new Set<number>(
    matchedOrder.map(({ pathIndex }) => pathToWaypointIndex.get(pathIndex) ?? 0),
  );
  const rawTravelMs = Math.max(115, Math.min(340, Math.round(65 + totalDistance * 20)));
  const dwellMs = bounceWaypoints.size <= 2 ? BOUNCE_DWELL_MS : BOUNCE_DWELL_MULTI_MS;
  const totalDwellMs = bounceWaypoints.size * dwellMs;
  const moveDuration = Math.max(
    REFLECTION_MIN_MOVE_MS,
    Math.min(REFLECTION_MAX_MOVE_MS, rawTravelMs + totalDwellMs),
  );
  const scaleFactor = rawTravelMs + totalDwellMs > 0 ? moveDuration / (rawTravelMs + totalDwellMs) : 1;
  const scaledDwellMs = bounceWaypoints.size > 0
    ? Math.max(55, Math.min(dwellMs * scaleFactor, (moveDuration * 0.65) / bounceWaypoints.size))
    : 0;
  const actualTotalDwellMs = bounceWaypoints.size * scaledDwellMs;
  const travelBudgetMs = Math.max(0, moveDuration - actualTotalDwellMs);

  const dwellRangeByWaypoint = new Map<number, { startT: number; endT: number }>();
  const segRange: { startT: number; endT: number }[] = [];
  let cursorMs = 0;
  for (let w = 0; w < waypoints.length; w++) {
    if (bounceWaypoints.has(w)) {
      const startT = cursorMs / moveDuration;
      cursorMs += scaledDwellMs;
      const endT = cursorMs / moveDuration;
      dwellRangeByWaypoint.set(w, { startT, endT });
    }
    if (w < waypoints.length - 1) {
      const startT = cursorMs / moveDuration;
      const segTravelMs = (segmentLengths[w] / safeTotal) * travelBudgetMs;
      cursorMs += segTravelMs;
      const endT = w === waypoints.length - 2 ? 1 : cursorMs / moveDuration;
      segRange.push({ startT, endT });
    }
  }

  const scheduledBounces: ScheduledBounce[] = matchedOrder.map(({ pathIndex, bounce }) => {
    const waypointIndex = pathToWaypointIndex.get(pathIndex) ?? 0;
    const dwell = dwellRangeByWaypoint.get(waypointIndex) ?? { startT: 0, endT: 0 };
    const triggerProgress = dwell.startT;
    const triggerMs = triggerProgress * moveDuration;
    const atCenter = cellCenterPoint(bounce.cell, subspaceCells);
    let wallNormal: { x: number; y: number };
    let contactPoint: { x: number; y: number };
    if (bounce.wall !== undefined) {
      const wallCenter = cellCenterPoint(bounce.wall, subspaceCells);
      const dx = wallCenter.x - atCenter.x;
      const dy = wallCenter.y - atCenter.y;
      const dist = Math.hypot(dx, dy);
      wallNormal = unitVector(dx, dy);
      const offset = Math.min(dist * 0.5, 0.46);
      contactPoint = { x: atCenter.x + wallNormal.x * offset, y: atCenter.y + wallNormal.y * offset };
    } else {
      const inStep = pathIndex > 0
        ? {
            x: coords[pathIndex].file - coords[pathIndex - 1].file,
            y: coords[pathIndex].rank - coords[pathIndex - 1].rank,
          }
        : null;
      const outStep = pathIndex < path.length - 1
        ? {
            x: coords[pathIndex + 1].file - coords[pathIndex].file,
            y: coords[pathIndex + 1].rank - coords[pathIndex].rank,
          }
        : null;
      wallNormal = edgeWallNormal(coords[pathIndex], inStep, outStep);
      contactPoint = { x: atCenter.x + wallNormal.x * 0.32, y: atCenter.y + wallNormal.y * 0.32 };
    }
    return {
      cell: bounce.cell,
      wall: bounce.wall,
      surface: bounce.surface,
      waypointIndex,
      dwellStartT: dwell.startT,
      dwellEndT: dwell.endT,
      triggerProgress,
      triggerMs,
      wallNormal,
      contactPoint,
    };
  });

  const segments: ReflectionSegment[] = segmentLengths.map((length, segIndex) => ({
    from: waypoints[segIndex],
    to: waypoints[segIndex + 1],
    startT: segRange[segIndex].startT,
    endT: segRange[segIndex].endT,
    length,
    freeTinted: scheduledBounces.some(
      (b) => b.surface === "elastic_body" && b.waypointIndex <= segIndex,
    ),
    startsAtBounce: bounceWaypoints.has(segIndex),
    endsAtBounce: bounceWaypoints.has(segIndex + 1),
  }));

  return {
    waypoints,
    segments,
    bounces: scheduledBounces,
    totalDistance,
    moveDuration,
  };
}

function pieceAtCell(piece: Piece, cell: number, subspaceCells?: SubspaceCellCoord[]): Piece {
  return { ...piece, cell, square: cellSquareName(cell, subspaceCells) };
}

function findPiece(before: Snapshot, next: Snapshot, id: number): Piece | undefined {
  return before.pieces.find((piece) => piece.id === id)
    ?? next.pieces.find((piece) => piece.id === id);
}

function mapRelocations(
  before: Snapshot,
  next: Snapshot,
  relocations: { piece_id: number; from: number; to: number }[],
  subspaceCells?: SubspaceCellCoord[],
): { piece: Piece; from: number; to: number }[] {
  return relocations.flatMap((entry) => {
    const piece = findPiece(before, next, entry.piece_id);
    return piece ? [{ piece: pieceAtCell(piece, entry.from, subspaceCells), from: entry.from, to: entry.to }] : [];
  });
}

function victimsFromHits(before: Snapshot, hits: EffectHit[], subspaceCells?: SubspaceCellCoord[]): Piece[] {
  return hits.flatMap((hit) => {
    if (hit.hp_after > 0) return [];
    const victim = before.pieces.find((piece) => piece.id === hit.piece_id);
    return victim ? [pieceAtCell(victim, hit.cell, subspaceCells)] : [];
  });
}

function victimsFromRemovals(
  before: Snapshot,
  hits: EffectHit[],
  removals: PieceRemoval[],
  subspaceCells?: SubspaceCellCoord[],
): Piece[] {
  const map = new Map<number, Piece>();
  for (const victim of victimsFromHits(before, hits, subspaceCells)) {
    map.set(victim.id, victim);
  }
  for (const removal of removals) {
    if (map.has(removal.piece_id)) continue;
    const victim = before.pieces.find((piece) => piece.id === removal.piece_id);
    if (victim) map.set(victim.id, pieceAtCell(victim, removal.cell, subspaceCells));
  }
  return [...map.values()];
}

function shotgunPlan(before: Snapshot, next: Snapshot, shotgun: ShotgunEvent): CombatPlan | null {
  const actor = findPiece(before, next, shotgun.actor_id);
  if (!actor) return null;
  const impact = combatTiming.shotgunReady + combatTiming.shotgunFlight;
  return { kind: "shotgun", actor, origin: shotgun.from, target: shotgun.toward,
    result: "none", blast: shotgun.area, count: 0, interval: 0, shotgun,
    victims: shotgun.hits.flatMap((hit) => {
      const victim = before.pieces.find((piece) => piece.id === hit.piece_id);
      return victim && hit.result !== "miss" && !next.pieces.some((piece) => piece.id === hit.piece_id)
        ? [{ ...victim, cell: hit.cell }] : [];
    }),
    impact, duration: impact + combatTiming.impactFlash, impactDone: false };
}

function spaceExpansionOpenPlan(
  before: Snapshot,
  next: Snapshot,
  actorId: number,
  remaining: number,
  area: number[],
): CombatPlan | null {
  const actor = findPiece(before, next, actorId);
  const subspaceCells = next.subspace?.cells ?? before.subspace?.cells ?? SUBSPACE_RING;
  const origin = actor?.cell ?? 4;
  return {
    kind: "space_expansion_open",
    effectId: "space_expansion",
    actor,
    origin,
    target: origin,
    result: "none",
    blast: area.length ? area : subspaceCells.map((entry) => entry.cell),
    subspaceRemaining: remaining,
    subspaceCells,
    count: 0,
    interval: 0,
    impact: combatTiming.spaceExpansionOpenImpact,
    duration: combatTiming.spaceExpansionOpenTotal,
    impactDone: false,
  };
}

function spaceExpansionClosePlan(before: Snapshot, next: Snapshot, event: SpaceExpansionEvent): CombatPlan {
  const subspaceCells = before.subspace?.cells ?? SUBSPACE_RING;
  const relocations = mapRelocations(before, next, event.relocations ?? [], subspaceCells);
  const actor = findPiece(before, next, event.actor_id);
  const origin = relocations[0]?.from ?? actor?.cell ?? subspaceCells[0].cell;
  const target = relocations[0]?.to ?? origin;
  return {
    kind: "space_expansion_close",
    effectId: "space_expansion",
    actor,
    origin,
    target,
    result: "none",
    blast: subspaceCells.map((entry) => entry.cell),
    relocations,
    subspaceRemaining: event.remaining,
    subspaceCells,
    count: 0,
    interval: 0,
    impact: combatTiming.spaceExpansionCloseImpact,
    duration: combatTiming.spaceExpansionCloseTotal,
    impactDone: false,
  };
}

function timeStopStartPlan(before: Snapshot, next: Snapshot, actorId: number, remaining: number): CombatPlan {
  const actor = findPiece(before, next, actorId);
  const origin = actor?.cell ?? 4;
  return {
    kind: "time_stop_start",
    effectId: "time_stop",
    actor,
    origin,
    target: origin,
    result: "none",
    blast: [],
    timeStopRemaining: remaining,
    count: 0,
    interval: 0,
    impact: combatTiming.timeStopStartImpact,
    duration: combatTiming.timeStopStartTotal,
    impactDone: false,
  };
}

function timeStopEndPlan(before: Snapshot, next: Snapshot, event: TimeStopEvent): CombatPlan {
  const actor = findPiece(before, next, event.actor_id);
  const origin = actor?.cell ?? 4;
  return {
    kind: "time_stop_end",
    effectId: "time_stop",
    actor,
    origin,
    target: origin,
    result: "none",
    blast: [],
    timeStopRemaining: event.remaining,
    count: 0,
    interval: 0,
    impact: combatTiming.timeStopEndImpact,
    duration: combatTiming.timeStopEndTotal,
    impactDone: false,
  };
}

function concealedImpactPlan(before: Snapshot, event: ConcealedImpactEvent): CombatPlan {
  const firstTarget = event.targets[0];
  const target = firstTarget?.cell ?? event.hits?.[0]?.cell ?? event.removals?.[0]?.cell ?? 0;
  const hits = event.hits ?? [];
  const removals = event.removals ?? [];
  const victims = victimsFromRemovals(before, hits, removals);
  const victim = firstTarget?.piece_id
    ? before.pieces.find((piece) => piece.id === firstTarget.piece_id)
    : victims[0];
  return {
    kind: "concealed_impact",
    effectId: "conceal_position",
    victim: victim ? pieceAtCell(victim, target) : undefined,
    origin: target,
    target,
    impactCell: target,
    result: event.result,
    blast: [],
    hits,
    removals,
    victims,
    count: 0,
    interval: 0,
    impact: combatTiming.concealedImpact,
    duration: combatTiming.concealedTotal,
    impactDone: false,
  };
}

function actionPlan(before: Snapshot, next: Snapshot, event: ActionEvent): CombatPlan | null {
  const actor = before.pieces.find((piece) => piece.id === event.actor_id);
  if (!actor) return null;
  const subspaceCells = before.subspace?.cells ?? next.subspace?.cells;
  const { from, destination, result } = event;
  const firstTarget = event.targets[0];
  const target = firstTarget?.cell ?? destination ?? from;
  const targetId = firstTarget?.piece_id ?? null;
  const base = { actor, origin: from, target, result, blast: event.area,
    count: 0, interval: 0, impactDone: false, subspaceCells };

  if (event.effect_id === "plague") {
    if (!firstTarget) return null; // Fog can redact the entire landing cell.
    return {
      ...base, kind: "plague", effectId: event.effect_id,
      impact: combatTiming.mortar, duration: combatTiming.mortar + combatTiming.impactFlash,
    };
  }
  if (event.effect_id === "position_shift") {
    const relocations = mapRelocations(before, next, event.relocations ?? [], subspaceCells);
    if (!relocations.length) return null;
    return {
      ...base,
      kind: "position_shift",
      effectId: event.effect_id,
      relocations,
      impact: combatTiming.positionShiftMid,
      duration: combatTiming.positionShiftTotal,
    };
  }
  if (event.effect_id === "unequal_exchange") {
    const hits = event.hits ?? [];
    const removals = event.removals ?? [];
    return {
      ...base,
      kind: "unequal_exchange",
      effectId: event.effect_id,
      hits,
      removals,
      corpseChanges: event.corpse_changes ?? [],
      victims: victimsFromRemovals(before, hits, removals, subspaceCells),
      impact: combatTiming.unequalExchangeGather,
      duration: combatTiming.unequalExchangeTotal,
    };
  }
  if (event.effect_id === "vampirism") {
    const hits = event.hits ?? [];
    const removals = event.removals ?? [];
    return {
      ...base,
      kind: "vampirism",
      effectId: event.effect_id,
      hits,
      removals,
      victims: victimsFromRemovals(before, hits, removals, subspaceCells),
      impact: result === "ward" ? combatTiming.vampirismWard : combatTiming.vampirismDrain,
      duration: result === "ward"
        ? combatTiming.vampirismWard + combatTiming.impactFlash
        : combatTiming.vampirismTotal,
    };
  }
  if (event.effect_id === "space_erasure") {
    const relocations = mapRelocations(before, next, event.relocations ?? [], subspaceCells);
    const pulled = relocations[0];
    return {
      ...base,
      kind: "space_erasure",
      effectId: event.effect_id,
      target: pulled?.to ?? target,
      relocations,
      impact: combatTiming.spaceErasureTear,
      duration: combatTiming.spaceErasureTotal,
    };
  }
  if (event.effect_id === "annihilation") {
    const hits = event.hits ?? [];
    const removals = event.removals ?? [];
    return {
      ...base,
      kind: "annihilation",
      effectId: event.effect_id,
      hits,
      removals,
      victims: victimsFromRemovals(before, hits, removals, subspaceCells),
      impact: combatTiming.annihilationCrack,
      duration: combatTiming.annihilationTotal,
    };
  }
  if (event.effect_id === "space_expansion") {
    return spaceExpansionOpenPlan(before, next, event.actor_id, next.subspace?.remaining ?? 2, event.area);
  }
  if (event.effect_id === "time_stop") {
    return timeStopStartPlan(before, next, event.actor_id, next.time_stop?.remaining ?? 3);
  }

  if (event.relocations?.length) return null;

  const victim = result === "hit" && targetId !== actor.id && !next.pieces.some((piece) => piece.id === targetId)
    ? before.pieces.find((piece) => piece.id === targetId) : undefined;
  const moveBase = { ...base, victim };

  if (event.effect_id === "plant_explosive") {
    return {
      ...moveBase,
      kind: "plant_explosive",
      effectId: event.effect_id,
      centers: event.targets.map((entry) => entry.cell),
      impact: combatTiming.plantExplosive,
      duration: combatTiming.plantExplosive + combatTiming.impactFlash,
    };
  }
  if (event.effect_id === "ignite_explosives") {
    const hits = event.hits ?? [];
    return {
      ...moveBase,
      kind: "ignite_explosives",
      effectId: event.effect_id,
      centers: event.targets.map((entry) => entry.cell),
      hits,
      victims: victimsFromHits(before, hits, subspaceCells),
      impact: combatTiming.igniteWindup,
      duration: combatTiming.igniteWindup + combatTiming.igniteBlast,
    };
  }
  if (event.effect_id === "nova_phoenix_to_egg" || event.effect_id === "divine_egg_hatch" || event.effect_id === "divine_egg_blast") {
    const hits = event.hits ?? [];
    const toPiece = destination === null
      ? undefined
      : next.pieces.find((piece) => piece.id === event.actor_id);
    return {
      ...moveBase,
      actor: pieceAtCell(actor, from, subspaceCells),
      victim: undefined,
      origin: from,
      target: from,
      kind: "form_change",
      effectId: event.effect_id,
      hits,
      victims: victimsFromHits(before, hits, subspaceCells),
      toPiece,
      impact: combatTiming.formChangeMid,
      duration: combatTiming.formChangeTotal,
    };
  }
  if (event.action_id === "self_destruct") {
    const nuke = actor.key === "tactical_nuke_drone";
    return { ...moveBase, kind: nuke ? "nuke" : "blast", impact: 0,
      duration: nuke ? combatTiming.nuke : combatTiming.blast };
  }
  if (event.action_id === "shoot") {
    const fromCoord = cellCoords(from, subspaceCells);
    const toCoord = cellCoords(target, subspaceCells);
    const isDiagonal = fromCoord.file !== toCoord.file && fromCoord.rank !== toCoord.rank;
    const vfxProfile = resolveRangedVfxProfile(actor.key, event.effect_id, isDiagonal);

    if (vfxProfile.kind === "ExplosivePenetrate") {
      const a = cellCenterPoint(from, subspaceCells);
      const b = cellCenterPoint(target, subspaceCells);
      const dist = Math.hypot(b.x - a.x, b.y - a.y);
      const flightEndMs = Math.round(
        Math.max(
          combatTiming.penetrationFlightMin,
          Math.min(combatTiming.penetrationFlightMax, 65 + dist * 10),
        ),
      );
      const breachAtMs = flightEndMs;
      const hitstopMs = result === "hit" ? combatTiming.penetrationHitstop : 0;
      const rayStartMs = breachAtMs + combatTiming.penetrationHitstop;
      const rawRays = event.penetration_rays ?? [];
      let rays: ScheduledPenetrationRay[] = [];
      const victimMap = new Map<number, Piece>();
      if (victim) victimMap.set(victim.id, victim);
      let duration = breachAtMs + (result === "hit" ? combatTiming.penetrationScorch : combatTiming.penetrationExplosion);
      if (rawRays.length > 0) {
        const maxCells = Math.max(1, ...rawRays.map((ray) => ray.cells.length));
        const travelBudget = Math.max(
          45,
          combatTiming.penetrationMaxTotal - rayStartMs - combatTiming.penetrationScorch,
        );
        const stepMs = Math.max(
          45,
          Math.min(combatTiming.penetrationCellStep, Math.floor(travelBudget / maxCells)),
        );
        rays = rawRays.map((ray) => {
          const contacts: ScheduledPenetrationContact[] = ray.contacts.map((contact) => {
            const idx = ray.cells.indexOf(contact.cell);
            const stepIndex = idx >= 0 ? idx + 1 : 1;
            const hitAtMs = rayStartMs + stepIndex * stepMs;
            const rawPiece = before.pieces.find((entry) => entry.id === contact.piece_id);
            const piece = rawPiece ? pieceAtCell(rawPiece, contact.cell, subspaceCells) : undefined;
            if (contact.removed && piece && !victimMap.has(piece.id)) {
              victimMap.set(piece.id, piece);
            }
            return {
              cell: contact.cell,
              pieceId: contact.piece_id,
              result: contact.result,
              removed: contact.removed,
              piece,
              hitAtMs,
              stepIndex,
            };
          });
          return {
            direction: ray.direction,
            cells: ray.cells,
            contacts,
            startAtMs: rayStartMs,
            endAtMs: rayStartMs + ray.cells.length * stepMs,
            stepMs,
          };
        });
        const lastEventEndMs = Math.max(
          breachAtMs + (result === "hit" ? combatTiming.penetrationScorch : combatTiming.penetrationExplosion),
          ...rays.map((ray) => ray.endAtMs + Math.max(combatTiming.penetrationTailFade, combatTiming.penetrationTrailFade)),
          ...rays.flatMap((ray) =>
            ray.contacts.map((contact) =>
              contact.hitAtMs + (contact.result === "hit" ? combatTiming.penetrationScorch : combatTiming.penetrationExplosion),
            ),
          ),
        );
        duration = Math.min(combatTiming.penetrationMaxTotal, lastEventEndMs);
      }
      return {
        ...moveBase,
        kind: "penetrating_shot",
        effectId: event.effect_id,
        vfxProfile,
        impact: breachAtMs,
        duration,
        victims: [...victimMap.values()],
        penetration: {
          flightEndMs,
          breachAtMs,
          hitstopMs,
          rayStartMs,
          shatterMs: combatTiming.penetrationShatter,
          explosionMs: combatTiming.penetrationExplosion,
          scorchMs: combatTiming.penetrationScorch,
          trailFadeMs: combatTiming.penetrationTrailFade,
          tailFadeMs: combatTiming.penetrationTailFade,
          rays,
        },
      };
    }
    if (vfxProfile.kind === "ExplosiveDirect" || vfxProfile.kind === "ExplosiveArc") {
      const a = cellCenterPoint(from, subspaceCells);
      const b = cellCenterPoint(target, subspaceCells);
      const dist = Math.hypot(b.x - a.x, b.y - a.y);
      const mode: BlastShotPlanData["mode"] = vfxProfile.kind === "ExplosiveDirect"
        ? "direct"
        : vfxProfile.shells === 2
          ? "double_arc"
          : "arc";
      const isDoubleArc = mode === "double_arc";
      const isSingleArc = mode === "arc";

      const shell2LaunchMs = isDoubleArc ? combatTiming.blastDoubleArcStagger : 0;
      const firstHitAtMs = isDoubleArc
        ? Math.round(
            Math.max(
              combatTiming.blastDoubleArcFirstMin,
              Math.min(combatTiming.blastDoubleArcFirstMax, 155 + dist * 8),
            ),
          )
        : isSingleArc
          ? Math.round(
              Math.max(
                combatTiming.blastArcFlightMin,
                Math.min(combatTiming.blastArcFlightMax, 155 + dist * 8),
              ),
            )
          : Math.round(
              Math.max(
                combatTiming.blastFlightMin,
                Math.min(combatTiming.blastFlightMax, 65 + dist * 10),
              ),
            );
      const centerHitAtMs = isDoubleArc
        ? firstHitAtMs + combatTiming.blastDoubleArcImpactGap
        : firstHitAtMs;
      const hitstopMs = result === "hit"
        ? (isDoubleArc ? combatTiming.blastDoubleArcHitstop : combatTiming.blastHitstop)
        : 0;
      const shatterMs = isDoubleArc ? combatTiming.blastDoubleArcShatter : combatTiming.blastShatter;
      const scorchMs = isDoubleArc ? combatTiming.blastDoubleArcScorch : combatTiming.blastScorch;
      const maxTotal = isDoubleArc
        ? combatTiming.blastDoubleArcMaxTotal
        : isSingleArc
          ? combatTiming.blastArcMaxTotal
          : combatTiming.blastDirectMaxTotal;
      const crossAtMs = centerHitAtMs + combatTiming.blastCrossDelay;

      const armCells: ScheduledBlastCell[] = [];
      const victimMap = new Map<number, Piece>();
      if (result === "hit" && victim) victimMap.set(victim.id, victim);
      if (result === "hit" && event.area.length > 0) {
        const seenArms = new Set<number>();
        for (const cell of event.area) {
          if (cell < 0 || cell >= 64 || cell === target || seenArms.has(cell)) continue;
          seenArms.add(cell);
          const armPt = cellCenterPoint(cell, subspaceCells);
          const dir = unitVector(armPt.x - b.x, armPt.y - b.y);
          const beforePiece = before.pieces.find((p) => p.cell === cell);
          const removed = Boolean(beforePiece && !next.pieces.some((p) => p.id === beforePiece.id));
          const warded = Boolean(
            beforePiece
            && !removed
            && next.combat_events.some(
              (e) => e.kind === "status_triggered" && e.status === "ward" && e.piece_id === beforePiece.id,
            ),
          );
          const piece = removed && beforePiece ? pieceAtCell(beforePiece, cell, subspaceCells) : undefined;
          if (piece && !victimMap.has(piece.id)) {
            victimMap.set(piece.id, piece);
          }
          armCells.push({ cell, dir, piece, warded });
        }
      }

      const duration = result !== "hit"
        ? centerHitAtMs + combatTiming.blastExplosion
        : armCells.length > 0
          ? Math.min(maxTotal, crossAtMs + scorchMs)
          : Math.min(maxTotal, centerHitAtMs + scorchMs);

      return {
        ...moveBase,
        kind: "blast_shot",
        effectId: event.effect_id,
        vfxProfile,
        impact: centerHitAtMs,
        duration,
        victims: [...victimMap.values()],
        blastShot: {
          mode,
          firstHitAtMs,
          centerHitAtMs,
          shell2LaunchMs,
          hitstopMs,
          crossAtMs,
          shatterMs,
          explosionMs: combatTiming.blastExplosion,
          scorchMs,
          armCells,
        },
      };
    }
    const count = vfxProfile.count;
    const interval = vfxProfile.intervalMs;
    const impact = (count - 1) * interval + combatTiming.projectile;
    return { ...moveBase, kind: "tracer", vfxProfile, count, interval, impact, duration: impact + combatTiming.impactFlash };
  }
  if (event.effect_id === "shift" || event.action_id === "king_reposition" || from === target) return null;
  if (destination !== null && destination !== from) {
    const corpseChanges = event.corpse_changes;
    const hasCreatedCorpse = corpseChanges?.some((change) => change.change === "created");
    const subspaceTransition = isSubspaceCell(from) !== isSubspaceCell(destination)
      ? (isSubspaceCell(destination) ? "enter" : "exit")
      : undefined;
    const reflection = event.bounces?.length && event.path.length > 1
      ? buildReflectionMotion(event.path, event.bounces, subspaceCells)
      : null;
    if (reflection) {
      const postImpact = (result === "none" ? 0 : combatTiming.impactFlash)
        + (hasCreatedCorpse ? combatTiming.corpseSpawnHold : 0);
      return {
        ...moveBase,
        kind: "move",
        target: destination,
        impactCell: target,
        corpseChanges,
        path: event.path.length > 1 ? event.path : undefined,
        waypoints: reflection.waypoints,
        bounces: reflection.bounces,
        reflectionSegments: reflection.segments,
        subspaceTransition,
        impact: reflection.moveDuration,
        duration: reflection.moveDuration + Math.max(REFLECTION_TRAIL_FADE_MS, postImpact),
      };
    }
    return {
      ...moveBase,
      kind: "move",
      target: destination,
      impactCell: target,
      corpseChanges,
      path: event.path.length > 1 ? event.path : undefined,
      subspaceTransition,
      impact: combatTiming.move,
      duration: combatTiming.move + (result === "none" ? 0 : combatTiming.impactFlash) + (hasCreatedCorpse ? combatTiming.corpseSpawnHold : 0),
    };
  }
  if (event.action_id === "move" && destination === from && targetId !== null && actor.key !== "tribal_dictator") {
    return { ...moveBase, kind: "return", impact: combatTiming.move, duration: combatTiming.move + combatTiming.return };
  }
  return null;
}

function movePresentedPiece(state: Snapshot, fallback: Snapshot, id: number, cell: number): Snapshot {
  const piece = state.pieces.find((entry) => entry.id === id) ?? fallback.pieces.find((entry) => entry.id === id);
  if (!piece) return state;
  const subspaceCells = state.subspace?.cells ?? fallback.subspace?.cells;
  return { ...state, pieces: [...state.pieces.filter((entry) => entry.id !== id), pieceAtCell(piece, cell, subspaceCells)] };
}

function chainPlan(before: Snapshot, next: Snapshot,
  event: Extract<CombatEvent, { kind: "chain_pull" }>): CombatPlan | null {
  const actor = findPiece(before, next, event.boss_id);
  const piece = findPiece(before, next, event.piece_id);
  if (!actor || !piece) return null;
  const impact = combatTiming.chainExtend + combatTiming.chainCatch + combatTiming.chainPull;
  return { kind: "chain", actor: pieceAtCell(actor, event.boss_cell),
    origin: event.boss_cell, target: event.from, result: "none", blast: [], count: 0, interval: 0,
    chain: { piece: pieceAtCell(piece, event.from), from: event.from, to: event.to },
    impact, duration: impact + combatTiming.chainFade, impactDone: false };
}

function undoLaterEvents(events: CombatEvent[], current: Snapshot, next: Snapshot): Snapshot {
  return events.reduceRight((state, later) => {
    if (later.kind === "chain_pull") {
      return movePresentedPiece(state, current, later.piece_id, later.from);
    }
    if (later.kind === "space_expansion" && later.phase === "ended") {
      let restored: Snapshot = { ...state, subspace: current.subspace };
      for (const rel of later.relocations ?? []) {
        restored = movePresentedPiece(restored, current, rel.piece_id, rel.from);
      }
      return restored;
    }
    if (later.kind === "time_stop" && later.phase === "ended") {
      return { ...state, time_stop: current.time_stop };
    }
    return state;
  }, next);
}

function withPreTransformPiece(state: Snapshot, prior: Snapshot, id: number, cell: number): Snapshot {
  const piece = prior.pieces.find((entry) => entry.id === id);
  if (!piece) return state;
  return { ...state, pieces: [...state.pieces.filter((entry) => entry.id !== id), pieceAtCell(piece, cell)] };
}

function isTransformBeforeCause(first: CombatEvent, second: CombatEvent | undefined): first is ActionEvent {
  if (first.kind !== "action_resolved" || first.effect_id !== "nova_phoenix_to_egg" || !second) return false;
  return second.kind === "shotgun" || (second.kind === "action_resolved" && second.action_id !== "reaction");
}

function isPairedSpaceExpansionStart(first: CombatEvent, second: CombatEvent | undefined): second is ActionEvent {
  return first.kind === "space_expansion" && first.phase === "started"
    && second?.kind === "action_resolved" && second.effect_id === "space_expansion";
}

function isPairedTimeStopStart(first: CombatEvent, second: CombatEvent | undefined): second is ActionEvent {
  return first.kind === "time_stop" && first.phase === "started"
    && second?.kind === "action_resolved" && second.effect_id === "time_stop";
}

function disclosedMovedEnemyIds(events: CombatEvent[]): Set<number> {
  const ids = new Set<number>();
  for (const event of events) {
    if (event.kind === "action_resolved") {
      if (event.destination !== null && event.destination !== event.from) {
        ids.add(event.actor_id);
      }
      for (const rel of event.relocations ?? []) {
        ids.add(rel.piece_id);
      }
    } else if (event.kind === "chain_pull") {
      ids.add(event.piece_id);
    } else if (event.kind === "space_expansion") {
      for (const rel of event.relocations ?? []) {
        ids.add(rel.piece_id);
      }
    }
  }
  return ids;
}

export function disclosedEnemyMove(before: Snapshot, next: Snapshot): { from: number; to: number } | null {
  if (before.phase !== "combat" || next.phase !== "combat" || before.turn !== 1) return null;
  if ((next.concealed_enemies?.length ?? 0) > 0) return null;
  const disclosedIds = disclosedMovedEnemyIds(next.combat_events);
  if (disclosedIds.size === 0) return null;
  const action = next.combat_events.find((event): event is ActionEvent => event.kind === "action_resolved");
  const positions = new Map(next.pieces.map((piece) => [piece.id, piece.cell]));
  const moved = before.pieces.filter((piece) =>
    piece.owner === 1 && disclosedIds.has(piece.id) && positions.has(piece.id) && positions.get(piece.id) !== piece.cell);
  const actor = moved.find((piece) => piece.id === action?.actor_id) ?? moved[0];
  return actor ? { from: actor.cell, to: positions.get(actor.id)! } : null;
}

function stealthVisibilityPlan(
  kind: "stealth_reveal" | "stealth_hide",
  pieces: Piece[],
  subspaceCells?: SubspaceCellCoord[],
): CombatPlan {
  const primary = pieces[0];
  const cell = primary?.cell ?? 0;
  const isReveal = kind === "stealth_reveal";
  return {
    kind,
    effectId: "conceal_position",
    origin: cell,
    target: cell,
    result: "none",
    blast: [],
    stealthPieces: pieces.map((piece) => pieceAtCell(piece, piece.cell, subspaceCells)),
    subspaceCells,
    count: 0,
    interval: 0,
    impact: isReveal ? combatTiming.stealthRevealImpact : combatTiming.stealthHideImpact,
    duration: isReveal ? combatTiming.stealthRevealTotal : combatTiming.stealthHideTotal,
    impactDone: false,
  };
}

function snapshotWithVisibility(
  base: Snapshot,
  before: Snapshot,
  hidingPieces: Piece[],
  revealingPieces: Piece[],
  combatEvents?: CombatEvent[],
): Snapshot {
  const hiddenIds = new Set(hidingPieces.map((piece) => piece.id));
  const revealedIds = new Set(revealingPieces.map((piece) => piece.id));
  const basePieces = base.pieces.filter((piece) => !revealedIds.has(piece.id));
  const existingIds = new Set(basePieces.map((piece) => piece.id));
  const pieces = [
    ...basePieces,
    ...hidingPieces.filter((piece) => !existingIds.has(piece.id)),
  ];
  const concealedMap = new Map<number, NonNullable<Snapshot["concealed_enemies"]>[number]>();
  for (const enemy of base.concealed_enemies ?? []) {
    if (!hiddenIds.has(enemy.id)) concealedMap.set(enemy.id, enemy);
  }
  for (const enemy of before.concealed_enemies ?? []) {
    if (revealedIds.has(enemy.id) && !concealedMap.has(enemy.id)) concealedMap.set(enemy.id, enemy);
  }
  const concealed = [...concealedMap.values()];
  return {
    ...base,
    pieces,
    concealed_enemies: concealed.length ? concealed : undefined,
    ...(combatEvents !== undefined ? { combat_events: combatEvents } : {}),
  };
}

// A command can resolve a piece action and an automatic hook. Stage the piece
// positions in engine event order so each impact reveals the matching board.
export function combatPresentationSteps(before: Snapshot, next: Snapshot): CombatPresentationStep[] {
  if (before.phase !== "combat") return [];
  const bothCombat = next.phase === "combat";
  const nextPieceMap = new Map(next.pieces.map((piece) => [piece.id, piece]));
  const beforePieceMap = new Map(before.pieces.map((piece) => [piece.id, piece]));
  const nextConcealedIds = new Set((next.concealed_enemies ?? []).map((enemy) => enemy.id));
  const beforeConcealedIds = new Set((before.concealed_enemies ?? []).map((enemy) => enemy.id));
  const disclosedIds = disclosedMovedEnemyIds(next.combat_events);

  const newlyConcealed = bothCombat
    ? before.pieces.filter((piece) => !nextPieceMap.has(piece.id) && nextConcealedIds.has(piece.id))
    : [];
  const newlyRevealed = bothCombat
    ? next.pieces.filter((piece) => !beforePieceMap.has(piece.id) && beforeConcealedIds.has(piece.id))
    : [];
  const redactedJumpPairs = bothCombat && before.turn === 1
    ? before.pieces.flatMap((piece) => {
        if (piece.owner !== 1 || disclosedIds.has(piece.id)) return [];
        const nextPiece = nextPieceMap.get(piece.id);
        return nextPiece && nextPiece.cell !== piece.cell ? [{ before: piece, next: nextPiece }] : [];
      })
    : [];

  const hidingPieces = [...newlyConcealed, ...redactedJumpPairs.map((pair) => pair.before)];
  const revealingPieces = [...newlyRevealed, ...redactedJumpPairs.map((pair) => pair.next)];
  const hasVisibilityTransition = hidingPieces.length > 0 || revealingPieces.length > 0;
  const preVisibility = hasVisibilityTransition
    ? snapshotWithVisibility(next, before, hidingPieces, revealingPieces)
    : next;
  const stageTarget = hasVisibilityTransition ? preVisibility : next;

  const events = next.combat_events.filter((event) =>
    event.kind === "action_resolved"
    || event.kind === "shotgun"
    || event.kind === "chain_pull"
    || event.kind === "concealed_impact"
    || event.kind === "space_expansion"
    || event.kind === "time_stop");
  const steps: CombatPresentationStep[] = [];
  let current = before;
  for (let index = 0; index < events.length;) {
    const event = events[index];
    if (isTransformBeforeCause(event, events[index + 1])) {
      // Defeat-triggered form replacement is recorded during damage resolution,
      // before the outer move/shot finishes. Stage the causing blow first, then
      // reveal the same-square transformation.
      const cause = events[index + 1];
      const afterPair = undoLaterEvents(events.slice(index + 2), current, stageTarget);
      const mid = withPreTransformPiece(afterPair, current, event.actor_id, event.from);
      const causePlan = cause.kind === "shotgun"
        ? shotgunPlan(current, mid, cause)
        : cause.kind === "action_resolved"
          ? actionPlan(current, mid, cause)
          : null;
      if (causePlan) steps.push({ plan: causePlan, before: current, after: mid });
      const transformPlan = actionPlan(mid, afterPair, event);
      if (transformPlan) steps.push({ plan: transformPlan, before: mid, after: afterPair });
      current = afterPair;
      index += 2;
      continue;
    }
    if (event.kind === "space_expansion" && isPairedSpaceExpansionStart(event, events[index + 1])) {
      const action = events[index + 1] as ActionEvent;
      const after = undoLaterEvents(events.slice(index + 2), current, stageTarget);
      const plan = spaceExpansionOpenPlan(current, after, event.actor_id, event.remaining, action.area);
      if (plan) steps.push({ plan, before: current, after });
      current = after;
      index += 2;
      continue;
    }
    if (event.kind === "time_stop" && isPairedTimeStopStart(event, events[index + 1])) {
      const after = undoLaterEvents(events.slice(index + 2), current, stageTarget);
      const plan = timeStopStartPlan(current, after, event.actor_id, event.remaining);
      steps.push({ plan, before: current, after });
      current = after;
      index += 2;
      continue;
    }
    let after: Snapshot;
    let plan: CombatPlan | null;
    if (event.kind === "chain_pull") {
      after = movePresentedPiece(current, stageTarget, event.piece_id, event.to);
      plan = chainPlan(current, stageTarget, event);
    } else if (event.kind === "space_expansion") {
      after = undoLaterEvents(events.slice(index + 1), current, stageTarget);
      plan = event.phase === "started"
        ? spaceExpansionOpenPlan(current, after, event.actor_id, event.remaining, [])
        : spaceExpansionClosePlan(current, after, event);
    } else if (event.kind === "time_stop") {
      after = undoLaterEvents(events.slice(index + 1), current, stageTarget);
      plan = event.phase === "started"
        ? timeStopStartPlan(current, after, event.actor_id, event.remaining)
        : timeStopEndPlan(current, after, event);
    } else if (event.kind === "concealed_impact") {
      after = undoLaterEvents(events.slice(index + 1), current, stageTarget);
      plan = concealedImpactPlan(current, event);
    } else {
      // The committed snapshot already includes later hooks/collapses. Undo their
      // board positions only while displaying this action's impact.
      after = undoLaterEvents(events.slice(index + 1), current, stageTarget);
      plan = event.kind === "shotgun" ? shotgunPlan(current, after, event) : actionPlan(current, after, event);
    }
    if (plan) steps.push({ plan, before: current, after });
    current = after;
    index += 1;
  }
  if (hasVisibilityTransition) {
    const subspaceCells = before.subspace?.cells ?? next.subspace?.cells;
    const startSnapshot = steps.length
      ? preVisibility
      : before.turn === 1
        ? before
        : snapshotWithVisibility(next, before, hidingPieces, revealingPieces, before.combat_events);
    const midVisibility = hidingPieces.length > 0 && revealingPieces.length > 0
      ? snapshotWithVisibility(next, before, [], revealingPieces)
      : next;
    if (hidingPieces.length > 0) {
      steps.push({
        before: startSnapshot,
        after: revealingPieces.length > 0 ? midVisibility : next,
        plan: stealthVisibilityPlan("stealth_hide", hidingPieces, subspaceCells),
      });
    }
    if (revealingPieces.length > 0) {
      steps.push({
        before: hidingPieces.length > 0 ? midVisibility : startSnapshot,
        after: next,
        plan: stealthVisibilityPlan("stealth_reveal", revealingPieces, subspaceCells),
      });
    }
  }
  if (!steps.length && before.turn === 1 && next.turn === 0 && next.phase === "combat"
    && (next.concealed_enemies?.length ?? 0) > 0) {
    steps.push({
      before,
      after: next,
      plan: {
        kind: "concealed_shift",
        effectId: "conceal_position",
        origin: 0,
        target: 0,
        result: "none",
        blast: [],
        count: 0,
        interval: 0,
        impact: 0,
        duration: combatTiming.concealedShift,
        impactDone: false,
      },
    });
  }
  if (steps.length) steps[steps.length - 1].after = next;
  return steps;
}
