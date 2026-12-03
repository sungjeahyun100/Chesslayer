import type { CombatEvent, EffectHit, ImpactResult, Piece, Snapshot } from "../types";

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
} as const;

export type CombatPlan = {
  dragged?: boolean;
  sequence?: number;
  kind: "move" | "return" | "tracer" | "mortar" | "blast" | "nuke" | "shotgun" | "chain"
    | "plant_explosive" | "ignite_explosives" | "form_change";
  effectId?: string;
  actor: Piece;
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
  chain?: { piece: Piece; from: number; to: number };
};

export type CombatPresentationStep = { plan: CombatPlan; before: Snapshot; after: Snapshot };

type ActionEvent = Extract<CombatEvent, { kind: "action_resolved" }>;
type ShotgunEvent = Extract<CombatEvent, { kind: "shotgun" }>;

function shotgunPlan(before: Snapshot, next: Snapshot, shotgun: ShotgunEvent): CombatPlan | null {
  const actor = before.pieces.find((piece) => piece.id === shotgun.actor_id)
    ?? next.pieces.find((piece) => piece.id === shotgun.actor_id);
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

function victimsFromHits(before: Snapshot, hits: EffectHit[]): Piece[] {
  return hits.flatMap((hit) => {
    if (hit.hp_after > 0) return [];
    const victim = before.pieces.find((piece) => piece.id === hit.piece_id);
    return victim ? [pieceAtCell(victim, hit.cell)] : [];
  });
}

function actionPlan(before: Snapshot, next: Snapshot, event: ActionEvent): CombatPlan | null {
  const actor = before.pieces.find((piece) => piece.id === event.actor_id);
  if (!actor) return null;
  const { from, destination, result } = event;
  const { cell: target, piece_id: targetId } = event.targets[0];
  const victim = result === "hit" && targetId !== actor.id && !next.pieces.some((piece) => piece.id === targetId)
    ? before.pieces.find((piece) => piece.id === targetId) : undefined;
  const base = { actor, victim, origin: from, target, result, blast: event.area,
    count: 0, interval: 0, impactDone: false };

  if (event.effect_id === "plant_explosive") {
    return {
      ...base,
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
      ...base,
      kind: "ignite_explosives",
      effectId: event.effect_id,
      centers: event.targets.map((entry) => entry.cell),
      hits,
      victims: victimsFromHits(before, hits),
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
      ...base,
      actor: pieceAtCell(actor, from),
      victim: undefined,
      origin: from,
      target: from,
      kind: "form_change",
      effectId: event.effect_id,
      hits,
      victims: victimsFromHits(before, hits),
      toPiece,
      impact: combatTiming.formChangeMid,
      duration: combatTiming.formChangeTotal,
    };
  }
  if (event.action_id === "self_destruct") {
    const nuke = actor.key === "tactical_nuke_drone";
    return { ...base, kind: nuke ? "nuke" : "blast", impact: 0,
      duration: nuke ? combatTiming.nuke : combatTiming.blast };
  }
  if (event.action_id === "shoot") {
    const kind = actor.key === "mortar" ? "mortar" : "tracer";
    const count = actor.key === "machine_gun_drone" ? 10 : ["pistol_infantry", "tribal_dictator"].includes(actor.key) ? 1 : 3;
    const interval = actor.key === "machine_gun_drone" ? combatTiming.machineGun : combatTiming.burst;
    const impact = kind === "mortar" ? combatTiming.mortar : (count - 1) * interval + combatTiming.projectile;
    return { ...base, kind, count, interval, impact, duration: impact + combatTiming.impactFlash };
  }
  if (event.effect_id === "shift" || event.action_id === "king_reposition" || from === target) return null;
  if (destination !== null && destination !== from) {
    return { ...base, kind: "move", target: destination, impactCell: target, impact: combatTiming.move,
      duration: combatTiming.move + (result === "none" ? 0 : combatTiming.impactFlash) };
  }
  if (destination === from && targetId !== null && actor.key !== "tribal_dictator") {
    return { ...base, kind: "return", impact: combatTiming.move, duration: combatTiming.move + combatTiming.return };
  }
  return null;
}

function pieceAtCell(piece: Piece, cell: number): Piece {
  return { ...piece, cell, square: `${"abcdefgh"[cell % 8]}${8 - Math.floor(cell / 8)}` };
}

function movePresentedPiece(state: Snapshot, fallback: Snapshot, id: number, cell: number): Snapshot {
  const piece = state.pieces.find((entry) => entry.id === id) ?? fallback.pieces.find((entry) => entry.id === id);
  if (!piece) return state;
  return { ...state, pieces: [...state.pieces.filter((entry) => entry.id !== id), pieceAtCell(piece, cell)] };
}

function chainPlan(before: Snapshot, next: Snapshot,
  event: Extract<CombatEvent, { kind: "chain_pull" }>): CombatPlan | null {
  const actor = before.pieces.find((piece) => piece.id === event.boss_id)
    ?? next.pieces.find((piece) => piece.id === event.boss_id);
  const piece = before.pieces.find((piece) => piece.id === event.piece_id)
    ?? next.pieces.find((piece) => piece.id === event.piece_id);
  if (!actor || !piece) return null;
  const impact = combatTiming.chainExtend + combatTiming.chainCatch + combatTiming.chainPull;
  return { kind: "chain", actor: pieceAtCell(actor, event.boss_cell),
    origin: event.boss_cell, target: event.from, result: "none", blast: [], count: 0, interval: 0,
    chain: { piece: pieceAtCell(piece, event.from), from: event.from, to: event.to },
    impact, duration: impact + combatTiming.chainFade, impactDone: false };
}

function undoLaterPulls(events: CombatEvent[], current: Snapshot, next: Snapshot): Snapshot {
  return events.reduceRight((state, later) =>
    later.kind === "chain_pull" ? movePresentedPiece(state, current, later.piece_id, later.from) : state, next);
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

// A command can resolve a piece action and an automatic hook. Stage the piece
// positions in engine event order so each impact reveals the matching board.
export function combatPresentationSteps(before: Snapshot, next: Snapshot): CombatPresentationStep[] {
  if (before.phase !== "combat") return [];
  const events = next.combat_events.filter((event) => event.kind !== "status_triggered");
  const steps: CombatPresentationStep[] = [];
  let current = before;
  for (let index = 0; index < events.length;) {
    const event = events[index];
    if (isTransformBeforeCause(event, events[index + 1])) {
      // Defeat-triggered form replacement is recorded during damage resolution,
      // before the outer move/shot finishes. Stage the causing blow first, then
      // reveal the same-square transformation.
      const cause = events[index + 1];
      const afterPair = undoLaterPulls(events.slice(index + 2), current, next);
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
    let after: Snapshot;
    let plan: CombatPlan | null;
    if (event.kind === "chain_pull") {
      after = movePresentedPiece(current, next, event.piece_id, event.to);
      plan = chainPlan(current, next, event);
    } else {
      // The committed snapshot already includes later pulls. Undo their board
      // positions only while displaying this action's impact.
      after = undoLaterPulls(events.slice(index + 1), current, next);
      plan = event.kind === "shotgun" ? shotgunPlan(current, after, event) : actionPlan(current, after, event);
    }
    if (plan) steps.push({ plan, before: current, after });
    current = after;
    index += 1;
  }
  if (steps.length) steps[steps.length - 1].after = next;
  return steps;
}
