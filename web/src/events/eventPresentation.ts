import {
  buildHeroEventPresentationPlan,
  pendingHeroEventDisplaySnapshot,
  type HeroEventPresentationStep,
} from "../hero/heroEventPresentation";
import type {
  CardDefinition,
  EventEffect,
  EventKind,
  EventPiece,
  HiddenSubtype,
  Relic,
  RouletteOutcome,
  Snapshot,
} from "../types";
import {
  buildExpeditionEventPresentationPlan,
  pendingExpeditionEventDisplaySnapshot,
} from "./expeditionEventPresentation";

export interface DrawCandidateItem {
  id: string;
  label: string;
  sublabel?: string;
  kind: "piece" | "card" | "relic" | "gold" | "status" | "penalty" | "upgrade";
  pieceKey?: string;
  card?: CardDefinition;
  cardInstanceId?: number;
  relic?: Relic;
  goldDelta?: number;
  tone?: "good" | "bad" | "neutral";
}

export type EventPresentationStep =
  | {
      kind: "card_deal";
      cards: CardDefinition[];
      durationMs: number;
    }
  | {
      kind: "roulette_spin";
      outcome: RouletteOutcome;
      durationMs: number;
    }
  | {
      kind: "container_open";
      style: "crate" | "vault";
      label: string;
      durationMs: number;
    }
  | {
      kind: "fate_category_draw";
      heading: string;
      candidates: DrawCandidateItem[];
      winnerIndex: number;
      durationMs: number;
    }
  | {
      kind: "target_draw";
      subject: "piece" | "card" | "relic" | "upgrade";
      heading: string;
      candidates: DrawCandidateItem[];
      winnerIndex: number;
      durationMs: number;
    }
  | {
      kind: "meal_scene";
      hungryPieces: EventPiece[];
      durationMs: number;
    }
  | {
      kind: "effect";
      effect: EventEffect;
      durationMs: number;
    }
  | {
      kind: "effect_batch";
      batchKind: "card_burn" | "hunger_clear";
      effects: EventEffect[];
      durationMs: number;
    }
  | HeroEventPresentationStep;

export interface EventPresentationPlan {
  sequence: number;
  instanceId: number;
  eventKind: EventKind;
  subtype: HiddenSubtype | null;
  mode: "entry" | "resolve";
  beforeSnapshot: Snapshot;
  committedSnapshot: Snapshot;
  steps: EventPresentationStep[];
}

export interface ActiveEventPresentation {
  plan: EventPresentationPlan;
  stepIndex: number;
}

export interface DrawTickSchedule {
  ticks: { timeMs: number; index: number }[];
  landAtMs: number;
  closeupAtMs: number;
}

export function computeDrawTickSchedule(
  candidateCount: number,
  winnerIndex: number,
  totalMs: number,
): DrawTickSchedule {
  if (candidateCount <= 1) {
    return {
      ticks: [{ timeMs: 120, index: 0 }],
      landAtMs: Math.round(totalMs * 0.45),
      closeupAtMs: Math.round(totalMs * 0.55),
    };
  }
  const safeWinner = ((winnerIndex % candidateCount) + candidateCount) % candidateCount;
  const appearMs = Math.min(200, Math.round(totalMs * 0.12));
  const landAtMs = Math.round(totalMs * 0.72);
  const closeupAtMs = Math.round(totalMs * 0.78);
  const spinSpan = Math.max(240, landAtMs - appearMs);
  const stepsCount = Math.max(candidateCount + 4, Math.min(18, candidateCount * 2 + 4));
  const startIndex =
    (((safeWinner - (stepsCount - 1)) % candidateCount) + candidateCount) % candidateCount;

  // Use cumulative easing weights so step intervals start fast and decelerate smoothly.
  const weights: number[] = [];
  let sum = 0;
  for (let i = 0; i < stepsCount - 1; i++) {
    const progress = (i + 1) / (stepsCount - 1);
    const weight = 0.35 + Math.pow(progress, 2.2) * 2.4;
    weights.push(weight);
    sum += weight;
  }

  const ticks: { timeMs: number; index: number }[] = [
    { timeMs: appearMs, index: startIndex },
  ];
  let elapsed = 0;
  for (let i = 0; i < weights.length; i++) {
    elapsed += (weights[i] / sum) * spinSpan;
    ticks.push({
      timeMs: Math.round(appearMs + elapsed),
      index: (startIndex + i + 1) % candidateCount,
    });
  }
  // Ensure the final tick lands exactly on the engine-determined winner.
  ticks[ticks.length - 1] = { timeMs: landAtMs, index: safeWinner };

  return { ticks, landAtMs, closeupAtMs };
}

export function buildEventPresentationPlan(
  before: Snapshot | null,
  next: Snapshot,
  sequence: number,
  reducedMotion: boolean,
): EventPresentationPlan | null {
  if (reducedMotion || !before || !next.event) {
    return null;
  }

  return next.event.hero
    ? buildHeroEventPresentationPlan(before, next, sequence)
    : buildExpeditionEventPresentationPlan(before, next, sequence);
}

export function pendingEventDisplaySnapshot(
  before: Snapshot,
  next: Snapshot,
  planOrMode: EventPresentationPlan | "entry" | "resolve",
): Snapshot {
  if (typeof planOrMode === "string") {
    return pendingExpeditionEventDisplaySnapshot(before, next, planOrMode);
  }

  return (
    pendingHeroEventDisplaySnapshot(before, next, planOrMode) ??
    pendingExpeditionEventDisplaySnapshot(before, next, planOrMode.mode)
  );
}
