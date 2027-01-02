import { expect, test } from "@playwright/test";
import { loadStatusCatalog, statusCatalog } from "../src/game/statusCatalog";
import { hungerStages, statusVisuals } from "../src/game/statusVisuals";
import { openCompendiumFromHub } from "./helpers/uiRuns";

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  loadStatusCatalog(await page.evaluate(async () => {
    const { default: init, status_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    return JSON.parse(status_catalog());
  }));
});

test("status catalog covers active battle badges without duplicate entries", () => {
  const kinds = statusCatalog.map((status) => status.kind);
  expect(new Set(kinds).size).toBe(kinds.length);
  const active = statusVisuals({ statuses: [
    "ingredient", "blessing", "hunger", "madness", "guilt", "incapacitated", "pest", "corpse_bags",
    "bell", "temporary", "explosive", "desperation", "frenzy", "leap_discount", "free_move",
  ].map((id) => ({ id, stacks: 1, label: "translated label" })), ward: true });
  for (const badge of active) {
    if (badge.kind === "hunger") continue;
    expect(statusCatalog.find((status) => status.kind === badge.kind)).toMatchObject({ name: badge.name, icon: badge.icon });
    expect(badge.description.length).toBeGreaterThan(0);
  }
  for (const [index, stage] of hungerStages().entries()) {
    const badge = statusVisuals({ statuses: [{ id: "hunger", stacks: index + 1, label: stage.label }], ward: false })[0];
    expect(badge).toMatchObject({ kind: "hunger", name: stage.name, description: stage.description, count: index + 1 });
    expect(statusCatalog.find((status) => status.kind === `hunger_${index + 1}`)).toMatchObject({
      name: stage.name, icon: badge.icon, effect: stage.description,
    });
  }
  expect(kinds).not.toContain("hunger");
  for (const unused of [
    "weakness", "dining", "aimed", "propellant", "entrenched_pending", "entrenched_ready",
    "suppressed", "reckless", "limiter", "temporary_upgrade",
    "spirit_bomb", "death_threshold", "excited", "movement_god", "move_rights", "disarmed",
  ]) {
    expect(kinds).not.toContain(unused);
  }
});

test("compendium status list opens details and filters by name", async ({ page }) => {
  const encounterStatuses = await page.evaluate(async () => {
    const { default: init, encounter_status_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    return JSON.parse(encounter_status_catalog()) as {
      kind: string; name: string; icon: string; effect: string; duration: string; stacking: string; removal: string;
    }[];
  });
  const arbiter = encounterStatuses.find((status) => status.kind === "arbiter")!;
  expect(arbiter.effect).toContain("아군과 적군 모든 기물");
  expect(arbiter.effect).toContain("행마한 기물의 진영 턴");

  await openCompendiumFromHub(page);
  await page.getByRole("navigation", { name: "도감 종류" }).getByRole("button", { name: /상태이상/ }).click();
  const list = page.getByRole("navigation", { name: "상태이상 선택" });
  await expect(list.getByRole("button")).toHaveCount(statusCatalog.length + encounterStatuses.length);
  for (const name of ["폭발물", "아공간", "시간정지", "은신", "자폭", "광란", "전선 도약", "무료 이동", arbiter.name]) {
    await expect(list.getByRole("button", { name, exact: true })).toBeVisible();
  }
  for (const name of ["자폭", "광란", "전선 도약", "무료 이동"]) {
    await list.getByRole("button", { name, exact: true }).click();
    await expect(page.locator(".compendium-status-detail h3")).toHaveText(name);
    const entry = statusCatalog.find((s) => s.name === name)!;
    const fields = [entry.effect, entry.duration!, entry.stacking!, entry.removal!];
    expect(fields.every(Boolean)).toBe(true);
    await expect(page.locator(".compendium-status-detail dd")).toHaveText(fields);
  }
  await list.getByRole("button", { name: arbiter.name, exact: true }).click();
  await expect(page.locator(".compendium-status-detail h3")).toHaveText(arbiter.name);
  await expect(page.locator(".compendium-status-detail dd")).toHaveText([
    arbiter.effect, arbiter.duration, arbiter.stacking, arbiter.removal,
  ]);
  for (const stage of hungerStages()) {
    await list.getByRole("button", { name: stage.name, exact: true }).click();
    await expect(page.locator(".compendium-status-detail h3")).toHaveText(stage.name);
    await expect(page.locator(".compendium-status-detail dd").first()).toHaveText(stage.description);
  }
  await page.getByRole("searchbox", { name: "상태이상 찾기" }).fill("아비터");
  await expect(list.getByRole("button")).toHaveCount(1);
  await expect(page.locator(".compendium-status-detail h3")).toHaveText(arbiter.name);

  await page.getByRole("searchbox", { name: "상태이상 찾기" }).fill("호신");
  await expect(list.getByRole("button")).toHaveCount(1);
  await expect(page.locator(".compendium-status-detail h3")).toHaveText("호신용품");
});
