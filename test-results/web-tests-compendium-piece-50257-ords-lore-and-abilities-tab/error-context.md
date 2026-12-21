# Instructions

- Following Playwright test failed.
- Explain why, be concise, respect Playwright best practices.
- Provide a snippet of code with the fix, if possible.

# Test info

- Name: web/tests/compendium-pieces.spec.ts >> codex developer mode unlocks all entries, ability badges/keywords, lore, and abilities tab
- Location: web/tests/compendium-pieces.spec.ts:94:1

# Error details

```
Error: page.goto: Protocol error (Page.navigate): Cannot navigate to invalid URL
Call log:
  - navigating to "/", waiting until "load"

```

# Test source

```ts
  1   | import { expect, test } from "@playwright/test";
  2   | import { enterMainHub } from "./helpers/uiRuns";
  3   | 
  4   | test("codex 3-part layout, filters, locked state, tier toggle, and interactive origin", async ({ page }) => {
  5   |   await page.goto("/");
  6   |   await enterMainHub(page);
  7   |   await page.getByRole("button", { name: /^도감/ }).click();
  8   | 
  9   |   const codex = page.locator(".codex-shell");
  10  |   await expect(codex).toBeVisible();
  11  |   await expect(codex.getByRole("heading", { name: "전술 도감" })).toBeVisible();
  12  |   await expect(codex.getByTestId("codex-collection-rate")).toContainText(/수집 \d+\/\d+/);
  13  | 
  14  |   // Category tabs
  15  |   const tabs = codex.getByRole("navigation", { name: "도감 종류" });
  16  |   await expect(tabs.getByRole("button", { name: "기물" })).toHaveAttribute("aria-pressed", "true");
  17  |   await expect(tabs.getByRole("button", { name: "특수능력" })).toBeVisible();
  18  |   await expect(tabs.getByRole("button", { name: "상태이상" })).toBeVisible();
  19  | 
  20  |   // Left rail has locked items with ??? / 미발견
  21  |   const list = codex.getByRole("navigation", { name: "기물 선택" });
  22  |   const lockedItem = list.locator('.codex-rail-item[data-unlocked="false"]').first();
  23  |   await expect(lockedItem).toBeVisible();
  24  |   await expect(lockedItem).toContainText("???");
  25  |   await expect(lockedItem).toContainText("미발견");
  26  | 
  27  |   // Selecting locked piece shows silhouette and unlock condition only (no movement or abilities)
  28  |   await lockedItem.click();
  29  |   await expect(codex.locator(".inspection-hero-piece.is-locked-silhouette")).toBeVisible();
  30  |   await expect(codex.locator(".inspection-identity h2")).toHaveText("???");
  31  |   await expect(codex.getByRole("heading", { name: "해금 · 조우 조건" })).toBeVisible();
  32  |   await expect(codex.getByRole("heading", { name: "행마법" })).toHaveCount(0);
  33  |   await expect(codex.getByRole("heading", { name: "특수능력" })).toHaveCount(0);
  34  | 
  35  |   // Select unlocked Knight and test interactive origin on 8x8 board
  36  |   await list.locator(".codex-rail-item", { hasText: /^나이트/ }).first().click();
  37  |   await expect(codex.getByTestId("codex-number")).toHaveText(/^No\.\d+/);
  38  |   await expect(codex.getByRole("heading", { name: "행마법" })).toBeVisible();
  39  |   await expect(codex.getByRole("heading", { name: "연계 · 해금" })).toBeVisible();
  40  |   await expect(codex).not.toContainText("전술 팁");
  41  | 
  42  |   // Knight at D4 has 8 moves; clicking A1 moves origin to A1 and shrinks to 2 moves
  43  |   await expect(codex.locator(".legend-origin")).toHaveText("기준 D4");
  44  |   await expect(codex.locator('.inspection-mini-board [data-move-kind="both"]')).toHaveCount(8);
  45  |   await codex.locator('.inspection-mini-board .square[data-square="a1"]').click();
  46  |   await expect(codex.locator(".legend-origin")).toHaveText("기준 A1");
  47  |   await expect(codex.locator('.inspection-mini-board [data-move-kind="both"]')).toHaveCount(2);
  48  |   await codex.getByRole("button", { name: "D4 초기화" }).click();
  49  |   await expect(codex.locator(".legend-origin")).toHaveText("기준 D4");
  50  | 
  51  |   // Select Queen and test 기본 ↔ 강화 toggle (click + Tab key)
  52  |   await list.locator(".codex-rail-item", { hasText: /^퀸/ }).first().click();
  53  |   const initialName = await codex.locator(".inspection-identity h2").innerText();
  54  |   expect(initialName).toBe("퀸");
  55  |   const tierToggle = codex.getByTestId("codex-tier-toggle");
  56  |   await expect(tierToggle).toBeVisible();
  57  |   await tierToggle.click();
  58  |   const upgradedName = await codex.locator(".inspection-identity h2").innerText();
  59  |   expect(upgradedName).not.toBe("퀸");
  60  | 
  61  |   // Tab key toggles back to base
  62  |   await page.keyboard.press("Tab");
  63  |   await expect(codex.locator(".inspection-identity h2")).toHaveText("퀸");
  64  | 
  65  |   // Filters: Enemy filter shows enemy pieces only; search works
  66  |   const factionFilter = codex.getByRole("group", { name: "진영 필터" });
  67  |   await factionFilter.getByRole("button", { name: "적군" }).click();
  68  |   await expect(list.locator(".codex-rail-item", { hasText: /^퀸/ })).toHaveCount(0);
  69  |   await factionFilter.getByRole("button", { name: "전체" }).click();
  70  | 
  71  |   await codex.getByRole("searchbox", { name: "기물 찾기" }).fill("폰");
  72  |   await expect(list.locator(".codex-rail-item", { hasText: "폰" }).first()).toBeVisible();
  73  |   await codex.getByRole("searchbox", { name: "기물 찾기" }).fill("");
  74  | 
  75  |   // ArrowUp / ArrowDown navigates list
  76  |   const firstRailItem = list.locator(".codex-rail-item").first();
  77  |   await firstRailItem.click();
  78  |   await expect(firstRailItem).toHaveAttribute("aria-pressed", "true");
  79  |   await page.keyboard.press("ArrowDown");
  80  |   await expect(list.locator(".codex-rail-item").nth(1)).toHaveAttribute("aria-pressed", "true");
  81  |   await page.keyboard.press("ArrowUp");
  82  |   await expect(firstRailItem).toHaveAttribute("aria-pressed", "true");
  83  | 
  84  |   // Clicking empty background does NOT close Codex
  85  |   await codex.locator(".codex-stage-wrap").click({ position: { x: 12, y: 12 } });
  86  |   await expect(codex).toBeVisible();
  87  | 
  88  |   // ESC closes Codex
  89  |   await page.keyboard.press("Escape");
  90  |   await expect(codex).toHaveCount(0);
  91  |   await expect(page.locator(".main-hub-screen")).toBeVisible();
  92  | });
  93  | 
  94  | test("codex developer mode unlocks all entries, ability badges/keywords, lore, and abilities tab", async ({ page }) => {
  95  |   await page.addInitScript(() => {
  96  |     localStorage.setItem("chesslayer.developer_mode.v1", "true");
  97  |   });
> 98  |   await page.goto("/");
      |              ^ Error: page.goto: Protocol error (Page.navigate): Cannot navigate to invalid URL
  99  |   await enterMainHub(page);
  100 |   await page.getByRole("button", { name: /^도감/ }).click();
  101 | 
  102 |   const codex = page.locator(".codex-shell");
  103 |   const list = codex.getByRole("navigation", { name: "기물 선택" });
  104 | 
  105 |   // Killer Queen should be unlocked in developer mode and show status badges + keyword chips + lore
  106 |   await codex.getByRole("searchbox", { name: "기물 찾기" }).fill("킬러 퀸");
  107 |   await list.getByRole("button", { name: /킬러 퀸/ }).click();
  108 |   await expect(codex.locator(".inspection-identity h2")).toHaveText("킬러 퀸");
  109 |   await expect(codex.locator(".codex-status-badge.inflict").first()).toContainText("부여:");
  110 |   await expect(codex.locator(".codex-keyword-chip").first()).toBeVisible();
  111 | 
  112 |   // Collapsible lore disclosure
  113 |   const lore = codex.locator(".codex-lore-disclosure");
  114 |   if ((await lore.count()) > 0) {
  115 |     await lore.locator("summary").click();
  116 |     await expect(lore).toHaveAttribute("open", "");
  117 |   }
  118 | 
  119 |   // Shooting piece shows shooting board tab inside codex
  120 |   await codex.getByRole("searchbox", { name: "기물 찾기" }).fill("소총수");
  121 |   await list.getByRole("button", { name: /소총수/ }).click();
  122 |   await codex.getByRole("tab", { name: "사격 범위" }).click();
  123 |   await expect(codex.locator(".inspection-mini-board.is-shooting .shot-chance").first()).toHaveText(/\d+%/);
  124 | 
  125 |   // Switch to 특수능력 tab and verify ability listing & owner jump
  126 |   await codex.getByRole("navigation", { name: "도감 종류" }).getByRole("button", { name: "특수능력" }).click();
  127 |   const abilityList = codex.getByRole("navigation", { name: "특수능력 선택" });
  128 |   await expect(abilityList.getByRole("button").first()).toBeVisible();
  129 |   await abilityList.getByRole("button", { name: /제1의 폭탄/ }).click();
  130 |   await expect(codex.locator(".codex-subtab-detail h2")).toHaveText("제1의 폭탄");
  131 | });
  132 | 
  133 | test("codex layout fits cleanly at desktop and mobile viewports without horizontal overflow", async ({ page }) => {
  134 |   await page.goto("/");
  135 |   await enterMainHub(page);
  136 |   await page.getByRole("button", { name: /^도감/ }).click();
  137 | 
  138 |   const codex = page.locator(".codex-shell");
  139 |   await expect(codex).toBeVisible();
  140 | 
  141 |   for (const viewport of [
  142 |     { width: 1440, height: 900 },
  143 |     { width: 390, height: 844 },
  144 |   ]) {
  145 |     await page.setViewportSize(viewport);
  146 |     const overflow = await codex.evaluate((el) => ({
  147 |       docOverflow: document.documentElement.scrollWidth > document.documentElement.clientWidth,
  148 |       codexOverflow: el.scrollWidth > el.clientWidth,
  149 |     }));
  150 |     expect(overflow).toEqual({ docOverflow: false, codexOverflow: false });
  151 |   }
  152 | });
  153 | 
```