import { expect, test } from "@playwright/test";

test("developer upgrade tree changes a piece and restores its original branch", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "새 게임 시작" }).click();
  await page.getByRole("button", { name: "개발자 모드 켜기" }).click();
  await page.locator('button.character[data-squad-id="avenger"]').click();
  await page.getByRole("button", { name: "런 시작" }).click();
  await page.getByRole("button", { name: "원정 현황", exact: true }).click();
  await page.getByRole("button", { name: /아군 퀸$/ }).click();
  const tree = page.getByRole("region", { name: /강화 경로 지도/ });
  await tree.getByRole("button", { name: /가면의 귀부인 · 즉시 변경/ }).click();
  await expect(page.getByRole("button", { name: /아군 가면의 귀부인$/ })).toBeVisible();
  await tree.getByRole("button", { name: /붉은 귀부인 · 즉시 변경/ }).click();
  await expect(page.getByRole("button", { name: /아군 붉은 귀부인$/ })).toBeVisible();
  await page.reload();
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await page.getByRole("button", { name: "원정 현황", exact: true }).click();
  await page.getByRole("button", { name: /아군 붉은 귀부인$/ }).click();
  await tree.locator('.skill-node[data-kind="5"]').click();
  await expect(page.getByRole("button", { name: /아군 퀸$/ })).toBeVisible();
});

test("이전 해금 진행도는 개발자 모드를 켜고 꺼도 보존된다", async ({ page }) => {
  const earned = JSON.stringify({ highest_floor: 4, unlocked_squads: ["guardian", "vanguard"],
    final_unlocked: true, final_defeated: false });
  await page.addInitScript(value => localStorage.setItem("chesslayer.progress.v1", value), earned);
  await page.goto("/");
  await page.getByRole("button", { name: "새 게임 시작" }).click();
  await expect(page.locator(".floor-selection")).toHaveCount(0);
  await page.getByRole("button", { name: "개발자 모드 켜기" }).click();
  const floorGroup = page.getByRole("group", { name: "개발자 출발 층 선택" });
  await expect(floorGroup.getByRole("button")).toHaveCount(4);
  await expect(floorGroup).toContainText("2층");
  await expect(floorGroup).toContainText("최종진화체");
  await expect(floorGroup).toContainText("3층");
  await expect(floorGroup).toContainText("신성 불사조");
  await expect(floorGroup).not.toContainText("4층");
  await expect(page.locator(".final-destination")).toBeVisible();
  await page.getByRole("button", { name: "개발자 모드 끄기" }).click();
  await expect(page.locator(".floor-selection")).toHaveCount(0);
  expect(await page.evaluate(() => localStorage.getItem("chesslayer.progress.v1"))).toBe(earned);
});
