import { expect, test, type Page } from "@playwright/test";
import { ENDLESS_BEST_KEY } from "../src/endless";
import { PROGRESS_KEY } from "../src/progress";

const campaignKey = "chesslayer.run.v1";
const endlessKey = "chesslayer.endless.run.v1";
const account = {
  [PROGRESS_KEY]: JSON.stringify({ highest_floor: 4, unlocked_squads: ["guardian", "avenger"],
    final_unlocked: true, final_defeated: true, extraField: "keep" }),
  [ENDLESS_BEST_KEY]: JSON.stringify({ reachedStage: 48, clearedStages: 47, highestFloor: 4, runSeed: 18,
    squad: "복수귀 부대", achievedAt: "2026-01-01T00:00:00.000Z", bossesDefeated: 3 }),
};

async function writeStorage(page: Page, values: Record<string, string>) {
  await page.evaluate((entries) => {
    for (const [key, value] of Object.entries(entries)) localStorage.setItem(key, value);
  }, values);
}

async function expectStorage(page: Page, values: Record<string, string>) {
  expect(await page.evaluate((keys) =>
    Object.fromEntries(keys.map((key) => [key, localStorage.getItem(key)])), Object.keys(values))).toEqual(values);
}

async function stateFor(page: Page, format: "campaign" | "endless") {
  return page.evaluate(async (mode) => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const game = WebGame.start_game_mode("avenger", 19, 1, "{}", mode);
    try { return JSON.parse(game.export_state()); }
    finally { game.free(); }
  }, format);
}

async function startRun(page: Page, mode: "campaign" | "endless") {
  await page.getByRole("button", { name: mode === "campaign" ? "새 게임 시작" : "무한 원정 시작" }).click();
  await page.locator('button.character[data-squad-id="avenger"]').click();
  await page.getByRole("button", { name: "런 시작" }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
}

test("스키마 및 규칙 불일치는 각 슬롯에서 안내하고 새 원정으로 교체할 수 있다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  const campaign = await stateFor(page, "campaign");
  const endless = await stateFor(page, "endless");
  campaign.header.schema_version += 1;
  endless.header.ruleset_id = "other-rules";
  const values = { ...account, [campaignKey]: JSON.stringify({ run: JSON.stringify(campaign), developerRun: false }),
    [endlessKey]: JSON.stringify({ run: JSON.stringify(endless), developerRun: false }) };
  await writeStorage(page, values);
  await page.reload();
  const status = page.locator(".save-notice");
  await expect(status).toContainText("일반 원정 · 저장 형식 버전이 현재 게임과 호환되지 않습니다");
  await expect(status).toContainText("무한 원정 · 저장된 원정의 규칙이 현재 게임과 호환되지 않습니다");
  await expect(page.getByRole("button", { name: /원정 이어하기/ })).toHaveCount(0);
  await expectStorage(page, values);

  await startRun(page, "campaign");
  await expect(page.locator(".save-notice")).toHaveCount(0);
  await page.locator('.map-node:enabled[data-kind="combat"]').first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expect(page.locator(".save-notice")).toHaveCount(0);
  await expectStorage(page, { ...account, [endlessKey]: values[endlessKey] });
  await page.reload();
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expectStorage(page, { ...account, [endlessKey]: values[endlessKey] });
});

for (const [mode, key, otherKey] of [
  ["campaign", campaignKey, endlessKey],
  ["endless", endlessKey, campaignKey],
] as const) {
  test(`${mode} 저장 초기화의 쓰기가 실패해도 이전 저장·계정 진행도·최고 기록을 보존한다`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.goto("/");
    const state = await stateFor(page, mode);
    const other = await stateFor(page, mode === "campaign" ? "endless" : "campaign");
    const values = { ...account, [key]: JSON.stringify({ run: JSON.stringify(state), developerRun: false }),
      [otherKey]: JSON.stringify({ run: JSON.stringify(other), developerRun: false }) };
    await writeStorage(page, values);
    await page.reload();
    const resumeLabel = mode === "campaign" ? "저장된 원정 이어하기" : "무한 원정 이어하기";
    await expect(page.getByRole("button", { name: resumeLabel })).toBeVisible();
    await page.evaluate((slotKey) => {
      const target = window as unknown as { __saveWriteFailures?: number };
      target.__saveWriteFailures = 0;
      const set = Storage.prototype.setItem;
      Storage.prototype.setItem = function (name, value) {
        if (name === slotKey) {
          target.__saveWriteFailures = (target.__saveWriteFailures ?? 0) + 1;
          throw new DOMException("Test write failure", "QuotaExceededError");
        }
        set.call(this, name, value);
      };
    }, key);

    await startRun(page, mode);
    await expect.poll(() => page.evaluate(() => (window as unknown as { __saveWriteFailures?: number }).__saveWriteFailures ?? 0)).toBeGreaterThan(0);
    await expect(page.locator(".save-notice")).toHaveCount(0);
    await page.locator('.map-node:enabled[data-kind="combat"]').first().click();
    await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
    await expect(page.locator(".save-notice")).toHaveCount(0);
    await expectStorage(page, values);
  });
}

test("메뉴 확인 뒤 손상된 저장도 이어하기에서 다시 검사한다", async ({ page }) => {
  await page.goto("/");
  await writeStorage(page, { ...account, [campaignKey]: JSON.stringify(await stateFor(page, "campaign")) });
  await page.reload();
  const resume = page.getByRole("button", { name: "저장된 원정 이어하기" });
  await expect(resume).toBeVisible();
  const values = { ...account, [campaignKey]: "{broken" };
  await writeStorage(page, values);
  await resume.click();
  await expect(page.locator(".save-notice")).toContainText("저장 데이터가 손상되었을 수 있습니다");
  await expect(resume).toHaveCount(0);
  await expectStorage(page, values);
});
