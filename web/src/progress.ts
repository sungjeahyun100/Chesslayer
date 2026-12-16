export const DEVELOPER_MODE_KEY = "chesslayer.developer_mode.v1";

const floorNames = ["최종 결전", "오프닝", "미들", "엔드", "침묵의 작전"];

export function floorName(floor: number) {
  return floorNames[floor] ?? `${floor}층`;
}

export function floorLabel(floor: number, final = false) {
  if (final || floor === 0) return floorName(0);
  return floor >= 1 && floor <= 3 ? `${floor}층 · ${floorName(floor)}` : `${floor}층`;
}
