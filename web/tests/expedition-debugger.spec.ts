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
    header: { schema_version: 11, ruleset_id: "chesslayer-r19" },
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
  await page.getByRole("button", { name: "설정" }).click();
  await expect(page.getByRole("menuitem", { name: /기물 테스트장/ })).toHaveCount(0);
  const entryButton = page.getByRole("menuitem", { name: /원정 레코드/ });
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
