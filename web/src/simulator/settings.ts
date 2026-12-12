import type { CompendiumSquad } from "../Compendium";

export const SIMULATOR_SETTINGS_KEY = "chesslayer.simulator.settings.v1";
export const SIMULATOR_BATTLE_KEY = "chesslayer.simulator.battle.v1";

export type SimulatorBattleSave = { initial: string; current: string };

export function loadBattle(): SimulatorBattleSave | null {
  const raw = localStorage.getItem(SIMULATOR_BATTLE_KEY);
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
  squad: string;
  encounter: number;
  deck: string[];
  relics: string[];
  upgrades: Record<number, number>;
};

type Squad = { id: string; deck: string[]; relics: string[]; pieces: { id: number; kind: number }[] };
type Content = { squads: Squad[]; encounters: { index: number }[] };

function reachableKinds(entry: CompendiumSquad, root: number): Set<number> {
  const reachable = new Set([root]);
  let changed = true;
  while (changed) {
    changed = false;
    for (const piece of entry.pieces) for (const path of piece.upgrades) {
      if (reachable.has(path.from) && !reachable.has(path.to)) {
        reachable.add(path.to);
        changed = true;
      }
    }
  }
  return reachable;
}

export function restoreSettings(content: Content, entries: CompendiumSquad[], key = SIMULATOR_SETTINGS_KEY): SimulatorSettings | null {
  const first = content.squads[0];
  if (!first) return null;
  let saved: Record<string, unknown> = {};
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(key) ?? "null");
    if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) saved = parsed as Record<string, unknown>;
  } catch { /* Malformed or unavailable browser storage: use current content defaults. */ }
  const savedSquad = content.squads.find((item) => item.id === saved.squad);
  const squad = savedSquad ?? first;
  const entry = entries.find((item) => item.id === squad.id);
  const allowedCards = new Set(entry?.cards.filter((card) => card.available).map((card) => card.definition.kind));
  const allowedRelics = new Set(entry?.relics.map((relic) => relic.id));
  const deck = savedSquad && Array.isArray(saved.deck)
    ? saved.deck.filter((kind): kind is string => typeof kind === "string" && allowedCards.has(kind))
    : [...squad.deck];
  const relics = savedSquad && Array.isArray(saved.relics)
    ? [...new Set(saved.relics.filter((id): id is string => typeof id === "string" && allowedRelics.has(id)))]
    : [...squad.relics];
  const upgrades: Record<number, number> = {};
  if (savedSquad && saved.upgrades && typeof saved.upgrades === "object" && !Array.isArray(saved.upgrades) && entry) {
    for (const piece of squad.pieces) {
      const target = (saved.upgrades as Record<string, unknown>)[piece.id];
      if (typeof target === "number" && Number.isInteger(target) && reachableKinds(entry, piece.kind).has(target))
        upgrades[piece.id] = target;
    }
  }
  return {
    squad: squad.id,
    encounter: content.encounters.some((item) => item.index === saved.encounter)
      ? saved.encounter as number : content.encounters[0]?.index ?? 0,
    deck, relics, upgrades,
  };
}

export function saveSettings(settings: SimulatorSettings, key = SIMULATOR_SETTINGS_KEY): void {
  try { localStorage.setItem(key, JSON.stringify(settings)); }
  catch { /* The simulator remains usable when storage is unavailable. */ }
}
