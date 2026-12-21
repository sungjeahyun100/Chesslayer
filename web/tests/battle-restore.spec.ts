import { expect, test } from "@playwright/test";
import { startDungeonFromTitle, startSimulator } from "./helpers/uiRuns";

for (const viewport of [{ width: 1440, height: 900 }, { width: 390, height: 844 }]) {
  test(`무르기는 연출과 적 턴이 끝난 뒤 직전 입력을 복원한다 (${viewport.width}px)`, async ({ page }, testInfo) => {
    await page.setViewportSize(viewport);
    await startSimulator(page, { encounter: 0, relics: [] });
    const undo = page.getByRole("button", { name: "무르기", exact: true });
    const endTurn = page.getByRole("button", { name: "턴 종료", exact: true });
    const board = page.locator(".board");
    const d1 = board.locator('[data-square="d1"].square');
    const d2 = board.locator('[data-square="d2"].square');
    const mana = page.getByTestId("mana-readout").locator("strong");
    await expect(undo).toBeDisabled();
    await expect(mana).toHaveText("4");
    await d1.click();
    await expect(d2).toHaveAttribute("data-legal", "true");
    await d2.click();
    await expect(board.locator('.combat-effects[data-plan-kind="move"]')).toHaveCount(1);
    await expect(undo).toBeDisabled();
    await expect(mana).toHaveText("1");
    await expect(undo).toBeEnabled();

    await endTurn.click();
    await expect(page.getByTestId("turn")).toContainText("적의 턴");
    await expect(undo).toBeDisabled();
    await expect(page.getByTestId("turn")).toContainText("나의 턴");
    await expect(undo).toBeEnabled();
    await undo.click();
    await expect(d2).toHaveAccessibleName(/백 퀸/);
    await expect(mana).toHaveText("1");
    await expect(board.locator(".last-enemy-move, .combat-effects")).toHaveCount(0);

    await d2.click();
    await expect(d2).toHaveClass(/\bselected\b/);
    await undo.scrollIntoViewIfNeeded();
    await testInfo.attach("되돌리기 전", { body: await page.screenshot(), contentType: "image/png" });
    await undo.click();
    await expect(d1).toHaveAccessibleName(/백 퀸/);
    await expect(mana).toHaveText("4");
    await expect(board.locator(".square.selected, .combat-effects")).toHaveCount(0);
    await expect(undo).toBeDisabled();
    await testInfo.attach("되돌리기 후", { body: await page.screenshot(), contentType: "image/png" });
  });
}

test("원정 패배 후 다시하기가 첫 턴 상태를 캠페인 슬롯에 저장한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.addInitScript(() => {
    const randomValues = crypto.getRandomValues.bind(crypto);
    crypto.getRandomValues = (array) => {
      if (array instanceof Uint32Array && array.length === 1) {
        array[0] = 41;
        return array;
      }
      return randomValues(array);
    };
  });
  await page.goto("/");
  await startDungeonFromTitle(page);
  await page.locator('.map-node[data-row="0"]:not(:disabled)').first().click();
  const combat = page.locator('main[data-phase="combat"]');
  const retry = page.getByRole("button", { name: "이 전투 다시하기" });
  const endTurn = page.getByRole("button", { name: "턴 종료", exact: true });
  const savedRun = () => page.evaluate(() => {
    const record = localStorage.getItem("chesslayer.run.v2");
    if (!record) throw new Error("캠페인 저장 슬롯이 비어 있습니다.");
    return JSON.parse(record).run as string;
  });
  await expect(combat).toBeVisible();
  const opening = await savedRun();
  expect(JSON.parse(opening).current.phase.type).toBe("combat");

  for (let round = 0; round < 8; round++) {
    await endTurn.click();
    await expect(page.getByTestId("turn")).toContainText("적의 턴");
    await expect(endTurn.or(retry).and(page.locator("button:enabled"))).toBeVisible();
    if (await retry.isVisible()) break;
  }
  await expect(page.locator('main[data-phase="defeat"]')).toBeVisible();
  await expect(retry).toBeEnabled();
  expect(JSON.parse(await savedRun()).current.phase.type).toBe("defeat");
  await retry.click();
  await expect(combat).toBeVisible();
  await expect(page.getByTestId("turn")).toContainText("나의 턴");
  await expect(page.getByRole("button", { name: "무르기", exact: true })).toBeDisabled();
  await expect.poll(savedRun).toBe(opening);
});
