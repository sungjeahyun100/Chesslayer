import { expect, test } from "@playwright/test";

test("developer upgrade tree changes a piece and restores its original branch", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "개발자 모드" }).click();
  await page.getByRole("button", { name: /새 게임 시작/ }).click();
  await page.getByRole("button", { name: "원정 현황", exact: true }).click();
  await page.getByRole("button", { name: /아군 퀸$/ }).click();
  const tree = page.getByRole("region", { name: /강화 경로 지도/ });
  await tree.getByRole("button", { name: /가면의 귀부인 · 즉시 변경/ }).click();
  await expect(page.getByRole("button", { name: /아군 가면의 귀부인$/ })).toBeVisible();
  await tree.getByRole("button", { name: /붉은 귀부인 · 즉시 변경/ }).click();
  await expect(page.getByRole("button", { name: /아군 붉은 귀부인$/ })).toBeVisible();
  await page.reload();
  await page.getByRole("button", { name: /저장된 원정 이어하기/ }).click();
  await page.getByRole("button", { name: "원정 현황", exact: true }).click();
  await page.getByRole("button", { name: /아군 붉은 귀부인$/ }).click();
  await tree.locator('.skill-node[data-kind="5"]').click();
  await expect(page.getByRole("button", { name: /아군 퀸$/ })).toBeVisible();
});

test("홈 화면에서 기본 던전(오프닝·폴리·모노)과 크로니클을 선택해 시작할 수 있다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  const picker = page.getByRole("group", { name: "던전 선택" });
  await expect(picker.getByRole("button")).toHaveText(["오프닝", "폴리", "모노"]);

  await picker.getByRole("button", { name: "폴리" }).click();
  await page.getByRole("button", { name: /새 게임 시작/ }).click();
  await expect(page.locator(".map-heading .eyebrow")).toHaveText("단일 던전");
  await expect(page.locator(".map-heading h1")).toHaveText("폴리");

  await page.goto("/");
  await page.getByRole("button", { name: /크로니클 시작/ }).click();
  await expect(page.locator(".map-heading .eyebrow")).toHaveText("크로니클 · 1/3층");
  await expect(page.locator(".map-heading h1")).toHaveText("오프닝");
});
