import { expect, test } from "@playwright/test";
import type { EncounterSummary } from "../src/encounters";
import type { Snapshot } from "../src/types";

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: /도감 보기/ }).click();
  await page.getByRole("navigation", { name: "도감 종류" }).getByRole("button", { name: /^몬스터/ }).click();
});

test("the monster guide lists every encounter and filters by floor, tier, and name or ID", async ({ page }) => {
  const encounters = await page.evaluate(async () => {
    const { simulator_catalog } = await import("/src/wasm/chesslayer_web.js");
    return JSON.parse(simulator_catalog()).encounters as EncounterSummary[];
  });
  const list = page.getByRole("navigation", { name: "몬스터 선택" });
  await expect(list.getByRole("heading")).toHaveText(["1층", "2층", "3층", "4층", "최종 결전"]);
  await expect(list.getByRole("button")).toHaveCount(encounters.length);
  expect((await list.locator("strong").allTextContents()).sort()).toEqual(encounters.map((entry) => entry.name).sort());

  const floor = page.getByLabel("층", { exact: true });
  const tier = page.getByLabel("등급", { exact: true });
  const search = page.getByRole("searchbox", { name: "몬스터 찾기" });
  await floor.selectOption("1");
  await tier.selectOption("elite");
  await expect(list.locator("strong")).toHaveText(["마하라자", "호드", "건어물", "런던"]);
  await search.fill(" 건어물 ");
  await expect(list.locator("strong")).toHaveText(["건어물"]);
  await search.fill("1f-e02");
  await expect(list.locator("strong")).toHaveText(["호드"]);
  await floor.selectOption("final");
  await expect(page.getByRole("status")).toHaveText("검색 결과가 없습니다.");
  await expect(page.locator(".compendium-monster-detail")).toHaveCount(0);

  await search.clear();
  await tier.selectOption("boss");
  await expect(list.locator("strong")).toHaveText(["부족의 독재자"]);
});

test("the monster guide shows the same pieces and squares as the first campaign battle", async ({ page }) => {
  const battle = await page.evaluate(async () => {
    const { WebGame } = await import("/src/wasm/chesslayer_web.js");
    const game = WebGame.start_run("avenger", 2026, 1, "{}");
    try {
      const map: Snapshot = JSON.parse(game.snapshot());
      const start = map.map.nodes.find((node) => node.available)!;
      const state: Snapshot = JSON.parse(game.dispatch(JSON.stringify({ type: "select_node", id: start.id })));
      return { name: state.encounter, pieces: state.pieces.filter((piece) => piece.owner === 1) };
    } finally {
      game.free();
    }
  });
  expect(battle.name).toBe("홀로 선 왕");
  await page.getByRole("searchbox", { name: "몬스터 찾기" }).fill(battle.name);
  const board = page.getByRole("img", { name: `${battle.name} 전투 시작 진형` });
  await expect(board.locator(".piece-image")).toHaveCount(battle.pieces.length);
  for (const piece of battle.pieces) {
    const square = board.locator(`[data-square="${piece.square}"]`);
    await expect(square.locator(".piece-image")).toHaveAttribute("data-piece-key", piece.key);
    await expect(square.locator(".royal-mark")).toHaveCount(piece.royal ? 1 : 0);
  }
  await expect(page.getByRole("heading", { name: `구성 기물 · ${battle.pieces.length}기` })).toBeVisible();
});

test("formation previews show fixed, random, and warehouse objectives", async ({ page }) => {
  const search = page.getByRole("searchbox", { name: "몬스터 찾기" });
  await search.fill("쌍둥이 신");
  const twins = page.getByRole("img", { name: "쌍둥이 신 전투 시작 진형" });
  await expect(twins.locator('[data-square="e8"] .royal-mark')).toBeVisible();
  await expect(twins.locator('[data-square="d8"] .royal-mark')).toBeVisible();
  await expect(twins.locator(".royal-mark")).toHaveCount(2);
  await expect(page.getByText("로얄 2기 모두 격파")).toBeVisible();

  await search.fill("랍스타");
  const lobsters = page.getByRole("img", { name: "랍스타 전투 시작 진형" });
  await expect(lobsters.locator('[data-piece-key="lobster"]')).toHaveCount(4);
  await expect(lobsters.locator('[data-square="a8"] .royal-mark')).toBeVisible();
  const royal = page.getByLabel("미리 볼 로얄 칸");
  await expect(royal.locator("option")).toHaveText(["a8 랍스타", "b8 랍스타", "g8 랍스타", "h8 랍스타"]);
  await royal.selectOption({ label: "g8 랍스타" });
  await expect(lobsters.locator('[data-square="g8"] .royal-mark')).toBeVisible();
  await expect(lobsters.locator(".royal-mark")).toHaveCount(1);
  await expect(lobsters.locator('[data-square="f8"] [data-piece-key="rook"]')).toBeVisible();
  await expect(lobsters.locator('[data-square="f7"] [data-piece-key="pawn"]')).toBeVisible();
  await expect(lobsters.locator('[data-square="g7"] [data-piece-key="pawn"]')).toBeVisible();
  await expect(page.getByText(/무작위로 지정되는 로얄 1기 격파/)).toBeVisible();
  await expect(page.getByText("랍스타 ×4")).toBeVisible();

  await search.fill("보급기지");
  const depot = page.getByRole("img", { name: "보급기지 전투 시작 진형" });
  await expect(depot.locator('[data-piece-key="warehouse"]')).toHaveCount(2);
  await expect(depot.locator(".royal-mark")).toHaveCount(2);
  await expect(page.getByText("적 창고 2개 모두 파괴")).toBeVisible();
});
