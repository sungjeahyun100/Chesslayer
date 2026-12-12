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
  squad?: string;
  encounter?: number;
  startPhase?: "reward" | "defeat";
  gold?: number;
  dead?: number[];
  seed?: number;
} = {}) {
  await page.goto("/expedition-debugger.html");
  await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();
  await page.evaluate(async ({ nodeKind, options }) => {
    const { default: init, WebGame, simulator_catalog, encounter_catalog_for_mode } =
      await import("/src/wasm/chesslayer_web.js");
    await init();
    const squads = JSON.parse(simulator_catalog()).squads as {
      id: string;
      deck: string[];
      relics: string[];
    }[];
    const squad = squads.find((item) => item.id === (options.squad ?? "avenger"))!;
    const encounters = JSON.parse(encounter_catalog_for_mode(squad.id)) as {
      index: number;
      floor: number;
      tier: "normal" | "elite" | "boss";
    }[];
    const tierMap: Partial<Record<NodeKind, "normal" | "elite" | "boss">> = {
      combat: "normal",
      elite: "elite",
      boss: "boss",
    };
    const tier = tierMap[nodeKind];
    const encounter = tier
      ? options.encounter ?? encounters.find((item) => item.tier === tier && item.floor === 1)?.index ?? null
      : null;

    const firstNode: Record<string, unknown> = {
      id: 0,
      row: 0,
      lane: 3,
      kind: nodeKind,
      next: [1],
    };
    if (tier && encounter !== null) {
      firstNode.spec = { type: "battle", encounter };
    }

    const config: Record<string, unknown> = {
      squad: squad.id,
      seed: options.seed ?? 1,
      floor: 1,
      gold: options.gold ?? 0,
      deck: squad.deck,
      relics: squad.relics,
      dead: options.dead ?? [],
      map: {
        nodes: [
          firstNode,
          { id: 1, row: 1, lane: 3, kind: "combat", next: [] },
        ],
        boss_policy: "victory",
      },
    };

    const game = WebGame.start_expedition_debugger(JSON.stringify(config));
    if (options.startPhase) {
      game.dispatch(JSON.stringify({ type: "select_node", id: 0 }));
      if (options.startPhase === "reward") {
        game.debug_finish_battle(true);
      } else if (options.startPhase === "defeat") {
        if (tier) game.debug_finish_battle(false);
        else game.debug_end_run();
      }
    }
    localStorage.setItem("chesslayer.expedition-debugger.run.v1", game.export_state());
    game.free();
  }, { nodeKind, options });

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  if (!options.startPhase) {
    await page.locator(".map-node-slot.is-available .map-node").first().click();
  }
}
