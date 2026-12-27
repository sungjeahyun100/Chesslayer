import { expect, test, type Page } from "@playwright/test";
import { enterMainHub, openDungeonSelect } from "./helpers/uiRuns";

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

function basicEntrances(page: Page) {
  return page.locator('section[aria-label="기본 던전"]').getByRole("button", { name: /입장/ }).all();
}

function chronicleCard(page: Page) {
  return page.locator(".dungeon-card.is-chronicle");
}

function chronicleEntrance(page: Page) {
  return chronicleCard(page).getByRole("button", { name: /입장/ });
}

test("잠긴 승천 단계마다 이전 크로니클 클리어 조건을 표시하고 크로니클 카드에만 노출한다", async ({ page }) => {
  await seedProfile(page, [], false);
  await expect(page.locator('section[aria-label="기본 던전"] .dungeon-ascension')).toHaveCount(0);
  const card = chronicleCard(page);
  await expect(card.locator(".dungeon-ascension")).toBeVisible();
  await expect(card.getByRole("radio", { name: "승천 0단계", exact: true })).toBeChecked();
  for (const level of [1, 2, 3]) {
    await expect(card.getByRole("radio", { name: new RegExp(`승천 ${level}단계 · 잠김`) })).toBeDisabled();
    await expect(card.getByText(`승천 ${level - 1}단계 크로니클 클리어 시 해금`, { exact: true })).toBeVisible();
  }
});

test("승천 2단계는 7기 편성으로 크로니클만 막고 기본 던전은 입장 가능하다", async ({ page }) => {
  await seedProfile(page, Array(5).fill("pawn"));
  const card = chronicleCard(page);
  await card.getByRole("radio", { name: "승천 1단계" }).check();
  await expect(chronicleEntrance(page)).toBeEnabled();
  for (const button of await basicEntrances(page)) await expect(button).toBeEnabled();

  await card.getByRole("radio", { name: "승천 2단계" }).check();
  await expect(card.getByRole("list", { name: "적용되는 승천 제약" }).getByRole("listitem")).toHaveCount(2);
  await expect(card.getByText("시작 기물은 로얄 포함 최대 6기입니다. 현재 7기입니다.")).toBeVisible();
  for (const button of await basicEntrances(page)) await expect(button).toBeEnabled();
  await chronicleEntrance(page).click();
  await expect(page.getByRole("alert")).toContainText("현재 7기입니다.");
  expect(await page.evaluate(() => localStorage.getItem("chesslayer.run.v2"))).toBeNull();

  // 기본 던전은 승천 2단계 선택 상태에서도 제한 없이 입장되고 타이머가 없다.
  await openDungeonSelect(page);
  await card.getByRole("radio", { name: "승천 2단계" }).check();
  await page.getByRole("button", { name: /오프닝 입장/ }).click();
  await page.locator('.map-node[data-kind="combat"]:enabled').first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expect(page.getByRole("timer")).toHaveCount(0);
});

test("승천 3단계는 강화 기물 이름을 표시하고 크로니클 입장만 막는다", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await seedProfile(page, ["tempest_pawn"]);
  const card = chronicleCard(page);
  await card.getByRole("radio", { name: "승천 2단계" }).check();
  await expect(chronicleEntrance(page)).toBeEnabled();
  for (const button of await basicEntrances(page)) await expect(button).toBeEnabled();

  await card.getByRole("radio", { name: "승천 3단계" }).check();
  await expect(card.getByRole("list", { name: "적용되는 승천 제약" }).getByRole("listitem")).toHaveCount(3);
  await expect(card.getByText(/강화된 시작 기물을 편성에서 빼세요/)).toContainText("템페스트 폰");
  for (const button of await basicEntrances(page)) await expect(button).toBeEnabled();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
  await chronicleEntrance(page).click();
  await expect(page.getByRole("alert")).toContainText("템페스트 폰");
  await expect(page.getByRole("alert")).toBeInViewport();
  await expect(page.locator(".hub-board-frame .board")).toBeInViewport();
  await expect(page.locator(".hub-board-frame .board")).toHaveCSS("outline-style", "solid");
  expect(await page.evaluate(() => localStorage.getItem("chesslayer.run.v2"))).toBeNull();
});

test("승천 전투 시간은 크로니클에서 동작하고 모달 정지·새로고침 유지·만료 패배를 처리한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.clock.install();
  await seedProfile(page, []);
  await chronicleCard(page).getByRole("radio", { name: "승천 1단계" }).check();
  await chronicleEntrance(page).click();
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
  await enterMainHub(page);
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
  await enterMainHub(page);
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(page.getByText("승천 1단계 해금!")).toBeVisible();
  await page.reload();
  await openDungeonSelect(page);
  await expect(page.getByRole("radio", { name: "승천 1단계", exact: true })).toBeEnabled();
  await expect(page.getByRole("radio", { name: /승천 2단계 · 잠김/ })).toBeDisabled();
});
