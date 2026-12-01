import { expect, type Page } from "@playwright/test";
import { SIMULATOR_SETTINGS_KEY, type SimulatorSettings } from "../../src/simulator/settings";
import type { NodeKind } from "../../src/types";

export async function startSimulator(page: Page, settings: Partial<SimulatorSettings> = {}) {
  await page.addInitScript(({ key, settings }) => {
    localStorage.setItem(key, JSON.stringify({ squad: "avenger", ...settings }));
  }, { key: SIMULATOR_SETTINGS_KEY, settings });
  await page.goto("/battle-simulator.html");
  await page.getByRole("button", { name: "전투 시작" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
}

export async function startAtNode(page: Page, nodeKind: NodeKind, options: {
  startPhase?: "reward" | "defeat";
  gold?: number;
  dead?: number[];
  seed?: number;
} = {}) {
  await page.addInitScript((settings) => {
    localStorage.setItem("chesslayer.expedition-debugger.settings.v1.extra", JSON.stringify(settings));
  }, { nodeKind, ...options });
  await page.goto("/expedition-debugger.html");
  await page.getByRole("button", { name: "설정으로 원정 시작" }).click();
}
