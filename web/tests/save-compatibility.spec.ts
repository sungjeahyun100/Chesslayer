import { expect, test, type Page } from "@playwright/test";
import { enterMainHub, startExpeditionFromHub } from "./helpers/uiRuns";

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
    const { default: init, WebGame, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    const game = WebGame.start_expedition(19, profile);
    try { return JSON.parse(game.export_state()); }
    finally { game.free(); profile.free(); }
  });
}

async function startRun(page: Page) {
  await startExpeditionFromHub(page);
}

test("호환되지 않는 원정 원본과 계정 기록을 보존하면서 새 원정을 저장할 수 있다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  const campaign = await stateFor(page);
  campaign.header.schema_version = 3;
  campaign.header.game_mode = "avenger";
  const oldRun = JSON.stringify(campaign);
  const activeKey = "chesslayer.run.v2";
  const values = { ...account, [campaignKey]: "previous campaign",
    [endlessKey]: "previous endless run" };
  await writeStorage(page, { ...values, [activeKey]: oldRun });
  await page.reload();
  await enterMainHub(page);
  const status = page.locator(".save-notice");
  await expect(status).toContainText("저장 형식 버전이 현재 게임과 호환되지 않습니다");
  await expect(page.getByRole("button", { name: /원정 이어하기/ })).toHaveCount(0);
  await expectStorage(page, { ...values, [activeKey]: oldRun });

  await startRun(page);
  await expect(page.locator(".save-notice")).toHaveCount(0);
  await page.locator('.map-node:enabled[data-kind="combat"]').first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expect(page.locator(".save-notice")).toHaveCount(0);
  await expectStorage(page, values);
  const previousState = () => page.evaluate((key) =>
    JSON.parse(localStorage.getItem(key)!).preserved.state, activeKey);
  expect(await previousState()).toBe(oldRun);
  await page.reload();
  await enterMainHub(page);
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expectStorage(page, values);
  expect(await previousState()).toBe(oldRun);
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
  await enterMainHub(page);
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
  await enterMainHub(page);
  await expect(page.locator(".save-notice")).toContainText("저장 원본은 보존됩니다");
  await expect(page.locator(".save-notice")).toContainText(/버전|호환|999/);
  await expectStorage(page, { "chesslayer.profile.v1": mismatchRaw });

  await writeStorage(page, { "chesslayer.profile.v1": "{broken" });
  await page.reload();
  await enterMainHub(page);
  await expect(page.locator(".save-notice")).toContainText("저장 원본은 보존됩니다");
  await expectStorage(page, { "chesslayer.profile.v1": "{broken" });
});

test("기존 스키마 3 보유 기물을 획득 기록으로 이관한다", async ({ page }) => {
  await page.goto("/");
  const legacyProfile = {
    header: { schema_version: 3, game_version: "1.0.0" },
    revision: "50",
    inventory: { pieces: [
      { id: "1", piece: "pawn" }, { id: "2", piece: "pawn" }, { id: "3", piece: "pawn" },
    ] },
    applied_transactions: ["expedition:legacy"],
  };
  await writeStorage(page, { "chesslayer.profile.v1": JSON.stringify(legacyProfile) });
  await page.reload();
  await enterMainHub(page);
  await expect(page.locator(".save-notice")).toHaveCount(0);
  await page.getByRole("button", { name: "제작대", exact: true }).click();
  await page.getByRole("searchbox", { name: "기물 검색" }).fill("pawn");
  await expect(page.getByRole("region", { name: "선택 기물" })).toContainText("획득 3 / 3 · 해금");
  await page.getByRole("button", { name: "출정 보드", exact: true }).click();
  await startExpeditionFromHub(page);
  await page.getByRole("button", { name: "원정 포기", exact: true }).click();
  await page.getByRole("button", { name: "원정 포기 확정" }).click();
  await expect(page.getByRole("region", { name: /원정 정산/ })).toContainText("+20 C");
  const saved = await page.evaluate(() => JSON.parse(localStorage.getItem("chesslayer.profile.v1")!));
  expect(saved.header.schema_version).toBe(8);
  expect(saved.applied_transactions).toContain("expedition:legacy");
  expect(saved.discovery_counts.pawn).toBe(3);
});
