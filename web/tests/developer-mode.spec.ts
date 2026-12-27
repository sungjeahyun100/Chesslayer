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
  await enterMainHub(page);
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

test("로그인, 메인 허브, 던전 선택 화면이 데스크톱과 모바일 뷰포트에서 가로 넘침 없이 렌더링된다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  for (const viewport of [
    { width: 1440, height: 900 },
    { width: 390, height: 844 },
  ]) {
    await page.setViewportSize(viewport);
    await page.goto("/");
    await expect(page.getByRole("main", { name: "로그인" })).toBeVisible();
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
  await expect(page.getByTestId("dev-input-join-contracts")).toHaveValue("10");

  await devPanel.getByRole("button", { name: "합류 계약서 1 감소" }).click();
  await expect(page.getByTestId("dev-input-join-contracts")).toHaveValue("9");

  await page.getByTestId("dev-input-position-swaps").fill("5");
  await expect(page.getByTestId("dev-input-position-swaps")).toHaveValue("5");

  await page.getByTestId("dev-input-join-shards").fill("60");
  await expect(page.getByTestId("dev-input-join-shards")).toHaveValue("60");

  await devPanel.getByRole("button", { name: "위치 조각 10 증가" }).click();
  await expect(page.getByTestId("dev-input-position-shards")).toHaveValue("10");

  // 기물 수량 추가
  await page.getByTestId("dev-piece-select").selectOption("knight");
  await page.getByTestId("dev-input-piece-count").fill("2");
  await page.getByTestId("dev-add-piece-btn").click();
  await expect(page.locator(".hub-side-menu")).toContainText("보유 2기");

  // 새로고침 후 영구 프로필 반영 확인
  await page.reload();
  await enterMainHub(page);
  await expect(page.getByTestId("dev-input-join-contracts")).toHaveValue("9");
  await expect(page.getByTestId("dev-input-position-swaps")).toHaveValue("5");
  await expect(page.getByTestId("dev-input-join-shards")).toHaveValue("60");
  await expect(page.getByTestId("dev-input-position-shards")).toHaveValue("10");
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

test("개발자 모드 OFF에서는 시작 진영 개발자 도구가 숨겨지고 기존 우클릭 상세창이 유지된다", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await enterMainHub(page);

  await expect(page.locator(".dev-board-toolbar")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "진영 비우기" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "기본 진영 복원" })).toHaveCount(0);

  const d1 = page.locator('.hub-board-square[data-square="d1"]');
  await d1.click();
  await expect(d1).toHaveAttribute("aria-label", /퀸/);

  await d1.click({ button: "right" });
  const inspection = page.getByRole("dialog", { name: "퀸 상세정보" });
  await expect(inspection).toBeVisible();
  await inspection.getByRole("button", { name: "닫기" }).click();
  await expect(inspection).toHaveCount(0);
  await expect(d1).toHaveAttribute("aria-label", /퀸/);
  await expect(page.locator(".hub-side-menu")).toContainText("보유 0기");
});

