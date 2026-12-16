import { expect, test } from "@playwright/test";
import type { EncounterSummary } from "../src/encounters";
import { enterMainHub } from "./helpers/uiRuns";

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await enterMainHub(page);
  await page.getByRole("button", { name: "기물 도감" }).click();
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

  const dungeon = page.getByLabel("던전", { exact: true });
  const tier = page.getByLabel("등급", { exact: true });
  const search = page.getByRole("searchbox", { name: "몬스터 찾기" });
  await expect(dungeon.locator("option")).toHaveText(["모든 던전", "오프닝", "폴리", "모노"]);
  await expect(page.locator(".compendium-monsters")).not.toContainText("1층 베타");

  await dungeon.selectOption("opening");
  await tier.selectOption("elite");
  const elites = encounters.filter(entry => entry.dungeon_id === "opening" && entry.tier === "elite");
  expect(elites.length).toBeGreaterThan(0);
  await expect(list.locator("strong")).toHaveText(elites.map(entry => entry.name));
  await expect(page.locator(".compendium-monster-meta")).toContainText("오프닝");
  await search.fill(elites[0].id);
  await expect(list.locator("strong")).toHaveText([elites[0].name]);

  await search.fill("");
  await tier.selectOption("all");
  await dungeon.selectOption("poly");
  const polyEncounters = encounters.filter(entry => entry.dungeon_id === "poly" && !entry.final);
  await expect(list.getByRole("button")).toHaveCount(polyEncounters.length);
  await list.getByRole("button", { name: /최종진화체/ }).click();
  await expect(page.locator(".compendium-monster-meta")).toContainText("폴리");
  await expect(page.locator(".compendium-monster-detail")).toContainText("양측 공통 상태");
  await expect(page.locator(".compendium-monster-detail")).toContainText("아비터");

  await dungeon.selectOption("mono");
  const monoEncounters = encounters.filter(entry => entry.dungeon_id === "mono" && !entry.final);
  await expect(list.getByRole("button")).toHaveCount(monoEncounters.length);
  await list.getByRole("button", { name: /킬러 퀸/ }).click();
  await expect(page.locator(".compendium-monster-meta")).toContainText("모노");
  await expect(page.locator(".compendium-monster-detail")).toContainText("구성 기물 · 1기");

});
