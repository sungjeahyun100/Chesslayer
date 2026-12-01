import { expect, test } from "@playwright/test";
import { startAtNode } from "./helpers/uiRuns";

test("expedition debugger keeps its save separate and shows real transitions", { tag: "@smoke" }, async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("chesslayer.run.v1", "untouched-campaign"));
  await page.goto("/expedition-debugger.html");
  await expect(page.getByRole("heading", { name: "원정 진행 디버거" })).toBeVisible();
  await page.getByRole("button", { name: "설정으로 원정 시작" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await page.getByRole("button", { name: "강제 승리" }).click();
  await expect(page.locator(".ed-head-status")).toContainText("reward");
  await expect(page.getByText("상태 전이 비교기", { exact: false })).toBeVisible();
  await page.getByRole("button", { name: "보상 건너뛰기 / 계속" }).click();
  await expect(page.locator(".ed-head-status")).toContainText("map");
  await page.getByRole("button", { name: "다음 전투 (강제)" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  const saves = await page.evaluate(() => ({ campaign: localStorage.getItem("chesslayer.run.v1"),
    debugger: localStorage.getItem("chesslayer.expedition-debugger.run.v1") }));
  expect(saves.campaign).toBe("untouched-campaign");
  expect(saves.debugger).toContain("expedition_debugger");
  await page.locator("summary").filter({ hasText: "스냅샷 · 재현" }).click();
  const [download] = await Promise.all([page.waitForEvent("download"), page.getByRole("button", { name: "JSON 내보내기" }).click()]);
  await page.getByRole("button", { name: "설정", exact: true }).click();
  await page.locator(".ed-upload input").setInputFiles((await download.path())!);
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await page.getByRole("button", { name: "반복 실행" }).click();
  await expect(page.getByRole("status").filter({ hasText: "동일 시드 재생 상태 일치" })).toBeVisible();
});

test("패배 화면은 전투 입력을 닫고 다음 원정 설정으로 돌아간다", async ({ page }) => {
  await startAtNode(page, "combat", { startPhase: "defeat" });
  const result = page.locator('main[data-phase="defeat"]');
  await expect(result).toBeVisible();
  await expect(result.getByRole("button", { name: "턴 종료" })).toHaveCount(0);
  await result.getByRole("button", { name: "새 원정 시작" }).click();
  await expect(page.getByRole("button", { name: "설정으로 원정 시작" })).toBeVisible();
});
