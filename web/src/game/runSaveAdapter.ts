export type RunSlot = "campaign" | "debugger";

interface RunState {
  state: string;
  developerRun: boolean;
}

export interface StoredRun extends RunState {
  preserved?: RunState;
}

export function decodeStoredRun(raw: string, developerRun = false): StoredRun {
  try {
    const record: unknown = JSON.parse(raw);
    if (record && typeof record === "object" && "run" in record && typeof record.run === "string") {
      const preserved = "preserved" in record ? record.preserved : undefined;
      return {
        state: record.run,
        developerRun: developerRun || ("developerRun" in record && record.developerRun === true),
        preserved: preserved && typeof preserved === "object" &&
          "state" in preserved && typeof preserved.state === "string" &&
          "developerRun" in preserved && typeof preserved.developerRun === "boolean"
            ? { state: preserved.state, developerRun: preserved.developerRun }
            : undefined,
      };
    }
  } catch { /* WASM reports unreadable state. */ }
  return { state: raw, developerRun };
}

export function encodeStoredRun({ state, developerRun, preserved }: StoredRun): string {
  return JSON.stringify({ run: state, developerRun, preserved });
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
    return decodeStoredRun(raw);
  },
  async save(slot, run) {
    localStorage.setItem(keys[slot], encodeStoredRun(run));
  },
  async clear(slot) {
    const key = keys[slot];
    localStorage.removeItem(key);
    localStorage.removeItem(key.replace(/v2$/, "v1"));
  },
};
