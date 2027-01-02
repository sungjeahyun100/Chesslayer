import { expect, test } from "@playwright/test";
import { enterMainHub, startAtNode } from "./helpers/uiRuns";

test("원정 디버거에서 퀸의 일반 행마와 포획에 마나가 3씩 든다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await startAtNode(page, "combat", { encounter: 3 });
  const mana = page.getByTestId("mana-readout");
  await expect(mana).toHaveText("4/4");

  const d2 = page.locator('.board .square[data-square="d2"]');
  await page.locator('.board .square[data-square="d1"]').click();
  await expect(d2.getByText("마나 3")).toBeVisible();

  const d7 = page.locator('.board .square[data-square="d7"]');
  const enemy = page.locator('.board .piece.owner-1[data-cell="11"]');
  await expect(enemy).toBeVisible();
  await expect(d7.getByText("마나 3")).toBeVisible();
  await d7.click();
  await expect(mana).toHaveText("1/4");
  await expect(enemy).toHaveCount(0);
  await expect(page.locator('.board .piece.owner-0[data-cell="11"]')).toBeVisible();
});

test("커스텀 원정 편성, 프리셋, 전투 편집과 상태 저장·복원을 검증한다", { tag: "@smoke" }, async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("chesslayer.run.v1", "untouched-campaign"));
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/expedition-debugger.html");

  await expect(page.getByRole("heading", { name: "커스텀 원정 편성실" })).toBeVisible();
  // JSON 및 개발자 내부 검사 UI가 노출되지 않아야 한다.
  await expect(page.getByText("상태 전이 비교기")).toHaveCount(0);
  await expect(page.getByText("JSON 내보내기")).toHaveCount(0);
  await expect(page.getByText("전체 엔진 내부 상태")).toHaveCount(0);

  // 전역 기물 팔레트에서 몬스터 기물을 보드에 배치하고 상태이상을 부여한다.
  await page.getByRole("tab", { name: "몬스터" }).click();
  const paletteItem = page.locator(".ed-palette-item").filter({ hasText: "신성 불사조" });
  await expect(paletteItem).toBeVisible();
  await paletteItem.click();
  await page.locator('.ed-editor-board-frame .board [data-square="a4"]').click();
  const statusCard = page.getByRole("complementary", { name: /설정 카드/ });
  await expect(statusCard).toBeVisible();
  await statusCard.getByRole("button", { name: "가호 부여" }).click();
  await expect(statusCard.getByRole("button", { name: "가호 해제" })).toBeVisible();

  // 원정 경로 빌더에서 노드와 보스 겹침 방지를 확인한다.
  await page.getByRole("button", { name: /2\. 원정 경로 빌더/ }).click();
  await expect(page.getByRole("region", { name: "커스텀 원정 경로 에디터" })).toBeVisible();
  // 보스 행(4단계)에는 빈 레인 추가 버튼이 노출되지 않아 겹치지 않는다.
  const row4AddButtons = page.locator('[aria-label^="4단계"][aria-label$="에 지점 추가"]');
  await expect(row4AddButtons).toHaveCount(0);

  // 시나리오 프리셋 저장·복제·불러오기를 검증한다.
  await page.getByRole("button", { name: /시나리오 프리셋/ }).click();
  await page.getByLabel("프리셋 이름").fill("테스트 시나리오");
  await page.getByRole("button", { name: "현재 편성 저장" }).click();
  await expect(page.locator(".ed-preset-card")).toHaveCount(1);
  await page.getByRole("button", { name: "복제" }).click();
  await expect(page.locator(".ed-preset-card")).toHaveCount(2);
  await page.getByRole("button", { name: "불러오기" }).first().click();
  await expect(page.getByRole("dialog", { name: "시나리오 프리셋" })).toHaveCount(0);

  // 원정 시작 후 일반 원정 저장소와 분리되어 실행된다.
  await page.getByRole("button", { name: "원정 시작" }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();

  const saves = await page.evaluate(() => ({
    campaign: localStorage.getItem("chesslayer.run.v1"),
    debugger: localStorage.getItem("chesslayer.expedition-debugger.run.v2"),
  }));
  expect(saves.campaign).toBe("untouched-campaign");
  const openingSave = JSON.parse(JSON.parse(saves.debugger!).run);
  expect(openingSave).toMatchObject({
    header: { schema_version: expect.any(Number), ruleset_id: expect.stringMatching(/^chesslayer-r\d+$/) },
    current: { session: { type: "debugger" } },
  });

  // 지도 화면에서 좌상단 샌드박스 툴바와 우상단 원정 현황이 겹치지 않아야 한다.
  const triggerBox = await page.locator(".ed-floating-trigger").boundingBox();
  const statusTriggerBox = await page.locator(".expedition-toolbar").boundingBox();
  const headingBox = await page.locator(".map-heading").boundingBox();
  expect(triggerBox && statusTriggerBox && headingBox).toBeTruthy();
  expect(triggerBox!.x + triggerBox!.width).toBeLessThan(statusTriggerBox!.x);
  expect(triggerBox!.y + triggerBox!.height).toBeLessThan(headingBox!.y);

  // 첫 번째 노드로 진입해 실제 전투 화면을 테스트한다.
  await page.locator(".map-node-slot.is-available .map-node").first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();

  // 상태이상 편집 모드를 켜고 아군 기물에 실시간 상태이상을 부여한다.
  await page.locator(".ed-floating-trigger").click();
  await page.getByRole("button", { name: /기물 상태이상 편집 모드/ }).click();
  await expect(page.locator(".ed-edit-mode-pill")).toBeVisible();

  await page.locator('.board [data-square="a4"]').click();
  const liveDialog = page.getByRole("dialog", { name: /상태이상 실시간 편집/ });
  await expect(liveDialog).toBeVisible();
  await liveDialog.getByRole("button", { name: "광기 증가" }).click();
  await expect(liveDialog.getByRole("button", { name: /죽음의 문턱/ })).toHaveCount(0);
  await liveDialog.getByLabel("레거시 상태 표시").check();
  await liveDialog.getByRole("searchbox", { name: "상태이상 검색" }).fill("죽음의 문턱");
  await liveDialog.getByRole("button", { name: "죽음의 문턱 부여" }).click();
  const combatSave = await page.evaluate(() =>
    JSON.parse(JSON.parse(localStorage.getItem("chesslayer.expedition-debugger.run.v2")!).run));
  expect(combatSave.current.map).toEqual(openingSave.current.map);
  expect(combatSave.checkpoint).toMatchObject({ phase: { type: "combat" } });

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await page.locator(".ed-floating-trigger").click();
  await page.getByRole("button", { name: /기물 상태이상 편집 모드/ }).click();
  await page.locator('.board [data-square="a4"]').click();
  await expect(liveDialog.getByRole("button", { name: /죽음의 문턱/ })).toHaveCount(0);
  await liveDialog.getByLabel("레거시 상태 표시").check();
  await liveDialog.getByRole("searchbox", { name: "상태이상 검색" }).fill("죽음의 문턱");
  await liveDialog.getByRole("button", { name: "죽음의 문턱 해제" }).click();
  await expect(liveDialog.getByRole("button", { name: "죽음의 문턱 부여" })).toBeVisible();
  await liveDialog.getByRole("button", { name: "상태이상 편집 닫기" }).click();
  await expect(page.locator('.piece[data-cell="32"] .board-status[data-status="madness"]')).toBeVisible();

  // 편집 모드를 끄고 전투에서 기물 드래그 앤 드롭이 정상 동작하는지 확인한다.
  await page.locator(".ed-edit-mode-pill").getByRole("button", { name: "끄기" }).click();
  await expect(page.locator(".ed-edit-mode-pill")).toHaveCount(0);

  const queen = page.locator('.board .piece.owner-0[data-cell="59"]');
  const destination = page.locator('.board .square[data-square="d2"]');
  const from = await queen.boundingBox();
  const to = await destination.boundingBox();
  expect(from && to).toBeTruthy();
  await page.mouse.move(from!.x + from!.width / 2, from!.y + from!.height / 2);
  await page.mouse.down();
  await page.mouse.move(to!.x + to!.width / 2, to!.y + to!.height / 2, { steps: 6 });
  await page.mouse.up();
  await expect(page.locator('.piece.owner-0[data-cell="51"]')).toBeVisible();

  // 금화 조정, 전투 즉시 승리, 보상 모달, 노드 재시작, 편성 화면 복귀 검증
  await page.locator(".ed-floating-trigger").click();
  await page.getByRole("button", { name: "+50" }).click();
  await expect(page.locator(".expedition-gold")).toContainText("150");
  await page.getByRole("button", { name: "전투 즉시 승리" }).click();
  const rewardDialog = page.getByRole("dialog", { name: "전투 승리" });
  await expect(rewardDialog).toBeVisible();

  // 보상 모달이 열린 상태에서도 플로팅 툴바로 현재 노드를 재시작할 수 있다.
  await page.locator(".ed-floating-trigger").click();
  await page.getByRole("button", { name: "현재 노드 다시 시작" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expect(rewardDialog).toHaveCount(0);

  // 편성 화면으로 복귀
  await page.locator(".ed-floating-trigger").click();
  await page.getByRole("button", { name: /편성 화면으로 돌아가기/ }).click();
  await expect(page.getByRole("heading", { name: "커스텀 원정 편성실" })).toBeVisible();
});

test("모바일 뷰포트에서도 전투 레이아웃·모달·드래그 앤 드롭이 플로팅 툴바와 겹치지 않는다", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await startAtNode(page, "combat");

  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  const boardBox = await page.locator(".board").boundingBox();
  const toolbarBox = await page.locator(".ed-floating-trigger").boundingBox();
  const expToolbarBox = await page.locator(".expedition-toolbar").boundingBox();
  expect(boardBox && toolbarBox && expToolbarBox).toBeTruthy();
  expect(toolbarBox!.x + toolbarBox!.width).toBeLessThan(expToolbarBox!.x);
  expect(toolbarBox!.y + toolbarBox!.height).toBeLessThan(boardBox!.y);

  const queenSquare = page.locator('.board [data-square="d1"]');
  const destination = page.locator('.board [data-square="d2"]');
  await queenSquare.click();
  await expect(queenSquare).toHaveClass(/selected/);
  await expect(destination).toHaveAttribute("data-legal", "true");
  const from = (await queenSquare.boundingBox())!;
  const to = (await destination.boundingBox())!;
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 6 });
  await page.mouse.up();
  await expect(destination).toHaveAccessibleName(/백 퀸/);

  // 상태 편집 모드 및 라이브 팝오버(하단 시트) 동작 확인
  await page.locator(".ed-floating-trigger").click();
  await page.getByRole("button", { name: /기물 상태이상 편집 모드/ }).click();
  await destination.click();
  const liveDialog = page.getByRole("dialog", { name: /상태이상 실시간 편집/ });
  await expect(liveDialog).toBeVisible();
  const dialogBox = await liveDialog.boundingBox();
  expect(dialogBox).toBeTruthy();
  expect(dialogBox!.width).toBeLessThanOrEqual(390);
});

