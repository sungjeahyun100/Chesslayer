import { expect, test } from "@playwright/test";
import { enterMainHub } from "./helpers/uiRuns";

test("codex 3-part layout, filters, locked state, tier toggle, and interactive origin", async ({ page }) => {
  await page.goto("/");
  await enterMainHub(page);
  await page.getByRole("button", { name: /^도감/ }).click();

  const codex = page.locator(".codex-shell");
  await expect(codex).toBeVisible();
  await expect(codex.getByRole("heading", { name: "전술 도감" })).toBeVisible();
  await expect(codex.getByTestId("codex-collection-rate")).toContainText(/수집 \d+\/\d+/);

  // Category tabs
  const tabs = codex.getByRole("navigation", { name: "도감 종류" });
  await expect(tabs.getByRole("button", { name: "기물" })).toHaveAttribute("aria-pressed", "true");
  await expect(tabs.getByRole("button", { name: "특수능력" })).toBeVisible();
  await expect(tabs.getByRole("button", { name: "상태이상" })).toBeVisible();

  // Left rail has locked items with ??? / 미발견
  const list = codex.getByRole("navigation", { name: "기물 선택" });
  const lockedItem = list.locator('.codex-rail-item[data-unlocked="false"]').first();
  await expect(lockedItem).toBeVisible();
  await expect(lockedItem).toContainText("???");
  await expect(lockedItem).toContainText("미발견");

  // Selecting locked piece shows silhouette and unlock condition only (no movement or abilities)
  await lockedItem.click();
  await expect(codex.locator(".inspection-hero-piece.is-locked-silhouette")).toBeVisible();
  await expect(codex.locator(".inspection-identity h2")).toHaveText("???");
  await expect(codex.getByRole("heading", { name: "해금 · 조우 조건" })).toBeVisible();
  await expect(codex.getByRole("heading", { name: "행마법" })).toHaveCount(0);
  await expect(codex.getByRole("heading", { name: "특수능력" })).toHaveCount(0);

  // Select unlocked Knight and test interactive origin on 8x8 board
  await list.locator(".codex-rail-item", { hasText: /^나이트/ }).first().click();
  await expect(codex.getByTestId("codex-number")).toHaveText(/^No\.\d+/);
  await expect(codex.getByRole("heading", { name: "행마법" })).toBeVisible();
  await expect(codex.getByRole("heading", { name: "연계 · 해금" })).toBeVisible();
  await expect(codex).not.toContainText("전술 팁");

  // Knight at D4 has 8 moves; clicking A1 moves origin to A1 and shrinks to 2 moves
  await expect(codex.locator(".legend-origin")).toHaveText("기준 D4");
  await expect(codex.locator('.inspection-mini-board [data-move-kind="both"]')).toHaveCount(8);
  await codex.locator('.inspection-mini-board .square[data-square="a1"]').click();
  await expect(codex.locator(".legend-origin")).toHaveText("기준 A1");
  await expect(codex.locator('.inspection-mini-board [data-move-kind="both"]')).toHaveCount(2);
  await codex.getByRole("button", { name: "D4 초기화" }).click();
  await expect(codex.locator(".legend-origin")).toHaveText("기준 D4");

  // Select Queen and test 기본 ↔ 강화 toggle (click + Tab key)
  await list.locator(".codex-rail-item", { hasText: /^퀸/ }).first().click();
  const initialName = await codex.locator(".inspection-identity h2").innerText();
  expect(initialName).toBe("퀸");
  const tierToggle = codex.getByTestId("codex-tier-toggle");
  await expect(tierToggle).toBeVisible();
  await tierToggle.click();
  const upgradedName = await codex.locator(".inspection-identity h2").innerText();
  expect(upgradedName).not.toBe("퀸");

  // Tab key toggles back to base
  await page.keyboard.press("Tab");
  await expect(codex.locator(".inspection-identity h2")).toHaveText("퀸");

  // Filters: Enemy filter shows enemy pieces only; search works
  const factionFilter = codex.getByRole("group", { name: "진영 필터" });
  await factionFilter.getByRole("button", { name: "적군" }).click();
  await expect(list.locator(".codex-rail-item", { hasText: /^퀸/ })).toHaveCount(0);
  await factionFilter.getByRole("button", { name: "전체" }).click();

  await codex.getByRole("searchbox", { name: "기물 찾기" }).fill("폰");
  await expect(list.locator(".codex-rail-item", { hasText: "폰" }).first()).toBeVisible();
  await codex.getByRole("searchbox", { name: "기물 찾기" }).fill("");

  // ArrowUp / ArrowDown navigates list
  const firstRailItem = list.locator(".codex-rail-item").first();
  await firstRailItem.click();
  await expect(firstRailItem).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("ArrowDown");
  await expect(list.locator(".codex-rail-item").nth(1)).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("ArrowUp");
  await expect(firstRailItem).toHaveAttribute("aria-pressed", "true");

  // Clicking empty background does NOT close Codex
  await codex.locator(".codex-stage-wrap").click({ position: { x: 12, y: 12 } });
  await expect(codex).toBeVisible();

  // ESC closes Codex
  await page.keyboard.press("Escape");
  await expect(codex).toHaveCount(0);
  await expect(page.locator(".main-hub-screen")).toBeVisible();
});

