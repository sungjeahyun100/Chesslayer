import { expect, test, type Locator, type Page } from "@playwright/test";

async function enterEvent(
  page: Page,
  name: string,
  options: { reducedMotion?: boolean; prepareDeadQueen?: boolean } = {},
) {
  const { reducedMotion = true, prepareDeadQueen = name === "기도의 방" } = options;
  if (reducedMotion) {
    await page.emulateMedia({ reducedMotion: "reduce" });
  }
  await page.goto("/expedition-debugger.html");
  if (prepareDeadQueen) {
    await page.locator('.ed-editor-board-frame .board [data-square="d1"]').click();
    await page.getByRole("button", { name: /사망으로 전환/ }).click();
  }
  await page.getByRole("button", { name: /2\. 원정 경로 빌더/ }).click();
  await page.locator('.ed-node-slot .map-node[data-row="0"]').click();
  const drawer = page.getByRole("complementary", { name: "지점 세부 설정" });
  await drawer.getByRole("button", { name: "이벤트", exact: true }).click();
  await expect(drawer.locator(".ed-encounter-card")).toHaveCount(9);
  await drawer
    .locator(".ed-encounter-card")
    .filter({ has: page.getByText(name, { exact: true }) })
    .click();
  await drawer.getByRole("button", { name: "지점 설정 닫기" }).click();
  await page.getByRole("button", { name: "원정 시작" }).click();
  await page.locator(".map-node-slot.is-available .map-node").first().click();
  return page.getByRole("region", { name: "실제 게임 화면" });
}

async function dragOfferTo(
  page: Page,
  offerLocator: Locator,
  squareLocator: Locator,
  assertDuringDrag?: () => Promise<void>,
) {
  const from = await offerLocator.boundingBox();
  const to = await squareLocator.boundingBox();
  if (!from || !to) throw new Error("Missing bounding box for drag");
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 6 });
  if (assertDuringDrag) await assertDuringDrag();
  await page.mouse.up();
}

