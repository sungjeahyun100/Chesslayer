import { test, expect } from "@playwright/test";
import { buildUpgradeTree, classifyUpgradeTree } from "../src/upgradeTree";
import type { RestOption, UpgradePath } from "../src/types";

const piece: RestOption = { id: 1, kind: 1, key: "piece-1", name: "기물 1", description: "현재 기물", cell: 0, origin: 0, square: "a8", upgrades: [], ward: false, can_upgrade: true, can_revive: false, dead: false, statuses: [] };
function paths(pairs: [number, number][]): UpgradePath[] {
  return pairs.map(([from, to]) => ({ from, to, from_key: `piece-${from}`, from_name: `기물 ${from}`,
    to_key: `piece-${to}`, to_name: `기물 ${to}`, effect: "효과", requirement: "선행 기물", required_pieces: [], unlocked: true, key: `${from}-${to}` }));
}

test("강화 경로의 순서가 달라져도 계열 구역과 단계 순서가 보존된다", () => {
  const input = paths([[1, 2], [1, 3], [1, 4], [2, 5], [2, 6], [5, 7], [3, 8], [8, 9]]);
  const tree = buildUpgradeTree(input, piece);
  expect(tree.diagnostics).toEqual({ multipleParents: [], cyclic: false });
  const byKind = new Map(tree.nodes.map((node) => [node.kind, node]));
  for (const edge of tree.edges) {
    expect(byKind.get(edge.from)!.x).toBeLessThan(byKind.get(edge.to)!.x);
  }
  for (let i = 1; i < tree.lanes.length; i++) {
    const previous = tree.lanes[i - 1];
    expect(tree.lanes[i].y).toBeGreaterThanOrEqual(previous.y + previous.height);
  }
  expect(tree.lanes.map((lane) => lane.id)).toEqual([2, 3, 4]);
  expect(buildUpgradeTree([...input].reverse(), piece)).toEqual(tree);
});

test("합류와 순환 관계는 삭제하지 않고 진단한다", () => {
  const merged = buildUpgradeTree(paths([[1, 2], [1, 3], [2, 4], [3, 4]]), piece);
  expect(merged.edges).toHaveLength(4);
  expect(merged.nodes.find((node) => node.kind === 4)?.incoming).toHaveLength(2);
  expect(merged.diagnostics.multipleParents).toEqual([4]);
  const cyclic = buildUpgradeTree(paths([[1, 2], [2, 3], [3, 1]]), piece);
  expect(cyclic.edges).toHaveLength(3);
  expect(cyclic.diagnostics.cyclic).toBe(true);
});

test("classifyUpgradeTree는 현재·완료·가능·재료부족·잠금·비활성 분기 6상태를 구분한다", () => {
  const input = paths([[1, 2], [1, 3], [2, 4], [2, 5], [3, 6]]);
  // Node 5 requires an unowned permanent piece
  input[3] = {
    ...input[3],
    unlocked: false,
    required_pieces: [{ kind: 99, name: "필수 기물", owned: false }],
  };
  const currentPiece: RestOption = {
    ...piece,
    kind: 2,
    key: "piece-2",
    name: "기물 2",
    upgrades: ["1-2"],
  };
  const tree = buildUpgradeTree(input, currentPiece);

  const affordable = classifyUpgradeTree(tree, currentPiece, input, {
    canAffordUpgrade: () => true,
  });
  expect(affordable.nodeStates.get(2)).toBe("current");
  expect(affordable.nodeStates.get(1)).toBe("passed");
  expect(affordable.nodeStates.get(4)).toBe("available");
  expect(affordable.nodeStates.get(5)).toBe("locked");
  expect(affordable.lockReasons.get(5)).toContain("필수 기물");
  expect(affordable.nodeStates.get(3)).toBe("inactive_branch");
  expect(affordable.nodeStates.get(6)).toBe("inactive_branch");
  expect(affordable.edgeStates.get("1-2")).toBe("passed");
  expect(affordable.edgeStates.get("2-4")).toBe("available");
  expect(affordable.edgeStates.get("1-3")).toBe("inactive_branch");

  const unaffordable = classifyUpgradeTree(tree, currentPiece, input, {
    canAffordUpgrade: () => false,
    insufficientReason: "진화석이 부족합니다.",
  });
  expect(unaffordable.nodeStates.get(4)).toBe("insufficient_material");
  expect(unaffordable.lockReasons.get(4)).toBe("진화석이 부족합니다.");
  expect(unaffordable.edgeStates.get("2-4")).toBe("insufficient_material");
});
