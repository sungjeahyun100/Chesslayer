export type RunSlot = "campaign" | "debugger";

export interface StoredRun {
  state: string;
  developerRun: boolean;
}

export interface RunSaveAdapter {
  load(slot: RunSlot): Promise<StoredRun | null>;
  save(slot: RunSlot, run: StoredRun): Promise<void>;
  clear(slot: RunSlot): Promise<void>;
}

const keys: Record<RunSlot, string> = {
  campaign: "chesslayer.run.v2",
  debugger: "chesslayer.expedition-debugger.run.v2",
};

export const localRunSaves: RunSaveAdapter = {
  async load(slot) {
    const key = keys[slot];
    const raw = localStorage.getItem(key) ?? localStorage.getItem(key.replace(/v2$/, "v1"));
    if (raw === null) return null;
    try {
      const record: unknown = JSON.parse(raw);
      if (record && typeof record === "object" && "run" in record && typeof record.run === "string") {
        return { state: record.run, developerRun: "developerRun" in record && record.developerRun === true };
      }
    } catch { /* WASM reports unreadable state. */ }
    return { state: raw, developerRun: false };
  },
  async save(slot, { state, developerRun }) {
    localStorage.setItem(keys[slot], JSON.stringify({ run: state, developerRun }));
  },
  async clear(slot) {
    const key = keys[slot];
    localStorage.removeItem(key);
    localStorage.removeItem(key.replace(/v2$/, "v1"));
  },
};
