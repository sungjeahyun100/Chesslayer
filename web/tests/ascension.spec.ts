import { expect, test, type Page } from "@playwright/test";
import { openDungeonSelect } from "./helpers/uiRuns";

async function seedProfile(page: Page, pieces: string[], developer = true) {
  await page.goto("/");
  await page.evaluate(async ({ pieces, developer }) => {
    const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    try {
      const save = JSON.parse(profile.export_state());
      save.starting_position.slots.push(...pieces.map((piece, index) => ({
        cell: 48 + index, piece, owned_piece_id: null, royal: false,
      })));
      localStorage.setItem("chesslayer.profile.v1", JSON.stringify(save));
      localStorage.setItem("chesslayer.developer_mode.v1", String(developer));
    } finally {
      profile.free();
    }
  }, { pieces, developer });
  await page.reload();
  await openDungeonSelect(page);
}

function entrances(page: Page) {
  return page.locator(".dungeon-select-screen").getByRole("button", { name: /입장/ }).all();
}

test("잠긴 승천 단계마다 이전 크로니클 클리어 조건을 표시한다", async ({ page }) => {
  await seedProfile(page, [], false);
  await expect(page.getByRole("radio", { name: "승천 0단계", exact: true })).toBeChecked();
  for (const level of [1, 2, 3]) {
    await expect(page.getByRole("radio", { name: new RegExp(`승천 ${level}단계 · 잠김`) })).toBeDisabled();
    await expect(page.getByText(`승천 ${level - 1}단계 크로니클 클리어 시 해금`, { exact: true })).toBeVisible();
  }
});

test("승천 2단계는 7기 편성으로 기본 던전과 크로니클에 입장할 수 없다", async ({ page }) => {
  await seedProfile(page, Array(5).fill("pawn"));
  await page.getByRole("radio", { name: "승천 1단계" }).check();
  for (const button of await entrances(page)) await expect(button).toBeEnabled();

  await page.getByRole("radio", { name: "승천 2단계" }).check();
  await expect(page.getByRole("list", { name: "적용되는 승천 제약" }).getByRole("listitem")).toHaveCount(2);
  await expect(page.getByText("시작 기물은 로얄 포함 최대 6기입니다. 현재 7기입니다.")).toBeVisible();
  for (const button of await entrances(page)) await expect(button).toBeDisabled();
});

test("승천 3단계는 강화 기물 이름을 표시하고 모든 입장을 막는다", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await seedProfile(page, ["tempest_pawn"]);
  await page.getByRole("radio", { name: "승천 2단계" }).check();
  for (const button of await entrances(page)) await expect(button).toBeEnabled();

  await page.getByRole("radio", { name: "승천 3단계" }).check();
  await expect(page.getByRole("list", { name: "적용되는 승천 제약" }).getByRole("listitem")).toHaveCount(3);
  await expect(page.getByText(/강화된 시작 기물을 편성에서 빼세요/)).toContainText("템페스트 폰");
  for (const button of await entrances(page)) await expect(button).toBeDisabled();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
});

test("승천 전투 시간은 모달에서 정지하고 새로고침 뒤에도 이어지며 만료 시 패배한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.clock.install();
  await seedProfile(page, []);
  await page.getByRole("radio", { name: "승천 1단계" }).check();
  await page.getByRole("button", { name: /오프닝 입장/ }).click();
  await page.locator('.map-node[data-kind="combat"]:enabled').first().click();
  const clock = page.getByRole("timer");
  await expect(clock).toHaveText("03:00");
  await page.clock.runFor(3_100);
  await expect(clock).toHaveText(/02:5[67]/);

  await page.getByRole("button", { name: "원정 현황" }).click();
  const status = page.getByRole("dialog", { name: "원정 현황" });
  await expect(status).toBeVisible();
  const paused = await clock.textContent();
  await page.clock.fastForward(10_000);
  await expect(clock).toHaveText(paused!);
  await status.getByRole("button", { name: "원정 현황 닫기" }).click();
  await page.clock.runFor(2_100);
  await expect(clock).toHaveText(/02:5[34]/);

  await page.reload();
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(clock).toHaveText(/02:5[234]/);
  await page.clock.fastForward(150_000);
  await expect(clock.locator("..")).toHaveAttribute("data-warning", "true");
  await page.clock.fastForward(31_000);
  await expect(page.getByRole("heading", { name: "전투 시간 제한(3분)을 초과했습니다." })).toBeVisible();
  await expect(page.locator('main[data-phase="defeat"]')).toBeVisible();
  await expect(clock).toHaveCount(0);
});

test("승리한 크로니클을 이어하면 승천 해금을 정산하고 저장한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const game = WebGame.start_chronicle(19);
    try {
      const save = JSON.parse(game.export_state());
      save.current.phase = { type: "victory" };
      localStorage.setItem("chesslayer.run.v2", JSON.stringify({ run: JSON.stringify(save) }));
    } finally {
      game.free();
    }
  });
  await page.reload();
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(page.getByText("승천 1단계 해금!")).toBeVisible();
  await page.reload();
  await openDungeonSelect(page);
  await expect(page.getByRole("radio", { name: "승천 1단계", exact: true })).toBeEnabled();
  await expect(page.getByRole("radio", { name: /승천 2단계 · 잠김/ })).toBeDisabled();
});
