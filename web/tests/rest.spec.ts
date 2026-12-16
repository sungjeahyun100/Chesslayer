import { expect, test } from "@playwright/test";
import { startAtNode } from "./helpers/uiRuns";

test("휴식에서 부활 미리보기를 취소하고 확정한 기물로 다음 전투에 진입한다", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await startAtNode(page, "rest", { gold: 30, dead: [200], pieces: [{ key: "pawn", file: 0, rank: 6 }] });
  const origin = page.locator('.board [data-square="a2"]');
  await origin.click();
  const confirm = page.getByRole("button", { name: /^부활 \(\d+G\)$/ });
  await expect(confirm).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(confirm).toHaveCount(0);
  await origin.click();
  await confirm.click();
  await expect(origin).toHaveAccessibleName("a2 폰");
  await page.getByRole("button", { name: /휴식 종료/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
  await page.locator(".map-node-slot.is-available .map-node").first().click();
  await expect(page.locator('.piece[data-piece-id="200"] img')).toHaveAttribute("data-piece-key", "pawn");
});
