import { expect, test } from "@playwright/test";
import { enterMainHub, openDungeonSelect } from "./helpers/uiRuns";

test("게스트 로그인 한 번으로 진입하고 베타 안내는 탭 세션당 한 번 자동으로 닫힌다", async ({ page }) => {
  await page.clock.install({ time: new Date("2026-01-01T00:00:00Z") });
  await page.clock.pauseAt(new Date("2026-01-01T00:01:00Z"));
  await page.goto("/");
  const guest = page.getByRole("button", { name: "게스트 로그인" });
  const notice = page.getByRole("main", { name: "베타 안내" });
  const hub = page.getByRole("main", { name: "메인 허브" });
  await expect(page.getByRole("heading", { name: "CHESSLAYER" })).toBeVisible();
  await expect(page.getByRole("checkbox")).toHaveCount(0);
  await guest.click();
  await expect(notice).toBeVisible();
  await page.clock.fastForward(1500);
  await expect(notice).toBeVisible();
  await page.clock.fastForward(500);
  await expect(hub.getByRole("heading", { name: "부대 편성" })).toBeVisible();

  await page.reload();
  await guest.click();
  await expect(hub).toBeVisible();
  await expect(notice).toHaveCount(0);

  await hub.getByRole("button", { name: "설정" }).click();
  await hub.getByRole("menuitem", { name: /타이틀 화면으로 돌아가기/ }).click();
  const login = page.getByRole("main", { name: "로그인" });
  await expect(login.getByRole("link", { name: "이용약관" })).toBeVisible();
  await expect(login.getByRole("link", { name: "개인정보처리방침" })).toBeVisible();
  await guest.click();
  await expect(hub).toBeVisible();
  await expect(notice).toHaveCount(0);
});

test("모바일 로그인 화면에서 이용약관과 개인정보처리방침을 새 탭으로 읽을 수 있다", async ({ page, context }) => {
  const mobile = { width: 390, height: 844 };
  await page.setViewportSize(mobile);
  await page.goto("/");
  const login = page.getByRole("main", { name: "로그인" });
  await expect(login).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(mobile.width);

  for (const [name, href] of [["이용약관", "/terms.html"], ["개인정보처리방침", "/privacy.html"]]) {
    const link = login.getByRole("link", { name, exact: true });
    await expect(link).toBeVisible();
    await expect(link).toHaveAttribute("href", href);
    await expect(link).toHaveAttribute("target", "_blank");
    await expect(link).toHaveAttribute("rel", "noopener noreferrer");
    const newTab = context.waitForEvent("page");
    await link.click();
    const tab = await newTab;
    await tab.setViewportSize(mobile);
    await expect(tab.getByRole("heading", { level: 1, name })).toBeVisible();
    await expect(tab.getByRole("link", { name: "게임으로 돌아가기" })).toHaveAttribute("href", "/");
    expect(await tab.evaluate(() => document.documentElement.scrollWidth)).toBe(mobile.width);
    await tab.close();
  }
});

test("빈 시작 진형은 두 출발을 모두 막고 WASM이 거부한 진형도 보드에서 안내한다", async ({ page }) => {
  await page.goto("/");
  const profileKey = "chesslayer.profile.v1";
  const original = await page.evaluate(async (key) => {
    const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    try {
      const saved = JSON.parse(profile.export_state());
      saved.starting_position = { slots: [], developer_modified: true };
      localStorage.setItem(key, JSON.stringify(saved));
      return JSON.stringify(saved);
    } finally {
      profile.free();
    }
  }, profileKey);
  await page.reload();
  const board = page.locator(".hub-board-frame .board");
  for (const entrance of ["오프닝 입장", "크로니클 입장"]) {
    await openDungeonSelect(page);
    await page.getByRole("button", { name: new RegExp(entrance) }).click();
    await expect(page.getByRole("alert")).toContainText("비어 있습니다");
    await expect(board).toHaveCSS("outline-style", "solid");
    await expect(page.locator(".hub-board-square.has-living")).toHaveCount(0);
    await page.getByRole("button", { name: "닫기" }).click();
    await expect(board).toHaveCSS("outline-style", "none");
  }
  expect(await page.evaluate(key => localStorage.getItem(key), profileKey)).toBe(original);
  await page.evaluate(key => {
    const saved = JSON.parse(localStorage.getItem(key)!);
    saved.starting_position.slots.push({ cell: 59, piece: "queen", owned_piece_id: null, royal: false });
    localStorage.setItem(key, JSON.stringify(saved));
  }, profileKey);
  await page.reload();
  await openDungeonSelect(page);
  await page.getByRole("button", { name: /오프닝 입장/ }).click();
  await expect(page.getByRole("alert")).toContainText("로얄");
  await expect(board).toHaveCSS("outline-style", "solid");
  expect(await page.evaluate(() => localStorage.getItem("chesslayer.run.v2"))).toBeNull();
});

test("허브에서 인벤토리의 미배치 기물을 키보드로 다시 배치할 수 있다", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");
  await enterMainHub(page);
  await page.locator('.hub-board-square[data-square="d1"]').click();
  await page.getByRole("button", { name: "배치 해제" }).click();
  const dock = page.getByRole("region", { name: "미배치 기물" });
  await dock.getByRole("button", { name: /퀸/ }).press("Enter");
  const cell = page.locator('.hub-board-square[data-square="c1"]');
  await cell.press("Enter");
  await page.getByRole("button", { name: "합류 확정" }).click();
  await expect(cell).toHaveAttribute("aria-label", /퀸/);
  await expect(dock).toHaveCount(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
});
