import { expect, test } from "@playwright/test";
import {
  enterMainHub,
  openDungeonSelect,
  startChronicleFromTitle,
  startDungeonFromTitle,
} from "./helpers/uiRuns";

test("developer upgrade tree changes a piece and restores its original branch", async ({ page }) => {
  await page.goto("/");
  await enterMainHub(page);
  await page.getByRole("button", { name: "설정" }).click();
  await page.getByRole("menuitemcheckbox", { name: /개발자 모드/ }).click();
  await page.getByRole("button", { name: /^던전/ }).click();
  await page.locator('.dungeon-card[data-dungeon-id="opening"] button').click();
  await page.getByRole("button", { name: "원정 현황", exact: true }).click();
  await page.getByRole("button", { name: /아군 퀸$/ }).click();
  const tree = page.getByRole("region", { name: /강화 경로 지도/ });
  await tree.getByRole("button", { name: /가면의 귀부인 · 즉시 변경/ }).click();
  await expect(page.getByRole("button", { name: /아군 가면의 귀부인$/ })).toBeVisible();
  await tree.getByRole("button", { name: /붉은 귀부인 · 즉시 변경/ }).click();
  await expect(page.getByRole("button", { name: /아군 붉은 귀부인$/ })).toBeVisible();
  await page.reload();
  await page.getByRole("button", { name: /저장된 원정 이어하기/ }).click();
  await page.getByRole("button", { name: "원정 현황", exact: true }).click();
  await page.getByRole("button", { name: /아군 붉은 귀부인$/ }).click();
  await tree.locator('.skill-node[data-kind="5"]').click();
  await expect(page.getByRole("button", { name: /아군 퀸$/ })).toBeVisible();
});

test("던전 선택 화면에서 기본 던전(오프닝·폴리·모노)과 크로니클을 확인하고 입장할 수 있다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await openDungeonSelect(page);

  const basicCards = page.getByRole("region", { name: "기본 던전" }).locator(".dungeon-card h3");
  await expect(basicCards).toHaveText(["오프닝", "폴리", "모노"]);

  const chronicleSteps = page.getByRole("list", { name: "크로니클 던전 순서" }).locator("strong");
  await expect(chronicleSteps).toHaveText(["오프닝", "폴리", "모노"]);

  await page.goto("/");
  await startDungeonFromTitle(page, "폴리");
  await expect(page.locator(".map-heading .eyebrow")).toHaveText("단일 던전");
  await expect(page.locator(".map-heading h1")).toHaveText("폴리");

  await page.goto("/");
  await startChronicleFromTitle(page);
  await expect(page.locator(".map-heading .eyebrow")).toHaveText("크로니클 · 1/3층");
  await expect(page.locator(".map-heading h1")).toHaveText("오프닝");
  await expect(page.getByRole("list", { name: "크로니클 진행 순서" }).locator("strong")).toHaveText([
    "오프닝",
    "폴리",
    "모노",
  ]);
});

