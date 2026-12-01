import { expect, test } from "@playwright/test";
import { startAtNode } from "./helpers/uiRuns";

test("선택한 보상과 남은 강화 기회가 지도에서 다시 열린다", async ({ page }) => {
  await startAtNode(page, "elite", { startPhase: "reward" });
  const reward = page.getByRole("dialog", { name: "전투 승리" });
  const choice = reward.locator(".reward-cards button").first();
  await choice.click();
  await expect(choice).toContainText("획득 완료");
  await reward.locator(".reward-continue").click();
  await page.getByRole("button", { name: /미획득 보상 확인 가능/ }).click();
  await expect(choice).toContainText("획득 완료");
  await reward.getByRole("button", { name: "기물 강화", exact: true }).click();
  await page.locator('.board [data-square="a2"]').click();
  await page.locator(".rest-workshop .skill-node.available").first().click();
  await page.getByRole("button", { name: "강화 확정", exact: true }).click();
  await expect(reward.getByRole("button", { name: "기물 강화", exact: true })).toBeDisabled();
  await reward.locator(".reward-continue").click();
  await expect(page.locator(".map-reward-badge")).toHaveCount(0);
});
