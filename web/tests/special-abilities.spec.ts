import { expect, test } from "@playwright/test";
import { combatPresentationSteps, type CombatPlan } from "../src/game/combatPlan";
import type { CombatEvent, Snapshot } from "../src/types";
import { startAtNode } from "./helpers/uiRuns";

// null means the snapshot or a separate event (e.g. shotgun) presents the result.
const plans: [string, string, CombatPlan["kind"] | null][] = [
  ["shoot", "direct_shot", "tracer"],
  ["shoot", "blast_shot", "blast_shot"],
  ["shoot", "penetrating_shot", "penetrating_shot"],
  ["self_destruct", "explosion", "blast"],
  ["self_destruct", "nuclear_explosion", "nuke"],
  ["corpse_throw", "plague", "plague"],
  ["feast", "grant_move_rights", null],
  ["sacrifice", "sacrifice", null],
  ["typhoon_shift", "shift", null],
  ["king_reposition", "shuffle", null],
  ["king_reposition", "reposition", null],
  ["boss_shot", "shotgun", null],
  ["boss_reload", "reload", null],
  ["plant_explosive", "plant_explosive", "plant_explosive"],
  ["ignite_explosives", "ignite_explosives", "ignite_explosives"],
  ["position_shift", "position_shift", "position_shift"],
  ["unequal_exchange", "unequal_exchange", "unequal_exchange"],
  ["vampirism", "vampirism", "vampirism"],
  ["space_expansion", "space_expansion", "space_expansion_open"],
  ["time_stop", "time_stop", "time_stop_start"],
  ["space_erasure", "space_erasure", "space_erasure"],
  ["annihilation", "annihilation", "annihilation"],
  ["build_barrier", "build_barrier", null],
  ["alekhine_battery", "reposition", null],
  ["frontline_leap", "reposition", null],
  ["custom:test", "test", null],
];

test("occupied targets never turn stationary abilities into capture lunges", () => {
  for (const [action_id, effect_id, expected] of plans) {
    const key = expected === "nuke" ? "tactical_nuke_drone" : "actor";
    const before = { phase: "combat", pieces: [{ id: 1, cell: 52, key }, { id: 2, cell: 36 }] } as Snapshot;
    const event: CombatEvent = {
      kind: "action_resolved", action_id, effect_id, actor_id: 1, from: 52, destination: 52,
      targets: [{ cell: 36, piece_id: 2 }], result: "none", path: [52, 36], area: [36],
      relocations: action_id === "position_shift" ? [{ piece_id: 1, from: 52, to: 36 }] : [],
    };
    const plan = combatPresentationSteps(before, { ...before, combat_events: [event] })[0]?.plan;
    expect(plan?.kind ?? null, effect_id).toBe(expected);
    if (expected === "plague") {
      expect(plan).toMatchObject({ origin: 52, target: 36, blast: [36], actor: { cell: 52 } });
      expect(plan!.impact).toBeGreaterThan(0);
      expect(plan!.duration).toBeGreaterThan(plan!.impact);
      const redacted = { ...event, targets: [], area: [], path: [52] };
      expect(combatPresentationSteps(before, { ...before, combat_events: [redacted] })).toHaveLength(0);
      const empty = { ...event, targets: [{ cell: 36, piece_id: null }] };
      expect(combatPresentationSteps(before, { ...before, combat_events: [empty] })[0].plan)
        .toMatchObject({ kind: "plague", origin: 52, target: 36 });
    }
  }
});

test("all active effects in the engine catalog have presentation expectations", async ({ page }) => {
  await page.goto("/expedition-debugger.html");
  const entries = await page.evaluate(async () => {
    const { default: init, compendium } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const pieces: { abilities: { id: string; effect_id: string }[] }[] = JSON.parse(compendium());
    return pieces.flatMap(piece => piece.abilities.map(a => [a.id, a.effect_id]));
  });
  expect(entries.length).toBeGreaterThan(0);
  for (const pair of entries) expect(plans.map(([id, effect]) => [id, effect])).toContainEqual(pair);
});