test("기본 던전 보스 클리어 시 결과 화면으로 이동하고 크로니클 보스 클리어 시 다음 층 전환을 표시한다", async ({ page }) => {
  // 1) 기본 던전(오프닝) 보스 클리어 -> 원정 결과 화면
  await page.goto("/expedition-debugger.html");
  await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();
  await page.evaluate(async () => {
    const { default: init, WebGame, encounter_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const encounters = JSON.parse(encounter_catalog()) as { index: number; dungeon_id?: string; tier: string }[];
    const openingBoss = encounters.find((e) => e.dungeon_id === "opening" && e.tier === "boss")!.index;
    const game = WebGame.start_expedition_debugger(JSON.stringify({
      seed: 19,
      dungeon: "opening",
      chronicle: false,
      floor: 1,
    }));
    game.debug_enter_node("boss", openingBoss);
    game.debug_finish_battle(true);
    localStorage.setItem("chesslayer.expedition-debugger.run.v2", game.export_state());
    game.free();
  });
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(page.locator(".battle-rewards")).toBeVisible();
  await page.getByRole("button", { name: /원정 마치기/ }).click();

  const outcome = page.locator(".outcome-result");
  await expect(outcome).toBeVisible();
  await expect(outcome).toContainText("원정 성공");
  await expect(outcome).toContainText("오프닝 정복 완료");
  await expect(outcome.getByLabel("원정 진행 결과")).toContainText("오프닝");
  await expect(outcome.getByRole("region", { name: "영구 획득 기물" })).toBeVisible();
  await expect(outcome.getByRole("region", { name: "지급된 영구 재화" })).toBeVisible();

  // 2) 크로니클 1층(오프닝) 보스 클리어 -> 층 전환 연출 -> 2층(폴리)
  await page.goto("/expedition-debugger.html");
  await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();
  await page.evaluate(async () => {
    const { default: init, WebGame, encounter_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const encounters = JSON.parse(encounter_catalog()) as { index: number; dungeon_id?: string; tier: string }[];
    const openingBoss = encounters.find((e) => e.dungeon_id === "opening" && e.tier === "boss")!.index;
    const game = WebGame.start_expedition_debugger(JSON.stringify({
      seed: 19,
      chronicle: true,
      floor: 1,
    }));
    game.debug_enter_node("boss", openingBoss);
    game.debug_finish_battle(true);
    localStorage.setItem("chesslayer.expedition-debugger.run.v2", game.export_state());
    game.free();
  });
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(page.locator(".battle-rewards")).toBeVisible();
  await page.getByRole("button", { name: "다음 층(폴리)으로 →" }).click();
  await expect(page.locator(".floor-transition")).toContainText("2 / 3층");
  await expect(page.locator(".floor-transition")).toContainText("폴리");
  await page.getByRole("button", { name: "층 전환 연출 건너뛰기" }).click();
  await expect(page.locator(".map-heading .eyebrow")).toHaveText("크로니클 · 2/3층");
  await expect(page.locator(".map-heading h1")).toHaveText("폴리");
  await expect(page.locator(".chronicle-progress-step.is-current")).toContainText("폴리");
});

test("타이틀, 메인 허브, 던전 선택 화면이 데스크톱과 모바일 뷰포트에서 가로 넘침 없이 렌더링된다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  for (const viewport of [
    { width: 1440, height: 900 },
    { width: 390, height: 844 },
  ]) {
    await page.setViewportSize(viewport);
    await page.goto("/");
    await expect(page.locator(".home")).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);

    await enterMainHub(page);
    await expect(page.locator(".hub-board-frame")).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);

    await page.getByRole("button", { name: /^던전/ }).click();
    await expect(page.locator(".dungeon-select-screen")).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  }
});

test("개발자 모드에서 재화·조각·기물 수량을 증감 및 직접 입력으로 조절하고 새로고침 후에도 유지된다", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await enterMainHub(page);

  await page.getByRole("button", { name: "설정" }).click();
  await page.getByRole("menuitemcheckbox", { name: /개발자 모드/ }).click();
  await page.keyboard.press("Escape");

  const devPanel = page.getByRole("region", { name: "개발자 모드 수량 조절" });
  await expect(devPanel).toBeVisible();

  // 버튼 증감(+10, +1, -1) 및 직접 입력 확인
  await devPanel.getByRole("button", { name: "합류 계약서 10 증가" }).click();
  await expect(page.getByTestId("join-contracts-count")).toHaveText("10장");

  await devPanel.getByRole("button", { name: "합류 계약서 1 감소" }).click();
  await expect(page.getByTestId("join-contracts-count")).toHaveText("9장");

  await page.getByTestId("dev-input-position-swaps").fill("5");
  await expect(page.getByTestId("position-swaps-count")).toHaveText("5장");

  await page.getByTestId("dev-input-join-shards").fill("60");
  await expect(page.getByTestId("join-shards-count")).toHaveText("60개");

  await devPanel.getByRole("button", { name: "위치 조각 10 증가" }).click();
  await expect(page.getByTestId("position-shards-count")).toHaveText("10개");

  // 기물 수량 추가
  await page.getByTestId("dev-piece-select").selectOption("knight");
  await page.getByTestId("dev-input-piece-count").fill("2");
  await page.getByTestId("dev-add-piece-btn").click();
  await expect(page.locator(".hub-side-menu")).toContainText("보유 2기");

  // 새로고침 후 영구 프로필 반영 확인
  await page.reload();
  await enterMainHub(page);
  await expect(page.getByTestId("join-contracts-count")).toHaveText("9장");
  await expect(page.getByTestId("position-swaps-count")).toHaveText("5장");
  await expect(page.getByTestId("join-shards-count")).toHaveText("60개");
  await expect(page.getByTestId("position-shards-count")).toHaveText("10개");
  await expect(page.locator(".hub-side-menu")).toContainText("보유 2기");

  // 인벤토리/제물방/강화방 데스크톱·모바일 가로 넘침 없음 확인
  await page.locator(".hub-side-menu").getByRole("button", { name: /인벤토리/ }).click();
  for (const viewport of [
    { width: 1440, height: 900 },
    { width: 390, height: 844 },
  ]) {
    await page.setViewportSize(viewport);
    for (const tabName of ["인벤토리", "제물방", "강화방"]) {
      await page.getByRole("tab", { name: tabName }).click();
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
    }
  }
});

