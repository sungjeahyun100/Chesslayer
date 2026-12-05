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
  await expect(floor.locator("option")).toHaveText(["모든 층", "1층 · 오프닝", "2층 · 미들", "3층 · 엔드", "최종 결전"]);
  await expect(page.locator(".compendium-monsters")).not.toContainText("1층 베타");

  await floor.selectOption("1");
  await tier.selectOption("elite");
  const elites = encounters.filter(entry => entry.floor === 1 && entry.tier === "elite");
  expect(elites.length).toBeGreaterThan(0);
  await expect(list.locator("strong")).toHaveText(elites.map(entry => entry.name));
  await expect(page.locator(".compendium-monster-meta")).toContainText("1층 · 오프닝");
  await search.fill(elites[0].id);
  await expect(list.locator("strong")).toHaveText([elites[0].name]);

  await search.fill("");
  await tier.selectOption("all");
  await floor.selectOption("2");
  const floorTwo = encounters.filter(entry => entry.floor === 2 && !entry.final);
  expect(floorTwo).toHaveLength(16);
  await expect(list.getByRole("button")).toHaveCount(floorTwo.length);
  await list.getByRole("button", { name: /최종진화체/ }).click();
  await expect(page.locator(".compendium-monster-meta")).toContainText("2층 · 미들");
  await expect(page.locator(".compendium-monster-detail")).toContainText("양측 공통 상태");
  await expect(page.locator(".compendium-monster-detail")).toContainText("아비터");

  await floor.selectOption("3");
  const floorThree = encounters.filter(entry => entry.floor === 3 && !entry.final);
  expect(floorThree).toHaveLength(10);
  await expect(list.getByRole("button")).toHaveCount(floorThree.length);
  await list.getByRole("button", { name: /킬러 퀸/ }).click();
  await expect(page.locator(".compendium-monster-meta")).toContainText("3층 · 엔드");
  await expect(page.locator(".compendium-monster-detail")).toContainText("구성 기물 · 1기");

  await floor.selectOption("final");
  await expect(list.locator("strong")).toHaveText(["부족의 독재자"]);
});
