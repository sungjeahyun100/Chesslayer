import type { Progress, RunMode } from "./types";

export const PROGRESS_KEY = "chesslayer.progress.v1";
export const DEVELOPER_MODE_KEY = "chesslayer.developer_mode.v1";
export const initialProgress: Progress = {
  highest_floor: 1,
  unlocked_squads: ["avenger"],
  final_unlocked: false,
  final_defeated: false,
};

export function mergeProgress(previous: Progress, next: Progress): Progress {
  return {
    highest_floor: Math.min(4, Math.max(1, previous.highest_floor || 1, next.highest_floor || 1)),
    unlocked_squads: ["avenger"],
    final_unlocked: previous.final_unlocked || next.final_unlocked,
    final_defeated: previous.final_defeated || next.final_defeated,
  };
}

export function developerProgress(progress: Progress, squadIds: string[]): Progress {
  return mergeProgress(progress, {
    highest_floor: 4,
    unlocked_squads: squadIds,
    final_unlocked: true,
    final_defeated: false,
  });
}

function decodeProgress(value: string): Partial<Progress> {
  const parsed: Partial<Progress> = JSON.parse(value);
  if (!parsed || !Array.isArray(parsed.unlocked_squads)) throw new Error("Invalid account progress");
  return parsed;
}

function progressView(parsed: Partial<Progress>): Progress {
  return mergeProgress(initialProgress, {
    highest_floor: typeof parsed.highest_floor === "number" ? parsed.highest_floor : 1,
    unlocked_squads: parsed.unlocked_squads ?? [],
    final_unlocked: parsed.final_unlocked === true,
    final_defeated: parsed.final_defeated === true,
  });
}

export function readProgress(): Progress {
  const value = localStorage.getItem(PROGRESS_KEY);
  try { return value === null ? initialProgress : progressView(decodeProgress(value)); }
  catch { return initialProgress; }
}

export function updateProgress(progress: Progress): Progress {
  const raw = localStorage.getItem(PROGRESS_KEY);
  const stored = raw === null ? initialProgress : decodeProgress(raw);
  const previous = progressView(stored);
  const next = mergeProgress(previous, progress);
  const earned: Partial<Progress> = {};
  if (next.highest_floor > previous.highest_floor) earned.highest_floor = next.highest_floor;
  if (next.final_unlocked && !previous.final_unlocked) earned.final_unlocked = true;
  if (next.final_defeated && !previous.final_defeated) earned.final_defeated = true;
  if (Object.keys(earned).length > 0) {
    localStorage.setItem(PROGRESS_KEY, JSON.stringify({ ...stored, ...earned }));
  }
  return next;
}

const floorNames = ["최종 결전", "오프닝", "미들", "엔드", "침묵의 작전"];
export const bossNames = ["부족의 독재자", "선봉대", "최종진화체", "신성 불사조", "특수부대"];
export function floorName(floor: number) {
  return floorNames[floor] ?? `${floor}층`;
}

export function floorLabel(floor: number, final = false, mode: RunMode = "campaign") {
  if (final || floor === 0) return floorName(0);
  const numberLabel = `${floor}층`;
  return mode === "campaign" && floor >= 1 && floor <= 3
    ? `${numberLabel} · ${floorName(floor)}`
    : numberLabel;
}
