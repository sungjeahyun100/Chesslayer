import { expect, test } from "@playwright/test";
import type { EnemyWorkerReply } from "../src/enemyWorker";
import { startSimulator } from "./helpers/uiRuns";

test("마나로 이동한 뒤 요청과 일치하는 적 Worker 응답으로 플레이어 턴이 돌아온다", { tag: "@smoke" }, async ({ page }) => {
  await page.addInitScript(() => {
    const postMessage = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (request: string) {
      const { ticket } = JSON.parse(request);
      for (const field of ["session_id", "revision", "request_id"]) {
        this.dispatchEvent(new MessageEvent("message", {
          data: { ticket: { ...ticket, [field]: "0" }, recommendation: null },
        }));
      }
      postMessage.call(this, request);
    };
  });
  await startSimulator(page, { encounter: 0, relics: [] });
  const queen = page.locator('.board [data-square="d1"].square');
  await queen.click();
  const destination = page.locator('.board [data-square="d2"].square');
  await expect(destination).toHaveAttribute("data-legal", "true");
  await destination.click();
  await expect(destination).toHaveAccessibleName(/백 퀸/);
  const worker = page.waitForEvent("worker", w => w.url().includes("enemyWorker"));
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await expect(page.getByTestId("turn")).toContainText("적의 턴");
  await worker;
  await expect(page.getByTestId("turn")).toContainText("나의 턴");
});

test("전투 스냅샷 Worker의 추천과 행동 예고가 메인 스레드와 일치한다", async ({ page }) => {
  await page.goto("/battle-simulator.html");
  await expect(page.getByRole("button", { name: "전투 시작" })).toBeEnabled();
  const result = await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const game = WebGame.start_simulator(JSON.stringify({
      encounter: 19, seed: 17,
      relics: ["strawberry_ice_cream"], upgrades: [],
    }));
    const worker = new Worker("/src/enemyWorker.ts", { type: "module" });
    try {
      game.dispatch('{"type":"end_turn"}');
      const captureIndex = JSON.parse(game.inspect_enemy(11)).moves.findIndex(
        (move: { captures: number[] }) => move.captures.includes(19),
      );
      game.dispatch(JSON.stringify({ type: "enemy_step_selected", from: 11, index: captureIndex }));
      const announced = JSON.parse(game.snapshot()).enemy_intents;
      const before = game.dispatch('{"type":"end_turn"}');
      const request = game.battle_search_request(9007199254740993n);
      const response = await new Promise<EnemyWorkerReply>((resolve, reject) => {
        worker.onmessage = ({ data }) => resolve(data);
        worker.onerror = (event) => reject(new Error(event.message));
        worker.postMessage(request);
      });
      if ("error" in response) throw new Error(response.error);
      const payload = JSON.parse(request);
      return {
        requestKeys: Object.keys(payload).sort(),
        battleEvents: payload.battle.events,
        relics: payload.battle.state.mechanics.relics,
        sentIntents: payload.remaining_intents.map(({ intent }: { intent: { type: string; data?: { ability: string } } }) => ({
          type: intent.type, ability: intent.data?.ability ?? null,
        })),
        announcedIntents: announced.map(({ type, ability }: { type: string; ability?: string }) => ({
          type, ability: ability ?? null,
        })),
        response,
        ticket: payload.ticket,
        liveRecommendation: JSON.parse(game.recommend_enemy_battle()),
        before,
        after: game.snapshot(),
      };
    } finally {
      worker.terminate();
      game.free();
    }
  });
  expect(result.requestKeys).toEqual(["battle", "remaining_intents", "ticket", "tier", "victory_revives_roster"]);
  expect(result.battleEvents).toEqual([]);
  expect(result.relics).toContain("strawberry_ice_cream");
  expect(result.announcedIntents).toHaveLength(5);
  expect(result.announcedIntents.slice(1)).toEqual(Array(4).fill({ type: "move", ability: null }));
  expect(result.sentIntents).toEqual(result.announcedIntents);
  expect(result.ticket.request_id).toBe("9007199254740993");
  expect(result.liveRecommendation).not.toBeNull();
  expect(result.response).toEqual({ ticket: result.ticket, recommendation: result.liveRecommendation });
  expect(result.after).toBe(result.before);
});

test("축복받은 적의 시체 포획 뒤 추가 행마가 행동 예고에 표시된다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/battle-simulator.html");
  const captureIndex = await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const game = WebGame.start_simulator(JSON.stringify({ encounter: 19, seed: 17, relics: [], upgrades: [] }));
    try {
      game.dispatch('{"type":"end_turn"}');
      return JSON.parse(game.inspect_enemy(11)).moves.findIndex(
        (move: { captures: number[] }) => move.captures.includes(19),
      );
    } finally {
      game.free();
    }
  });
  expect(captureIndex).toBeGreaterThanOrEqual(0);
  await page.addInitScript((index) => {
    const postMessage = Worker.prototype.postMessage;
    let first = true;
    Worker.prototype.postMessage = function (request: string) {
      if (!first) return postMessage.call(this, request);
      first = false;
      const { ticket } = JSON.parse(request);
      this.dispatchEvent(new MessageEvent("message", {
        data: { ticket, recommendation: { type: "enemy_step_selected", from: 11, index } },
      }));
    };
    const randomValues = crypto.getRandomValues.bind(crypto);
    crypto.getRandomValues = (array) => {
      if (array instanceof Uint32Array && array.length === 1) {
        array[0] = 17;
        return array;
      }
      return randomValues(array);
    };
  }, captureIndex);
  await startSimulator(page, { encounter: 19, relics: [] });
  const slots = page.getByTestId("enemy-intent").getByRole("listitem");
  await expect(slots).toHaveCount(1);
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await expect(slots).toHaveCount(5);
  await expect(page.getByTestId("turn")).toContainText("나의 턴");
  await expect(slots.filter({ hasText: "행마" })).toHaveCount(4);
});