test("개발자 모드 ON에서 시작 진영 반환·제거·비우기와 2단계 기본 진영 복원이 동작하고 로얄 기물은 유지된다", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await enterMainHub(page);
  await page.getByRole("button", { name: "설정" }).click();
  await page.getByRole("menuitemcheckbox", { name: /개발자 모드/ }).click();
  await page.keyboard.press("Escape");

  let toolbar = page.getByRole("region", { name: "시작 진영 개발자 도구" });
  await expect(toolbar).toBeVisible();
  await expect(toolbar).toContainText("좌클릭: 삭제 / Shift+좌클릭: 인벤토리 반환");
  await expect(toolbar).toContainText("로얄 기물 유지");
  await expect(toolbar.getByRole("button", { name: "진영 비우기" })).toBeEnabled();
  await expect(toolbar.getByRole("button", { name: "전체삭제" })).toBeEnabled();
  await expect(toolbar.getByRole("button", { name: "기본 진영 복원" })).toHaveAttribute(
    "title",
    /인벤토리로 반환/,
  );

  // 모바일 폭에서도 개발자 툴바와 로얄 안내가 가로 넘침을 만들지 않는다.
  await page.setViewportSize({ width: 390, height: 844 });
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
  ).toBe(true);
  await page.setViewportSize({ width: 1440, height: 1000 });

  const d1 = page.locator('.hub-board-square[data-square="d1"]');
  const e1 = page.locator('.hub-board-square[data-square="e1"]');
  await d1.click();
  const pieceConfirm = page.getByRole("alertdialog", { name: "진영 기물 삭제 확인" });
  await expect(pieceConfirm).toBeVisible();
  await expect(pieceConfirm).toContainText("정말");
  await expect(pieceConfirm).toContainText("삭제하시겠습니까");
  await expect(d1).toHaveAttribute("aria-label", /퀸/);
  await pieceConfirm.getByRole("button", { name: "취소" }).click();
  await expect(pieceConfirm).toHaveCount(0);
  await expect(d1).toHaveAttribute("aria-label", /퀸/);
  await d1.click();
  await page
    .getByRole("alertdialog", { name: "진영 기물 삭제 확인" })
    .getByRole("button", { name: "삭제 확인" })
    .click();
  await expect(d1).toHaveAttribute("aria-label", /빈 칸/);
  await expect(page.locator(".hub-side-menu")).toContainText("보유 0기");
  await expect(page.locator(".hub-hint-banner")).toContainText("완전히 제거");

  // 로얄 기물은 좌클릭/Shift+좌클릭으로도 삭제·반환되지 않는다.
  await e1.click();
  await expect(e1).toHaveAttribute("aria-label", /킹.*로얄/);
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await expect(page.locator(".hub-hint-banner")).toContainText(
    "로얄 기물은 진영에서 제거할 수 없습니다",
  );
  await expect(toolbar.getByRole("button", { name: "진영 비우기" })).toBeDisabled();
  await expect(toolbar.getByRole("button", { name: "전체삭제" })).toBeDisabled();
  await e1.click({ modifiers: ["Shift"] });
  await expect(e1).toHaveAttribute("aria-label", /킹.*로얄/);
  await expect(page.locator(".hub-side-menu")).toContainText("보유 0기");

  // 개발자 모드에서도 우클릭은 상세 정보를 연다.
  await e1.click({ button: "right" });
  const kingInspection = page.getByRole("dialog", { name: /킹 상세정보/ });
  await expect(kingInspection).toBeVisible();
  await kingInspection.getByRole("button", { name: "닫기" }).click();

  // 로얄만 남은 상태도 저장·복원된다.
  await page.reload();
  await enterMainHub(page);
  toolbar = page.getByRole("region", { name: "시작 진영 개발자 도구" });
  await expect(toolbar).toBeVisible();
  await expect(page.locator('.hub-board-square[data-square="d1"]')).toHaveAttribute(
    "aria-label",
    /빈 칸/,
  );
  await expect(page.locator('.hub-board-square[data-square="e1"]')).toHaveAttribute(
    "aria-label",
    /킹.*로얄/,
  );
  await expect(toolbar.getByRole("button", { name: "진영 비우기" })).toBeDisabled();
  await expect(toolbar.getByRole("button", { name: "전체삭제" })).toBeDisabled();
  await expect(page.locator(".hub-side-menu")).toContainText("보유 0기");

  // 기본 진영 복원: 1차 클릭 후 3초 타임아웃으로 원래 라벨 복귀
  const resetButton = toolbar.getByRole("button", { name: "기본 진영 복원" });
  const confirmButton = toolbar.getByRole("button", { name: "정말 복원? (재클릭)" });
  await resetButton.click();
  await expect(confirmButton).toBeVisible();
  await expect(resetButton).toBeVisible({ timeout: 5_000 });

  // 포커스 아웃 시에도 원래 라벨 복귀
  await resetButton.click();
  await expect(confirmButton).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(resetButton).toBeVisible();

  // 2차 클릭으로 기본 시작 진영 복원, 로얄과 기존 보유 기물 유지
  await resetButton.click();
  await expect(confirmButton).toBeVisible();
  await confirmButton.click();
  await expect(page.locator('.hub-board-square[data-square="d1"]')).toHaveAttribute(
    "aria-label",
    /퀸/,
  );
  await expect(page.locator('.hub-board-square[data-square="e1"]')).toHaveAttribute(
    "aria-label",
    /킹.*로얄/,
  );
  await expect(toolbar.getByRole("button", { name: "진영 비우기" })).toBeEnabled();
  await expect(toolbar.getByRole("button", { name: "전체삭제" })).toBeEnabled();
  await expect(page.locator(".hub-side-menu")).toContainText("보유 0기");
  await expect(page.locator(".hub-hint-banner")).toContainText("기본 시작 진영으로 복원");

  // Shift+좌클릭으로 비로얄 기물을 인벤토리로 반환한다.
  await d1.click({ modifiers: ["Shift"] });
  await expect(d1).toHaveAttribute("aria-label", /빈 칸/);
  await expect(page.getByRole("dialog", { name: "퀸 상세정보" })).toHaveCount(0);
  await expect(page.locator(".hub-side-menu")).toContainText("보유 1기");
  await expect(page.locator(".hub-hint-banner")).toContainText("인벤토리로 반환");

  // 전체삭제: 확인 후 비로얄 기물을 진영과 인벤토리에서 삭제하고 로얄은 유지한다.
  await resetButton.click();
  await confirmButton.click();
  await expect(d1).toHaveAttribute("aria-label", /퀸/);
  await toolbar.getByRole("button", { name: "전체삭제" }).click();
  const allDeleteConfirm = page.getByRole("alertdialog", { name: "진영 전체 삭제 확인" });
  await expect(allDeleteConfirm).toBeVisible();
  await expect(allDeleteConfirm).toContainText("모든 비로얄 기물");
  await allDeleteConfirm.getByRole("button", { name: "취소" }).click();
  await expect(d1).toHaveAttribute("aria-label", /퀸/);
  await toolbar.getByRole("button", { name: "전체삭제" }).click();
  await page
    .getByRole("alertdialog", { name: "진영 전체 삭제 확인" })
    .getByRole("button", { name: "전체 삭제 확인" })
    .click();
  await expect(d1).toHaveAttribute("aria-label", /빈 칸/);
  await expect(e1).toHaveAttribute("aria-label", /킹.*로얄/);
  await expect(toolbar.getByRole("button", { name: "전체삭제" })).toBeDisabled();
  await expect(page.locator(".hub-side-menu")).toContainText("보유 1기");
  await expect(page.locator(".hub-hint-banner")).toContainText("시작 진영에서 삭제");

  // 기본 진영 복원 후 진영 비우기: 비로얄 기물만 인벤토리로 반환하고 로얄은 유지한다.
  await resetButton.click();
  await confirmButton.click();
  await expect(d1).toHaveAttribute("aria-label", /퀸/);
  const clearButton = toolbar.getByRole("button", { name: "진영 비우기" });
  await expect(clearButton).toBeEnabled();
  await clearButton.click();
  await expect(d1).toHaveAttribute("aria-label", /빈 칸/);
  await expect(e1).toHaveAttribute("aria-label", /킹.*로얄/);
  await expect(clearButton).toBeDisabled();
  await expect(page.locator(".hub-side-menu")).toContainText("보유 2기");
  await expect(page.locator(".hub-hint-banner")).toContainText(
    "로얄 기물을 제외한 모든 기물을 인벤토리로 반환",
  );

  // 인벤토리 합류 탭의 부대 보드에서도 같은 개발자 도구가 노출된다.
  await page
    .locator(".hub-side-menu")
    .getByRole("button", { name: /^인벤토리/ })
    .click();
  await expect(page.locator(".inventory-screen")).toBeVisible();
  await page.getByRole("tab", { name: "합류" }).click();
  const squadPanel = page.getByRole("region", { name: "부대 보드" });
  await expect(squadPanel.getByRole("region", { name: "시작 진영 개발자 도구" })).toBeVisible();
  await expect(squadPanel.getByRole("button", { name: "진영 비우기" })).toBeDisabled();
  await expect(squadPanel.getByRole("button", { name: "전체삭제" })).toBeDisabled();
  await page.setViewportSize({ width: 390, height: 844 });
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
  ).toBe(true);
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.getByRole("button", { name: "← 메인 허브로 돌아가기" }).click();

  // 개발자 모드를 끄면 개발자 도구가 사라지고 좌클릭/우클릭 기본 동작으로 돌아간다.
  await expect(page.locator(".main-hub-screen")).toBeVisible();
  await toolbar.getByRole("button", { name: "기본 진영 복원" }).click();
  await confirmButton.click();
  await expect(page.locator('.hub-board-square[data-square="d1"]')).toHaveAttribute(
    "aria-label",
    /퀸/,
  );

  await page.getByRole("button", { name: "설정" }).click();
  await page.getByRole("menuitemcheckbox", { name: /개발자 모드/ }).click();
  await page.keyboard.press("Escape");
  await expect(page.locator(".dev-board-toolbar")).toHaveCount(0);
  await page.locator('.hub-board-square[data-square="d1"]').click();
  await expect(page.locator('.hub-board-square[data-square="d1"]')).toHaveAttribute(
    "aria-label",
    /퀸/,
  );
  await page.locator('.hub-board-square[data-square="d1"]').click({ button: "right" });
  await expect(page.getByRole("dialog", { name: "퀸 상세정보" })).toBeVisible();
});