test("codex developer mode unlocks all entries, ability badges/keywords, lore, and abilities tab", async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem("chesslayer.developer_mode.v1", "true");
  });
  await page.goto("/");
  await enterMainHub(page);
  await page.getByRole("button", { name: /^도감/ }).click();

  const codex = page.locator(".codex-shell");
  const list = codex.getByRole("navigation", { name: "기물 선택" });

  // Killer Queen should be unlocked in developer mode and show status badges + keyword chips + lore
  await codex.getByRole("searchbox", { name: "기물 찾기" }).fill("킬러 퀸");
  await list.getByRole("button", { name: /킬러 퀸/ }).click();
  await expect(codex.locator(".inspection-identity h2")).toHaveText("킬러 퀸");
  await expect(codex.locator(".codex-status-badge.inflict").first()).toContainText("부여:");
  await expect(codex.locator(".codex-keyword-chip").first()).toBeVisible();

  // Collapsible lore disclosure
  const lore = codex.locator(".codex-lore-disclosure");
  if ((await lore.count()) > 0) {
    await lore.locator("summary").click();
    await expect(lore).toHaveAttribute("open", "");
  }

  // Shooting piece shows shooting board tab inside codex
  await codex.getByRole("searchbox", { name: "기물 찾기" }).fill("소총수");
  await list.getByRole("button", { name: /소총수/ }).click();
  await codex.getByRole("tab", { name: "사격 범위" }).click();
  await expect(codex.locator(".inspection-mini-board.is-shooting .shot-chance").first()).toHaveText(/\d+%/);

  // Switch to 특수능력 tab and verify ability listing & owner jump
  await codex.getByRole("navigation", { name: "도감 종류" }).getByRole("button", { name: "특수능력" }).click();
  const abilityList = codex.getByRole("navigation", { name: "특수능력 선택" });
  await expect(abilityList.getByRole("button").first()).toBeVisible();
  await abilityList.getByRole("button", { name: /제1의 폭탄/ }).click();
  await expect(codex.locator(".codex-subtab-detail h2")).toHaveText("제1의 폭탄");
});

test("codex layout fits cleanly at desktop and mobile viewports without horizontal overflow", async ({ page }) => {
  await page.goto("/");
  await enterMainHub(page);
  await page.getByRole("button", { name: /^도감/ }).click();

  const codex = page.locator(".codex-shell");
  await expect(codex).toBeVisible();

  for (const viewport of [
    { width: 1440, height: 900 },
    { width: 390, height: 844 },
  ]) {
    await page.setViewportSize(viewport);
    const overflow = await codex.evaluate((el) => ({
      docOverflow: document.documentElement.scrollWidth > document.documentElement.clientWidth,
      codexOverflow: el.scrollWidth > el.clientWidth,
    }));
    expect(overflow).toEqual({ docOverflow: false, codexOverflow: false });
  }
});
