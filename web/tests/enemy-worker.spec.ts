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

test("보너스 행마가 있는 자유 탐색에서 Worker와 메인 스레드의 추천이 일치한다", async ({ page }) => {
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
        remainingIntents: payload.remaining_intents,
        bonusMoves: payload.battle.state.mechanics.enemy_bonus_moves,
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
  expect(result.remainingIntents).toBeNull();
  expect(result.bonusMoves).toBe(4);
  expect(result.ticket.request_id).toBe("9007199254740993");
  expect(result.liveRecommendation).not.toBeNull();
  expect(result.response).toEqual({ ticket: result.ticket, recommendation: result.liveRecommendation });
  expect(result.after).toBe(result.before);
});

test("축복받은 적이 시체를 포획한 다음 턴에 추가 행동권을 사용한다", async ({ page }) => {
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
    Worker.prototype.postMessage = function (request: string) {
      const { ticket, battle } = JSON.parse(request);
      const searches = JSON.parse(document.documentElement.dataset.enemySearches ?? "[]") as number[];
      searches.push(battle.state.turn.actions_left);
      document.documentElement.dataset.enemySearches = JSON.stringify(searches);
      if (searches.length > 1) return postMessage.call(this, request);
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
  const endTurn = page.getByRole("button", { name: "턴 종료", exact: true });
  await endTurn.click();
  await expect(page.getByTestId("turn")).toContainText("나의 턴");
  await endTurn.click();
  await expect.poll(async () => {
    const searches = await page.locator("html").getAttribute("data-enemy-searches");
    return (JSON.parse(searches ?? "[]") as number[]).slice(0, 3);
  }, { timeout: 10_000 }).toEqual([1, 5, 4]);
});
