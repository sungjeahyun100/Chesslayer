import { expect, test } from "@playwright/test";
import type { EncounterSummary } from "../src/encounters";

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: /도감 보기/ }).click();
  await page.getByRole("navigation", { name: "도감 종류" }).getByRole("button", { name: /^몬스터/ }).click();
});

test("the monster guide lists every encounter and filters by floor, tier, and name or ID", async ({ page }) => {
  const encounters = await page.evaluate(async () => {
    const { default: init, encounter_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    return JSON.parse(encounter_catalog()) as EncounterSummary[];
  });
  const list = page.getByRole("navigation", { name: "몬스터 선택" });
  await expect(list.getByRole("button")).toHaveCount(encounters.length);
  expect((await list.locator("strong").allTextContents()).sort()).toEqual(encounters.map((entry) => entry.name).sort());

  const floor = page.getByLabel("층", { exact: true });
  const tier = page.getByLabel("등급", { exact: true });
  const search = page.getByRole("searchbox", { name: "몬스터 찾기" });
  await floor.selectOption("1");
  await tier.selectOption("elite");
  const elites = encounters.filter(entry => entry.floor === 1 && !entry.beta && entry.tier === "elite");
  expect(elites.length).toBeGreaterThan(0);
  await expect(list.locator("strong")).toHaveText(elites.map(entry => entry.name));
  await search.fill(elites[0].id);
  await expect(list.locator("strong")).toHaveText([elites[0].name]);
  await floor.selectOption("final");
  await expect(list.getByRole("button")).toHaveCount(0);

  await search.fill("");
  await tier.selectOption("all");
  await floor.selectOption("1-beta");
  const betaEncounters = encounters.filter(entry => entry.beta);
  expect(betaEncounters).toHaveLength(10);
  await expect(list.getByRole("button")).toHaveCount(betaEncounters.length);
  await list.getByRole("button", { name: /킬러 퀸/ }).click();
  await expect(page.locator(".compendium-monster-detail")).toContainText("구성 기물 · 1기");
});
