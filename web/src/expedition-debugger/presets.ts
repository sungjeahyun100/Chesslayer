import type { ScenarioPreset, ScenarioState } from "./types";

export const PRESETS_KEY = "chesslayer.expedition-debugger.presets.v1";
export const DRAFT_KEY = "chesslayer.expedition-debugger.draft.v2";
export const RUN_KEY = "chesslayer.expedition-debugger.run.v1";

export function loadPresets(): ScenarioPreset[] {
  try {
    const raw = localStorage.getItem(PRESETS_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

export function savePresets(presets: ScenarioPreset[]): void {
  try {
    localStorage.setItem(PRESETS_KEY, JSON.stringify(presets));
  } catch {
    /* Storage quota failures do not block editing in memory. */
  }
}

export function loadDraft(): ScenarioState | null {
  try {
    const raw = localStorage.getItem(DRAFT_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || typeof parsed.squadId !== "string") return null;
    return parsed as ScenarioState;
  } catch {
    return null;
  }
}

export function saveDraft(state: ScenarioState): void {
  try {
    localStorage.setItem(DRAFT_KEY, JSON.stringify(state));
  } catch {
    /* Draft remains active in memory. */
  }
}

export function loadSavedRun(): string | null {
  try {
    return localStorage.getItem(RUN_KEY);
  } catch {
    return null;
  }
}

export function saveActiveRun(saved: string): void {
  try {
    localStorage.setItem(RUN_KEY, saved);
  } catch {
    /* Active run continues in memory. */
  }
}

export function clearSavedRun(): void {
  try {
    localStorage.removeItem(RUN_KEY);
  } catch {
    /* Ignore storage cleanup failures. */
  }
}
