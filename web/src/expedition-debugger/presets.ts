import type { ScenarioPreset, ScenarioState } from "./types";

export const PRESETS_KEY = "chesslayer.expedition-debugger.presets.v2";
export const DRAFT_KEY = "chesslayer.expedition-debugger.draft.v3";

function restoreScenario(state: ScenarioState): ScenarioState {
  return {
    ...state,
    ascension: state.ascension ?? 0,
    roster: state.roster.map((piece) => ({ ...piece, random_abilities: piece.random_abilities ?? [] })),
  };
}

export function loadPresets(): ScenarioPreset[] {
  try {
    const raw = localStorage.getItem(PRESETS_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((preset) => Array.isArray(preset?.state?.roster))
      .map((preset) => ({ ...preset, state: restoreScenario(preset.state) }));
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
    if (!parsed || typeof parsed !== "object" || !Array.isArray(parsed.roster) || parsed.roster.length === 0) return null;
    return restoreScenario(parsed);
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
