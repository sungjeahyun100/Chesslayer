import { expect, test } from "@playwright/test";
import { SIMULATOR_SETTINGS_KEY as settingsKey } from "../src/simulator/settings";

test("battle setup survives return, replay, reload, and sanitizes stale content", async ({ page }) => {
  await page.goto("/battle-simulator.html");
  await page.evaluate(() => localStorage.setItem("chesslayer.run.v1", "existing-expedition"));
  await expect(page.getByLabel("플레이어 부대")).toHaveValue("avenger");
  const target = await page.evaluate(async () => {
    const { default: init, compendium } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const entries = JSON.parse(compendium()) as { id: string; pieces: { key: string; upgrades: { to: number }[] }[] }[];
    return entries.find((entry) => entry.id === "avenger")!.pieces.find((piece) => piece.key === "pawn")!.upgrades[0].to;
  });
  await page.locator(".sim-piece-list button").filter({ hasText: "#9" }).click();
  await page.locator(`.skill-node[data-kind="${target}"]`).click();
  await page.locator(".sim-catalog:not(.sim-relics) article button").first().click();
  await page.locator(".sim-catalog:not(.sim-relics) article button").first().click();
  await page.locator(".sim-relics article button:not([disabled])").first().click();
  await page.getByLabel("층 필터").selectOption("final");
  await page.locator(".sim-encounter-list button").click();
  const before = await page.evaluate((key) => JSON.parse(localStorage.getItem(key)!), settingsKey);
  await page.getByRole("button", { name: "전투 시작" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await page.getByRole("button", { name: "전투 재시작" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await page.getByRole("button", { name: "설정으로 돌아가기" }).click();
  expect(await page.evaluate((key) => JSON.parse(localStorage.getItem(key)!), settingsKey)).toEqual(before);
  await expect(page.locator(".sim-piece-list button").filter({ hasText: "#9" })).toContainText("→");
  await page.getByRole("button", { name: "전투 시작" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await page.getByRole("button", { name: "설정으로 돌아가기" }).click();
  await page.reload();
  await expect(page.locator(".sim-launch")).toBeVisible();
  await expect(page.locator(".sim-enemy-detail")).toContainText("최종 결전");
  expect(await page.evaluate((key) => JSON.parse(localStorage.getItem(key)!), settingsKey)).toEqual(before);
  expect(await page.evaluate(() => localStorage.getItem("chesslayer.run.v1"))).toBe("existing-expedition");

  await page.evaluate(({ key, before, target }) => localStorage.setItem(key, JSON.stringify({ ...before,
    deck: [...before.deck, "removed-card", "removed-card"], relics: [...before.relics, "removed-relic", before.relics[0]],
    upgrades: { ...before.upgrades, 9: 999999, 999: target },
  })), { key: settingsKey, before, target });
  await page.reload();
  await expect(page.locator(".sim-launch")).toBeVisible();
  const cleaned = await page.evaluate((key) => JSON.parse(localStorage.getItem(key)!), settingsKey);
  expect(cleaned.deck).toEqual(before.deck);
  expect(cleaned.relics).toEqual(before.relics);
  expect(cleaned.upgrades).toEqual({});
  expect(cleaned.squad).toBe(before.squad);
  expect(cleaned.encounter).toBe(before.encounter);
});
