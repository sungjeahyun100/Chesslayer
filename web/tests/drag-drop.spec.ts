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

test("대상 카드는 취소 후 다시 끌어 사용할 수 있고 기물은 합법 칸에만 놓인다", async ({ page }) => {
  await startSimulator(page, { deck: ["pawn_order"], relics: [] });
  const card = page.locator(".hand [data-card-id]");
  const pawn = page.locator('.board [data-square="a2"]');
  await dragTo(page, card, pawn);
  await expect(pawn).toHaveAttribute("data-drop", "valid");
  await expect(page.locator(".card-drag-arrow")).toBeVisible();
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect(card).toBeVisible();
  await expect(page.locator(".card-drag-arrow")).toHaveCount(0);

  await dragTo(page, card, pawn);
  await page.mouse.up();
  await expect(card).toHaveCount(0);
  await dragTo(page, pawn, page.locator('.board [data-square="b2"]'));
  await page.mouse.up();
  await expect(pawn).toHaveAccessibleName(/백 폰/);
  const destination = page.locator('.board [data-square="a3"]');
  await dragTo(page, pawn, destination);
  await expect(destination).toHaveAttribute("data-legal", "true");
  await page.mouse.up();
  await expect(destination).toHaveAccessibleName(/백 폰/);
  await expect(pawn).toHaveAccessibleName(/빈 칸/);
});

test("대상 없는 카드는 보드에 놓으면 한 번만 사용되고 비활성 카드는 손패에 남는다", async ({ page }) => {
  await startSimulator(page, { deck: ["divinity", "divinity"], relics: [] });
  const cards = page.locator(".hand [data-card-id]");
  const destination = page.locator('.board [data-square="d5"]');
  await dragTo(page, cards.first(), destination);
  await expect(cards.first()).toHaveClass(/drag-untargeted/);
  await page.mouse.up();
  await expect(cards).toHaveCount(1);
  await expect(page.locator('.board .piece[data-piece-id="1"]').getByTitle("일시 강화 · 이번 전투 한정")).toBeVisible();
  await expect(cards).toBeDisabled();
  await dragTo(page, cards, destination);
  await page.mouse.up();
  await expect(cards).toHaveCount(1);
});
