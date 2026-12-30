import type { Snapshot } from "./types";

export const DEVELOPER_MODE_KEY = "chesslayer.developer_mode.v1";

export function floorName(floor: number) {
  return floor === 0 ? "최종 결전" : `${floor}층`;
}

export function floorLabel(floor: number, final = false) {
  return floorName(final ? 0 : floor);
}

export function expeditionLabel(state: Pick<Snapshot, "floor" | "expedition">) {
  return floorName(state.expedition?.floor ?? state.floor);
}

export function expeditionStageLabel(state: Pick<Snapshot, "floor" | "expedition">) {
  return state.expedition
    ? `원정 · ${state.expedition.floor}/${state.expedition.total_floors}층`
    : expeditionLabel(state);
}
