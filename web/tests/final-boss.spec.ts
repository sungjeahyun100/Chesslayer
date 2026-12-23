import { expect, test } from "@playwright/test";
import { startSimulator } from "./helpers/uiRuns";

for (const viewport of [{ width: 1440, height: 900 }, { width: 390, height: 844 }]) {
  test(`최종 보스 전투가 ${viewport.width}px 화면에서 체력과 탄약을 표시한다`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await startSimulator(page, { encounter: 22 });
    const panel = page.getByRole("status", { name: "부족의 독재자 상태" });
    await expect(page.getByRole("status", { name: "부족의 독재자 체력", exact: true })).toBeVisible();
    await expect(panel).toContainText("샷건");
    await expect(page.getByTestId("enemy-intent")).toHaveCount(0);
    await expect(page.locator(".board .square")).toHaveCount(64);
    const board = await page.locator(".board-frame").boundingBox();
    expect(board).not.toBeNull();
    expect(board!.x).toBeGreaterThanOrEqual(0);
    expect(board!.x + board!.width).toBeLessThanOrEqual(viewport.width);
  });
}

test("일반 전투에서 행마와 적 턴 인계가 동작한다", async ({ page }) => {
  await startSimulator(page, { encounter: 0 });
  await expect(page.getByTestId("enemy-intent")).toHaveCount(0);
  await page.locator('.board [data-square="d1"]').click();
  await page.locator('.board [data-square="d2"]').click();
  await expect(page.locator('.board [data-square="d2"]')).toHaveAccessibleName(/백 퀸/);

  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await expect(page.getByTestId("turn")).toContainText("나의 턴", { timeout: 15_000 });
  await expect(page.getByTestId("enemy-intent")).toHaveCount(0);

  await page.getByRole("button", { name: "설정으로 돌아가기" }).click();
  await expect(page.getByRole("button", { name: "전투 시작" })).toBeVisible();
});