test("패배 화면은 전투 입력을 닫고 다음 원정 편성실로 돌아간다", async ({ page }) => {
  await startAtNode(page, "combat", { startPhase: "defeat" });
  const result = page.locator('main[data-phase="defeat"]');
  await expect(result).toBeVisible();
  await expect(result.getByRole("button", { name: "턴 종료" })).toHaveCount(0);
  await result.getByRole("button", { name: /편성실로 돌아가기/ }).click();
  await expect(page.getByRole("heading", { name: "커스텀 원정 편성실" })).toBeVisible();
});

test("메인 허브 설정의 원정 레코드 버튼이 커스텀 원정 디버거로 연결된다", async ({ page }) => {
  await page.goto("/");
  await enterMainHub(page);
  await page.getByTitle("설정", { exact: true }).click();
  const entryButton = page.getByRole("link", { name: "원정 레코드" });
  await expect(entryButton).toBeVisible();
  await entryButton.click();
  await expect(page).toHaveURL(/\/expedition-debugger\.html$/);
  await expect(page.getByRole("heading", { name: "커스텀 원정 편성실" })).toBeVisible();
});

test("커스텀 원정 디버거에서 아군 4차원 게릴라가 공간 팽창을 발동하고 아공간 진입 및 소멸까지 수행한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/expedition-debugger.html");
  await page.getByRole("tab", { name: "일반" }).click();
  await page.locator(".ed-palette-item", { hasText: "4차원 게릴라" }).click();
  await page.locator('.ed-editor-board-frame .board [data-square="a1"]').click();
  // 두 턴 동안 공간 팽창을 관찰할 수 있는 고정 조우로 진행한다.
  await page.getByRole("button", { name: /원정 경로 빌더/ }).click();
  await page.getByText("고정 조우로 덮어쓰기 (선택)").click();
  await page.locator(".ed-encounter-list .ed-encounter-card").first().click();

  await page.getByRole("button", { name: "원정 시작" }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
  await page.locator(".map-node-slot.is-available .map-node").first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();

  await page.locator('.board .square[data-square="a1"]').click();
  const abilityButton = page.locator('.battle-skill-bar .battle-skill-btn[data-ability-id="space_expansion"]');
  await expect(abilityButton).toBeVisible();
  await expect(abilityButton).toHaveAttribute("data-state", "usable");
  await expect(abilityButton).toHaveAttribute("aria-label", /공간 팽창.*사용 가능/);
  await abilityButton.click({ button: "right" });
  await expect(page.locator(".battle-skill-popover")).toContainText("즉시 발동");
  await expect(page.locator(".battle-skill-popover")).not.toContainText("대상 없음");

  await abilityButton.click();
  await expect(page.getByTestId("subspace-ring")).toBeVisible();
  await expect(page.locator(".subspace-cell")).toHaveCount(36);

  const endTurn = page.getByRole("button", { name: "턴 종료", exact: true });
  await expect(endTurn).toBeEnabled();
  await expect(page.getByTestId("subspace-status")).toContainText("남은 2수");

  await page.locator('.board .square[data-square="a1"]').click();
  const legalSubspace = page.locator(".subspace-cell.legal");
  expect(await legalSubspace.count()).toBeGreaterThan(0);
  const targetCell = await legalSubspace.first().getAttribute("data-subspace-cell");
  expect(targetCell).toBeTruthy();
  await legalSubspace.first().click();
  await expect(page.getByTestId("mana-readout")).toHaveText("1/4");

  const guerrillaInSubspace = page.locator(`.board .piece.owner-0[data-cell="${targetCell}"]`);
  await expect(guerrillaInSubspace).toBeVisible();
  await expect(guerrillaInSubspace).toHaveAttribute("data-subspace-piece", "true");

  await page.locator(`[data-subspace-cell="${targetCell}"]`).click();
  await expect(page.locator(".selected-piece-info")).toContainText("현재 아공간 체류 중 (상대 공격·효과 불가)");

  await endTurn.click();
  await expect(endTurn).toBeEnabled();
  await expect(page.getByTestId("subspace-status")).toContainText("남은 1수");
  await expect(guerrillaInSubspace).toHaveAttribute("data-subspace-piece", "true");

  await endTurn.click();
  await expect(endTurn).toBeEnabled();
  await expect(page.getByTestId("subspace-ring")).toHaveCount(0);
  await expect(page.getByTestId("subspace-status")).toHaveCount(0);
  await expect(page.locator('.board .piece.owner-0[data-subspace-piece="true"]')).toHaveCount(0);
});

