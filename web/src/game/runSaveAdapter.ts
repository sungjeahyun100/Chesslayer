import type { RunMode } from "../types";
import { parseEndlessRecord, type EndlessRecord } from "../endless";

export type RunSlot = RunMode | "debugger";

export interface StoredRun {
  state: string;
  developerRun: boolean;
  previousBest?: EndlessRecord;
}

export interface RunSaveAdapter {
  load(slot: RunSlot): Promise<StoredRun | null>;
  save(slot: RunSlot, run: StoredRun): Promise<void>;
}

const keys: Record<RunSlot, string> = {
  campaign: "chesslayer.run.v1",
  endless: "chesslayer.endless.run.v1",
  debugger: "chesslayer.expedition-debugger.run.v1",
};

export const localRunSaves: RunSaveAdapter = {
  async load(slot) {
    const raw = localStorage.getItem(keys[slot]);
    if (raw === null) return null;
    try {
      const record: unknown = JSON.parse(raw);
      if (record && typeof record === "object" && "run" in record && typeof record.run === "string") {
        return {
          state: record.run,
          developerRun: "developerRun" in record && record.developerRun === true,
          previousBest: "previousBest" in record ? parseEndlessRecord(record.previousBest) : undefined,
        };
      }
    } catch { /* Let WASM report unreadable state. */ }
    // Pass bare engine states and unreadable payloads through for WASM validation.
    return { state: raw, developerRun: false };
  },
  async save(slot, { state, developerRun, previousBest }) {
    localStorage.setItem(keys[slot], JSON.stringify({ run: state, developerRun, previousBest }));
  },
};
