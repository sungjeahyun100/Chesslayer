import { expect, test } from "@playwright/test";

test("sandbox keeps all pieces and their upgrade paths available", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "기물 테스트장" }).click();
  const board = page.locator(".sandbox-v2-board");
  const pieces = page.locator(".sandbox-v2-starters button");
  await expect(pieces.filter({ hasText: "드론" }).first()).toBeVisible();
  await expect(pieces.filter({ hasText: "저격수" })).toBeVisible();
  await pieces.filter({ hasText: /^폰$/ }).click();
  await board.locator('[data-square="d4"]').click();
  await expect(board.locator('[data-square="d4"] img')).toHaveAttribute("data-piece-key", "pawn");
  await page.locator(".sandbox-v2-tree button").filter({ hasText: "템페스트 폰" }).click();
  await expect(board.locator('[data-square="d4"] img')).toHaveAttribute("data-piece-key", "tempest_pawn");
  await expect(board.locator('[data-square="c4"]')).toHaveAttribute("data-legal", "true");
  await board.locator('[data-square="c4"]').click();
  await expect(board.locator('[data-square="c4"] img')).toHaveAttribute("data-piece-key", "tempest_pawn");
  await page.getByRole("button", { name: "보드 초기화" }).click();
  await expect(board.locator("img")).toHaveCount(0);
});

test("승격 선택을 취소한 뒤 원하는 기물로 확정할 수 있다", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "기물 테스트장" }).click();
  const board = page.locator(".sandbox-v2-board");
  await page.locator(".sandbox-v2-starters button").filter({ hasText: /^폰$/ }).click();
  const from = board.locator('[data-square="a7"]');
  const to = board.locator('[data-square="a8"]');
  await from.click();
  await to.click();
  const dialog = page.getByRole("dialog", { name: "승격 선택" });
  await dialog.getByRole("button", { name: /취소/ }).click();
  await expect(from.locator("img")).toHaveAttribute("data-piece-key", "pawn");
  await to.click();
  await dialog.getByRole("button", { name: "퀸으로 승격" }).click();
  await expect(to.locator("img")).toHaveAttribute("data-piece-key", "queen");
});

test("드론의 자폭 범위는 확정 전에 표시되고 확정 후 낙진으로 바뀐다", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "기물 테스트장" }).click();
  await page.locator(".sandbox-v2-starters button").filter({ hasText: "수류탄 드론" }).click();
  const center = page.locator('.sandbox-v2-board [data-square="d4"]');
  await center.click();
  await page.locator(".sandbox-v2-tree").getByRole("button", { name: /전술핵 드론/ }).click();
  await page.getByRole("button", { name: /자폭 · 범위 보기/ }).click();
  await expect(center).toHaveClass(/blast-preview/);
  await expect(center.locator("img")).toBeVisible();
  await center.click();
  await expect(center.locator("img")).toHaveCount(0);
  await expect(center.locator(".fallout-badge")).toBeVisible();
});

test("기관총 드론의 행마, 사격과 자폭은 각자의 대상을 표시한다", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "기물 테스트장" }).click();
  const board = page.locator(".sandbox-v2-board");
  const drone = board.locator('[data-square="d4"]');
  const target = board.locator('[data-square="d6"]');
  await page.locator(".sandbox-v2-starters button").filter({ hasText: "수류탄 드론" }).click();
  await drone.click();
  await page.locator(".sandbox-v2-tree").getByRole("button", { name: /기관총 드론/ }).click();
  await page.getByRole("button", { name: "흑 배치" }).click();
  await page.locator(".sandbox-v2-starters button").filter({ hasText: /^폰$/ }).click();
  await target.click();
  await drone.click();
  await expect(board.locator('[data-square="d5"]')).toHaveAttribute("data-legal", "true");
  await expect(target).not.toHaveClass(/targetable/);

  await page.getByRole("button", { name: /자폭 · 범위 보기/ }).click();
  await expect(drone).toHaveClass(/blast-preview/);
  await expect(target).not.toHaveClass(/targetable/);

  await page.getByRole("button", { name: /기관총 사격/ }).click();
  await expect(target.locator(".aim-target")).toHaveText(/\d+%/);
  await expect(drone).not.toHaveClass(/blast-preview/);
  await target.click();
  await expect(page.locator(".sandbox-resources")).toContainText("포탄량 9 / 10");
  await expect(drone.locator("img")).toHaveAttribute("data-piece-key", "machine_gun_drone");
});

test("카드 대상으로 표시된 칸에 실제 전투 효과를 적용하고 원정 전용 카드를 표시한다", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "기물 테스트장" }).click();
  const square = page.locator('.sandbox-v2-board [data-square="d4"]');
  const query = page.getByRole("searchbox", { name: "카드 검색" });
  await page.locator(".sandbox-v2-starters button").filter({ hasText: /^폰$/ }).click();
  await square.click();
  await query.fill("유산소 운동");
  await page.getByRole("button", { name: "유산소 운동 손패 추가" }).click();
  await page.getByRole("button", { name: "유산소 운동 사용" }).click();
  await expect(square).toHaveClass(/targetable/);
  await square.click();
  await expect(page.getByRole("region", { name: "손패" })).toContainText("묘지 1");
  await square.click();
  await expect(page.getByText(/체력 2\/2/)).toBeVisible();

  await query.fill("포상금");
  await expect(page.getByRole("button", { name: "포상금 손패 추가" })).toBeDisabled();
  await expect(page.locator(".sandbox-v2-unavailable")).toContainText("원정");
});