for (const width of [1440, 390]) {
  test(`시체 투척 점유 칸의 역병과 기물 상태 · ${width}px`, async ({ page }, info) => {
    await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
    await startAtNode(page, "combat", { encounter: 3, pieces: [{ key: "slaughter_cart", file: 0, rank: 6 }] });
    const cart = page.locator('.board [data-square="a2"]');
    const target = page.locator('.board [data-square="a7"]');
    const skill = page.locator('.battle-skill-bar [data-ability-id="corpse_throw"]');
    await page.locator(".ed-floating-trigger").click();
    await page.getByRole("button", { name: /기물 상태이상 편집 모드/ }).click();
    await cart.click();
    const editor = page.getByRole("dialog", { name: /상태이상 실시간 편집/ });
    await editor.getByLabel("레거시 상태 표시").check();
    await editor.getByRole("button", { name: "시체자루 증가" }).click();
    await editor.getByRole("button", { name: "상태이상 편집 닫기" }).click();
    await page.locator(".ed-edit-mode-pill").getByRole("button", { name: "끄기" }).click();
    await cart.click();
    await expect(skill).toHaveAttribute("data-state", "usable");
    await skill.click();
    await expect(target).toHaveClass(/targetable/);
    await page.keyboard.press("Escape");
    await expect(target).not.toHaveClass(/targetable/);
    await expect(page.locator('.piece[data-cell="48"] [data-status="corpse_bags"]')).toBeVisible();
    await cart.click();
    await skill.click();
    await expect(target).toHaveClass(/targetable/);
    await page.screenshot({ path: info.outputPath("before.png") });
    await page.clock.install();
    await page.clock.pauseAt(new Date());
    await target.click();
    await expect(page.locator(".combat-plague-shell")).toBeVisible();
    await expect(page.locator(".combat-moving-piece")).toHaveCount(0);
    await expect(page.locator('.piece[data-cell="48"]')).toBeVisible();
    await page.clock.runFor(450);
    await expect(page.locator(".combat-plague-impact")).toBeAttached();
    await page.clock.runFor(900);
    await page.clock.resume();
    await expect(target).toHaveAccessibleName(/역병 2라운드/);
    const badge = page.locator('.plague-overlay[data-cell="8"]');
    await expect(badge).toHaveText("☣ 2");
    await expect(badge).toHaveCSS("pointer-events", "none");
    const layer = page.locator(".board .piece-layer");
    const zIndex = (node: HTMLElement | SVGElement) => Number(getComputedStyle(node).zIndex);
    expect(await badge.evaluate(zIndex)).toBeGreaterThan(await layer.evaluate(zIndex));
    const victim = page.locator('.piece[data-cell="8"]');
    await expect(victim.locator('[data-status="ingredient"]')).toBeVisible();
    await expect(victim.locator('[data-status="pest"] .board-status-count')).toHaveText("3");
    await expect(page.locator('[data-status="corpse_bags"]')).toHaveCount(0);
    await page.screenshot({ path: info.outputPath("after.png") });
    await target.hover();
    await page.keyboard.press("i");
    const detail = page.getByRole("dialog", { name: /상세정보/ });
    await expect(detail).toContainText("식재료");
    await expect(detail).toContainText("페스트");
  });
}

test("가드맨은 빈 칸을 선택해 방벽을 설치한다", async ({ page }) => {
  await startAtNode(page, "combat", { encounter: 3, pieces: [{ key: "guardsman", file: 0, rank: 6 }] });
  await page.locator('.board [data-square="a2"]').click();
  const skill = page.locator('.battle-skill-bar [data-ability-id="build_barrier"]');
  await expect(skill).toHaveAttribute("data-state", "usable");
  await skill.click();
  const target = page.locator('.board [data-square="a3"]');
  await expect(target).toHaveClass(/targetable/);
  await target.click();
  await expect(target).toHaveAccessibleName(/방벽/);
});