test("개발자 모드 인벤토리에서 좌클릭 확인 삭제와 전체삭제가 동작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await enterMainHub(page);
  await page.getByRole("button", { name: "설정" }).click();
  await page.getByRole("menuitemcheckbox", { name: /개발자 모드/ }).click();
  await page.keyboard.press("Escape");
  await page.locator(".hub-side-menu").getByRole("button", { name: /^인벤토리/ }).click();
  await expect(page.locator(".inventory-screen")).toBeVisible();

  // 테스트 기물 2기 지급
  await page.getByTestId("dev-piece-select").selectOption("knight");
  await page.getByTestId("dev-input-piece-count").fill("2");
  await page.getByTestId("dev-add-piece-btn").click();
  const squares = page.locator(".inventory-board-square[data-owned-piece-id]");
  await expect(squares).toHaveCount(2);

  const toolbar = page.getByRole("region", { name: "개발자 모드 인벤토리 도구" });
  await expect(toolbar).toContainText("좌클릭: 기물 삭제");
  await expect(toolbar.getByRole("button", { name: "전체삭제" })).toBeEnabled();

  // 좌클릭하면 즉시 삭제하지 않고 확인을 묻는다.
  await squares.first().click();
  const pieceConfirm = page.getByRole("alertdialog", { name: "기물 삭제 확인" });
  await expect(pieceConfirm).toBeVisible();
  await expect(pieceConfirm).toContainText("정말");
  await expect(pieceConfirm).toContainText("삭제하시겠습니까");
  await expect(squares).toHaveCount(2);
  await pieceConfirm.getByRole("button", { name: "취소" }).click();
  await expect(pieceConfirm).toHaveCount(0);
  await expect(squares).toHaveCount(2);

  await squares.first().click();
  await page
    .getByRole("alertdialog", { name: "기물 삭제 확인" })
    .getByRole("button", { name: "삭제 확인" })
    .click();
  await expect(squares).toHaveCount(1);
  await expect(page.locator(".inventory-board-toolbar")).toContainText("보유 기물 1기");
  await expect(page.locator(".hub-hint-banner")).toContainText("인벤토리에서 삭제");

  // 전체삭제도 확인 후 실행한다.
  await toolbar.getByRole("button", { name: "전체삭제" }).click();
  const allConfirm = page.getByRole("alertdialog", { name: "인벤토리 전체 삭제 확인" });
  await expect(allConfirm).toBeVisible();
  await expect(allConfirm).toContainText("모든 기물");
  await allConfirm.getByRole("button", { name: "취소" }).click();
  await expect(squares).toHaveCount(1);
  await toolbar.getByRole("button", { name: "전체삭제" }).click();
  await page
    .getByRole("alertdialog", { name: "인벤토리 전체 삭제 확인" })
    .getByRole("button", { name: "전체 삭제 확인" })
    .click();
  await expect(squares).toHaveCount(0);
  await expect(toolbar.getByRole("button", { name: "전체삭제" })).toBeDisabled();
  await expect(page.locator(".hub-hint-banner")).toContainText("모든 기물을 삭제");

  // 삭제 결과가 저장된다.
  await page.reload();
  await enterMainHub(page);
  await expect(page.locator(".hub-side-menu")).toContainText("보유 0기");
});
