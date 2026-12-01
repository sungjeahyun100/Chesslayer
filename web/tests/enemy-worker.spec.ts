import { expect, test } from "@playwright/test";
import { startSimulator } from "./helpers/uiRuns";

test("카드로 이동한 뒤 적 Worker의 응답으로 플레이어 턴이 돌아온다", { tag: "@smoke" }, async ({ page }) => {
  await startSimulator(page, { deck: ["pawn_order"], relics: [] });
  await page.locator(".hand [data-card-id]").click();
  const pawn = page.locator('.board [data-square="a2"]');
  await pawn.click();
  await pawn.click();
  const destination = page.locator('.board [data-square="a3"]');
  await expect(destination).toHaveAttribute("data-legal", "true");
  await destination.click();
  await expect(destination).toHaveAccessibleName(/백 폰/);
  const worker = page.waitForEvent("worker", w => w.url().includes("enemyWorker"));
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await expect(page.getByTestId("turn")).toContainText("적의 턴");
  await worker;
  await expect(page.getByTestId("turn")).toContainText("나의 턴");
});
