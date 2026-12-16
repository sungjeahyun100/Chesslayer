import type { Snapshot } from "./types";

export const DEVELOPER_MODE_KEY = "chesslayer.developer_mode.v1";

const floorNames = ["최종 결전", "오프닝", "폴리", "모노", "침묵의 작전"];

export function floorName(floor: number) {
  return floorNames[floor] ?? `${floor}층`;
}

export function floorLabel(floor: number, final = false) {
  if (final || floor === 0) return floorName(0);
  return floor >= 1 && floor <= 3 ? `${floor}층 · ${floorName(floor)}` : `${floor}층`;
}

export function expeditionLabel(state: Pick<Snapshot, "floor" | "expedition">) {
  if (state.expedition) {
    return state.expedition.kind === "chronicle"
      ? `${state.expedition.floor}층 · ${state.expedition.dungeon_name}`
      : state.expedition.dungeon_name;
  }
  return floorLabel(state.floor);
}

export function expeditionStageLabel(state: Pick<Snapshot, "floor" | "expedition">) {
  if (state.expedition) {
    return state.expedition.kind === "chronicle"
      ? `크로니클 · ${state.expedition.floor}/${state.expedition.total_floors}층`
      : "단일 던전";
  }
  return `${state.floor}층`;
}
