import { expect, test } from "@playwright/test";
import { startAtNode } from "./helpers/uiRuns";

const SKILL_BAR_PIECES = [
  // Killer Queen at d3 (file: 3, rank: 5) between pawns c3 (2,5) and e3 (4,5)
  // Empty g2 (6,6) between pawns f2 (5,6) and h2 (7,6) enables Frontline Leap.
  { key: "killer_queen", file: 3, rank: 5 },
  { key: "pawn", file: 2, rank: 5 },
  { key: "pawn", file: 4, rank: 5 },
  { key: "pawn", file: 5, rank: 6 },
  { key: "pawn", file: 7, rank: 6 },
];

for (const viewport of [{ width: 1440, height: 900 }, { width: 390, height: 844 }]) {
  test(`다중 능력 기물 선택 시 보드 하단 원형 스킬 바, 단축키/좌클릭 타겟팅 및 우클릭 팝오버가 동작한다 (${viewport.width}px)`, async ({ page }, testInfo) => {
    await page.setViewportSize(viewport);
    await page.emulateMedia({ reducedMotion: "reduce" });
    await startAtNode(page, "combat", {
      encounter: 0,
      relics: ["frontline_leap"],
      pieces: SKILL_BAR_PIECES,
    });

    const boardFrame = page.locator(".board-frame");
    const skillBar = page.locator(".battle-skill-bar");
    const square = (name: string) => page.locator(`.board [data-square="${name}"]`);

    await square("d3").click();
    await expect(skillBar).toBeVisible();

    // Skill bar sits below the board without overlapping board squares.
    const boardBox = (await boardFrame.boundingBox())!;
    const barBox = (await skillBar.boundingBox())!;
    expect(barBox.y).toBeGreaterThanOrEqual(boardBox.y + boardBox.height - 1);
    expect(barBox.x + barBox.width).toBeLessThanOrEqual(viewport.width);

    // No duplicate ability buttons remain in the right inspector sidebar.
    await expect(page.locator(".selected-piece-info .ability-button")).toHaveCount(0);

    const buttons = skillBar.locator(".battle-skill-btn");
    await expect(buttons).toHaveCount(3);

    // Check hotkey badges only (no ability name text rendered below buttons).
    const plantBtn = skillBar.locator('.battle-skill-btn[data-ability-id="plant_explosive"]');
    const igniteBtn = skillBar.locator('.battle-skill-btn[data-ability-id="ignite_explosives"]');
    const leapBtn = skillBar.locator('.battle-skill-btn[data-ability-id="frontline_leap"]');
    await expect(plantBtn).toHaveAttribute("data-hotkey", "1");
    await expect(plantBtn).toHaveText("1");
    await expect(plantBtn).toHaveAttribute("data-state", "usable");
    await expect(igniteBtn).toHaveAttribute("data-hotkey", "2");
    await expect(igniteBtn).toHaveText("2");
    await expect(igniteBtn).toHaveAttribute("data-state", "unusable");
    await expect(leapBtn).toHaveAttribute("data-hotkey", "3");
    await expect(leapBtn).toHaveText("3");
    await expect(leapBtn).toHaveAttribute("data-state", "usable");

    // Hotkey "1" enters targeting mode; pressing "1" again cancels it.
    await page.keyboard.press("1");
    await expect(plantBtn).toHaveAttribute("data-state", "selected");
    await expect(square("c3")).toHaveClass(/targetable/);
    await page.keyboard.press("1");
    await expect(plantBtn).toHaveAttribute("data-state", "usable");
    await expect(square("c3")).not.toHaveClass(/targetable/);

    // Click enters targeting; clicking outside cancels it.
    await plantBtn.click();
    await expect(plantBtn).toHaveAttribute("data-state", "selected");
    await expect(square("c3")).toHaveClass(/targetable/);
    await page.locator(".battle-heading").click();
    await expect(plantBtn).toHaveAttribute("data-state", "usable");
    await expect(square("c3")).not.toHaveClass(/targetable/);

    // Click enters targeting; Escape cancels targeting (and resets selection).
    await plantBtn.click();
    await expect(plantBtn).toHaveAttribute("data-state", "selected");
    await page.keyboard.press("Escape");
    await expect(square("c3")).not.toHaveClass(/targetable/);
    await expect(skillBar).toHaveCount(0);

    // Re-select piece for unusable & popover checks.
    await square("d3").click();
    await expect(skillBar).toBeVisible();

    // Unusable button hotkey "2" and forced left click do nothing.
    await page.keyboard.press("2");
    await expect(igniteBtn).toHaveAttribute("data-state", "unusable");
    await igniteBtn.click({ force: true });
    await expect(igniteBtn).toHaveAttribute("data-state", "unusable");

    // Right-click opens detail popover for usable and unusable abilities.
    const popover = page.locator(".battle-skill-popover");
    await plantBtn.click({ button: "right" });
    await expect(popover).toBeVisible();
    await expect(popover).toHaveAttribute("data-ability-id", "plant_explosive");
    await expect(popover).toHaveAttribute("data-state", "usable");
    await expect(popover).toContainText("사용 가능");
    await expect(popover).toContainText(/마나 \d+/);

    const popBox = (await popover.boundingBox())!;
    expect(popBox.x).toBeGreaterThanOrEqual(0);
    expect(popBox.y).toBeGreaterThanOrEqual(0);
    expect(popBox.x + popBox.width).toBeLessThanOrEqual(viewport.width);
    expect(popBox.y + popBox.height).toBeLessThanOrEqual(viewport.height);

    await testInfo.attach("하단 원형 스킬 바 및 팝오버", {
      body: await page.screenshot({ fullPage: true }),
      contentType: "image/png",
    });

    // Right-clicking another button switches the popover immediately.
    await igniteBtn.click({ button: "right", force: true });
    await expect(popover).toHaveAttribute("data-ability-id", "ignite_explosives");
    await expect(popover).toHaveAttribute("data-state", "unusable");
    await expect(popover).toContainText("사용 불가");

    // Re-right-clicking closes popover.
    await igniteBtn.click({ button: "right", force: true });
    await expect(popover).toHaveCount(0);

    // Escape closes popover WITHOUT deselecting the piece.
    await plantBtn.click({ button: "right" });
    await expect(popover).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(popover).toHaveCount(0);
    await expect(skillBar).toBeVisible();

    // Outside click closes popover.
    await plantBtn.click({ button: "right" });
    await expect(popover).toBeVisible();
    await page.locator(".battle-heading").click();
    await expect(popover).toHaveCount(0);
  });
}

