import { expect, test } from "@playwright/test";
import { startAtNode } from "./helpers/uiRuns";

test("보물을 건너뛰면 다음 노드를 선택할 수 있다", async ({ page }) => {
  await startAtNode(page, "treasure");
  await page.getByRole("button", { name: /유물을 받지 않고 떠나기/ }).click();
  await expect(page.locator(".map-node:enabled").first()).toBeVisible();
});
