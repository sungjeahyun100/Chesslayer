import { expect, test } from "@playwright/test";
import { statusCatalog } from "../src/game/statusCatalog";
import { hungerStages, statusVisuals } from "../src/game/statusVisuals";
import { enterMainHub } from "./helpers/uiRuns";

test("status catalog covers active battle badges without duplicate entries", () => {
  const kinds = statusCatalog.map((status) => status.kind);
  expect(new Set(kinds).size).toBe(kinds.length);
  const active = statusVisuals({ statuses: [
    "ingredient", "blessing", "hunger", "madness", "guilt", "incapacitated", "pest", "corpse_bags",
    "spirit_bomb", "death_threshold", "bell", "temporary", "excited", "movement_god", "explosive",
  ].map((id) => ({ id, stacks: 1, label: "translated label" })), ward: true });
  for (const badge of active) {
    if (badge.kind === "hunger") continue;
    expect(statusCatalog.find((status) => status.kind === badge.kind)).toMatchObject({ name: badge.name, icon: badge.icon });
  }
  for (const [index, stage] of hungerStages.entries()) {
    const badge = statusVisuals({ statuses: [{ id: "hunger", stacks: index + 1, label: stage.label }], ward: false })[0];
    expect(badge).toMatchObject({ kind: "hunger", name: stage.name, description: stage.description, count: index + 1 });
    expect(statusCatalog.find((status) => status.kind === `hunger_${index + 1}`)).toMatchObject({
      name: stage.name, icon: badge.icon, effect: stage.description,
    });
  }
  expect(kinds).not.toContain("hunger");
  for (const unused of ["weakness", "dining", "aimed", "propellant", "entrenched_pending", "entrenched_ready", "suppressed", "reckless", "limiter", "temporary_upgrade"]) {
    expect(kinds).not.toContain(unused);
  }
});

test("compendium status list opens details and filters by name", async ({ page }) => {
  await page.goto("/");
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

  await enterMainHub(page);
  await page.getByRole("button", { name: /^도감/ }).click();
  await page.getByRole("navigation", { name: "도감 종류" }).getByRole("button", { name: /상태이상/ }).click();
  const list = page.getByRole("navigation", { name: "상태이상 선택" });
  await expect(list.getByRole("button")).toHaveCount(statusCatalog.length + encounterStatuses.length);
  for (const name of ["폭발물", "아공간", "시간정지", "은신", arbiter.name]) {
    await expect(list.getByRole("button", { name, exact: true })).toBeVisible();
  }
  await list.getByRole("button", { name: arbiter.name, exact: true }).click();
  await expect(page.locator(".compendium-status-detail h3")).toHaveText(arbiter.name);
  await expect(page.locator(".compendium-status-detail dd")).toHaveText([
    arbiter.effect, arbiter.duration, arbiter.stacking, arbiter.removal,
  ]);
  for (const stage of hungerStages) {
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
