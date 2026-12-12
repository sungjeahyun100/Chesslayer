import { expect, test } from "@playwright/test";
import type { EnemyWorkerReply } from "../src/enemyWorker";
import { startSimulator } from "./helpers/uiRuns";

test("카드로 이동한 뒤 요청과 일치하는 적 Worker 응답으로 플레이어 턴이 돌아온다", { tag: "@smoke" }, async ({ page }) => {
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
  await startSimulator(page, { encounter: 0, deck: ["pawn_order"], relics: [] });
  await page.locator(".hand [data-card-id]").click();
  const pawn = page.locator('.board [data-square="a2"]');
  await pawn.click();
  await pawn.click();
  const destination = page.locator('.board [data-square="a3"]');
  await expect(destination).toHaveAttribute("data-legal", "true");
  await destination.click();
  await expect(destination).toHaveAccessibleName(/백 폰/);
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
      squad: "avenger", encounter: 0, seed: 19, deck: ["pawn_order"],
      relics: ["strawberry_ice_cream"], upgrades: [],
    }));
    const worker = new Worker("/src/enemyWorker.ts", { type: "module" });
    try {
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
  expect(result.announcedIntents.length).toBeGreaterThan(0);
  expect(result.sentIntents).toEqual(result.announcedIntents);
  expect(result.ticket.request_id).toBe("9007199254740993");
  expect(result.liveRecommendation).not.toBeNull();
  expect(result.response).toEqual({ ticket: result.ticket, recommendation: result.liveRecommendation });
  expect(result.after).toBe(result.before);
});
