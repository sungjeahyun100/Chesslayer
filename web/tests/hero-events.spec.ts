import { expect, test, type Page } from "@playwright/test";

async function enterEvent(page: Page, name: string) {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/expedition-debugger.html");
  await page.locator(".ed-squad-card", { hasText: "영웅 부대" }).click();
  if (name === "기도의 방") {
    await page.locator('.ed-editor-board-frame .board [data-square="d1"]').click();
    await page.getByRole("button", { name: /사망으로 전환/ }).click();
  }
  await page.getByRole("button", { name: /2\. 원정 경로 빌더/ }).click();
  await page.locator('.ed-node-slot .map-node[data-row="0"]').click();
  const drawer = page.getByRole("complementary", { name: "지점 세부 설정" });
  await drawer.getByRole("button", { name: "이벤트", exact: true }).click();
  await expect(drawer.locator(".ed-encounter-card")).toHaveCount(9); // random plus all eight
  await drawer.locator(".ed-encounter-card").filter({ has: page.getByText(name, { exact: true }) }).click();
  await drawer.getByRole("button", { name: "지점 설정 닫기" }).click();
  await page.getByRole("button", { name: "원정 시작" }).click();
  await page.locator(".map-node-slot.is-available .map-node").first().click();
  return page.getByRole("region", { name: "실제 게임 화면" });
}

test("구조에서 교체를 취소하고 새로고침 후 같은 후보를 빈칸에 영입한다", async ({ page }) => {
  const game = await enterEvent(page, "구조");
  const candidates = game.getByLabel("구조할 기물");
  await expect(candidates.locator("option")).toHaveCount(4);
  const names = await candidates.locator("option").allTextContents();
  await candidates.selectOption("0");
  await game.getByLabel("영입 위치").selectOption("59");
  await game.getByText("선택 취소").click();
  await expect(game.getByText("영입 확정")).toBeDisabled();
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(candidates.locator("option")).toHaveText(names);
  await candidates.selectOption("1");
  await game.getByLabel("영입 위치").selectOption("48");
  await game.getByText("영입 확정").click();
  await expect(game.locator(".event-result")).toContainText("영입");
  await game.getByText("원정 경로로 돌아가기").click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("강화의 방에서 공용 강화 트리로 지급된 진화석을 사용한다", async ({ page }) => {
  const game = await enterEvent(page, "강화의 방");
  await game.getByRole("button", { name: /퀸.*강화/ }).click();
  const tree = page.getByRole("region", { name: "퀸 강화 트리", exact: true });
  await tree.getByRole("button", { name: /^템페스트 퀸 ·/ }).click();
  await tree.getByRole("button", { name: "강화하기" }).click();
  await tree.locator('[data-perfect-slot="true"]').click();
  await tree.getByRole("button", { name: /강화 실행.*100%/ }).click();
  await expect(page.getByRole("region", { name: "템페스트 퀸 강화 트리", exact: true })).toBeVisible();
});

test("제물방에서 선택을 취소하거나 확정하면 확정 결과만 남는다", async ({ page }) => {
  const game = await enterEvent(page, "제물방");
  const piece = game.getByRole("checkbox", { name: /퀸/ });
  await piece.check();
  await game.getByText("선택 취소").click();
  await expect(piece).not.toBeChecked();
  await piece.check();
  await game.getByText("제물 확정").click();
  await expect(game.locator(".event-result")).toContainText("완전한 진화석 1개");
  await expect(piece).toHaveCount(0);
});

test("기도의 방에서 디버거의 사망 기물을 무료로 부활시킨다", async ({ page }) => {
  const game = await enterEvent(page, "기도의 방");
  await game.getByRole("button", { name: /퀸.*부활.*0G/ }).click();
  await expect(game.locator(".event-result")).toContainText("부활");
});

test("앰부쉬에서 적 Worker로 패배해도 결과 확인 후 지도로 복귀한다", async ({ page }) => {
  const game = await enterEvent(page, "앰부쉬");
  await expect(game.locator(".board .piece.owner-0")).toHaveCount(1);
  await game.getByRole("button", { name: "턴 종료", exact: true }).click();
  await expect(game.locator(".event-result")).toContainText("사망");
  await game.getByText("원정 경로로 돌아가기").click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("이벤트 상점의 진열대를 복원하고 기존 상점 종료 버튼으로 복귀한다", async ({ page }) => {
  const game = await enterEvent(page, "상점");
  const stock = game.locator(".shop-stock");
  await expect(stock.first()).toBeVisible();
  const products = await stock.allTextContents();
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(stock).toHaveText(products);
  await game.getByRole("button", { name: /맵으로 돌아가기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("대장장이의 방은 진화석 지급 없이 강화 화면을 제공하고 나갈 수 있다", async ({ page }) => {
  const game = await enterEvent(page, "대장장이의 방");
  await expect(game.locator('[data-item-id="perfect_evolution_stone"] .hero-consumable-qty')).toHaveText("0");
  await expect(game.getByRole("button", { name: /퀸.*강화/ })).toBeEnabled();
  await game.getByText("원정 경로로 돌아가기").click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("지뢰밭은 진입 즉시 사망 결과를 표시하고 확인 후 복귀한다", async ({ page }) => {
  const game = await enterEvent(page, "함정 - 지뢰밭");
  await expect(game.locator(".event-result")).toContainText("사망");
  await game.getByText("원정 경로로 돌아가기").click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});
