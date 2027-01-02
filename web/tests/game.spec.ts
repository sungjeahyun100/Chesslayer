import { expect, test } from "@playwright/test";
import { enterMainHub, startExpeditionFromHub, startSimulator } from "./helpers/uiRuns";

test("새 원정에서 전투에 진입하고 저장된 전투를 이어한다", { tag: "@smoke" }, async ({ page }) => {
  await page.goto("/");
  await startExpeditionFromHub(page);
  await expect(page.locator(".floor-transition")).toHaveCount(0);
  await page.locator('.map-node:enabled[data-kind="combat"]').first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  const mana = page.getByTestId("mana-readout");
  await expect(mana).toHaveText("4/4");
  await page.locator('.board [data-square="d1"].square').click();
  await page.locator('.board [data-square="d2"].square').click();
  await expect(mana).toHaveText("1/4");
  await page.reload();
  await enterMainHub(page);
  await page.getByRole("button", { name: "1층 출정 시작" }).click();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog", { name: "새 원정 시작" })).toHaveCount(0);
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expect(mana).toHaveText("1/4");
  await expect(page.locator('.piece.owner-0[data-cell="51"]')).toBeVisible();
  await expect(page.locator(".floor-transition")).toHaveCount(0);
});

test("적 로얄 조회와 상세 정보는 이동을 실행하지 않는다", async ({ page }) => {
  await startSimulator(page, { encounter: 0 });
  const royal = page.locator(".piece.owner-1.royal-piece").first();
  const cell = await royal.getAttribute("data-cell");
  const square = page.locator(".board .square").nth(Number(cell));
  await square.click();
  await expect(page.locator(".enemy-piece-info")).toBeVisible();
  await expect(page.locator(".enemy-move-dot").first()).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator(".enemy-piece-info")).toHaveCount(0);
  await square.hover();
  await page.keyboard.press("i");
  const details = page.getByRole("dialog", { name: /상세정보/ });
  await expect(details.getByRole("heading", { name: "행마법" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(details).toHaveCount(0);
  await expect(royal).toHaveAttribute("data-cell", cell!);
});

test("빈 칸의 우클릭과 우드래그로 보드 표시를 켜고 끈다", async ({ page }) => {
  await startSimulator(page, { encounter: 0 });
  const square = page.locator(".board .square").nth(27);
  const mark = page.locator('.board-annotation-mark[data-cell="27"]:not(.preview)');
  await square.click({ button: "right" });
  await expect(mark).toHaveCount(1);
  await square.click({ button: "right" });
  await expect(mark).toHaveCount(0);

  const target = page.locator(".board .square").nth(36);
  const arrow = page.locator('.board-annotation-arrow[data-from="27"][data-to="36"]:not(.preview)');
  for (const count of [1, 0]) {
    await square.hover();
    await page.mouse.down({ button: "right" });
    await target.hover();
    await page.mouse.up({ button: "right" });
    await expect(arrow).toHaveCount(count);
  }
  await expect(page.locator(".square.selected")).toHaveCount(0);
});

test("층 전환 연출은 중앙 유지 구간을 거쳐 끝나며 보드 조작이 열린다", async ({ page }) => {
  await page.goto("/");
  await enterMainHub(page);
  const hub = page.getByRole("main", { name: "메인 허브" });
  for (const sq of ["f7", "f8", "f9", "f10", "f11"]) {
    await hub.locator(`[data-lobby-square="${sq}"]`).click();
  }
  await expect(hub).toHaveAttribute("data-room-id", "expedition");

  await page.getByRole("button", { name: "원정 시작", exact: true }).click();
  const overlay = page.locator(".floor-transition");
  await expect(overlay).toBeVisible();
  await expect(overlay).toHaveClass(/stage-hold/);
  await expect(overlay).toHaveCount(0);
  await expect(page.locator('.map-node:enabled[data-kind="combat"]').first()).toBeVisible();
});

test("층 전환 연출은 건너뛰기 버튼으로 즉시 종료할 수 있다", async ({ page }) => {
  await page.goto("/");
  await enterMainHub(page);
  const hub = page.getByRole("main", { name: "메인 허브" });
  for (const sq of ["f7", "f8", "f9", "f10", "f11"]) {
    await hub.locator(`[data-lobby-square="${sq}"]`).click();
  }
  await expect(hub).toHaveAttribute("data-room-id", "expedition");

  await page.getByRole("button", { name: "원정 시작", exact: true }).click();
  const overlay = page.locator(".floor-transition");
  await expect(overlay).toBeVisible();
  await overlay.getByRole("button", { name: "층 전환 연출 건너뛰기" }).click();
  await expect(overlay).toHaveCount(0);
  await expect(page.locator(".act-map-screen")).toBeVisible();
});
