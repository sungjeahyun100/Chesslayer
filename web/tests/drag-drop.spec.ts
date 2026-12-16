import { expect, test, type Locator, type Page } from "@playwright/test";
import { startSimulator } from "./helpers/uiRuns";

async function point(locator: Locator) {
  await locator.scrollIntoViewIfNeeded();
  const box = (await locator.boundingBox())!;
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

async function dragTo(page: Page, from: Locator, to: Locator) {
  const start = await point(from);
  const end = await point(to);
  await page.mouse.move(start.x, start.y);
  await page.mouse.down();
  await page.mouse.move(end.x, end.y, { steps: 8 });
}

test("기물 드래그를 취소할 수 있고 합법 칸에만 놓을 수 있다", async ({ page }) => {
  await startSimulator(page, { encounter: 0 });
  const queen = page.locator('.board [data-square="d1"]');
  const destination = page.locator('.board [data-square="d2"]');
  await dragTo(page, queen, destination);
  await expect(destination).toHaveAttribute("data-drop", "valid");
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect(queen).toHaveAccessibleName(/백 퀸/);

  const king = page.locator('.board [data-square="e1"]');
  await dragTo(page, queen, king);
  await expect(king).toHaveAttribute("data-drop", "invalid");
  await page.mouse.up();
  await expect(queen).toHaveAccessibleName(/백 퀸/);

  await dragTo(page, queen, destination);
  await expect(destination).toHaveAttribute("data-legal", "true");
  await page.mouse.up();
  await expect(destination).toHaveAccessibleName(/백 퀸/);
  await expect(queen).toHaveAccessibleName(/빈 칸/);
});
