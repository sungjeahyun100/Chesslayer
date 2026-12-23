import type { UpgradePath } from "../types";
import { buildUpgradeTree, upgradeEdgeKey, type UpgradeEdgeStatus } from "../upgradeTree";
import type { CodexPieceRecord } from "./codexData";

export interface CodexTreeNode {
  codexNo: string;
  owner: 0 | 1;
  status: "undiscovered" | "discovered" | "collected";
}

export function buildCodexUpgradeTree(
  current: CodexPieceRecord,
  byKind: ReadonlyMap<number, CodexPieceRecord>,
) {
  const paths = new Map<string, UpgradePath>();
  for (const source of byKind.values()) {
    for (const { to } of source.piece.upgrades) {
      const target = byKind.get(to);
      if (!target) continue;
      const from = source.piece.kind;
      const key = upgradeEdgeKey(from, to);
      paths.set(key, {
        key,
        from,
        from_key: source.unlocked ? source.piece.key : "",
        from_name: source.unlocked ? source.piece.name : "???",
        to,
        to_key: target.unlocked ? target.piece.key : "",
        to_name: target.unlocked ? target.piece.name : "???",
        effect: "",
        requirement: "",
        required_pieces: [],
        unlocked: false,
      });
    }
  }

  const { kind, key, name, description } = current.piece;
  const piece = { id: kind, kind, key, name, description };
  const tree = buildUpgradeTree([...paths.values()], piece);
  if (!tree.edges.length) return null;

  const nodes = new Map<number, CodexTreeNode>();
  for (const { kind } of tree.nodes) {
    const record = byKind.get(kind)!;
    nodes.set(kind, {
      codexNo: record.codexNo,
      owner: record.faction === "enemy" ? 1 : 0,
      status: record.collected ? "collected" : record.unlocked ? "discovered" : "undiscovered",
    });
  }

  const edgeStates = new Map<string, UpgradeEdgeStatus>();
  for (const { key, from, to } of tree.edges) {
    const source = nodes.get(from)!.status;
    const target = nodes.get(to)!.status;
    const state = source === "undiscovered" || target === "undiscovered" ? "locked"
      : source === "collected" && target === "collected" ? "passed"
      : "available";
    edgeStates.set(key, state);
  }
  return { piece, tree, nodes, edgeStates };
}
