import { expect, test } from "@playwright/test";
import { startSimulator } from "./helpers/uiRuns";

test("재사용 제한이 걸린 손패가 다음 턴에 다시 활성화된다", async ({ page }) => {
  await startSimulator(page, { deck: ["exile", "anarchist", "elitist"], relics: [] });
  const hand = page.locator(".hand");
  const board = page.getByRole("group", { name: "체스 보드" });
  const king = board.getByRole("button", { name: /^e1 백 킹/ });
  const anarchist = hand.getByRole("button", { name: /아나키스트/ });

  await expect(anarchist).toBeDisabled();
  await hand.getByRole("button", { name: /추방령/ }).click();
  await anarchist.click();
  await king.click();
  await hand.getByRole("button", { name: /엘리트주의자/ }).click();
  await expect(anarchist).toBeDisabled();
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await expect(anarchist).toBeEnabled({ timeout: 20_000 });
});

test("전투 시작 시 유물 대상 선택 창을 닫고 기물 능력을 사용할 수 있다", async ({ page }) => {
  await startSimulator(page, { relics: ["ppongtta_ice_cream"], upgrades: { 9: 99, 10: 8 } });
  const choice = page.getByRole("dialog", { name: "뽕따맛 아이스크림" });
  await expect(choice).toBeVisible();
  await choice.getByRole("button", { name: /태풍 폰.*a2/ }).click();
  await expect(choice).toHaveCount(0);

  await page.locator('.board [data-square="a2"]').click();
  await expect(page.getByRole("button", { name: /태풍 조정/ })).toBeVisible();
});
