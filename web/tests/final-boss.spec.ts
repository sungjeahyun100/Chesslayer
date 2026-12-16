import { expect, test } from "@playwright/test";
import { SIMULATOR_BATTLE_KEY } from "../src/simulator/settings";
import { startSimulator } from "./helpers/uiRuns";

test("최종 보스는 HP·탄약과 행동 유형만 담은 예고를 전투 시작부터 전달한다", async ({ page }) => {
  await startSimulator(page, { encounter: 22 });
  const panel = page.getByRole("status", { name: "부족의 독재자 상태" });
  await expect(page.getByRole("status", { name: "부족의 독재자 체력", exact: true })).toBeVisible();
  await expect(panel).toContainText("샷건");
  await expect(panel).not.toContainText("다음 행동");
  await expect(panel).not.toContainText("행동 없음");

  const intents = await page.evaluate(async (saveKey) => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const saved = localStorage.getItem(saveKey);
    if (!saved) throw new Error("Missing saved boss battle");
    const game = WebGame.restore_slot(JSON.parse(saved).current, "simulator");
    try {
      const state = JSON.parse(game.snapshot());
      return state.enemy_intents;
    } finally {
      game.free();
    }
  }, SIMULATOR_BATTLE_KEY);
  expect(intents.length).toBeGreaterThan(0);
  const expectedLabels: string[] = [];
  for (const intent of intents) {
    if (intent.type === "ability") {
      expect(intent).toEqual({ type: "ability", ability: expect.any(String), name: expect.any(String) });
      expectedLabels.push(intent.name);
    } else {
      expect([{ type: "move" }, { type: "wait" }]).toContainEqual(intent);
      expectedLabels.push(intent.type === "move" ? "행마" : "대기");
    }
  }

  const intentPanel = page.getByTestId("enemy-intent");
  await expect(intentPanel).toBeVisible();
  await expect(intentPanel.locator(".enemy-intent-name")).toHaveText(expectedLabels);

  const intentBox = await intentPanel.boundingBox();
  const boardBox = await page.locator(".board-frame").boundingBox();
  expect(intentBox).not.toBeNull();
  expect(boardBox).not.toBeNull();
  expect(intentBox!.x + intentBox!.width).toBeLessThanOrEqual(boardBox!.x);
});

test("일반·특수능력 전투에서 행동 예고가 첫 턴부터 표시되고 턴 내 유지 및 턴 종료 시 갱신된다", async ({ page }) => {
  await startSimulator(page, { encounter: 0 });
  const intentPanel = page.getByTestId("enemy-intent");
  await expect(intentPanel).toBeVisible();
  const initialItems = await intentPanel.locator(".enemy-intent-name").allTextContents();
  expect(initialItems.length).toBeGreaterThan(0);
  expect(initialItems).toContain("행마");

  await page.locator('.board [data-square="d1"]').click();
  await page.locator('.board [data-square="d2"]').click();
  await expect(page.locator('.board [data-square="d2"]')).toHaveAccessibleName(/백 퀸/);
  await expect(intentPanel.locator(".enemy-intent-name")).toHaveText(initialItems);

  // 턴 종료 후 적 턴이 끝나고 다음 플레이어 턴의 행동 예고가 정상 표시됨
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await expect(page.getByTestId("turn")).toContainText("나의 턴", { timeout: 15_000 });
  await expect(intentPanel).toBeVisible();
  expect(await intentPanel.locator(".enemy-intent-name").count()).toBeGreaterThan(0);

  // 설정 복귀 시 이전 전투 행동 예고가 남지 않음
  await page.getByRole("button", { name: "설정으로 돌아가기" }).click();
  await expect(intentPanel).toHaveCount(0);
});
