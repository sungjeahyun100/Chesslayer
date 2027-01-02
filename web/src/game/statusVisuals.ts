import { statusCatalog, statusByKind } from "./statusCatalog";
import type { Piece, Snapshot } from "../types";

export type StatusKind = "ingredient" | "blessing" | "hunger" | "madness" | "guilt" | "weakness"
  | "incapacitated" | "dining" | "death_threshold" | "bell" | "temporary" | "aimed" | "propellant"
  | "entrenched_pending" | "entrenched_ready" | "suppressed" | "reckless" | "ward" | "pest" | "corpse_bags" | "spirit_bomb"
  | "excited" | "movement_god" | "explosive" | "arbiter"
  | "desperation" | "frenzy" | "leap_discount" | "free_move";
export type StatusVisual = { kind: StatusKind; name: string; icon: string; description: string; count: number; label: string };
export type StatusChange = { id: number; pieceId: number; cell: number; kind: StatusKind; event: "apply" | "stack" | "remove" | "trigger" };

export function hungerStages() {
  return statusCatalog.filter((entry) => entry.kind.startsWith("hunger_")).map((entry) => ({
    name: entry.name, label: entry.name.split("-").at(-1), description: entry.effect,
  }));
}

function catalogVisual(kind: string) {
  const entry = () => statusByKind.get(kind);
  return {
    get name() { return entry()?.name ?? kind; },
    get icon() { return entry()?.icon ?? "•"; },
    get description() { return entry()?.effect ?? ""; },
  };
}

export const statusDefinitions: Record<StatusKind, { name: string; icon: string; description: string }> = {
  ingredient: catalogVisual("ingredient"),
  blessing: catalogVisual("blessing"),
  hunger: catalogVisual("hunger_1"),
  madness: catalogVisual("madness"),
  guilt: catalogVisual("guilt"),
  weakness: { name: "약화", icon: "⌄", description: "해당 진영의 다음 턴에 중첩만큼 기물 단계가 내려갑니다." },
  incapacitated: catalogVisual("incapacitated"),
  pest: catalogVisual("pest"),
  corpse_bags: catalogVisual("corpse_bags"),
  spirit_bomb: { name: "원기옥", icon: "◉", description: "이번 전투 동안 턴 종료 시 남은 행마권을 다음 턴으로 이월합니다." },
  excited: { name: "흥분", icon: "↟", description: "공격력이 늘어날 때마다 행마권 1을 얻습니다." },
  movement_god: { name: "행마의 신", icon: "✦", description: "이번 턴 동안 행마의 신처럼 움직입니다." },
  dining: { name: "식사의 예법", icon: "♜", description: "인접한 시체를 먹을 수 있습니다." },
  death_threshold: { name: "죽음의 문턱", icon: "☠", description: "다음 전투 시작 시 살아 있다면 즉시 사망합니다." },
  bell: catalogVisual("bell"),
  temporary: catalogVisual("temporary"),
  desperation: catalogVisual("desperation"),
  frenzy: catalogVisual("frenzy"),
  leap_discount: catalogVisual("leap_discount"),
  free_move: catalogVisual("free_move"),
  aimed: { name: "다음 사격 명중률", icon: "⌖", description: "다음 사격의 명중률 보정입니다." },
  propellant: { name: "다음 관통", icon: "⇥", description: "다음 관통 공격의 보정입니다." },
  entrenched_pending: { name: "진지 유지 중", icon: "▣", description: "진지를 유지하고 있습니다." },
  entrenched_ready: { name: "방어 진지 강화", icon: "⬟", description: "방어 진지가 강화되었습니다." },
  suppressed: { name: "이동 제압", icon: "⊘", description: "이동 제압이 적용 중입니다." },
  reckless: { name: "무모한 돌격", icon: "⚔", description: "무모한 돌격이 적용 중입니다." },
  ward: catalogVisual("ward"),
  explosive: catalogVisual("explosive"),
  arbiter: catalogVisual("arbiter"),
};

const orderedKinds = Object.keys(statusDefinitions) as StatusKind[];

export function statusVisuals(piece: Pick<Piece, "statuses" | "ward">): StatusVisual[] {
  const byId = new Map(piece.statuses.map((status) => [status.id, status]));
  if (piece.ward) byId.set("ward", { id: "ward", stacks: 1, label: statusDefinitions.ward.name });
  return orderedKinds.flatMap((kind) => {
    const status = byId.get(kind);
    if (!status) return [];
    const stage = kind === "hunger" ? hungerStages()[status.stacks - 1] : undefined;
    const definition = stage ?? statusDefinitions[kind];
    return [{ kind, icon: statusDefinitions[kind].icon, name: definition.name,
      description: status.description ?? definition.description, count: status.stacks, label: status.label }];
  });
}

// Compare the engine's visible state once per accepted command. Position changes
// alone do not produce events; status effects are tied to piece IDs.
export function statusChanges(before: Snapshot, after: Snapshot): Omit<StatusChange, "id">[] {
  if (before.phase !== "combat" && after.phase !== "combat") return [];
  const oldPieces = new Map(before.pieces.map((piece) => [piece.id, piece]));
  const changes: Omit<StatusChange, "id">[] = [];
  // Snapshots staged only to animate a pull share the same event batch. A
  // newly dispatched command has its own batch, even for an identical trigger.
  if (before.combat_events !== after.combat_events) {
    for (const event of after.combat_events) {
      if (event.kind === "status_triggered")
        changes.push({ pieceId: event.piece_id, cell: event.cell, kind: event.status, event: "trigger" });
    }
  }
  for (const piece of after.pieces) {
    const old = oldPieces.get(piece.id);
    const previous = new Map((old ? statusVisuals(old) : []).map((status) => [status.kind, status]));
    const current = new Map(statusVisuals(piece).map((status) => [status.kind, status]));
    for (const status of current.values()) {
      const prior = previous.get(status.kind);
      if (!prior) changes.push({ pieceId: piece.id, cell: piece.cell, kind: status.kind, event: "apply" });
      else if (status.count > prior.count) changes.push({ pieceId: piece.id, cell: piece.cell, kind: status.kind, event: "stack" });
    }
    if (old) for (const status of previous.values()) if (!current.has(status.kind)) {
      if (status.kind === "ward" && changes.some((change) => change.pieceId === piece.id && change.kind === "ward" && change.event === "trigger")) continue;
      changes.push({ pieceId: piece.id, cell: piece.cell, kind: status.kind, event: "remove" });
    }
  }
  return changes;
}
