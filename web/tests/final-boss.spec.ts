import { expect, test } from "@playwright/test";

test("최종 보스는 HP·탄약·다음 행동과 위험 범위를 전투 시작부터 공개한다", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "새 게임 시작" }).click();
  await page.getByRole("button", { name: "개발자 모드 켜기" }).click();
  await page.locator('button.character[data-squad-id="avenger"]').click();
  await page.locator("button.final-destination").click();
  await page.getByRole("button", { name: "런 시작" }).click();
  await expect(page.locator("main")).toHaveAttribute("data-phase", "map");
  await page.locator('.map-node[data-kind="boss"]').click();
  await expect(page.locator("main")).toHaveAttribute("data-phase", "combat");
  const panel = page.getByRole("status", { name: "부족의 독재자 상태와 행동 예고" });
  await expect(page.getByRole("status", { name: "부족의 독재자 체력", exact: true })).toBeVisible();
  await expect(panel).toContainText("다음 행동");
  await expect(page.locator(".square.boss-risk").first()).toBeVisible();
});
