import { expect, type Page } from "@playwright/test";
import { SIMULATOR_SETTINGS_KEY, type SimulatorSettings } from "../../src/simulator/settings";
import type { NodeKind } from "../../src/types";

export async function enterMainHub(page: Page) {
  const guest = page.getByRole("button", { name: "게스트 로그인" });
  const skip = page.getByRole("button", { name: "안내 건너뛰기" });
  const hub = page.getByRole("main", { name: "메인 허브" });
  await expect(guest.or(skip).or(hub)).toBeVisible();
  if (await guest.isVisible()) {
    await guest.click();
    await expect(skip.or(hub)).toBeVisible();
  }
  if (await skip.isVisible()) await skip.click();
  await expect(hub.locator('[data-room-id="main"]')).toBeVisible();
}

export async function openCompendiumFromHub(page: Page) {
  await enterMainHub(page);
  const board = page.getByRole("main", { name: "메인 허브" }).locator(".board");
  // Deselect King (cell 60), select Queen (cell 70), move to e9 (cell 26), then strike compendium lectern (cell 24)
  for (const cell of [60, 70, 26, 24]) {
    await board.locator(`[data-cell="${cell}"]`).click();
  }
  await expect(page.locator(".codex-shell")).toBeVisible();
}

export async function startExpeditionFromHub(page: Page) {
  await enterMainHub(page);
  const hub = page.getByRole("main", { name: "메인 허브" });
  // Walk King north from f6 (5,5) -> f11 (5,0) north door into 8x7 expedition room
  for (const sq of ["f7", "f8", "f9", "f10", "f11"]) {
    await hub.locator(`[data-lobby-square="${sq}"]`).click();
  }
  await expect(hub).toHaveAttribute("data-room-id", "expedition");
  // King lands directly inside 8x2 zone (4,5) -> '원정 시작' is immediately enabled (no E6 rule)
  await page.getByRole("button", { name: "원정 시작", exact: true }).click();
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
  relics?: string[];
  firstEnemyMove?: { from: number; to: number };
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
      relics: options.relics ?? [],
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
    if (options.startPhase || options.firstEnemyMove) {
      game.dispatch(JSON.stringify({ type: "select_node", id: 0 }));
      if (options.firstEnemyMove) {
        game.dispatch(JSON.stringify({ type: "end_turn" }));
        const { from, to } = options.firstEnemyMove;
        const index = JSON.parse(game.inspect_enemy(from)).moves.findIndex((move: { to: number }) => move.to === to);
        if (index < 0) throw new Error(`테스트의 적 행마가 유효하지 않습니다 (${from} → ${to})`);
        game.dispatch(JSON.stringify({ type: "enemy_step_selected", from, index }));
      }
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
  if (!options.startPhase && !options.firstEnemyMove) {
    await page.locator(".map-node-slot.is-available .map-node").first().click();
  }
}
