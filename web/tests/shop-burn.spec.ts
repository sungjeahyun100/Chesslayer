import { expect, test } from "@playwright/test";
import { startAtNode } from "./helpers/uiRuns";

test("상점에서 선택한 카드 한 장을 소각하고 지도로 돌아간다", async ({ page }) => {
  await startAtNode(page, "shop", { gold: 150 });
  await page.getByRole("button", { name: /카드 소각 ·/ }).click();
  const cards = page.getByRole("group", { name: "소각할 카드 선택" }).getByRole("button");
  const before = await cards.count();
  await cards.first().click();
  await page.getByRole("button", { name: "이 카드 소각하기" }).click();
  await expect(cards).toHaveCount(before - 1);
  await page.getByRole("button", { name: /맵으로 돌아가기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});
