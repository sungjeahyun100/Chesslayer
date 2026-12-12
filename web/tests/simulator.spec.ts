import { expect, test } from "@playwright/test";
import { SIMULATOR_BATTLE_KEY as battleKey, SIMULATOR_SETTINGS_KEY as settingsKey } from "../src/simulator/settings";
import { startSimulator } from "./helpers/uiRuns";

test("battle setup survives return, restart, reload, and sanitizes stale content", async ({ page }) => {
  await page.goto("/battle-simulator.html");
  await page.evaluate(() => localStorage.setItem("chesslayer.run.v1", "existing-expedition"));
  await expect(page.getByLabel("플레이어 부대")).toHaveValue("avenger");
  const target = await page.evaluate(async () => {
    const { default: init, compendium } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const entries = JSON.parse(compendium()) as { id: string; pieces: { key: string; upgrades: { to: number }[] }[] }[];
    return entries.find((entry) => entry.id === "avenger")!.pieces.find((piece) => piece.key === "pawn")!.upgrades[0].to;
  });
  await page.locator(".sim-piece-list button").filter({ hasText: "#9" }).click();
  await page.locator(`.skill-node[data-kind="${target}"]`).click();
  await page.locator(".sim-catalog:not(.sim-relics) article button").first().click();
  await page.locator(".sim-catalog:not(.sim-relics) article button").first().click();
  await page.locator(".sim-relics article button:not([disabled])").first().click();
  await page.getByLabel("층 필터").selectOption("final");
  await page.locator(".sim-encounter-list button").click();
  const before = await page.evaluate((key) => JSON.parse(localStorage.getItem(key)!), settingsKey);
  await page.getByRole("button", { name: "전투 시작" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await page.getByRole("button", { name: "전투 재시작" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await page.getByRole("button", { name: "설정으로 돌아가기" }).click();
  expect(await page.evaluate((key) => JSON.parse(localStorage.getItem(key)!), settingsKey)).toEqual(before);
  await expect(page.locator(".sim-piece-list button").filter({ hasText: "#9" })).toContainText("→");
  await page.getByRole("button", { name: "전투 시작" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await page.getByRole("button", { name: "설정으로 돌아가기" }).click();
  await page.reload();
  await expect(page.locator(".sim-launch")).toBeVisible();
  await expect(page.locator(".sim-enemy-detail")).toContainText("최종 결전");
  expect(await page.evaluate((key) => JSON.parse(localStorage.getItem(key)!), settingsKey)).toEqual(before);
  expect(await page.evaluate(() => localStorage.getItem("chesslayer.run.v1"))).toBe("existing-expedition");

  await page.evaluate(({ key, before, target }) => localStorage.setItem(key, JSON.stringify({ ...before,
    deck: [...before.deck, "removed-card", "removed-card"], relics: [...before.relics, "removed-relic", before.relics[0]],
    upgrades: { ...before.upgrades, 9: 999999, 999: target },
  })), { key: settingsKey, before, target });
  await page.reload();
  await expect(page.locator(".sim-launch")).toBeVisible();
  const cleaned = await page.evaluate((key) => JSON.parse(localStorage.getItem(key)!), settingsKey);
  expect(cleaned.deck).toEqual(before.deck);
  expect(cleaned.relics).toEqual(before.relics);
  expect(cleaned.upgrades).toEqual({});
  expect(cleaned.squad).toBe(before.squad);
  expect(cleaned.encounter).toBe(before.encounter);
});

test("시뮬레이터가 현재 전투를 이어하고 초기 상태로 재시작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await startSimulator(page, { encounter: 0, deck: ["pawn_order"], relics: [] });
  const savedBattle = () => page.evaluate((key) => JSON.parse(localStorage.getItem(key)!), battleKey);
  const opening = await savedBattle();
  expect(opening.current).toBe(opening.initial);
  const initial = JSON.parse(opening.initial);
  expect(initial.current.session.type).toBe("simulator");

  const order = page.locator(".hand [data-card-id]");
  const pawn = page.locator('.board [data-square="a2"]');
  const destination = page.locator('.board [data-square="a3"]');
  await order.click();
  await pawn.click();
  await pawn.click();
  await destination.click();
  await expect(destination).toHaveAccessibleName(/백 폰/);
  const moved = await savedBattle();
  expect(moved.initial).toBe(opening.initial);
  expect(moved.current).not.toBe(opening.initial);

  await page.reload();
  await page.getByRole("button", { name: "저장된 전투 이어하기" }).click();
  await expect(destination).toHaveAccessibleName(/백 폰/);
  await expect(order).toHaveCount(0);
  expect(await savedBattle()).toEqual(moved);
  await page.getByRole("button", { name: "전투 재시작" }).click();
  await expect(pawn).toHaveAccessibleName(/백 폰/);
  await expect(order).toHaveCount(1);
  expect(await savedBattle()).toEqual(opening);

  const wrongSlot = { ...opening, current: JSON.stringify({
    ...initial, current: { ...initial.current, session: { type: "run" } },
  }) };
  await page.evaluate(({ key, battle }) => localStorage.setItem(key, JSON.stringify(battle)), { key: battleKey, battle: wrongSlot });
  await page.reload();
  await expect(page.getByRole("status").filter({ hasText: "저장 슬롯과 일치하지 않습니다" })).toBeVisible();
  await expect(page.getByRole("button", { name: "저장된 전투 이어하기" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "전투 시작" })).toBeEnabled();
  expect(await savedBattle()).toEqual(wrongSlot);
});
