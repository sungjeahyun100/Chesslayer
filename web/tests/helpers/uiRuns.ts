import { expect, type Page } from "@playwright/test";
import { SIMULATOR_SETTINGS_KEY, type SimulatorSettings } from "../../src/simulator/settings";
import type { NodeKind } from "../../src/types";

export async function enterMainHub(page: Page) {
  await page.getByRole("button", { name: /메인 허브 입장/ }).click();
  await expect(page.locator(".main-hub-screen")).toBeVisible();
}

export async function openDungeonSelect(page: Page) {
  await enterMainHub(page);
  await page.getByRole("button", { name: /던전 선택/ }).click();
  await expect(page.locator(".dungeon-select-screen")).toBeVisible();
}

export async function startDungeonFromTitle(page: Page, dungeonName = "오프닝") {
  await openDungeonSelect(page);
  await page
    .locator(".dungeon-card")
    .filter({ hasText: dungeonName })
    .getByRole("button", { name: new RegExp(`${dungeonName} 입장`) })
    .click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
}

export async function startChronicleFromTitle(page: Page) {
  await openDungeonSelect(page);
  await page.getByRole("button", { name: /크로니클 입장/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
}

export async function startSimulator(page: Page, settings: Partial<SimulatorSettings> = {}) {
  await page.addInitScript(({ key, settings }) => {
    localStorage.setItem(key, JSON.stringify(settings));
  }, { key: SIMULATOR_SETTINGS_KEY, settings });
  await page.goto("/battle-simulator.html");
  await page.getByRole("button", { name: "전투 시작" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
}

export async function startAtNode(page: Page, nodeKind: NodeKind, options: {
  encounter?: number;
  rewards?: { id: string; quantity: number }[];
  startPhase?: "reward" | "defeat";
  gold?: number;
  dead?: number[];
  pieces?: { key: string; file: number; rank: number }[];
  seed?: number;
} = {}) {
  await page.goto("/expedition-debugger.html");
  await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();
  await page.evaluate(async ({ nodeKind, options }) => {
    const { default: init, WebGame, encounter_catalog, expedition_debug_piece_catalog } =
      await import("/src/wasm/chesslayer_web.js");
    await init();
    const encounters = JSON.parse(encounter_catalog()) as {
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
      firstNode.spec = { type: "battle", encounter, rewards: options.rewards?.map((reward) => ({ type: "item", ...reward })) };
    }

    const config: Record<string, unknown> = {
      seed: options.seed ?? 1,
      floor: 1,
      gold: options.gold ?? 0,
      dead: options.dead ?? [],
      map: {
        nodes: [
          firstNode,
          { id: 1, row: 1, lane: 3, kind: "combat", next: [] },
        ],
        boss_policy: "victory",
      },
    };

    if (options.pieces) {
      const kinds = JSON.parse(expedition_debug_piece_catalog()) as { key: string; kind: number }[];
      config.roster = {
        upsert: options.pieces.map(({ key, ...position }, index) => ({
          id: 200 + index, kind: kinds.find((piece) => piece.key === key)!.kind, origin: position, position,
        })),
      };
    }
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
    localStorage.setItem("chesslayer.expedition-debugger.run.v2", game.export_state());
    game.free();
  }, { nodeKind, options });

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  if (!options.startPhase) {
    await page.locator(".map-node-slot.is-available .map-node").first().click();
  }
}
