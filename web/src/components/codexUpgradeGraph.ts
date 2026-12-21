import type { CodexPieceRecord } from "./codexData";

export interface UpgradeNode {
  kind: number;
  codexNo: string;
  name: string;
  unlocked: boolean;
  tag: string;
  requirements: string[];
}

interface UpgradeEdge {
  from: number;
  to: number;
}

export interface UpgradeGraph {
  currentKind: number;
  columns: UpgradeNode[][];
  edges: UpgradeEdge[];
}

export function buildUpgradeGraph(
  currentKind: number,
  byKind: ReadonlyMap<number, CodexPieceRecord>,
): UpgradeGraph {
  const columns = new Map<number, UpgradeNode[]>();
  const ranks = new Map([[currentKind, 0]]);

  function visit(kind: number, rank: number, step: -1 | 1, path: Set<number>) {
    const record = byKind.get(kind);
    if (!record || path.has(kind)) return;
    const previousRank = ranks.get(kind);
    if (rank !== 0 && previousRank !== undefined && Math.abs(previousRank) >= Math.abs(rank)) return;
    ranks.set(kind, rank);

    path.add(kind);
    const neighbors = step === -1
      ? record.incomingEdges.map((edge) => edge.from)
      : record.piece.upgrades.map((edge) => edge.to);
    for (const next of neighbors) visit(next, rank + step, step, path);
    path.delete(kind);
  }

  visit(currentKind, 0, -1, new Set());
  visit(currentKind, 0, 1, new Set());

  const edges: UpgradeEdge[] = [];
  const requirementsByKind = new Map<number, Set<string>>();
  for (const [kind, rank] of ranks) {
    const source = byKind.get(kind)!;
    const targets = new Set<number>();
    for (const upgrade of source.piece.upgrades) {
      const targetRank = ranks.get(upgrade.to);
      if (targetRank === undefined || targetRank <= rank) continue;
      // Incoming and outgoing branches meet at the current node.
      if (rank < 0 && targetRank > 0) continue;

      const canShowRequirement = source.unlocked
        && upgrade.required_pieces.every(({ kind: requiredKind }) => byKind.get(requiredKind)?.unlocked);
      const requirements = requirementsByKind.get(upgrade.to) ?? new Set<string>();
      if (!targets.has(upgrade.to)) {
        targets.add(upgrade.to);
        edges.push({ from: kind, to: upgrade.to });
      }
      requirements.add(canShowRequirement ? upgrade.requirement : "관련 기물 발견 후 공개");
      requirementsByKind.set(upgrade.to, requirements);
    }
  }

  for (const [kind, rank] of ranks) {
    const record = byKind.get(kind)!;
    const requirements = [...(requirementsByKind.get(kind) ?? [])].filter(Boolean);
    const nodes = columns.get(rank) ?? [];
    nodes.push({
      kind,
      codexNo: record.codexNo,
      name: record.unlocked ? record.piece.name : "???",
      unlocked: record.unlocked,
      tag: rank === 0 ? "현재 기물" : rank < 0 ? "선행" : "강화",
      requirements,
    });
    columns.set(rank, nodes);
  }

  return {
    currentKind,
    columns: [...columns.entries()].sort(([left], [right]) => left - right).map(([, nodes]) => nodes),
    edges,
  };
}

export function upgradePathKinds(edges: UpgradeEdge[], kind: number | null) {
  function walk(start: number, from: "from" | "to", to: "from" | "to"): Set<number> {
    const visited = new Set([start]);
    for (const current of visited) {
      for (const edge of edges) {
        if (edge[from] === current) visited.add(edge[to]);
      }
    }
    return visited;
  }

  return kind === null ? null : {
    ancestors: walk(kind, "to", "from"),
    descendants: walk(kind, "from", "to"),
  };
}
