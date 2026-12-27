import { expect, test } from "@playwright/test";
import { enterMainHub } from "./helpers/uiRuns";

test("codex 3-part layout, filters, locked state, tier toggle, and interactive origin", async ({ page }) => {
  await page.goto("/");
  await enterMainHub(page);
  await page.getByRole("button", { name: /^도감/ }).click();

  const codex = page.locator(".codex-shell");
  await expect(codex).toBeVisible();
  await expect(codex.getByRole("heading", { name: "전술 도감" })).toBeVisible();
  await expect(codex.getByTestId("codex-collection-rate")).toContainText(/발견 \d+\/\d+/);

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

  await codex.getByRole("searchbox", { name: "기물 찾기" }).fill("교주");
  await list.getByRole("button", { name: /교주/ }).click();
  await expect(codex.locator(".inspection-identity h2")).toHaveText("교주");
  await expect(codex.locator(".inspection-hero-piece img[data-piece-key='cult_leader']")).toBeVisible();
  await expect(codex.locator(".codex-unlock-text")).toContainText("바운싱 퀸에서 영구 강화");
  await codex.getByRole("button", { name: "트리 보기" }).click();
  const cultTree = page.getByRole("dialog", { name: "교주 · 승급 · 진화 경로" });
  const cult = await cultTree.getByRole("button", { name: / 교주 ·/ }).getAttribute("data-ut-kind");
  const bouncing = await cultTree.getByRole("button", { name: / 바운싱 퀸 ·/ }).getAttribute("data-ut-kind");
  const amazon = await cultTree.getByRole("button", { name: / 아마존 ·/ }).getAttribute("data-ut-kind");
  await expect(cultTree.locator(`.ut-connection[data-from="${amazon}"][data-to="${bouncing}"]`)).toHaveCount(1);
  await expect(cultTree.locator(`.ut-connection[data-from="${bouncing}"][data-to="${cult}"]`)).toHaveCount(1);
  await cultTree.getByRole("button", { name: "트리 닫기" }).click();

  // Shooting piece shows shooting board tab inside codex
  await codex.getByRole("searchbox", { name: "기물 찾기" }).fill("소총수");
  const rifleman = list.getByRole("button", { name: /소총수/ });
  await expect(rifleman).toContainText("쿨타임 1턴");
  await rifleman.click();
  const rifleShot = codex.locator(".inspection-item.ability-active").filter({ hasText: "전열 소총 사격" });
  await expect(rifleShot.locator(".ability-cost-pill.mana strong")).toHaveText("0");
  await expect(rifleShot.locator(".ability-cost-pill.cooldown strong")).toHaveText("1턴");
  await expect(rifleShot.locator("p")).toContainText("1칸 명중률은 95%");
  await expect(codex.locator(".inspection-item.ability-passive")).toHaveCount(0);
  await codex.getByRole("tab", { name: "사격 범위" }).click();
  await expect(codex.locator(".inspection-mini-board.is-shooting .shot-chance").first()).toHaveText(/\d+%/);

  // Switch to 특수능력 tab and verify ability listing & owner jump
  await codex.getByRole("navigation", { name: "도감 종류" }).getByRole("button", { name: "특수능력" }).click();
  const abilityList = codex.getByRole("navigation", { name: "특수능력 선택" });
  await expect(abilityList.getByRole("button").first()).toBeVisible();
  await expect(abilityList.getByRole("button", { name: /전열 소총 사격/ })).toContainText("쿨타임 1턴");
  const mortarShot = abilityList.getByRole("button", { name: /박격포 곡사/ });
  await expect(mortarShot).toContainText("쿨타임 3턴");
  await mortarShot.click();
  await expect(codex.locator(".codex-subtab-detail .ability-cost-pill.cooldown strong")).toHaveText("3턴");
  await expect(codex.locator(".codex-subtab-desc")).toContainText("2~5칸");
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

test.describe("codex upgrade tree", () => {
  test.use({ hasTouch: true });

  test("codex upgrade tree opens in a fullscreen modal, masks locked entries, supports dismissal, and leaves the profile unchanged", async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.goto("/");
    await enterMainHub(page);
    const savedProfile = () => page.evaluate(() => localStorage.getItem("chesslayer.profile.v1"));
    const profileBefore = await savedProfile();
    await page.getByRole("button", { name: /^도감/ }).click();

    const codex = page.locator(".codex-shell");
    const list = codex.getByRole("navigation", { name: "기물 선택" });
    const openTreeBtn = codex.getByRole("button", { name: "트리 보기" });
    const dialog = page.getByRole("dialog", { name: /승급 · 진화 경로/ });
    const tree = dialog.getByRole("region", { name: "승급 · 진화 경로" });
    const current = tree.locator('[aria-current="true"]');
    const heading = codex.locator(".inspection-identity h2");
    const lockedHeading = codex.getByRole("heading", { name: "해금 · 조우 조건" });

    // Inline tree should not be rendered inside codex before clicking '트리 보기'
    await list.locator(".codex-rail-item", { hasText: /^폰/ }).first().click();
    await expect(codex.getByRole("region", { name: "승급 · 진화 경로" })).toHaveCount(0);
    await expect(openTreeBtn).toBeVisible();

    // Open fullscreen modal for Pawn
    await openTreeBtn.click();
    await expect(dialog).toBeVisible();
    await expect(current).toContainText("폰");
    const pawnKind = await current.getAttribute("data-ut-kind");
    await expect(tree.locator(`.ut-connection[data-from="${pawnKind}"]`)).toHaveCount(5);
    const locked = tree.getByRole("button", { name: /No\.\d+ \?\?\? · 미발견/ }).first();
    await expect(locked.locator("img")).toHaveCount(0);
    await locked.press("Enter");
    await expect(dialog).toHaveCount(0);
    await expect(heading).toHaveText("???");
    await expect(lockedHeading).toBeFocused();
    await expect(codex.locator(".codex-locked-copy p")).toContainText(/영구 강화|관련 기물 발견 후 공개/);
    await expect(codex.getByRole("heading", { name: "행마법" })).toHaveCount(0);

    // Select Queen and open fullscreen modal
    await list.locator(".codex-rail-item", { hasText: /^퀸/ }).first().click();
    await expect(codex.getByRole("region", { name: "승급 · 진화 경로" })).toHaveCount(0);
    await openTreeBtn.click();
    await expect(dialog).toBeVisible();
    await expect(current).toHaveAccessibleName(/No\.\d+ 퀸 · 수집 완료/);
    const amazon = tree.getByRole("button", { name: /아마존 · 발견$/ });
    await amazon.press("Enter");
    await expect(dialog).toHaveCount(0);
    await expect(heading).toHaveText("아마존");
    await expect(heading).toBeFocused();
    await expect(codex.locator(".codex-unlock-text")).toContainText("살아 있는 퀸");
    await expect(codex.getByRole("button", { name: /강화하기|연구|구매/ })).toHaveCount(0);

    // Re-open modal for zoom, pan, and dismissal tests
    await openTreeBtn.click();
    await expect(dialog).toBeVisible();
    await expect(current).toHaveAccessibleName(/아마존 · 발견$/);

    const zoom = dialog.getByRole("group", { name: "도감 트리 카메라 조작" });
    const stage = tree.locator(".ut-stage");
    await zoom.getByRole("button", { name: "전체 보기" }).click();
    const fit = await stage.evaluate((el) => el.style.transform);
    await zoom.getByRole("button", { name: "트리 확대" }).click();
    await expect.poll(() => stage.evaluate((el) => el.style.transform)).not.toBe(fit);

    const box = (await tree.boundingBox())!;
    await page.mouse.move(box.x + 12, box.y + 12);
    const beforePan = await stage.evaluate((el) => el.style.transform);
    await page.mouse.down();
    await page.mouse.move(box.x + 52, box.y + 42, { steps: 4 });
    await page.mouse.up();
    await expect.poll(() => stage.evaluate((el) => el.style.transform)).not.toBe(beforePan);
    await expect(heading).toHaveText("아마존");
    await zoom.getByRole("button", { name: "전체 보기" }).click();
    await expect.poll(() => stage.evaluate((el) => el.style.transform)).toBe(fit);

    // Escape closes ONLY the modal and restores focus to '트리 보기'
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
    await expect(codex).toBeVisible();
    await expect(openTreeBtn).toBeFocused();

    // Close button closes modal
    await openTreeBtn.click();
    await expect(dialog).toBeVisible();
    await dialog.getByRole("button", { name: "트리 닫기" }).click();
    await expect(dialog).toHaveCount(0);
    await expect(codex).toBeVisible();
    await expect(openTreeBtn).toBeFocused();

    // Backdrop click closes modal
    await openTreeBtn.click();
    await expect(dialog).toBeVisible();
    await page.locator(".codex-tree-modal-backdrop").click({ position: { x: 4, y: 4 } });
    await expect(dialog).toHaveCount(0);
    await expect(codex).toBeVisible();

    // Mobile viewport overflow and touch navigation
    await page.setViewportSize({ width: 390, height: 844 });
    await expect.poll(() => codex.evaluate((shell) => shell.scrollWidth === shell.clientWidth)).toBe(true);
    await openTreeBtn.tap();
    await expect(dialog).toBeVisible();
    await expect.poll(() => dialog.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
    await zoom.getByRole("button", { name: "현재 기물", exact: true }).tap();
    await current.tap();
    await expect(heading).toHaveText("아마존");
    await expect(dialog).toBeVisible();

    const predecessor = tree.getByRole("button", { name: /No\.\d+ 퀸 · 수집 완료/ });
    await zoom.getByRole("button", { name: "전체 보기" }).tap();
    await predecessor.tap();
    await expect(dialog).toHaveCount(0);
    await expect(heading).toHaveText("퀸");
    expect(await savedProfile()).toBe(profileBefore);
  });
});
