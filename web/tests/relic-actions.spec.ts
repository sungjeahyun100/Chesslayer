import { expect, test } from "@playwright/test";
import { startAtNode } from "./helpers/uiRuns";

test("원정 현황에 유물 8종의 아이콘과 엔진 설명이 표시된다", async ({ page }) => {
  const relics = {
    alekhine_battery: "알레킨의 포대", frontline_leap: "전선 도약", irregular_ambush: "변칙 기습",
    desperation_banner: "결사대의 깃발", cell_division: "세포 분열", vanguard_frenzy: "선봉의 광기",
    phantom_reinforcements: "환각의 증원", dress_code: "복장 불량",
  };
  await startAtNode(page, "combat", {
    encounter: 2, relics: Object.keys(relics), pieces: [{ key: "pawn", file: 1, rank: 6 }],
  });
  const pawn = page.locator('.piece[data-cell="41"]');
  await expect(pawn.locator('[data-status="frenzy"]')).toHaveAttribute("title", /광란/);
  await expect(pawn.locator('[data-status="desperation"]')).toHaveAttribute("title", /자폭/);
  await page.getByRole("button", { name: "원정 현황", exact: true }).click();
  const panel = page.getByRole("dialog", { name: "원정 현황" });
  for (const name of Object.values(relics)) {
    const entry = panel.locator(".status-relics button").filter({ hasText: name });
    await expect(entry.getByRole("img", { name: `${name} 아이콘` })).toBeVisible();
    await expect(entry.locator("[data-art-placeholder]")).toHaveCount(0);
    await expect(entry).toHaveAttribute("title", /\S+/);
    await entry.click();
    await expect(panel.locator(".status-relic-detail p")).toHaveText((await entry.getAttribute("title"))!);
  }
  await expect(panel.locator(".status-relic-detail")).toContainText("추방 2기");
});

for (const viewport of [{ width: 1440, height: 900 }, { width: 390, height: 844 }]) {
  test(`알레킨의 포대와 전선 도약은 취소할 수 있고 마나와 턴을 유지한다 (${viewport.width}px)`, async ({ page }, testInfo) => {
    await page.setViewportSize(viewport);
    await page.emulateMedia({ reducedMotion: "reduce" });
    await startAtNode(page, "combat", {
      encounter: 0, relics: ["alekhine_battery", "frontline_leap"],
      pieces: [
        { key: "rook", file: 3, rank: 5 },
        { key: "pawn", file: 2, rank: 5 }, { key: "pawn", file: 4, rank: 5 },
        { key: "pawn", file: 5, rank: 6 }, { key: "pawn", file: 7, rank: 6 },
      ],
    });
    const square = (name: string) => page.locator(`.board [data-square="${name}"]`);
    const swap = page.locator(".battle-skill-bar").getByRole("button", { name: /알레킨의 포대/ });
    const leap = page.locator(".battle-skill-bar").getByRole("button", { name: /전선 도약/ });
    const undo = page.getByRole("button", { name: "무르기", exact: true });
    const mana = page.getByTestId("mana-readout");
    const initialMana = await mana.innerText();

    await square("d3").click();
    await expect(swap).toHaveAttribute("data-state", "usable");
    await swap.click({ button: "right" });
    await expect(page.locator(".battle-skill-popover")).toContainText(/교환/);
    await swap.click();
    await expect(square("d1")).toHaveClass(/targetable/);
    await square("d2").click();
    await expect(square("d3")).toHaveAccessibleName(/백 룩/);
    await expect(undo).toBeDisabled();
    await swap.click();
    await square("d1").click();
    await expect(square("d3")).toHaveAccessibleName(/백 퀸/);
    await expect(square("d1")).toHaveAccessibleName(/백 룩/);
    await expect(mana).toHaveText(initialMana, { useInnerText: true });
    await expect(page.getByTestId("turn")).toContainText("나의 턴");

    await square("d3").click();
    await expect(swap).toHaveCount(0);
    await leap.click();
    await expect(square("g2")).toHaveClass(/targetable/);
    await page.keyboard.press("Escape");
    await expect(square("g2")).not.toHaveClass(/targetable/);
    await square("d3").click();
    await leap.click();
    await expect(square("g2")).toHaveAttribute("title", /전선 도약/);
    await testInfo.attach("도약 전", { body: await page.screenshot({ fullPage: true }), contentType: "image/png" });
    await square("g2").click();
    await expect(square("g2")).toHaveAccessibleName(/백 퀸/);
    await expect(square("d3")).toHaveAccessibleName(/빈 칸/);
    await expect(page.getByTestId("turn")).toContainText("나의 턴");
    await expect(mana).toHaveText(initialMana, { useInnerText: true });
    await square("g2").click();
    await expect(square("g3")).toHaveAttribute("data-mana-cost", "2");
    await expect(page.locator('.piece[data-cell="54"] [data-status="leap_discount"]')).toBeVisible();
    await testInfo.attach("도약 후", { body: await page.screenshot({ fullPage: true }), contentType: "image/png" });
    await undo.click();
    await expect(square("d3")).toHaveAccessibleName(/백 퀸/);
    await undo.click();
    await expect(square("d3")).toHaveAccessibleName(/백 룩/);
    await expect(undo).toBeDisabled();
  });
}

