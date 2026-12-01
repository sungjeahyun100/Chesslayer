import { expect, test } from "@playwright/test";
import type { EncounterSummary } from "../src/encounters";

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
  await expect(list.getByRole("button")).toHaveCount(encounters.length);
  expect((await list.locator("strong").allTextContents()).sort()).toEqual(encounters.map((entry) => entry.name).sort());

  const floor = page.getByLabel("층", { exact: true });
  const tier = page.getByLabel("등급", { exact: true });
  const search = page.getByRole("searchbox", { name: "몬스터 찾기" });
  await floor.selectOption("1");
  await tier.selectOption("elite");
  const elites = encounters.filter(entry => entry.floor === 1 && entry.tier === "elite");
  expect(elites.length).toBeGreaterThan(0);
  await expect(list.locator("strong")).toHaveText(elites.map(entry => entry.name));
  await search.fill(elites[0].id);
  await expect(list.locator("strong")).toHaveText([elites[0].name]);
  await floor.selectOption("final");
  await expect(list.getByRole("button")).toHaveCount(0);
});
