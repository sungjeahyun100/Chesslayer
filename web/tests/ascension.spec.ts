import { expect, test, type Page } from "@playwright/test";
import { enterMainHub } from "./helpers/uiRuns";

async function seedProfile(page: Page, pieces: string[], unlocked = true) {
  await page.goto("/");
  await page.evaluate(async ({ pieces, unlocked }) => {
    const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    try {
      const save = JSON.parse(profile.export_state());
      save.starting_position.slots.push(...pieces.map((piece, index) => ({
        cell: 48 + index, piece, royal: false,
      })));
      if (unlocked) save.max_ascension_unlocked = 3;
      localStorage.setItem("chesslayer.profile.v1", JSON.stringify(save));
    } finally {
      profile.free();
    }
  }, { pieces, unlocked });
  await page.reload();
  await enterMainHub(page);
  await page.locator(".hub-ascension summary").click();
}

function ascensionLevel(page: Page) {
  return page.getByRole("combobox", { name: "승천 단계" });
}

function startButton(page: Page) {
  return page.getByRole("button", { name: "1층 출정 시작", exact: true });
}

test("허브의 승천 단계는 이전 단계의 원정 완수로 해금한다", async ({ page }) => {
  await seedProfile(page, [], false);
  const level = ascensionLevel(page);
  await expect(level).toHaveValue("0");
  for (const value of [1, 2, 3]) {
    const option = level.locator(`option[value="${value}"]`);
    await expect(option).toBeDisabled();
    await expect(option).toContainText("이전 단계 완수 시 해금");
  }
});

test("승천 3단계도 강화 기물을 포함한 7기 편성으로 출정한다", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await seedProfile(page, ["tempest_pawn", ...Array(4).fill("pawn")]);
  await ascensionLevel(page).selectOption("3");
  await expect(page.getByText("전투 제한 시간 3분")).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
  await startButton(page).click();
  await page.locator('.map-node[data-kind="combat"]:enabled').first().click();
  await expect(page.getByRole("timer")).toBeVisible();
  const saved = await page.evaluate(() => JSON.parse(JSON.parse(localStorage.getItem("chesslayer.run.v2")!).run));
  expect(saved.current.battle.state.players).toHaveLength(7);
});

test("원정의 승천 전투 시간은 모달 정지·새로고침 유지·만료 패배를 처리한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.clock.install();
  await seedProfile(page, []);
  await ascensionLevel(page).selectOption("1");
  await startButton(page).click();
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

test("승리한 원정을 이어하면 승천 해금을 정산하고 저장한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await page.evaluate(async () => {
    const { default: init, WebGame, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    const game = WebGame.start_expedition(19, profile);
    const finalFloor = WebGame.start_expedition_debugger(JSON.stringify({ seed: 19, floor: 10 }));
    try {
      const save = JSON.parse(game.export_state());
      save.current.map = JSON.parse(finalFloor.export_state()).current.map;
      const nodes = save.current.map.nodes;
      const path: number[] = [];
      let node = nodes[0];
      while (node) {
        path.push(node.id);
        node = nodes[node.next[0]];
      }
      const final = path.at(-1);
      save.current.floor = 10;
      save.current.traversal = {
        ...save.current.traversal,
        path,
        completed: path,
        current_node: final,
        last_cleared_node: final,
        last_counted_node: final,
        cleared_stages: String(save.current.map.rows * 10),
        bosses_defeated: 10,
      };
      save.current.phase = { type: "victory" };
      localStorage.setItem("chesslayer.run.v2", JSON.stringify({ run: JSON.stringify(save) }));
    } finally {
      finalFloor.free();
      game.free();
      profile.free();
    }
  });
  await page.reload();
  await enterMainHub(page);
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(page.getByText("승천 1단계 해금!")).toBeVisible();
  await page.reload();
  await enterMainHub(page);
  await expect(page.getByLabel("최고 도달 층수")).toContainText("10층");
  await page.locator(".hub-ascension summary").click();
  await expect(ascensionLevel(page).locator('option[value="1"]')).toBeEnabled();
  await expect(ascensionLevel(page).locator('option[value="2"]')).toBeDisabled();
});
