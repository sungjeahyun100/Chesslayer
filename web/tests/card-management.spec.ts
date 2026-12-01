import { expect, test } from "@playwright/test";
import { startSimulator } from "./helpers/uiRuns";

test("사용한 카드가 손패에서 사라지고 묘지 목록에 표시된다", async ({ page }) => {
  await startSimulator(page, { deck: ["pawn_order"], relics: [] });
  const hand = page.locator(".hand [data-card-id]");
  const name = await hand.getByRole("heading").innerText();
  await hand.click();
  await page.locator('.board [data-square="a2"]').click();
  await expect(hand).toHaveCount(0);
  await page.locator('[data-pile="discard"]').click();
  const dialog = page.getByRole("dialog", { name: "묘지 카드 목록" });
  await expect(dialog.getByRole("heading", { name, exact: true })).toBeVisible();
  await dialog.getByRole("button", { name: "카드 목록 닫기" }).click();
  await expect(dialog).toHaveCount(0);
});
