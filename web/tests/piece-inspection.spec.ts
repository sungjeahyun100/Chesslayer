import { expect, test } from "@playwright/test";
import { startSimulator } from "./helpers/uiRuns";

test("아군과 적군 기물 우클릭 시 비대칭 인스펙션 화면이 열리고 중복 설명 없이 정보를 분리 표시한다", async ({ page }) => {
  await startSimulator(page, { encounter: 0 });

  // Inspect the starting queen.
  const queen = page.locator('.board .square[data-square="d1"]');
  await expect(queen).toBeVisible();
  const square = await queen.getAttribute("data-square");
  await queen.click({ button: "right" });

  const dialog = page.getByRole("dialog", { name: /상세정보/ });
  await expect(dialog).toBeVisible();
  await expect(dialog).toHaveAttribute("data-faction", "ally");
  await expect(dialog.locator('[data-testid="inspection-move-mana"]')).toBeVisible();
  await expect(dialog.locator(".inspection-telemetry")).toContainText("아군");
  await expect(dialog.locator(".inspection-telemetry")).toContainText(square!.toUpperCase());
  await expect(dialog.locator(".inspection-mini-board [data-origin=\"true\"]")).toHaveCount(1);
  await expect(dialog.locator('.inspection-mini-board [data-move-kind="both"]')).toHaveCount(27);
  await expect(dialog.getByRole("heading", { name: "행마법" })).toBeVisible();
  await expect(dialog.getByRole("heading", { name: "특수능력" })).toBeVisible();
  await expect(dialog.getByRole("heading", { name: "상태이상" })).toBeVisible();
  await expect(dialog.locator(".inspection-section").nth(1)).toContainText("고유 특수능력 없음");
  await expect(dialog.locator(".inspection-section").nth(2)).toContainText("적용된 상태이상 없음");

  // Verify no paragraph inside the inspection dialog is repeated verbatim.
  const queenTexts = await dialog.locator(".inspection-intel p").allInnerTexts();
  expect(new Set(queenTexts).size).toBe(queenTexts.length);

  // Close via right-click on the overlay itself.
  await dialog.click({ button: "right", position: { x: 24, y: 24 } });
  await expect(dialog).toHaveCount(0);

  // 3) Enemy royal piece (e8 -> cell 4) shows enemy faction and royal marker.
  await page.locator(".board .square").nth(4).click({ button: "right" });
  await expect(dialog).toBeVisible();
  await expect(dialog).toHaveAttribute("data-faction", "enemy");
  await expect(dialog.locator('[data-testid="inspection-move-mana"]')).toContainText("영입 시 행마 마나");
  await expect(dialog.locator(".inspection-telemetry")).toContainText("적군");
  await expect(dialog.locator(".inspection-telemetry")).toContainText("로얄");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
});

test("능동·패시브 특수능력을 가진 적 기물의 능력 구분과 중복 제거를 검증한다", async ({ page }) => {
  await page.goto("/battle-simulator.html");
  await page.getByRole("button", { name: /킬러 퀸/ }).click();
  await page.getByRole("button", { name: "전투 시작" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();

  const kqPiece = page.locator(".piece.owner-1").first();
  const cell = Number(await kqPiece.getAttribute("data-cell"));
  await page.locator(".board .square").nth(cell).click({ button: "right" });

  const dialog = page.getByRole("dialog", { name: /상세정보/ });
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".inspection-section").nth(1)).toContainText("제1의 폭탄");
  await expect(dialog.locator(".inspection-section").nth(1)).toContainText("점화");
  await expect(dialog.locator(".inspection-section").nth(1).locator(".kind-tag.active").first()).toHaveText("능동");

  const kqDescriptions = await dialog.locator(".inspection-item-body p").allInnerTexts();
  expect(new Set(kqDescriptions).size).toBe(kqDescriptions.length);

  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
});

test("인스펙션 열기·닫기가 기존 선택 상태와 마나·턴 상태를 훼손하지 않는다", async ({ page }) => {
  await startSimulator(page, { encounter: 0 });

  // Left-click enemy royal to open enemy inspection sidebar, then inspect an ally piece and close with ESC.
  const enemyRoyal = page.locator(".piece.owner-1.royal-piece").first();
  const enemyCell = Number(await enemyRoyal.getAttribute("data-cell"));
  await page.locator(".board .square").nth(enemyCell).click();
  await expect(page.locator(".enemy-piece-info")).toBeVisible();

  await page.locator(".board .square").nth(59).click({ button: "right" });
  const dialog = page.getByRole("dialog", { name: /상세정보/ });
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);

  // Prior enemy inspection remains intact!
  await expect(page.locator(".enemy-piece-info")).toBeVisible();

  await page.keyboard.press("Escape");
  await expect(page.locator(".enemy-piece-info")).toHaveCount(0);
  const queen = page.locator('.board [data-square="d1"]');
  await queen.click();
  await expect(queen).toHaveClass(/selected/);

  await page.locator(".board .square").nth(enemyCell).click({ button: "right" });
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(queen).toHaveClass(/selected/);
  await expect(page.locator(".combat-resources")).toContainText("4/4");
});

test("데스크톱과 좁은 화면 해상도에서 인스펙션 레이아웃이 잘리거나 넘치지 않는다", async ({ page }) => {
  await startSimulator(page, { encounter: 0 });

  for (const viewport of [
    { width: 1280, height: 800 },
    { width: 640, height: 760 },
  ]) {
    await page.setViewportSize(viewport);
    await page.locator(".board .square").nth(60).click({ button: "right" });
    const dialog = page.getByRole("dialog", { name: /상세정보/ });
    await expect(dialog).toBeVisible();
    await expect(dialog).toHaveAttribute("data-phase", "open");
    await page.waitForTimeout(320);
    await expect(dialog.getByRole("heading", { name: "행마법" })).toBeVisible();
    await expect(dialog.getByRole("heading", { name: "특수능력" })).toBeVisible();
    await expect(dialog.getByRole("heading", { name: "상태이상" })).toBeVisible();

    const overflow = await dialog.evaluate((el) => ({
      docOverflow: document.documentElement.scrollWidth > document.documentElement.clientWidth,
      overlayOverflow: el.scrollWidth > el.clientWidth,
    }));
    expect(overflow.docOverflow).toBe(false);
    expect(overflow.overlayOverflow).toBe(false);

    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
  }
});
