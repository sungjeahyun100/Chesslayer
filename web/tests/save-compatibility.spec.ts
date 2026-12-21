import { expect, test, type Page } from "@playwright/test";
import { startDungeonFromTitle } from "./helpers/uiRuns";

const campaignKey = "chesslayer.run.v1";
const endlessKey = "chesslayer.endless.run.v1";
const account = {
  ["chesslayer.progress.v1"]: JSON.stringify({ highest_floor: 4, unlocked_squads: ["guardian", "avenger"],
    final_unlocked: true, final_defeated: true, extraField: "keep" }),
  ["chesslayer.endless.best.v1"]: JSON.stringify({ reachedStage: 48, clearedStages: 47, highestFloor: 4, runSeed: 18,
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

async function stateFor(page: Page) {
  return page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const game = new WebGame(19);
    try { return JSON.parse(game.export_state()); }
    finally { game.free(); }
  });
}

async function startRun(page: Page) {
  await startDungeonFromTitle(page, "오프닝");
}

test("스키마 및 규칙 불일치는 각 슬롯에서 안내하고 새 원정으로 교체할 수 있다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  const campaign = await stateFor(page);
  campaign.header.schema_version = 3;
  campaign.header.game_mode = "avenger";
  const values = { ...account, [campaignKey]: JSON.stringify(campaign),
    [endlessKey]: "previous endless run" };
  await writeStorage(page, values);
  await page.reload();
  const status = page.locator(".save-notice");
  await expect(status).toContainText("저장 형식 버전이 현재 게임과 호환되지 않습니다");
  await expect(page.getByRole("button", { name: /원정 이어하기/ })).toHaveCount(0);
  await expectStorage(page, values);

  await startRun(page);
  await expect(page.locator(".save-notice")).toHaveCount(0);
  await page.locator('.map-node:enabled[data-kind="combat"]').first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expect(page.locator(".save-notice")).toHaveCount(0);
  await expectStorage(page, values);
  await page.reload();
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expectStorage(page, values);
});

test("새 원정 저장 실패 시 이전 원정과 계정 기록을 보존한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  const values = { ...account, [campaignKey]: "previous run", [endlessKey]: "previous endless run" };
  await writeStorage(page, values);
  await page.evaluate(() => {
    const set = Storage.prototype.setItem;
    Storage.prototype.setItem = function (key, value) {
      if (key === "chesslayer.run.v2") throw new DOMException("Test write failure", "QuotaExceededError");
      set.call(this, key, value);
    };
  });
  await startRun(page);
  await page.getByRole("button", { name: "원정 현황" }).click();
  await page.getByRole("button", { name: "원정 현황 닫기" }).click();
  await expectStorage(page, values);
});

test("메뉴 확인 뒤 손상된 저장도 이어하기에서 다시 검사한다", async ({ page }) => {
  await page.goto("/");
  await writeStorage(page, { ...account, [campaignKey]: JSON.stringify(await stateFor(page)) });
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

test("영구 프로필 스키마 불일치 및 손상 시 안내를 표시하고 원본을 덮어쓰지 않는다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  const validProfile = await page.evaluate(async () => {
    const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    try {
      return JSON.parse(profile.export_state());
    } finally {
      profile.free();
    }
  });
  validProfile.header.schema_version = 999;
  const mismatchRaw = JSON.stringify(validProfile);

  await writeStorage(page, { "chesslayer.profile.v1": mismatchRaw });
  await page.reload();
  await page.getByRole("button", { name: /메인 허브 입장/ }).click();
  await expect(page.locator(".main-hub-screen")).toBeVisible();
  await expect(page.locator(".save-notice")).toContainText("저장 원본은 보존됩니다");
  await expect(page.locator(".save-notice")).toContainText(/버전|호환|999/);
  await expectStorage(page, { "chesslayer.profile.v1": mismatchRaw });

  await writeStorage(page, { "chesslayer.profile.v1": "{broken" });
  await page.reload();
  await page.getByRole("button", { name: /메인 허브 입장/ }).click();
  await expect(page.locator(".main-hub-screen")).toBeVisible();
  await expect(page.locator(".save-notice")).toContainText("저장 원본은 보존됩니다");
  await expectStorage(page, { "chesslayer.profile.v1": "{broken" });
});

test("기존 스키마 3 영구 프로필은 안내 없이 복원되고 개발자 시작 진영 편집을 저장한다", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  const legacyProfile = await page.evaluate(async () => {
    const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    try {
      const parsed = JSON.parse(profile.export_state());
      parsed.header.schema_version = 3;
      delete parsed.starting_position.developer_modified;
      return parsed;
    } finally {
      profile.free();
    }
  });
  await writeStorage(page, { "chesslayer.profile.v1": JSON.stringify(legacyProfile) });
  await page.reload();
  await page.getByRole("button", { name: /메인 허브 입장/ }).click();
  await expect(page.locator(".main-hub-screen")).toBeVisible();
  await expect(page.locator(".save-notice")).toHaveCount(0);

  await page.getByRole("button", { name: "설정" }).click();
  await page.getByRole("menuitemcheckbox", { name: /개발자 모드/ }).click();
  await page.keyboard.press("Escape");

  const d1 = page.locator('.hub-board-square[data-square="d1"]');
  await expect(d1).toHaveAttribute("aria-label", /퀸/);
  await d1.click({ modifiers: ["Shift"] });
  await expect(d1).toHaveAttribute("aria-label", /빈 칸/);
  await expect(page.locator(".hub-side-menu")).toContainText("보유 1기");
  await expect(page.locator(".save-notice")).toHaveCount(0);
  const saved = await page.evaluate(() =>
    JSON.parse(localStorage.getItem("chesslayer.profile.v1") ?? "null"),
  );
  expect(saved?.header?.schema_version).toBe(5);
});
