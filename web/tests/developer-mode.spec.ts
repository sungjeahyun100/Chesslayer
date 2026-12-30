import { expect, test } from "@playwright/test";
import { enterMainHub, startExpeditionFromHub } from "./helpers/uiRuns";

test("층 보상 수령 후 새 지도로 이동하고 10층 보상 후에는 원정을 완수한다", async ({ page }) => {
  for (const floor of [1, 5, 10]) {
    await page.emulateMedia({ reducedMotion: floor === 1 ? "no-preference" : "reduce" });
    await page.goto("/expedition-debugger.html");
    await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();
    await page.evaluate(async (floor) => {
      const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
      await init();
      const game = WebGame.start_expedition_debugger(JSON.stringify({ seed: 19, floor }));
      try {
        const map = JSON.parse(game.snapshot()).map;
        const boss = JSON.parse(game.debug_jump(floor, map.rows - 1)).map.nodes.find(
          (node: { available: boolean; kind: string }) => node.available && node.kind === "boss",
        );
        game.dispatch(JSON.stringify({ type: "select_node", id: boss.id }));
        game.debug_finish_battle(true);
        localStorage.setItem("chesslayer.expedition-debugger.run.v2", game.export_state());
      } finally {
        game.free();
      }
    }, floor);
    await page.reload();
    await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
    const reward = page.getByRole("dialog", { name: "전투 승리" });
    const stone = reward.getByRole("button", { name: /^강화석 보상 완전한/ });
    await stone.click();
    await expect(stone).toBeDisabled();
    if (floor < 10) {
      await page.getByRole("button", { name: /다음 층으로/ }).click();
      await expect(page.locator(".act-map-screen")).toHaveAttribute("data-floor", String(floor + 1));
      await expect(page.locator(".map-heading h1")).toHaveText(`${floor + 1}층 / 10층`);
      await expect(page.locator('.map-node[data-row="0"]:enabled').first()).toBeInViewport();
      await expect(page.locator('.map-node[data-kind="boss"]')).toHaveCount(1);
      await expect(page.locator(".map-node-slot.is-visited, .map-node-slot.is-current")).toHaveCount(0);
      await expect(page.locator(".inventory-panel")).toContainText("완전한 진화석");
      await page.locator(".ed-floating-trigger").click();
      await expect(page.getByRole("button", { name: "현재 노드 다시 시작" })).toBeDisabled();
      await expect(page.locator(".outcome-result")).toHaveCount(0);
    } else {
      await page.getByRole("button", { name: /원정 마치기/ }).click();
      const outcome = page.locator(".outcome-result");
      await expect(outcome).toContainText("원정 완수");
      await expect(outcome).toContainText("도달 층수 10층 · 연습 원정");
    }
  }
});

test("메인 허브에서 데스크톱·모바일 모두 단일 보스와 상단 HUD가 있는 1층 지도로 입장한다", async ({ page }) => {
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
    await expect(page.getByRole("group", { name: "출정 준비 보드 1~2랭크" })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);

    await startExpeditionFromHub(page);
    const heading = page.locator(".map-heading");
    await expect(heading.getByRole("heading")).toHaveText("1층 / 10층");
    await expect(page.locator(".expedition-gold")).toHaveCount(1);
    await expect(heading.getByLabel("보유 금화 0")).toBeInViewport();
    await expect(page.getByText(/금화 0|원정 영역/)).toHaveCount(0);
    await expect(heading.getByRole("button", { name: "원정 현황" })).toBeInViewport();
    await expect(heading.getByRole("button", { name: "원정 포기" })).toBeInViewport();
    await expect(page.locator('.map-node[data-row="0"]:enabled').first()).toBeInViewport();
    const boss = page.locator('.map-node[data-kind="boss"]');
    await expect(boss).toHaveCount(1);
    await expect(boss).toHaveAttribute("data-next", "");
    await page.evaluate(() => window.scrollTo(0, 0));
    await expect(boss).toBeInViewport();
    await expect(heading).toBeInViewport();
    const box = (await boss.boundingBox())!;
    expect(box.y).toBeGreaterThan((await heading.boundingBox())!.height);
    expect(Math.abs(box.x + box.width / 2 - viewport.width / 2)).toBeLessThan(1);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  }
});

