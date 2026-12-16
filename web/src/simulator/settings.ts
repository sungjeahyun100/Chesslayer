import type { CompendiumPiece } from "../Compendium";

export const SIMULATOR_SETTINGS_KEY = "chesslayer.simulator.settings.v2";
export const SIMULATOR_BATTLE_KEY = "chesslayer.simulator.battle.v2";

export type SimulatorBattleSave = { initial: string; current: string };

export function loadBattle(): SimulatorBattleSave | null {
  const raw = localStorage.getItem(SIMULATOR_BATTLE_KEY) ?? localStorage.getItem("chesslayer.simulator.battle.v1");
  if (raw === null) return null;
  const saved: unknown = JSON.parse(raw);
  if (!saved || typeof saved !== "object"
    || !("initial" in saved) || typeof saved.initial !== "string"
    || !("current" in saved) || typeof saved.current !== "string") {
    throw new Error("올바르지 않은 시뮬레이터 저장 형식입니다.");
  }
  return { initial: saved.initial, current: saved.current };
}

export function saveBattle(battle: SimulatorBattleSave): void {
  localStorage.setItem(SIMULATOR_BATTLE_KEY, JSON.stringify(battle));
}

export type SimulatorSettings = {
  encounter: number;
  relics: string[];
  upgrades: Record<number, number>;
};

type Content = { pieces: { id: number; kind: number }[]; encounters: { index: number }[] };

function reachableKinds(pieces: CompendiumPiece[], root: number): Set<number> {
  const reachable = new Set([root]);
  let changed = true;
  while (changed) {
    changed = false;
    for (const piece of pieces) for (const path of piece.upgrades) {
      if (reachable.has(path.from) && !reachable.has(path.to)) {
        reachable.add(path.to);
        changed = true;
      }
    }
  }
  return reachable;
}

export function restoreSettings(content: Content, pieces: CompendiumPiece[], relicCatalog: { kind: string }[], key = SIMULATOR_SETTINGS_KEY): SimulatorSettings | null {
  let saved: Record<string, unknown> = {};
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(key) ?? "null");
    if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) saved = parsed as Record<string, unknown>;
  } catch { /* Malformed or unavailable browser storage: use current content defaults. */ }
  const allowedRelics = new Set(relicCatalog.map((relic) => relic.kind));
  const relics = Array.isArray(saved.relics)
    ? [...new Set(saved.relics.filter((id): id is string => typeof id === "string" && allowedRelics.has(id)))]
    : [];
  const upgrades: Record<number, number> = {};
  if (saved.upgrades && typeof saved.upgrades === "object" && !Array.isArray(saved.upgrades)) {
    for (const piece of content.pieces) {
      const target = (saved.upgrades as Record<string, unknown>)[piece.id];
      if (typeof target === "number" && Number.isInteger(target) && reachableKinds(pieces, piece.kind).has(target))
        upgrades[piece.id] = target;
    }
  }
  return {
    encounter: content.encounters.some((item) => item.index === saved.encounter)
      ? saved.encounter as number : content.encounters[0]?.index ?? 0,
    relics, upgrades,
  };
}

export function saveSettings(settings: SimulatorSettings, key = SIMULATOR_SETTINGS_KEY): void {
  try { localStorage.setItem(key, JSON.stringify(settings)); }
  catch { /* The simulator remains usable when storage is unavailable. */ }
}
