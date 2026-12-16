import {
  buildEventPresentationPlan as buildExpeditionPlan,
  pendingEventDisplaySnapshot as pendingExpeditionSnapshot,
  type EventPresentationStep,
} from "../expedition/expeditionEventPresentation";
export type { EventPresentationStep } from "../expedition/expeditionEventPresentation";
import type { EventKind, Snapshot } from "../types";

export interface EventPresentationPlan {
  sequence: number;
  instanceId: number;
  eventKind: EventKind;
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

  return buildExpeditionPlan(before, next, sequence);
}

export function pendingEventDisplaySnapshot(before: Snapshot, next: Snapshot, plan: EventPresentationPlan): Snapshot {
  return pendingExpeditionSnapshot(before, next, plan) ?? next;
}
