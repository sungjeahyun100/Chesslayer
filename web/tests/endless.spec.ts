import { expect, test } from "@playwright/test";
import { ENDLESS_BEST_KEY } from "../src/endless";

test("저장소를 열 수 없는 모바일 브라우저에서도 무한 원정에 진입한다", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.addInitScript(() => {
    Object.defineProperty(window, "localStorage", { get() { throw new Error("storage disabled"); } });
  });
  await page.goto("/");
  await page.getByRole("button", { name: "무한 원정 시작", exact: false }).click();
  await page.locator('button.character[data-squad-id="avenger"]').click();
  await page.getByRole("button", { name: "런 시작" }).click();
  await page.locator('.map-node:enabled[data-kind="combat"]').first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expect(page.locator(".hand [data-card-id]").first()).toBeVisible();
});

test("endless records only write improvements, sanitize bad storage and tolerate failures", async ({ page }) => {
  await page.goto("/");
  const result = await page.evaluate(async () => {
    const { readEndlessBest, updateEndlessBest, ENDLESS_BEST_KEY } = await import("/src/endless.ts");
    const original = Storage.prototype.setItem;
    let writes = 0;
    Storage.prototype.setItem = function (key, value) { if (key === ENDLESS_BEST_KEY) writes++; original.call(this, key, value); };
    const missing = readEndlessBest();
    updateEndlessBest({ clearedStages: 47, highestFloor: 4 });
    updateEndlessBest({ clearedStages: 47, highestFloor: 4 });
    updateEndlessBest({ clearedStages: 3, highestFloor: 1 });
    const best = readEndlessBest();
    const bestWrites = writes;
    original.call(localStorage, ENDLESS_BEST_KEY, "broken json");
    const corrupt = readEndlessBest();
    original.call(localStorage, ENDLESS_BEST_KEY, JSON.stringify({ clearedStages: -1, highestFloor: "4" }));
    const invalid = readEndlessBest();
    Storage.prototype.setItem = () => { throw new Error("storage disabled"); };
    const unsaved = updateEndlessBest({ clearedStages: 2, highestFloor: 1 });
    Storage.prototype.setItem = original;
    return { missing, best, bestWrites, corrupt, invalid, unsaved };
  });
  expect(result).toEqual({ missing: { clearedStages: 0, highestFloor: 0 }, best: { clearedStages: 47, highestFloor: 4 }, bestWrites: 1,
    corrupt: { clearedStages: 0, highestFloor: 0 }, invalid: { clearedStages: 0, highestFloor: 0 }, unsaved: { clearedStages: 2, highestFloor: 1 } });
});

test("normal endless records preserve reached stage and expedition metadata on reload", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await page.evaluate(() => localStorage.setItem("chesslayer.run.v1", "existing-campaign"));
  await page.getByRole("button", { name: "무한 원정 시작", exact: false }).click();
  await page.locator("button.character").filter({ hasText: "복수귀 부대" }).click();
  await page.getByRole("button", { name: "런 시작" }).click();
  await page.locator(".map-node:enabled").first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  const record = await page.evaluate((key) => JSON.parse(localStorage.getItem(key)!), ENDLESS_BEST_KEY);
  expect(record).toMatchObject({ reachedStage: 1, clearedStages: 0, highestFloor: 1, squad: "복수귀 부대", bossesDefeated: 0 });
  expect(Number.isNaN(Date.parse(record.achievedAt))).toBe(false);
  await page.reload();
  await page.getByRole("button", { name: "무한 원정 이어하기" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  expect(await page.evaluate((key) => JSON.parse(localStorage.getItem(key)!), ENDLESS_BEST_KEY)).toEqual(record);
  expect(await page.evaluate(() => localStorage.getItem("chesslayer.run.v1"))).toBe("existing-campaign");
});
