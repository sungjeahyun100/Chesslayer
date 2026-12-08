import { expect, test } from "@playwright/test";

for (const [reason, version, character] of [
  ["제거된 부대", 24, "guardian"],
  ["지원 이전 버전", 22, "avenger"],
] as const) {
  test(`${reason} 저장을 보존하고 새 부대를 선택할 수 있다`, async ({ page }) => {
    const saved = JSON.stringify({ version, character, seed: 7, floor: 1, commands: [] });
    await page.addInitScript(value => localStorage.setItem("chesslayer.run.v1", value), saved);
    await page.goto("/");
    await expect(page.getByRole("status")).toContainText("저장 데이터는 보존");
    await expect(page.getByRole("button", { name: "저장된 원정 이어하기" })).toHaveCount(0);
    expect(await page.evaluate(() => localStorage.getItem("chesslayer.run.v1"))).toBe(saved);
    await page.getByRole("button", { name: "새 게임 시작" }).click();
    await expect(page.locator('button.character[data-squad-id="avenger"]')).toBeEnabled();
  });
}

test("영웅 초안은 새 원정을 안내하고 이전 슬롯을 보존한다", async ({ page }) => {
  const saved = JSON.stringify({ version: 32, character: "hero", game_mode: "hero",
    seed: 7, floor: 1, progress: {}, commands: [] });
  await page.addInitScript(value => localStorage.setItem("chesslayer.run.v1", value), saved);
  await page.goto("/");
  await expect(page.getByRole("status")).toContainText("영웅 부대의 규칙이 변경되어 새 원정을 시작해야 합니다.");
  await expect(page.getByRole("button", { name: "저장된 원정 이어하기" })).toHaveCount(0);
  expect(await page.evaluate(() => localStorage.getItem("chesslayer.run.v1"))).toBe(saved);
  await page.getByRole("button", { name: "새 게임 시작" }).click();
  await expect(page.locator('button.character[data-squad-id="hero"]')).toBeEnabled();
});

test("지원하는 이전 복수귀 저장은 이어하기에서 전투로 복원된다", async ({ page }) => {
  const saved = JSON.stringify({ version: 23, character: "avenger", seed: 19, floor: 1,
    progress: {}, commands: [{ type: "select_node", id: 0 }] });
  await page.addInitScript(value => localStorage.setItem("chesslayer.run.v1", value), saved);
  await page.goto("/");
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(page.locator('main[data-phase="combat"][data-game-mode="avenger"]')).toBeVisible();
  await expect(page.locator(".hand [data-card-id]").first()).toBeVisible();
  const migrated = await page.evaluate(() => JSON.parse(localStorage.getItem("chesslayer.run.v1")!));
  expect(migrated).toMatchObject({ game_mode: "avenger", mode: "campaign" });
});
