import { expect, test, type Page } from "@playwright/test";
import { enterMainHub } from "./helpers/uiRuns";

const profileKey = "chesslayer.profile.v1";
const runKey = "chesslayer.run.v2";

async function seedOutcomeRun(
  page: Page,
  options: {
    floor: number;
    phase: "victory" | "defeat";
    abandoned?: boolean;
    clearedStages: number;
    bossesDefeated?: number;
    elitesDefeated?: number;
    priorDiscoveries?: { key: string; count: number };
    recruitedKey?: string;
    runId: string;
  },
) {
  await page.goto("/");
  await page.evaluate(
    async ({ profileKey, runKey, options }) => {
      const { default: init, WebGame, WebProfile } = await import("/src/wasm/chesslayer_web.js");
      await init();
      const profile = new WebProfile();
      if (options.priorDiscoveries) {
        profile.developer_add_discoveries(
          options.priorDiscoveries.key,
          options.priorDiscoveries.count,
        );
      }
      const game = WebGame.start_expedition(42, profile, options.runId);
      const floorTemplate = WebGame.start_expedition_debugger(
        JSON.stringify({ seed: 42, floor: options.floor }),
      );
      try {
        const save = JSON.parse(game.export_state());
        const templateMap = JSON.parse(floorTemplate.export_state()).current.map;
        save.current.map = templateMap;
        const nodes = templateMap.nodes;
        const path: number[] = [];
        let node = nodes[0];
        while (node) {
          path.push(node.id);
          node = nodes[node.next[0]];
        }
        const wonBoss = options.phase === "victory";
        const expectedBosses = options.floor - 1 + (wonBoss ? 1 : 0);
        const usedPath = wonBoss ? path : options.clearedStages > 0 ? path.slice(0, -1) : [];
        const currentId = usedPath.at(-1) ?? null;
        save.current.floor = options.floor;
        save.current.traversal = {
          ...save.current.traversal,
          path: usedPath,
          completed: usedPath,
          current_node: currentId,
          last_cleared_node: options.clearedStages > 0 ? currentId : null,
          last_counted_node: options.clearedStages > 0 ? currentId : null,
          cleared_stages: String(options.clearedStages),
          bosses_defeated: options.bossesDefeated ?? expectedBosses,
          prior_floor_elites: options.elitesDefeated ?? 0,
        };
        if (options.abandoned) {
          save.current.abandoned = true;
        }
        if (options.recruitedKey) {
          save.current.recruited_pieces.push({
            piece_id: 3_000_000,
            piece: options.recruitedKey,
            source: "rest",
          });
          save.current.next_recruit_id = 3_000_001;
        }
        save.current.phase = { type: options.phase };
        localStorage.setItem(profileKey, profile.export_state());
        localStorage.setItem(runKey, JSON.stringify({ run: JSON.stringify(save) }));
      } finally {
        floorTemplate.free();
        game.free();
        profile.free();
      }
    },
    { profileKey, runKey, options },
  );
  await page.reload();
  await enterMainHub(page);
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(page.locator(".outcome-result")).toBeVisible();
}

async function readSavedSettlementTotal(page: Page) {
  return page.evaluate((key) => {
    const profile = JSON.parse(localStorage.getItem(key)!);
    const settlements = Object.values(profile.settlements) as {
      reward: { total: number; floor_reward: number; elite_bonus: number; boss_bonus: number; growth_bonus: number; completion_bonus: number; abandon_penalty: number; reached_floor: number; abandoned: boolean };
    }[];
    return settlements[0]?.reward ?? null;
  }, profileKey);
}

test("승리(10층 완주): 트랙 도착·완주 보너스·해금 카드·합계 일치", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await seedOutcomeRun(page, {
    floor: 10,
    phase: "victory",
    clearedStages: 50,
    elitesDefeated: 2,
    priorDiscoveries: { key: "pawn", count: 2 },
    recruitedKey: "pawn",
    runId: "outcome-victory-10",
  });

  const reward = await readSavedSettlementTotal(page);
  expect(reward).not.toBeNull();
  expect(reward!.completion_bonus).toBe(150);

  const track = page.locator(".floor-track");
  await expect(track).toHaveAttribute("data-reached-floor", "10");
  await expect(track).toHaveAttribute("data-current-floor", "10");
  await expect(track).toHaveAttribute("data-end-kind", "victory");
  await expect(page.getByTestId("floor-arrival-badge")).toContainText("완주");

  await expect(page.locator('[data-row-id="floor"]')).toContainText(`+${reward!.floor_reward} C`);
  await expect(page.locator('[data-row-id="kills"]')).toContainText(`+${reward!.elite_bonus + reward!.boss_bonus} C`);
  await expect(page.locator('[data-row-id="completion"]')).toContainText("+150 C");
  await expect(page.getByTestId("settlement-total")).toHaveText(`+${reward!.total.toLocaleString()} C`);

  const progress = page.getByRole("region", { name: "기물 해금 진척도" });
  await expect(progress).toContainText("2 → 3 / 3");
  await expect(progress).toContainText("제작 해금!");

  await expect(page.getByRole("button", { name: "로비로 돌아가기" })).toBeVisible();
});

