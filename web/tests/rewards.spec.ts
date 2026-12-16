import { expect, test } from "@playwright/test";
import { startAtNode } from "./helpers/uiRuns";

test("획득한 보상과 남은 보상이 지도와 저장에서 유지된다", async ({ page }) => {
  await startAtNode(page, "elite", { startPhase: "reward", seed: 1, rewards: [
    { id: "imperfect_evolution_stone", quantity: 1 },
    { id: "perfect_evolution_stone", quantity: 1 },
  ] });
  const reward = page.getByRole("dialog", { name: "전투 승리" });
  const first = reward.getByRole("button", { name: /^강화석 보상 불완전한/ });
  const second = reward.getByRole("button", { name: /^강화석 보상 완전한/ });
  await first.click();
  await expect(first).toContainText("획득 완료");
  await reward.locator(".reward-continue").click();
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await page.getByRole("button", { name: /미획득 보상 확인 가능/ }).click();
  await expect(first).toBeDisabled();
  await expect(second).toBeEnabled();
  await second.click();
  await expect(second).toContainText("획득 완료");
  await reward.locator(".reward-continue").click();
  await expect(page.locator(".map-reward-badge")).toHaveCount(0);
});

test("전투 중 포획한 기물을 보상 화면에서 1~2랭크에 영입하고 새로고침 후에도 유지된다", async ({ page }) => {
  await page.goto("/expedition-debugger.html");
  await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();

  const capturedName = await page.evaluate(async () => {
    const { default: init, WebGame, encounter_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const encounters = JSON.parse(encounter_catalog()) as { index: number; dungeon_id?: string; tier: string }[];
    const candidates = encounters.filter((e) => e.tier === "normal");

    for (const enc of candidates) {
      const game = WebGame.start_expedition_debugger(JSON.stringify({
        seed: 7,
        dungeon: enc.dungeon_id ?? "opening",
        floor: 1,
      }));
      game.debug_enter_node("combat", enc.index);

      for (let step = 0; step < 12; step++) {
        const s = JSON.parse(game.snapshot()) as {
          phase: string;
          turn: number;
          effect_choice: { targets: number[] } | null;
          pieces: { id: number; owner: number; royal: boolean; cell: number; name: string }[];
          moves: { from: number; to: number }[];
        };
        if (s.phase !== "combat") break;
        if (s.effect_choice?.targets?.length) {
          game.dispatch(JSON.stringify({ type: "resolve_effect", target: s.effect_choice.targets[0] }));
          continue;
        }
        if (s.turn === 0) {
          const cap = s.moves.find((m) =>
            s.pieces.some((p) => p.owner === 1 && !p.royal && p.cell === m.to),
          );
          if (cap) {
            const victim = s.pieces.find((p) => p.owner === 1 && !p.royal && p.cell === cap.to)!;
            game.dispatch(JSON.stringify({ type: "move", from: cap.from, to: cap.to }));
            const after = JSON.parse(game.snapshot()) as {
              phase: string;
              effect_choice: { targets: number[] } | null;
              reward_offers: { reward: { type: string; name?: string } }[];
            };
            while (after.effect_choice?.targets?.length) {
              game.dispatch(JSON.stringify({ type: "resolve_effect", target: after.effect_choice.targets[0] }));
              break;
            }
            if (game.snapshot().includes('"phase":"combat"')) {
              game.debug_finish_battle(true);
            }
            const rewardSnap = JSON.parse(game.snapshot()) as {
              reward_offers: { reward: { type: string; name?: string } }[];
            };
            if (rewardSnap.reward_offers.some((o) => o.reward.type === "recruit")) {
              localStorage.setItem("chesslayer.expedition-debugger.run.v2", game.export_state());
              game.free();
              return victim.name;
            }
            game.free();
            return null;
          }
          game.dispatch(JSON.stringify({ type: "end_turn" }));
        } else {
          const rec = JSON.parse(game.recommend_enemy_battle());
          game.dispatch(JSON.stringify(rec ?? { type: "enemy_step_selected", from: null, index: null }));
        }
      }
      game.free();
    }
    return null;
  });

  expect(capturedName).not.toBeNull();
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();

  const reward = page.getByRole("dialog", { name: "전투 승리" });
  await expect(reward).toBeVisible();
  const offerBtn = reward.locator(".expedition-recruit-candidates button.expedition-recruit-candidate").first();
  await offerBtn.click();

  const emptySquare = reward.locator('.expedition-recruit-board button.expedition-recruit-square.is-empty').first();
  await emptySquare.click();
  await reward.getByRole("button", { name: "영입 확정" }).click();
  await expect(offerBtn).toContainText("영입 완료");

  await reward.locator(".reward-continue").click();
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await page.getByRole("button", { name: "원정 현황", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "원정 현황" })).toContainText(capturedName!);
});
