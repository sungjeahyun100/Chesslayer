import { expect, test } from "@playwright/test";
import { startSimulator } from "./helpers/uiRuns";

test("최종 보스는 HP·탄약과 행동 유형만 담은 예고를 전투 시작부터 전달한다", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "새 게임 시작" }).click();
  await page.getByRole("button", { name: "개발자 모드 켜기" }).click();
  await page.locator('button.character[data-squad-id="avenger"]').click();
  await page.locator("button.final-destination").click();
  await page.getByRole("button", { name: "런 시작" }).click();
  await expect(page.locator("main")).toHaveAttribute("data-phase", "map");
  await page.locator('.map-node[data-kind="boss"]').click();
  await expect(page.locator("main")).toHaveAttribute("data-phase", "combat");
  const panel = page.getByRole("status", { name: "부족의 독재자 상태" });
  await expect(page.getByRole("status", { name: "부족의 독재자 체력", exact: true })).toBeVisible();
  await expect(panel).toContainText("샷건");
  await expect(panel).not.toContainText("다음 행동");
  await expect(panel).not.toContainText("행동 없음");

  const { intents, plan, plans } = await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const saved = localStorage.getItem("chesslayer.run.v1");
    if (!saved) throw new Error("Missing saved boss battle");
    const game = WebGame.restore(saved);
    try {
      const state = JSON.parse(game.snapshot());
      return { intents: state.enemy_intents, plan: state.boss.plan, plans: state.boss.plans };
    } finally {
      game.free();
    }
  });
  expect(intents.length).toBeGreaterThan(0);
  expect(plan).toBeNull();
  expect(plans).toEqual([]);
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

  // 카드 선택 및 사용 시 같은 플레이어 턴 동안 기존 행동 예고 유지
  const playableCard = page.locator(".hand .playing-card:not(:disabled)").first();
  await playableCard.click();
  const targetSquare = page.locator(".board .square.targetable").first();
  if (await targetSquare.count()) {
    await targetSquare.click();
  } else {
    await page.keyboard.press("Escape");
  }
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