test("중도 패배(4층): 클릭 스킵으로 즉시 최종 상태 전환 및 합계 일치", async ({ page }) => {
  await seedOutcomeRun(page, {
    floor: 4,
    phase: "defeat",
    clearedStages: 12,
    elitesDefeated: 1,
    runId: "outcome-defeat-4",
  });

  const reward = await readSavedSettlementTotal(page);
  expect(reward).not.toBeNull();

  const result = page.locator(".outcome-result");
  await expect(result).toHaveAttribute("data-animation-state", "playing");
  await result.click({ position: { x: 24, y: 24 } });
  await expect(result).toHaveAttribute("data-animation-state", "done");

  const track = page.locator(".floor-track");
  await expect(track).toHaveAttribute("data-reached-floor", "4");
  await expect(track).toHaveAttribute("data-current-floor", "4");
  await expect(track).toHaveAttribute("data-end-kind", "defeat");
  await expect(page.getByTestId("floor-arrival-badge")).toContainText("패배");
  await expect(page.getByTestId("settlement-total")).toHaveText(`+${reward!.total.toLocaleString()} C`);
});

test("1승 이상 포기(6층): Space 스킵 및 -20% 포기 패널티 표시", async ({ page }) => {
  await seedOutcomeRun(page, {
    floor: 6,
    phase: "defeat",
    abandoned: true,
    clearedStages: 5,
    elitesDefeated: 1,
    runId: "outcome-abandon-win-6",
  });

  const reward = await readSavedSettlementTotal(page);
  expect(reward).not.toBeNull();
  expect(reward!.abandoned).toBe(true);
  expect(reward!.abandon_penalty).toBeGreaterThan(0);

  const result = page.locator(".outcome-result");
  await expect(result).toHaveAttribute("data-animation-state", "playing");
  await page.keyboard.press("Space");
  await expect(result).toHaveAttribute("data-animation-state", "done");

  const track = page.locator(".floor-track");
  await expect(track).toHaveAttribute("data-reached-floor", "6");
  await expect(track).toHaveAttribute("data-current-floor", "6");
  await expect(track).toHaveAttribute("data-end-kind", "abandoned");
  await expect(page.getByTestId("floor-arrival-badge")).toContainText("포기");

  const penaltyRow = page.locator('[data-row-id="abandon"]');
  await expect(penaltyRow).toContainText("원정 포기 패널티 (-20%)");
  await expect(penaltyRow).toContainText(`-${reward!.abandon_penalty} C`);
  await expect(page.getByTestId("settlement-total")).toHaveText(`+${reward!.total.toLocaleString()} C`);
});

test("0승 포기(1층): 전투 승리 기록 없음 0 C 및 모바일 가로 넘침 없음", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 390, height: 844 });
  await seedOutcomeRun(page, {
    floor: 1,
    phase: "defeat",
    abandoned: true,
    clearedStages: 0,
    runId: "outcome-abandon-zero-1",
  });

  const reward = await readSavedSettlementTotal(page);
  expect(reward).not.toBeNull();
  expect(reward!.total).toBe(0);

  const track = page.locator(".floor-track");
  await expect(track).toHaveAttribute("data-reached-floor", "1");
  await expect(track).toHaveAttribute("data-end-kind", "abandoned");
  await expect(page.getByTestId("floor-arrival-badge")).toContainText("포기");

  const penaltyRow = page.locator('[data-row-id="abandon"]');
  await expect(penaltyRow).toContainText("전투 승리 기록 없음");
  await expect(penaltyRow).toContainText("0 C");
  await expect(page.getByTestId("settlement-total")).toHaveText("0 C");
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});
