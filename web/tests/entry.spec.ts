import { expect, test } from "@playwright/test";
import { enterMainHub } from "./helpers/uiRuns";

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
  await expect(hub.getByRole("heading", { name: "출정 진형" })).toBeVisible();

  await page.reload();
  await guest.click();
  await expect(hub).toBeVisible();
  await expect(notice).toHaveCount(0);

  await hub.getByRole("button", { name: "설정" }).click();
  await hub.getByRole("button", { name: "타이틀 화면으로 돌아가기" }).click();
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

test("손상된 준비 진형 원본을 보존하고 기본 진형으로 출정할 수 있다", async ({ page }) => {
  await page.goto("/");
  const profileKey = "chesslayer.profile.v1";
  const original = await page.evaluate(async (key) => {
    const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    const saved = JSON.parse(profile.export_state());
    profile.free();
    saved.starting_position.slots = [];
    const raw = JSON.stringify(saved);
    localStorage.setItem(key, raw);
    return raw;
  }, profileKey);
  await page.reload();
  await enterMainHub(page);
  await expect(page.getByText("저장 원본은 보존됩니다.", { exact: false })).toBeVisible();
  await expect(page.getByRole("button", { name: "d1 퀸" })).toBeVisible();
  await expect(page.getByRole("button", { name: "e1 킹 로얄" })).toBeVisible();
  await page.getByRole("button", { name: "1층 출정 시작", exact: true }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
  expect(await page.evaluate(key => localStorage.getItem(key), profileKey)).toBe(original);
});

test("로비 뽑기 잔액 부족과 설정에서 시뮬레이터 연결을 확인한다", async ({ page }) => {
  await page.goto("/");
  await enterMainHub(page);
  await page.getByRole("button", { name: "로비 뽑기로 이동" }).click();
  await expect(page.getByRole("button", { name: "뽑기 머신 · 80 C" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "기물 뽑기 · 80 C" })).toBeDisabled();
  await expect(page.getByText("뽑기에 필요한 C가 부족합니다.")).toBeVisible();
  await page.getByRole("button", { name: "설정", exact: true }).click();
  await page.getByRole("link", { name: /시뮬레이터/ }).click();
  await expect(page).toHaveURL(/\/battle-simulator\.html$/);
  await expect(page.getByRole("button", { name: "전투 시작" })).toBeVisible();
});