test("변칙 기습과 일반 이동은 같은 칸에서 선택하고 취소할 수 있다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await startAtNode(page, "combat", {
    encounter: 3, relics: ["irregular_ambush"],
    pieces: [{ key: "queen", file: 2, rank: 3 }],
    firstEnemyMove: { from: 11, to: 27 }, // d7 → d5
  });
  const queen = page.locator('.board [data-square="c5"]');
  const target = page.locator('.board [data-square="d6"]');
  const victim = page.locator('.board [data-square="d5"]');
  const picker = page.getByRole("dialog", { name: "행마 선택" });
  const mana = page.getByTestId("mana-readout").locator("strong");
  const before = Number(await mana.innerText());

  await queen.click();
  await expect(target).toHaveAttribute("title", /변칙 기습.*d5/);
  await target.click();
  await expect(picker).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(picker).toHaveCount(0);
  await expect(target).toBeFocused();
  await expect(queen).toHaveAccessibleName(/백 퀸/);
  await expect(mana).toHaveText(String(before));
  await target.press("Enter");
  await picker.getByRole("button", { name: /일반 이동/ }).click();
  await expect(target).toHaveAccessibleName(/백 퀸/);
  await expect(victim).toHaveAccessibleName(/흑 폰/);
  await expect(mana).toHaveText(String(before - 3));
  await page.getByRole("button", { name: "무르기", exact: true }).click();
  await queen.dragTo(target);
  await picker.getByRole("button", { name: /변칙 기습.*d5/ }).click();
  await expect(target).toHaveAccessibleName(/백 퀸/);
  await expect(victim).toHaveAccessibleName(/빈 칸/);
  await expect(mana).toHaveText(String(before - 1));
});