test("구조(rescue)에서 드래그·교체 취소 후 복원하고 빈칸에 영입 확정 시 타 후보가 잠긴다", async ({ page }) => {
  const game = await enterEvent(page, "구조");
  const scene = game.locator('.expedition-event-scene[data-event-kind="rescue"]');
  await expect(scene).toBeVisible();
  await expect(scene).toHaveAttribute("data-event-category", "positive");
  await expect(scene.getByRole("button", { name: /영입 스킵/ })).toHaveCount(0);

  const board = scene.getByRole("group", { name: "이벤트 보드" });
  await expect(board.locator(".expedition-board-square")).toHaveCount(64);
  const offers = scene.getByRole("group", { name: "영입 가능한 기물 후보" }).locator(".expedition-recruit-icon-btn");
  await expect(offers).toHaveCount(3);
  const initialLabels = await offers.evaluateAll((els) => els.map((e) => e.getAttribute("aria-label") ?? ""));

  // 로얄(e1)에는 드롭해도 확인창이 뜨지 않고, 기존 기물(d1 퀸)에는 교체 비교 팝오버가 뜬다.
  await dragOfferTo(page, offers.first(), board.locator('.expedition-board-square[data-square="e1"]'), async () => {
    await expect(page.locator(".expedition-recruit-arrow")).toBeVisible();
    await expect(board.locator('.expedition-board-square[data-square="e1"]')).toHaveClass(/is-royal-locked-hover/);
  });
  await expect(scene.getByRole("dialog", { name: "영입 확인" })).toHaveCount(0);

  await dragOfferTo(page, offers.first(), board.locator('.expedition-board-square[data-square="d1"]'));
  const confirm = scene.getByRole("dialog", { name: "영입 확인" });
  await expect(confirm).toContainText("기존 기물을 이 기물로 교체하시겠습니까?");
  await expect(confirm.locator(".expedition-recruit-compare")).toContainText("퀸");
  await confirm.getByRole("button", { name: "취소" }).click();
  await expect(confirm).toHaveCount(0);

  // 새로고침 복원 후에도 동일 후보가 유지된다.
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  const restoredOffers = game.getByRole("group", { name: "영입 가능한 기물 후보" }).locator(".expedition-recruit-icon-btn");
  await expect(restoredOffers).toHaveCount(3);
  const restoredLabels = await restoredOffers.evaluateAll((els) => els.map((e) => e.getAttribute("aria-label") ?? ""));
  expect(restoredLabels).toEqual(initialLabels);

  // 빈 칸(a2 = cell 48)에 두 번째 후보를 드래그해 영입 확정한다.
  await dragOfferTo(page, restoredOffers.nth(1), game.locator('.expedition-board-square[data-square="a2"]'), async () => {
    await expect(page.locator(".expedition-recruit-arrow")).toBeVisible();
    await expect(game.locator('.expedition-recruit-preview[data-preview-cell="48"]')).toBeVisible();
  });
  await expect(game.getByRole("dialog", { name: "영입 확인" })).toContainText("이 위치에 구조한 기물을 영입하시겠습니까?");
  await game.getByRole("dialog", { name: "영입 확인" }).getByRole("button", { name: "영입 확정" }).click();

  await expect(game.locator(".event-result")).toContainText("영입");
  await expect(restoredOffers.nth(1)).toHaveAttribute("data-recruited", "true");
  await expect(restoredOffers.first()).toHaveAttribute("data-locked", "true");
  await expect(restoredOffers.nth(2)).toHaveAttribute("data-locked", "true");

  // 결과 확인 상태에서 새로고침 후 복원해도 결과 화면과 잠금 상태가 유지된다.
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(game.locator(".event-result")).toContainText("영입");
  await expect(game.locator('.expedition-recruit-icon-btn[data-locked="true"]')).toHaveCount(2);

  await game.getByRole("button", { name: /원정 경로로 돌아가기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("강화의 방(enhancement)에서 진화석 획득 연출 후 공용 강화 트리로 진화하고 복원 시 재지급되지 않는다", async ({ page }) => {
  const game = await enterEvent(page, "강화의 방", { reducedMotion: false });
  const scene = game.locator('.expedition-event-scene[data-event-kind="enhancement"]');
  await expect(scene).toBeVisible();
  await expect(scene).toHaveAttribute("data-event-category", "positive");

  // 진입 시 진화석 획득 연출을 재생한 뒤 보유량 1개가 반영된다.
  await expect(scene.locator(".expedition-event-ceremony-card.is-stone-gain")).toBeVisible();
  await expect(scene.locator(".expedition-event-ceremony-card.is-stone-gain")).toHaveCount(0, { timeout: 4000 });
  await expect(scene.locator('[data-item-id="perfect_evolution_stone"] .expedition-consumable-qty')).toHaveText("1");

  // 보드의 강조된 퀸(d1) 클릭 -> 전체 화면 강화 트리 오픈 -> 아마존으로 확정 진화
  const d1 = scene.locator('.expedition-board-square[data-square="d1"]');
  await expect(d1).toHaveAttribute("data-target", "true");
  await d1.click();

  const tree = page.getByRole("region", { name: "퀸 강화 트리", exact: true });
  await expect(tree).toBeVisible();
  await tree.getByRole("button", { name: /^아마존 ·/ }).click();
  await tree.getByRole("button", { name: "강화하기" }).click();
  await tree.locator('[data-perfect-slot="true"]').click();
  await tree.getByRole("button", { name: /강화 실행.*100%/ }).click();

  const upgradedTree = page.getByRole("region", { name: "아마존 강화 트리", exact: true });
  await expect(upgradedTree).toBeVisible({ timeout: 5000 });
  await expect(upgradedTree).toContainText("강화 완료 (0/1)");
  await expect(upgradedTree).not.toContainText("강화 가능");
  await upgradedTree.getByRole("button", { name: /^템페스트 퀸 · 잠김/ }).click();
  await expect(upgradedTree.getByRole("button", { name: "강화하기" })).toBeDisabled();
  await expect(upgradedTree.getByRole("dialog")).toContainText("이번 방문의 강화 기회를 모두 사용했습니다.");
  await upgradedTree.getByRole("button", { name: /방으로 돌아가기/ }).click();

  // 방으로 복귀 시 진화된 기물과 소비된 진화석 수량이 반영되고, 새로고침해도 재지급되지 않는다.
  await expect(scene).toContainText("이번 방문의 강화 기회를 모두 사용했습니다.");
  await expect(scene.locator('.expedition-board-square[data-target="true"]')).toHaveCount(0);
  await expect(scene.locator('.expedition-board-square[data-square="d1"]')).toHaveAttribute("aria-label", /아마존/);
  await expect(scene.locator('[data-item-id="perfect_evolution_stone"] .expedition-consumable-qty')).toHaveText("0");

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(game.locator('[data-item-id="perfect_evolution_stone"] .expedition-consumable-qty')).toHaveText("0");
  await expect(game.locator('.expedition-board-square[data-square="d1"]')).toHaveAttribute("aria-label", /아마존/);

  await game.getByRole("button", { name: /원정 경로로 돌아가기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("기도의 방(prayer)에서 사망 영혼을 무료 부활시키고 새로고침 후에도 생존 상태가 유지된다", async ({ page }) => {
  const game = await enterEvent(page, "기도의 방");
  const scene = game.locator('.expedition-event-scene[data-event-kind="prayer"]');
  await expect(scene).toBeVisible();
  await expect(scene).toHaveAttribute("data-event-category", "positive");
  await expect(scene).toContainText("남은 횟수 1회 · 무료 (0G)");

  // 사망한 퀸(d1)이 반투명 영혼으로 표시되고 부활 가능 대상으로 강조된다.
  const d1 = scene.locator('.expedition-board-square[data-square="d1"]');
  await expect(d1).toHaveAttribute("data-dead", "true");
  await expect(d1).toHaveAttribute("data-target", "true");
  await expect(scene.locator('.expedition-dead-ghost[data-cell="59"]')).toBeVisible();

  await d1.click();
  const pop = scene.getByRole("dialog", { name: "부활 확인" });
  await expect(pop).toBeVisible();
  await expect(pop).toContainText("무료 부활");
  await pop.getByRole("button", { name: "무료 부활 확정" }).click();

  await expect(scene.locator(".event-result")).toContainText("부활");
  await expect(d1).toHaveClass(/has-living/);

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(game.locator('.expedition-board-square[data-square="d1"]')).toHaveClass(/has-living/);
  await expect(game.locator(".event-result")).toContainText("부활");

  await game.getByRole("button", { name: /원정 경로로 돌아가기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("이벤트 상점(shop)은 기존 상점 UI를 재사용하고 복원 후 퇴장이 동작한다", async ({ page }) => {
  const game = await enterEvent(page, "상점");
  await expect(game.locator(".roster-shop-panel.is-event-shop")).toBeVisible();
  const stock = game.locator(".shop-stock");
  await expect(stock.first()).toBeVisible();
  const products = await stock.allTextContents();

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(stock).toHaveText(products);

  await game.getByRole("button", { name: /맵으로 돌아가기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("제물방(sacrifice)에서 보드 기물을 선택·취소·확정하면 연출 후 영구 제거되고 진화석을 얻는다", async ({ page }) => {
  const game = await enterEvent(page, "제물방", { reducedMotion: false });
  const scene = game.locator('.expedition-event-scene[data-event-kind="sacrifice"]');
  await expect(scene).toBeVisible();
  await expect(scene).toHaveAttribute("data-event-category", "neutral");

  // 비로얄 퀸(d1)은 선택 가능, 로얄 킹(e1)은 선택 불가.
  const d1 = scene.locator('.expedition-board-square[data-square="d1"]');
  const e1 = scene.locator('.expedition-board-square[data-square="e1"]');
  await expect(d1).toHaveAttribute("data-target", "true");
  await expect(e1).not.toHaveAttribute("data-target", "true");

  await d1.click();
  await expect(d1).toHaveAttribute("data-selected", "true");
  await expect(scene.locator(".expedition-sacrifice-stats")).toContainText("1기");
  await scene.getByRole("button", { name: "선택 취소" }).click();
  await expect(d1).not.toHaveAttribute("data-selected", "true");

  // 다시 선택 후 확인창의 영구 제거 경고를 확인하고 확정
  await d1.click();
  await scene.getByRole("button", { name: /제물 바치기/ }).click();
  const confirmBox = scene.getByRole("alertdialog", { name: "제물 최종 확인" });
  await expect(confirmBox).toContainText("영구 제거");
  await confirmBox.getByRole("button", { name: "제물 확정" }).click();

  // 연출 완료 후 퀸은 사망 영혼으로도 남지 않고 영구 제거되며 진화석 1개를 획득한다.
  await expect(scene.locator(".event-result")).toContainText("완전한 진화석 1개", { timeout: 6000 });
  await expect(d1).toHaveClass(/is-vacant/);
  await expect(scene.locator(".expedition-dead-ghost")).toHaveCount(0);
  await expect(scene).toContainText("영구 제거 · 부활 불가");
  await expect(scene.locator('[data-item-id="perfect_evolution_stone"] .expedition-consumable-qty')).toHaveText("1");

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(game.locator(".event-result")).toContainText("완전한 진화석 1개");
  await expect(game.locator('.expedition-board-square[data-square="d1"]')).toHaveClass(/is-vacant/);

  await game.getByRole("button", { name: /원정 경로로 돌아가기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("대장장이의 방(blacksmith)은 진화석 지급 연출 없이 공용 강화 보드를 제공하고 나갈 수 있다", async ({ page }) => {
  const game = await enterEvent(page, "대장장이의 방", { reducedMotion: false });
  const scene = game.locator('.expedition-event-scene[data-event-kind="blacksmith"]');
  await expect(scene).toBeVisible();
  await expect(scene).toHaveAttribute("data-event-category", "neutral");
  await expect(scene.locator(".expedition-event-ceremony-card.is-stone-gain")).toHaveCount(0);
  await expect(scene.locator('[data-item-id="perfect_evolution_stone"] .expedition-consumable-qty')).toHaveText("0");
  await expect(scene.locator('.expedition-board-square[data-square="d1"]')).toHaveAttribute("data-target", "true");

  await scene.getByRole("button", { name: /원정 경로로 돌아가기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("앰부쉬(ambush)에서 룰렛·대치 연출 후 전투 화면으로 전환되고 패배 시 부대 복원 결과를 표시한다", async ({ page }) => {
  const game = await enterEvent(page, "앰부쉬", { reducedMotion: false });

  // 진입 시 룰렛 -> 대치 연출을 거쳐 전투 화면으로 전환된다. 회피 버튼은 없다.
  await expect(game.locator('.expedition-event-scene[data-event-kind="ambush"]')).toBeVisible();
  await expect(game.getByRole("button", { name: /우회|회피/ })).toHaveCount(0);
  await expect(game.locator(".board .piece.owner-0")).toHaveCount(1, { timeout: 6000 });
  await expect(game.locator('.board .piece.owner-1[data-cell="3"]')).toBeVisible();

  // 전투 중 새로고침해도 룰렛 재연출 없이 전투 화면이 즉시 복원된다.
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(game.locator(".board .piece.owner-0")).toHaveCount(1);
  await expect(game.locator('.expedition-event-scene[data-event-kind="ambush"]')).toHaveCount(0);

  // 룩과 같은 열로 이동한 뒤 턴을 종료하면 패배 및 복원 결과를 표시한다.
  await game.locator('.board .square[data-square="e2"]').click();
  await game.locator('.board .square[data-square="d2"]').click();
  await game.getByRole("button", { name: "턴 종료", exact: true }).click();
  const resolvedScene = game.locator('.expedition-event-scene[data-event-kind="ambush"]');
  await expect(resolvedScene.locator(".event-result")).toContainText("사망", { timeout: 8000 });
  await expect(resolvedScene).toContainText("일반 사망 · 부활 가능");

  await resolvedScene.getByRole("button", { name: /원정 경로로 돌아가기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("지뢰밭(minefield)에서 룰렛·폭발 연출 후 대상 기물이 일반 사망 처리되고 복원 시 재추첨하지 않는다", async ({ page }) => {
  const game = await enterEvent(page, "함정 - 지뢰밭", { reducedMotion: false });
  const scene = game.locator('.expedition-event-scene[data-event-kind="minefield"]');
  await expect(scene).toBeVisible();
  await expect(scene).toHaveAttribute("data-event-category", "negative");

  // 룰렛·폭발 연출 진행 후 최종 결과 화면 확인
  await expect(scene.locator(".event-result")).toContainText("사망", { timeout: 6000 });
  await expect(scene).toContainText("일반 사망 · 부활 가능");

  // 사망한 대상 기물이 보드 위 원래 칸에 사망 영혼으로 남아있고 결과 패널의 이름과 일치한다.
  const outcomeTitle = await scene.locator(".expedition-event-outcome-chip strong").textContent();
  expect(outcomeTitle).toBeTruthy();
  const deadGhostCount = await scene.locator(".expedition-dead-ghost").count();
  expect(deadGhostCount).toBe(1);

  // 새로고침 복원 후에도 재추첨 없이 동일한 결과와 사망 영혼을 유지한다.
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(game.locator(".event-result")).toContainText("사망");
  await expect(game.locator(".expedition-event-outcome-chip strong")).toHaveText(outcomeTitle!);

  await game.getByRole("button", { name: /원정 경로로 돌아가기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("기도의 방(prayer)에 부활 가능한 기물이 없으면 안내만 표시하고 대체 보상 없이 복귀한다", async ({ page }) => {
  const game = await enterEvent(page, "기도의 방", { prepareDeadQueen: false });
  const scene = game.locator('.expedition-event-scene[data-event-kind="prayer"]');
  await expect(scene).toBeVisible();
  await expect(scene.locator(".expedition-prayer-empty-notice")).toContainText("부활 가능한 기물이 없습니다.");
  await expect(scene.locator(".expedition-dead-ghost")).toHaveCount(0);
  await expect(page.locator(".expedition-gold")).toContainText("100");

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(game.locator(".expedition-prayer-empty-notice")).toContainText("부활 가능한 기물이 없습니다.");

  await game.getByRole("button", { name: /원정 경로로 돌아가기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
  await expect(page.locator(".expedition-gold")).toContainText("100");
});