test("개발자 모드 전용 공장 초기화는 2단계 확인 후 신규 유저 상태로 완전히 되돌린다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  const resetLabel = "공장 초기화 (신규 유저 상태)";
  const confirmMessage =
    "프로필, 메타 재화, 해금 기록, 진행 중인 원정, 튜토리얼 상태가 모두 삭제되고 신규 유저 최초 진입 상태로 돌아갑니다. 계속하시겠습니까?";

  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/");
  await enterMainHub(page);

  // 1. 일반 모드에서는 로비 설정 및 인게임 원정 현황에 공장 초기화 버튼이 노출되지 않는다.
  await page.getByRole("button", { name: "설정", exact: true }).click();
  await expect(page.locator("#hub-settings")).toBeVisible();
  await expect(page.getByRole("button", { name: resetLabel })).toHaveCount(0);

  // 2. 개발자 모드를 켜고 메타 재화, 발견 기록, 뽑기, 원정 진행 상태를 만든다.
  await page.getByRole("button", { name: /개발자 모드/ }).click();
  await expect(page.getByRole("button", { name: resetLabel })).toBeVisible();
  await page.locator(".hub-developer summary").click();
  const currencyForm = page.locator(".hub-developer form").first();
  await currencyForm.locator('input[name="amount"]').fill("500");
  await currencyForm.getByRole("button", { name: "잔액 설정" }).click();
  await expect(page.getByLabel("메타 재화")).toContainText("500 C");

  const discoveryForm = page.locator(".hub-developer form").nth(1);
  await discoveryForm.locator('select[name="piece"]').selectOption("pawn");
  await discoveryForm.locator('input[name="count"]').fill("3");
  await discoveryForm.getByRole("button", { name: "획득 기록 추가" }).click();
  await page.getByRole("button", { name: "설정", exact: true }).click();

  await page.getByRole("button", { name: "로비 뽑기로 이동" }).click();
  await page.getByRole("button", { name: /기물 뽑기/ }).click();
  await expect(page.getByRole("dialog", { name: "기물 획득" })).toBeVisible();
  await page.getByRole("button", { name: "확인", exact: true }).click();
  await page.getByRole("button", { name: "출정 보드", exact: true }).click();
  await expect(page.getByRole("button", { name: /보관함 1기/ })).toBeVisible();

  // 원정 시작 전에 일반 모드 상태에서 버튼이 숨겨지는지 한 번 더 확인한다.
  await startExpeditionFromHub(page);
  await expect(page.locator(".act-map-screen")).toBeVisible();
  await expect(await page.evaluate(() =>
    Object.keys(localStorage).some((key) => key.startsWith("chesslayer.")),
  )).toBe(true);

  // 3. 인게임 원정 현황에서 2단계 확인 모달의 취소가 상태를 보존하는지 확인한다.
  await page.getByRole("button", { name: "원정 현황" }).click();
  const statusDialog = page.getByRole("dialog", { name: "원정 현황" });
  await expect(statusDialog.getByRole("button", { name: resetLabel })).toBeVisible();
  await statusDialog.getByRole("button", { name: resetLabel }).click();

  const resetDialog = page.getByRole("dialog", { name: "공장 초기화 확인" });
  await expect(resetDialog).toContainText(confirmMessage);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await resetDialog.getByRole("button", { name: "취소", exact: true }).click();
  await expect(resetDialog).toHaveCount(0);
  await expect(statusDialog).toBeVisible();

  // Escape 키로 취소해도 원정 현황 창이 함께 닫히지 않아야 한다.
  await statusDialog.getByRole("button", { name: resetLabel }).click();
  await expect(resetDialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(resetDialog).toHaveCount(0);
  await expect(statusDialog).toBeVisible();

  // 모바일 뷰포트에서도 확인 모달이 가로 넘침 없이 표시되는지 확인한다.
  await page.setViewportSize({ width: 390, height: 844 });
  await statusDialog.getByRole("button", { name: resetLabel }).click();
  await expect(resetDialog).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);

  // 4. 초기화 실행 시 즉시 타이틀 화면으로 돌아가고 모든 chesslayer.* 저장 키가 삭제된다.
  await resetDialog.getByRole("button", { name: "초기화 실행" }).click();
  await expect(page.getByRole("button", { name: "게스트 로그인" })).toBeVisible();
  const storageKeys = await page.evaluate(() => ({
    local: Object.keys(localStorage).filter((key) => key.startsWith("chesslayer.")),
    session: Object.keys(sessionStorage).filter((key) => key.startsWith("chesslayer.")),
  }));
  expect(storageKeys.local).toEqual([]);
  expect(storageKeys.session).toEqual([]);

  // 5. 재진입 시 온보딩(베타 안내)부터 신규 유저 상태로 표시되는지 확인한다.
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.getByRole("button", { name: "게스트 로그인" }).click();
  await expect(page.getByRole("main", { name: "베타 안내" })).toBeVisible();
  await page.getByRole("button", { name: "안내 건너뛰기" }).click();

  const assertCleanHub = async () => {
    const hub = page.getByRole("main", { name: "메인 허브" });
    await expect(hub).toBeVisible();
    await expect(page.getByLabel("메타 재화")).toContainText("0 C");
    await expect(page.getByLabel("최고 도달 층수")).toContainText("—");
    await expect(page.getByRole("button", { name: /보관함 0기/ })).toBeVisible();
    await expect(hub.locator(".hub-formation-info")).toContainText("편성 2 / 16");
    await expect(page.getByRole("button", { name: "저장된 원정 이어하기" })).toHaveCount(0);
    await expect(hub.locator(".hub-ascension summary")).toContainText("승천 0단계");
    const board = page.getByRole("group", { name: "출정 준비 보드 1~2랭크" });
    await expect(board.getByRole("button", { name: "d1 퀸" })).toBeVisible();
    await expect(board.getByRole("button", { name: "e1 킹" })).toBeVisible();

    await page.getByRole("button", { name: "설정", exact: true }).click();
    await expect(page.getByRole("button", { name: /개발자 모드/ })).toContainText("꺼짐");
    await expect(page.getByRole("button", { name: resetLabel })).toHaveCount(0);
    await page.getByRole("button", { name: "설정", exact: true }).click();
  };

  await assertCleanHub();

  // 6. 새로고침(F5) 후에도 이전 데이터가 되살아나지 않는다.
  await page.reload();
  await enterMainHub(page);
  await assertCleanHub();

  // 7. 로비 설정 메뉴에서도 개발자 모드로 켠 뒤 공장 초기화 실행 흐름을 확인한다.
  await page.getByRole("button", { name: "설정", exact: true }).click();
  await page.getByRole("button", { name: /개발자 모드/ }).click();
  await page.getByRole("button", { name: resetLabel }).click();
  await expect(page.locator("#hub-settings")).not.toBeVisible();
  await expect(page.getByRole("dialog", { name: "공장 초기화 확인" })).toBeVisible();
  await page.getByRole("dialog", { name: "공장 초기화 확인" }).getByRole("button", { name: "초기화 실행" }).click();
  await expect(page.getByRole("button", { name: "게스트 로그인" })).toBeVisible();
});