test("0-마나 능력은 미리보기를 켜지 않고, 마나 소비 > 0 능력 호버·타겟팅 시 마지막 구슬부터 주황색 미리보기와 우선순위가 동작한다", async ({ page }, testInfo) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await startAtNode(page, "combat", {
    encounter: 0,
    relics: ["frontline_leap"],
    pieces: SKILL_BAR_PIECES,
  });

  // First verify with real engine snapshot: 0-cost abilities (frontline_leap, plant_explosive) do not turn on preview.
  const skillBar = page.locator(".battle-skill-bar");
  const resources = page.locator(".combat-resources");
  const previewGems = resources.locator('.mana-gem[data-preview-spend="true"]');
  const availableGems = resources.locator(".mana-gem.available");

  await page.locator('.board [data-square="d3"]').click();
  await expect(skillBar).toBeVisible();
  const plantBtn = skillBar.locator('.battle-skill-btn[data-ability-id="plant_explosive"]');
  const igniteBtn = skillBar.locator('.battle-skill-btn[data-ability-id="ignite_explosives"]');
  const leapBtn = skillBar.locator('.battle-skill-btn[data-ability-id="frontline_leap"]');

  expect(Number(await leapBtn.getAttribute("data-mana-cost"))).toBe(0);
  await leapBtn.hover();
  await expect(previewGems).toHaveCount(0);
  await igniteBtn.hover();
  await expect(previewGems).toHaveCount(0);
  await plantBtn.hover();
  await expect(previewGems).toHaveCount(0);

  // Now simulate engine snapshot reporting mana_cost: 2 for plant_explosive (test-only UI check; engine rules unchanged).
  await page.addInitScript(() => {
    const patchSnapshot = (raw: string) => {
      const snap = JSON.parse(raw);
      if (Array.isArray(snap.abilities)) {
        for (const ab of snap.abilities) {
          if (ab.id === "plant_explosive") ab.mana_cost = 2;
        }
      }
      if (Array.isArray(snap.pieces)) {
        for (const p of snap.pieces) {
          if (Array.isArray(p.active_ability_info)) {
            for (const info of p.active_ability_info) {
              if (info.id === "plant_explosive") info.mana_cost = 2;
              if (info.id === "ignite_explosives") info.mana_cost = 3;
            }
          }
        }
      }
      return JSON.stringify(snap);
    };
    const origParse = JSON.parse;
    JSON.parse = function (text: string, reviver?: (this: unknown, key: string, value: unknown) => unknown) {
      const result = origParse.call(this, text, reviver);
      if (result && typeof result === "object" && Array.isArray((result as { abilities?: unknown }).abilities) && Array.isArray((result as { pieces?: unknown }).pieces)) {
        const snap = result as { abilities: { id: string; mana_cost?: number }[]; pieces: { active_ability_info?: { id: string; mana_cost?: number }[] }[] };
        for (const ab of snap.abilities) {
          if (ab.id === "plant_explosive") ab.mana_cost = 2;
        }
        for (const p of snap.pieces) {
          for (const info of p.active_ability_info ?? []) {
            if (info.id === "plant_explosive") info.mana_cost = 2;
            if (info.id === "ignite_explosives") info.mana_cost = 3;
          }
        }
      }
      return result;
    };
    void patchSnapshot;
  });

  await startAtNode(page, "combat", {
    encounter: 0,
    relics: ["frontline_leap"],
    pieces: SKILL_BAR_PIECES,
  });

  await page.locator('.board [data-square="d3"]').click();
  await expect(skillBar).toBeVisible();

  const plantCost = Number(await plantBtn.getAttribute("data-mana-cost"));
  const leapCost = Number(await leapBtn.getAttribute("data-mana-cost"));
  expect(plantCost).toBe(2);
  expect(leapCost).toBe(0);

  // Initially no preview.
  await expect(previewGems).toHaveCount(0);

  // Hovering an unusable ability (even with cost > 0) does not preview mana.
  await igniteBtn.hover();
  await expect(previewGems).toHaveCount(0);

  // Hovering a 0-cost usable ability does not preview mana.
  await leapBtn.hover();
  await expect(previewGems).toHaveCount(0);

  // Hovering a >0-cost usable ability previews the last N available orbs.
  const totalAvailable = await availableGems.count();
  expect(totalAvailable).toBeGreaterThanOrEqual(plantCost);
  await plantBtn.hover();
  await expect(previewGems).toHaveCount(plantCost);
  for (let i = 0; i < totalAvailable; i++) {
    if (i >= totalAvailable - plantCost) {
      await expect(availableGems.nth(i)).toHaveAttribute("data-preview-spend", "true");
    } else {
      await expect(availableGems.nth(i)).not.toHaveAttribute("data-preview-spend");
    }
  }

  await testInfo.attach("마나 구슬 주황색 소비 미리보기", {
    body: await page.screenshot({ fullPage: true }),
    contentType: "image/png",
  });

  // Unhovering clears preview.
  await page.locator(".battle-heading").hover();
  await expect(previewGems).toHaveCount(0);

  // Selecting (targeting) keeps preview active.
  await plantBtn.click();
  await expect(plantBtn).toHaveAttribute("data-state", "selected");
  await expect(previewGems).toHaveCount(plantCost);

  // While targeting plant_explosive (cost 2), hovering frontline_leap (cost 0) overrides preview to 0.
  await leapBtn.hover();
  await expect(previewGems).toHaveCount(0);

  // Moving mouse away returns preview to the targeted ability cost (2).
  await page.locator(".battle-heading").hover();
  await expect(previewGems).toHaveCount(plantCost);

  // Escape cancels targeting and clears preview.
  await page.keyboard.press("Escape");
  await expect(previewGems).toHaveCount(0);

  // Re-select and execute ability -> clears preview.
  await page.locator('.board [data-square="d3"]').click();
  await plantBtn.click();
  await expect(previewGems).toHaveCount(plantCost);
  await page.locator('.board [data-square="c3"]').click();
  await expect(previewGems).toHaveCount(0);
});
