export type StatusCatalogEntry = {
  kind: string;
  name: string;
  icon: string;
  effect: string;
  duration?: string;
  stacking?: string;
  removal?: string;
};

// Populated once the WASM module is ready, before any board or codex renders.
export let statusCatalog: StatusCatalogEntry[] = [];
export const statusByKind = new Map<string, StatusCatalogEntry>();

export function loadStatusCatalog(entries: StatusCatalogEntry[]) {
  statusByKind.clear();
  for (const entry of entries) statusByKind.set(entry.kind, entry);
  statusCatalog = [...statusByKind.values()];
}
