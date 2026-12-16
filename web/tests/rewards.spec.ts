import { expect, test } from "@playwright/test";
import { startAtNode } from "./helpers/uiRuns";

test("획득한 보상과 남은 보상이 지도와 저장에서 유지된다", async ({ page }) => {
  await startAtNode(page, "elite", { startPhase: "reward", seed: 1, rewards: [
    { id: "imperfect_evolution_stone", quantity: 1 },
    { id: "perfect_evolution_stone", quantity: 1 },
  ] });
  const reward = page.getByRole("dialog", { name: "전투 승리" });
  const first = reward.getByRole("button", { name: /^강화석 보상 불완전한/ });
  const second = reward.getByRole("button", { name: /^강화석 보상 완전한/ });
  await first.click();
  await expect(first).toContainText("획득 완료");
  await reward.locator(".reward-continue").click();
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await page.getByRole("button", { name: /미획득 보상 확인 가능/ }).click();
  await expect(first).toBeDisabled();
  await expect(second).toBeEnabled();
  await second.click();
  await expect(second).toContainText("획득 완료");
  await reward.locator(".reward-continue").click();
  await expect(page.locator(".map-reward-badge")).toHaveCount(0);
});