test("절차적 전투에 승천과 기물별 랜덤 능력을 적용하고 복원한다", async ({ page }) => {
  await page.goto("/expedition-debugger.html");
  await page.getByRole("group", { name: "승천 단계 선택" }).getByText("3단계").click();
  await expect(page.locator(".ed-ascension")).toContainText("3분");
  await page.locator('.ed-editor-board-frame [data-square="d1"]').click();
  const picker = page.getByLabel("랜덤 능력 추가");
  for (const key of ["max_mana_plus1", "move_mana_minus1", "attack_plus_2"]) {
    await picker.selectOption(key);
  }
  await expect(picker).toBeDisabled();
  await page.locator(".ed-abilities button").last().click();
  await picker.selectOption("health_plus_2");
  await page.getByRole("button", { name: /원정 경로 빌더/ }).click();
  await expect(page.getByRole("button", { name: /현재 층·시드 절차적 생성/ })).toHaveAttribute("aria-pressed", "true");
  await page.locator('[data-editor-node-id][data-kind="boss"]').click();
  await page.getByRole("button", { name: "10층", exact: true }).click();
  await expect(page.locator(".ed-encounter-card.is-selected")).toContainText("부족의 독재자");
  await page.getByRole("button", { name: "원정 시작" }).click();
  await page.locator(".map-node-slot.is-available .map-node").first().click();
  await expect(page.getByTestId("mana-readout")).toHaveText("5/5");
  const view = await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const saved = JSON.parse(localStorage.getItem("chesslayer.expedition-debugger.run.v2")!).run;
    const game = WebGame.restore_slot(saved, "debugger");
    try {
      const snapshot = JSON.parse(game.snapshot());
      return {
        encounter: JSON.parse(saved).current.map.nodes[0].encounter,
        floor: snapshot.floor, level: snapshot.ascension, time: snapshot.battle_time_remaining_ms,
        queen: snapshot.pieces.find((piece: {cell: number}) => piece.cell === 59),
      };
    } finally {
      game.free();
    }
  });
  expect(view).toMatchObject({ encounter: null, floor: 10, level: 3 });
  expect(view.time).toBeGreaterThan(0);
  expect(view.time).toBeLessThanOrEqual(180000);
  expect(view.queen.random_abilities.map((ability: {key: string}) => ability.key))
    .toEqual(["max_mana_plus_1", "move_mana_minus_1", "health_plus_2"]);
  await page.locator('.board [data-square="d1"]').click();
  await expect(page.locator('.board [data-square="d2"]')).toContainText("마나 2");
});