test("폴리·모노 독립 클리어와 크로니클 1~3층 연속 클리어 및 재개가 동작한다", async ({ page }) => {
  for (const [dungeonId, expectedText] of [
    ["poly", "폴리 정복 완료"],
    ["mono", "모노 정복 완료"],
  ] as const) {
    await page.goto("/expedition-debugger.html");
    await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();
    await page.evaluate(async (id) => {
      const { default: init, WebGame, encounter_catalog } = await import("/src/wasm/chesslayer_web.js");
      await init();
      const encounters = JSON.parse(encounter_catalog()) as { index: number; dungeon_id?: string; tier: string }[];
      const boss = encounters.find((e) => e.dungeon_id === id && e.tier === "boss")!.index;
      const game = WebGame.start_expedition_debugger(JSON.stringify({
        seed: 23,
        dungeon: id,
        chronicle: false,
        floor: 1,
      }));
      game.debug_enter_node("boss", boss);
      game.debug_finish_battle(true);
      localStorage.setItem("chesslayer.expedition-debugger.run.v2", game.export_state());
      game.free();
    }, dungeonId);
    await page.reload();
    await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
    await page.getByRole("button", { name: /원정 마치기/ }).click();
    await expect(page.locator(".outcome-result")).toContainText("원정 성공");
    await expect(page.locator(".outcome-result")).toContainText(expectedText);
  }

  // Chronicle 1F -> 2F (with reload resume) -> 3F -> Final Victory
  await page.goto("/expedition-debugger.html");
  await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();
  await page.evaluate(async () => {
    const { default: init, WebGame, encounter_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const encounters = JSON.parse(encounter_catalog()) as { index: number; dungeon_id?: string; tier: string }[];
    const openingBoss = encounters.find((e) => e.dungeon_id === "opening" && e.tier === "boss")!.index;
    const game = WebGame.start_expedition_debugger(JSON.stringify({
      seed: 29,
      chronicle: true,
      floor: 1,
    }));
    game.debug_enter_node("boss", openingBoss);
    game.debug_finish_battle(true);
    localStorage.setItem("chesslayer.expedition-debugger.run.v2", game.export_state());
    game.free();
  });
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await page.getByRole("button", { name: "다음 층(폴리)으로 →" }).click();
  await page.getByRole("button", { name: "층 전환 연출 건너뛰기" }).click();
  await expect(page.locator(".map-heading .eyebrow")).toHaveText("크로니클 · 2/3층");

  // Reload and resume on Floor 2, then clear Poly boss -> Floor 3 (Mono) -> clear Mono boss.
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(page.locator(".map-heading h1")).toHaveText("폴리");

  await page.evaluate(async () => {
    const { default: init, WebGame, encounter_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const encounters = JSON.parse(encounter_catalog()) as { index: number; dungeon_id?: string; tier: string }[];
    const polyBoss = encounters.find((e) => e.dungeon_id === "poly" && e.tier === "boss")!.index;
    const raw = localStorage.getItem("chesslayer.expedition-debugger.run.v2")!;
    const parsed = JSON.parse(raw) as { run?: string };
    const game = WebGame.restore_state(typeof parsed.run === "string" ? parsed.run : raw);
    game.debug_enter_node("boss", polyBoss);
    game.debug_finish_battle(true);
    localStorage.setItem("chesslayer.expedition-debugger.run.v2", game.export_state());
    game.free();
  });
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await page.getByRole("button", { name: "다음 층(모노)으로 →" }).click();
  await page.getByRole("button", { name: "층 전환 연출 건너뛰기" }).click();
  await expect(page.locator(".map-heading .eyebrow")).toHaveText("크로니클 · 3/3층");
  await expect(page.locator(".map-heading h1")).toHaveText("모노");

  await page.evaluate(async () => {
    const { default: init, WebGame, encounter_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const encounters = JSON.parse(encounter_catalog()) as { index: number; dungeon_id?: string; tier: string }[];
    const monoBoss = encounters.find((e) => e.dungeon_id === "mono" && e.tier === "boss")!.index;
    const raw = localStorage.getItem("chesslayer.expedition-debugger.run.v2")!;
    const parsed = JSON.parse(raw) as { run?: string };
    const game = WebGame.restore_state(typeof parsed.run === "string" ? parsed.run : raw);
    game.debug_enter_node("boss", monoBoss);
    game.debug_finish_battle(true);
    localStorage.setItem("chesslayer.expedition-debugger.run.v2", game.export_state());
    game.free();
  });
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await page.getByRole("button", { name: /원정 마치기/ }).click();

  const outcome = page.locator(".outcome-result");
  await expect(outcome).toBeVisible();
  await expect(outcome).toContainText("원정 성공");
  await expect(outcome).toContainText("크로니클 완수");
  await expect(outcome).toContainText("보스 3기");
});
