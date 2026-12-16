import { expect, test } from "@playwright/test";
import { startAtNode } from "./helpers/uiRuns";

test("상점에서 기물과 강화석을 사고 리롤과 소각을 한다", async ({ page }) => {
  await startAtNode(page, "shop", { gold: 1_000 });
  const pieces = page.getByRole("region", { name: "기물 진열대" });
  const supplies = page.getByRole("region", { name: "강화석 및 소모품" });
  const balance = page.locator(".shop-balance");
  await expect(pieces.getByRole("button")).toHaveCount(3);
  await expect(supplies.getByRole("button")).toHaveCount(5);
  const firstPiece = pieces.getByRole("button").first();
  const price = Number((await firstPiece.innerText()).match(/\d+/)?.[0]);
  await firstPiece.click();
  await expect(firstPiece).toBeDisabled();
  await expect(balance).toContainText(`${1_000 - price}G`);

  const stone = supplies.getByRole("button", { name: "불완전한 진화석 구매 · 50G", exact: true });
  await stone.click();
  await expect(supplies.getByRole("button", { name: "불완전한 진화석 구매 완료 · 50G" })).toBeDisabled();
  await page.getByRole("button", { name: "진열대 새로고침 · 10G" }).click();
  await expect(stone).toBeEnabled();
  await expect(page.getByRole("button", { name: "진열대 새로고침 · 15G" })).toBeVisible();
  await expect(balance).toContainText(`${1_000 - price - 50 - 10}G`);

  await page.getByRole("button", { name: "기물 소각", exact: true }).click();
  const roster = page.getByRole("group", { name: "소각할 기물 선택" });
  await expect(roster.getByRole("button")).toHaveCount(2);
  await roster.getByRole("button", { name: /퀸 · d1/ }).click();
  await expect(page.getByText("소각 환급")).toContainText("+16G");
  await page.getByRole("button", { name: "이 기물 소각하기" }).click();
  await expect(roster.getByRole("button")).toHaveCount(1);
  await expect(balance).toContainText(`${1_000 - price - 50 - 10 + 16}G`);
  await page.getByRole("button", { name: /맵으로 돌아가기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});