test("로비 출정 진형과 개체 능력을 읽고 원본을 보존한다", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/expedition-debugger.html");
  const load = page.getByRole("button", { name: "로비 출정 진형 불러오기" });
  await load.click();
  await expect(page.getByText(/현재 편성을 유지합니다/)).toBeVisible();
  await expect(page.getByLabel("e1 킹 로얄")).toBeVisible();
  const saved = await page.evaluate(async () => {
    const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    profile.place_piece(1, 56);
    profile.place_piece(2, 57);
    const save = JSON.parse(profile.export_state());
    profile.free();
    save.lobby_inventory[1].random_abilities = ["health_plus_2"];
    const raw = JSON.stringify(save);
    localStorage.setItem("chesslayer.profile.v1", raw);
    return raw;
  });
  await load.click();
  await expect(page.getByLabel("a1 킹 로얄")).toBeVisible();
  await page.getByLabel("b1 퀸").click();
  await expect(page.locator(".ed-abilities")).toContainText("1/3");
  expect(await page.evaluate(() => localStorage.getItem("chesslayer.profile.v1"))).toBe(saved);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});

test("승천과 랜덤 능력이 없던 초안과 프리셋을 기본값으로 연다", async ({ page }) => {
  await page.goto("/expedition-debugger.html");
  const levels = page.getByLabel("승천 단계 선택");
  await levels.getByText("2단계").click();
  await page.evaluate(() => {
    const draftKey = "chesslayer.expedition-debugger.draft.v3";
    const state = JSON.parse(localStorage.getItem(draftKey)!);
    delete state.ascension;
    for (const piece of state.roster) delete piece.random_abilities;
    state.flags.hungerProtectionUsed = true;
    localStorage.setItem(draftKey, JSON.stringify(state));
    localStorage.setItem("chesslayer.expedition-debugger.presets.v2", JSON.stringify([
      { id: "old", name: "이전 편성", updatedAt: 1, state },
    ]));
  });
  await page.reload();
  await expect(levels.getByText("0단계")).toHaveAttribute("aria-pressed", "true");
  await levels.getByText("2단계").click();
  await page.getByRole("button", { name: /시나리오 프리셋/ }).click();
  await page.getByRole("dialog").getByRole("button", { name: "불러오기" }).click();
  await expect(levels.getByText("0단계")).toHaveAttribute("aria-pressed", "true");
  await page.locator('.ed-editor-board-frame [data-square="d1"]').click();
  await expect(page.locator(".ed-abilities")).toContainText("0/3");
  await expect(page.getByText("허기 보호 사용됨")).toHaveCount(0);
});
