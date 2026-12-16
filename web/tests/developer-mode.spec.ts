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

test("개발자 모드에서 시작 층을 선택할 수 있다", async ({ page }) => {
  await page.goto("/");
  const floors = page.getByRole("combobox", { name: "시작 층" });
  await expect(floors).toHaveCount(0);
  const developerMode = page.getByRole("button", { name: "개발자 모드" });
  await developerMode.click();
  await expect(floors.getByRole("option")).toHaveText(["1층", "2층", "3층"]);
  await developerMode.click();
  await expect(floors).toHaveCount(0);
  await developerMode.click();
  await floors.selectOption("3");
  await page.getByRole("button", { name: /새 게임 시작/ }).click();
  await expect(page.locator(".map-heading .eyebrow")).toContainText("3층");
});
