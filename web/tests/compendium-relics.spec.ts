import { expect, test } from "@playwright/test";
import type { CompendiumRelic } from "../src/Compendium";
import { rarityNames } from "../src/rarity";
import { openCompendiumFromHub } from "./helpers/uiRuns";

test("유물 도감은 채택된 19종만 표시하고 필터·검색·방향키로 상세 정보를 탐색한다", async ({ page }) => {
  await page.goto("/");
  const catalog = await page.evaluate(async () => {
    const { default: init, relic_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    return JSON.parse(relic_catalog()) as CompendiumRelic[];
  });
  const expected = [
    "sugar", "devil_sugar", "ice_cream", "fully_armed", "pride", "strawberry_ice_cream",
    "blueberry_ice_cream", "reinforcement", "self_defense", "recruitment_office", "initiative",
    "alekhine_battery", "frontline_leap", "irregular_ambush", "desperation_banner", "cell_division",
    "vanguard_frenzy", "phantom_reinforcements", "dress_code",
  ];
  expect(catalog.map((r) => r.id).sort()).toEqual(expected.sort());
  await openCompendiumFromHub(page);
  await page.getByRole("navigation", { name: "도감 종류" }).getByRole("button", { name: "유물" }).click();
  const list = page.getByRole("navigation", { name: "유물 선택" });
  const rows = list.getByRole("button");
  const detail = page.locator(".compendium-relic-detail");
  const search = page.getByRole("searchbox", { name: "유물 찾기" });
  const filter = (group: string, name: string) =>
    page.getByRole("group", { name: group }).getByRole("button", { name, exact: true }).click();
  await expect(rows).toHaveCount(19);
  await expect(list.locator("strong")).toHaveText(catalog.map((r) => r.name));
  await expect(list).not.toContainText(/유체화 신발|민첩성|알레킨의 총구/);
  for (const [id, label] of Object.entries(rarityNames)) {
    await filter("희귀도 필터", label);
    await expect(rows).toHaveCount(catalog.filter((r) => r.rarity === id).length);
  }
  await filter("유형 필터", "액티브");
  await expect(rows).toHaveCount(0);
  await filter("희귀도 필터", "전체");
  await expect(rows).toHaveCount(2);
  await rows.first().click();
  await expect(detail).toContainText("턴당 1회");
  await page.keyboard.press("ArrowDown");
  await expect(detail.locator("h2")).toHaveText("전선 도약");
  await expect(detail).toContainText("전투당 2회");
  await expect(detail.locator(".relic-rarity")).toHaveText("희귀");
  await expect(detail.locator(".kind-tag")).toHaveText("액티브");
  await expect(detail.locator(".relic-icon")).toBeVisible();
  await page.keyboard.press("ArrowUp");
  await expect(detail.locator("h2")).toHaveText("알레킨의 포대");
  await filter("유형 필터", "패시브");
  await expect(rows).toHaveCount(17);
  await search.fill("설탕");
  await expect(rows).toHaveCount(2);
  await search.fill("최대 체력");
  await expect(rows).toHaveCount(1);
  await expect(detail.locator("h2")).toHaveText("오만함");
  await expect(detail.locator(".kind-tag")).toHaveText("패시브");
  await expect(detail.locator("dd").last()).toHaveText(catalog.find((r) => r.id === "pride")!.description);
  for (const [width, height] of [[1440, 900], [390, 844]]) {
    await page.setViewportSize({ width, height });
    await expect(detail).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
    await page.screenshot({ path: test.info().outputPath(`relic-${width}.png`) });
  }
});
