import { expect, test } from "@playwright/test";
import { startAtNode } from "./helpers/uiRuns";

test("이벤트에서 선택한 카드가 결과에 표시되고 지도로 돌아간다", async ({ page }) => {
  await startAtNode(page, "event", { seed: 3 });
  const card = page.locator(".event-card-grid button").last();
  const name = await card.getByRole("heading").textContent();
  await card.click();
  await expect(page.locator(".event-result")).toContainText(name!);
  await page.locator(".location-actions button").click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});