for (const viewport of [{ width: 1440, height: 900 }, { width: 390, height: 844 }]) {
  test(`전투 유물 원형 버튼은 상태별 테두리를 표시하고 우클릭 팝오버로 상세정보를 열고 닫는다 (${viewport.width}px)`, async ({ page }, testInfo) => {
    await page.setViewportSize(viewport);
    await page.emulateMedia({ reducedMotion: "reduce" });
    await startAtNode(page, "combat", {
      encounter: 2,
      relics: ["alekhine_battery", "dress_code", "sugar", "self_defense"],
      pieces: [{ key: "rook", file: 3, rank: 5 }],
    });

    const leftHud = page.locator(".battle-hud-left");
    const grid = leftHud.locator(".battle-relic-grid");
    await expect(grid).toBeVisible();
    // No heading text ("보유 유물") or button caption labels in the battle relic grid.
    await expect(leftHud).not.toContainText("보유 유물");
    await expect(grid).toHaveText("");

    const batteryBtn = grid.locator('.battle-relic-btn[data-relic-id="alekhine_battery"]');
    const dressBtn = grid.locator('.battle-relic-btn[data-relic-id="dress_code"]');
    const sugarBtn = grid.locator('.battle-relic-btn[data-relic-id="sugar"]');
    const selfDefBtn = grid.locator('.battle-relic-btn[data-relic-id="self_defense"]');

    await expect(batteryBtn).toHaveAttribute("data-visual-state", "active");
    await expect(dressBtn).toHaveAttribute("data-visual-state", "inactive");
    await expect(sugarBtn).toHaveAttribute("data-visual-state", "passive");
    await expect(selfDefBtn).toHaveAttribute("data-visual-state", "passive");

    // Right-click opens detail popover.
    const popover = page.locator(".battle-relic-popover");
    await batteryBtn.click({ button: "right" });
    await expect(popover).toBeVisible();
    await expect(popover).toHaveAttribute("data-relic-id", "alekhine_battery");
    await expect(popover).toHaveAttribute("data-visual-state", "active");
    await expect(popover).toContainText("알레킨의 포대");
    await expect(popover).toContainText("활성");
    await expect(popover).toContainText("이번 턴 1회 남음");

    // Verify popover fits inside viewport.
    const popBox = (await popover.boundingBox())!;
    expect(popBox.x).toBeGreaterThanOrEqual(0);
    expect(popBox.y).toBeGreaterThanOrEqual(0);
    expect(popBox.x + popBox.width).toBeLessThanOrEqual(viewport.width);
    expect(popBox.y + popBox.height).toBeLessThanOrEqual(viewport.height);

    await testInfo.attach("유물 원형 버튼 및 팝오버", {
      body: await page.screenshot({ fullPage: true }),
      contentType: "image/png",
    });

    // Right-clicking another relic switches popover immediately.
    await dressBtn.click({ button: "right" });
    await expect(popover).toHaveAttribute("data-relic-id", "dress_code");
    await expect(popover).toHaveAttribute("data-visual-state", "inactive");
    await expect(popover).toContainText("복장 불량");
    await expect(popover).toContainText("비활성");

    // Re-right-clicking the same relic closes the popover.
    await dressBtn.click({ button: "right" });
    await expect(popover).toHaveCount(0);

    // Escape closes the popover.
    await sugarBtn.click({ button: "right" });
    await expect(popover).toHaveAttribute("data-relic-id", "sugar");
    await expect(popover).toContainText("패시브");
    await page.keyboard.press("Escape");
    await expect(popover).toHaveCount(0);

    // Outside click closes the popover.
    await selfDefBtn.click({ button: "right" });
    await expect(popover).toHaveAttribute("data-relic-id", "self_defense");
    await page.locator(".battle-area").click({ position: { x: 4, y: 4 } });
    await expect(popover).toHaveCount(0);

    // Executing Alekhine's Battery transitions its button state from active to inactive.
    await page.locator('.board [data-square="d3"]').click();
    await page.locator(".battle-skill-bar").getByRole("button", { name: /알레킨의 포대/ }).click();
    await page.locator('.board [data-square="d1"]').click();
    await expect(batteryBtn).toHaveAttribute("data-visual-state", "inactive");
  });
}

test("활성 유물 원형 버튼 좌클릭은 1단계 주체 선택 후 2단계 대상을 고른다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await startAtNode(page, "combat", {
    encounter: 0,
    relics: ["alekhine_battery", "frontline_leap"],
    pieces: [
      { key: "rook", file: 3, rank: 5 },
      { key: "pawn", file: 2, rank: 5 }, { key: "pawn", file: 4, rank: 5 },
      { key: "pawn", file: 5, rank: 6 }, { key: "pawn", file: 7, rank: 6 },
    ],
  });
  const square = (name: string) => page.locator(`.board [data-square="${name}"]`);
  const batteryBtn = page.locator('.battle-relic-btn[data-relic-id="alekhine_battery"]');
  const leapBtn = page.locator('.battle-relic-btn[data-relic-id="frontline_leap"]');

  // Stage 1: clicking Alekhine's Battery highlights BOTH legal sources (d3 and d1), no auto-select.
  await batteryBtn.click();
  await expect(batteryBtn).toHaveAttribute("data-armed", "true");
  await expect(page.locator(".action-hint")).toContainText("위치를 바꿀 첫 번째 기물을 선택하세요.");
  await expect(square("d3")).toHaveClass(/targetable/);
  await expect(square("d1")).toHaveClass(/targetable/);

  // Clicking the armed relic button again cancels cleanly.
  await batteryBtn.click();
  await expect(batteryBtn).not.toHaveAttribute("data-armed");
  await expect(square("d3")).not.toHaveClass(/targetable/);
  await expect(square("d1")).not.toHaveClass(/targetable/);

  // Stage 1 -> Stage 2 -> Execute: click d3 as source, then d1 as target.
  await batteryBtn.click();
  await square("d3").click();
  await expect(page.locator(".action-hint")).toContainText("자리를 바꿀 상대 기물을 선택하세요.");
  await expect(square("d1")).toHaveClass(/targetable/);
  await expect(square("d3")).not.toHaveClass(/targetable/);
  await square("d1").click();
  await expect(square("d3")).toHaveAccessibleName(/백 퀸/);
  await expect(square("d1")).toHaveAccessibleName(/백 룩/);
  await expect(batteryBtn).toHaveAttribute("data-visual-state", "inactive");

  // Frontline Leap with 1 eligible piece STILL starts at Stage 1 (highlights d3, NOT g2 yet).
  await leapBtn.click();
  await expect(leapBtn).toHaveAttribute("data-armed", "true");
  await expect(page.locator(".action-hint")).toContainText("이동시킬 아군 기물을 선택하세요.");
  await expect(square("d3")).toHaveClass(/targetable/);
  await expect(square("g2")).not.toHaveClass(/targetable/);
  await square("d3").click();
  await expect(page.locator(".action-hint")).toContainText("도약할 빈 칸을 선택하세요.");
  await expect(square("g2")).toHaveClass(/targetable/);
  await square("g2").click();
  await expect(square("g2")).toHaveAccessibleName(/백 퀸/);
  await expect(square("d3")).toHaveAccessibleName(/빈 칸/);
});

