import { expect, test } from "@playwright/test";
import { enterMainHub } from "./helpers/uiRuns";

test("piece tabs, search, and mana costs", async ({ page }) => {
  await page.goto("/");
  await enterMainHub(page);
  await page.getByRole("button", { name: "기물 도감" }).click();
  await page.getByRole("navigation", { name: "도감 종류" }).getByRole("button", { name: /기물/ }).click();
  const list = page.getByRole("navigation", { name: "기물 선택" });
  await expect(page.getByRole("button", { name: "플레이어블 기물" })).toHaveAttribute("aria-pressed", "true");
  await expect(list.getByRole("button", { name: /창고/ })).toHaveCount(0);
  await expect(list.getByRole("button", { name: /제왕/ })).toHaveCount(0);
  await expect(list.getByRole("button", { name: /부족의 독재자/ })).toHaveCount(0);
  await page.getByRole("button", { name: "몬스터 전용 기물" }).click();
  await expect(list.getByRole("button", { name: /창고/ })).toBeVisible();
  await expect(list.getByRole("button", { name: /제왕/ })).toBeVisible();
  await expect(list.getByRole("button", { name: /부족의 독재자/ })).toBeVisible();
  await expect(list.getByRole("button", { name: /킬러 퀸/ })).toBeVisible();
  await expect(list.getByRole("button", { name: /신성 불사조/ })).toBeVisible();
  await expect(list.getByRole("button", { name: /더 월드/ })).toBeVisible();
  await list.getByRole("button", { name: /킬러 퀸/ }).click();
  await expect(page.locator(".compendium-piece-detail")).not.toContainText("1층 베타");
  await expect(page.locator(".compendium-piece-detail .eyebrow")).toHaveText("몬스터 전용");
  await expect(page.locator(".compendium-piece-mana svg.mana-icon")).toBeVisible();
  await expect(page.locator(".compendium-piece-detail")).toContainText("아군으로 행마 시 마나 3");
  await expect(page.locator(".compendium-piece-stats")).toHaveText("기본 능력치 · 체력 3 / 공격력 1");
  await expect(page.locator(".compendium-piece-abilities")).toContainText("제1의 폭탄");
  await expect(page.locator(".compendium-piece-abilities")).toContainText("점화");
  await page.getByRole("searchbox", { name: "기물 찾기" }).fill("창고");
  await expect(list.getByRole("button")).toHaveCount(1);
  await page.getByRole("searchbox", { name: "기물 찾기" }).fill("");
  await page.getByRole("button", { name: "플레이어블 기물" }).click();
  await list.getByText("퀸", { exact: true }).click();
  await expect(page.locator(".compendium-piece-mana svg.mana-icon")).toBeVisible();
  await expect(page.locator(".compendium-piece-detail")).toContainText("아군으로 행마 시 마나 3");
});

test("compendium shows a separate shooting board only for shooting pieces", async ({ page }) => {
  await page.goto("/");
  await enterMainHub(page);
  await page.getByRole("button", { name: "기물 도감" }).click();
  await page.getByRole("navigation", { name: "도감 종류" }).getByRole("button", { name: /기물/ }).click();
  await expect(page.locator(".compendium-shooting-board")).toHaveCount(0);

  await page.getByRole("navigation", { name: "기물 선택" }).getByRole("button", { name: /소총수/ }).click();
  const shooting = page.locator(".compendium-shooting-board");
  await expect(shooting).toBeVisible();
  await expect(shooting.locator(".shot-chance").first()).toHaveText(/\d+%/);
});
