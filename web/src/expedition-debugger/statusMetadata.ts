import { statusCatalog } from "../game/statusCatalog";
import { hungerStages, statusDefinitions, type StatusKind } from "../game/statusVisuals";
import type { Piece } from "../types";
import type { DebugStatusEntry, DebugStatusScope } from "./types";

export interface StatusMeta {
  id: string;
  name: string;
  icon: string;
  description: string;
  color: string;
  scopeLabel: string;
}

export const scopeLabels: Record<DebugStatusScope, string> = {
  battle_only: "전투",
  floor: "층 유지",
  expedition: "원정 유지",
};

const fallbackStatuses: Record<string, { name: string; icon: string; description: string; color: string }> = {
  disarmed: {
    name: "비무장",
    icon: "⊘",
    description: "상대 기물을 포획하는 행동을 할 수 없습니다.",
    color: "#6c5b7b",
  },
  dies_next_turn: {
    name: "다음 턴 사망",
    icon: "⧖",
    description: "다음 플레이어 턴 시작 시 사망합니다.",
    color: "#8a2936",
  },
};

const statusColors: Record<string, string> = {
  ingredient: "#8b6743",
  blessing: "#ba8c2d",
  hunger: "#922f31",
  madness: "#7e4b9c",
  guilt: "#454056",
  agility: "#218b91",
  weakness: "#8d6149",
  incapacitated: "#783e43",
  pest: "#5e7a34",
  corpse_bags: "#6d5f47",
  spirit_bomb: "#2d6f8a",
  excited: "#b55233",
  dining: "#727c38",
  death_threshold: "#952d3b",
  ward: "#b18b3c",
  disarmed: "#6c5b7b",
  dies_next_turn: "#8a2936",
  explosive: "#c83b22",
  arbiter: "#4b5d73",
};

const catalogMap = new Map(statusCatalog.map((entry) => [entry.kind, entry]));

export function getStatusMeta(entry: DebugStatusEntry): StatusMeta {
  const visual = statusDefinitions[entry.id as StatusKind];
  const fallback = fallbackStatuses[entry.id];
  const catalog = catalogMap.get(entry.id);
  return {
    id: entry.id,
    name: visual?.name ?? fallback?.name ?? catalog?.name ?? entry.id,
    icon: visual?.icon ?? fallback?.icon ?? catalog?.icon ?? "•",
    description: visual?.description ?? fallback?.description ?? catalog?.effect ?? "",
    color: statusColors[entry.id] ?? fallback?.color ?? "#526d63",
    scopeLabel: scopeLabels[entry.scope],
  };
}

export function hungerStageName(stacks: number): string {
  if (stacks <= 0) return "";
  return hungerStages[Math.min(2, stacks - 1)]?.label ?? "기아";
}

export function readLivePieceStacks(
  piece: Piece,
  statusId: string,
  localDiesNextTurn: boolean,
): number {
  if (statusId === "ward") return piece.ward ? 1 : 0;
  if (statusId === "disarmed") return piece.stats?.disarmed ? 1 : 0;
  if (statusId === "dies_next_turn") return localDiesNextTurn ? 1 : 0;
  return piece.statuses.find((status) => status.id === statusId)?.stacks ?? 0;
}