test("변칙 기습 원형 버튼 좌클릭은 1단계에서 기습 가능한 기물을 강조하고 선택 후 기습 칸을 연다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await startAtNode(page, "combat", {
    encounter: 3, relics: ["irregular_ambush"],
    pieces: [{ key: "queen", file: 2, rank: 3 }],
    firstEnemyMove: { from: 11, to: 27 }, // d7 -> d5
  });
  const ambushBtn = page.locator('.battle-relic-btn[data-relic-id="irregular_ambush"]');
  const queen = page.locator('.board [data-square="c5"]');
  const target = page.locator('.board [data-square="d6"]');
  await expect(ambushBtn).toHaveAttribute("data-visual-state", "active");
  await ambushBtn.click();
  await expect(page.locator(".action-hint")).toContainText("기습을 실행할 아군 기물을 선택하세요.");
  await expect(queen).toHaveClass(/targetable/);
  await expect(target).not.toHaveAttribute("data-legal", "true");
  await queen.click();
  await expect(target).toHaveAttribute("title", /변칙 기습.*d5/);
  await expect(target).toHaveAttribute("data-legal", "true");
});

test("알레킨의 포대에 후보 기물이 여럿이면 1단계 선택 및 2단계 주체 전환 후 교환한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await startAtNode(page, "combat", {
    encounter: 0,
    relics: ["alekhine_battery"],
    pieces: [
      { key: "rook", file: 3, rank: 5 }, // d3
      { key: "rook", file: 1, rank: 7 }, // b1
    ],
  });
  const square = (name: string) => page.locator(`.board [data-square="${name}"]`);
  const batteryBtn = page.locator('.battle-relic-btn[data-relic-id="alekhine_battery"]');
  await expect(batteryBtn).toHaveAttribute("data-visual-state", "active");

  await batteryBtn.click();
  await expect(page.locator(".action-hint")).toContainText("위치를 바꿀 첫 번째 기물을 선택하세요.");
  await expect(square("d3")).toHaveClass(/targetable/);
  await expect(square("b1")).toHaveClass(/targetable/);
  await expect(square("d1")).toHaveClass(/targetable/);

  // Pick d3 first, then switch source directly to b1 in Stage 2.
  await square("d3").click();
  await expect(page.locator(".action-hint")).toContainText("자리를 바꿀 상대 기물을 선택하세요.");
  await expect(square("d1")).toHaveClass(/targetable/);
  await expect(square("b1")).not.toHaveClass(/targetable/);
  await square("b1").click();
  await expect(square("d1")).toHaveClass(/targetable/);
  await expect(square("d3")).not.toHaveClass(/targetable/);
  await square("d1").click();
  await expect(square("b1")).toHaveAccessibleName(/백 퀸/);
  await expect(square("d1")).toHaveAccessibleName(/백 룩/);
  await expect(batteryBtn).toHaveAttribute("data-visual-state", "inactive");
});
