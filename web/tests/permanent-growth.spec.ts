import { expect, test, type Page } from "@playwright/test";
import { enterMainHub, startExpeditionFromHub } from "./helpers/uiRuns";

const profileKey = "chesslayer.profile.v1";

async function seedPreparation(page: Page, full = false, stored = 0) {
  await page.goto("/");
  await page.evaluate(async ({ full, stored, profileKey }) => {
    const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    try {
      profile.developer_set_meta_currency(2000);
      profile.developer_add_discoveries("pawn", 3);
      for (let i = 0; i < stored; i++) profile.craft("pawn");
      if (full) {
        for (let cell = 48; cell < 64; cell++) {
          if (cell !== 59 && cell !== 60) profile.place_piece(profile.craft("pawn"), cell);
        }
      }
      localStorage.setItem(profileKey, profile.export_state());
    } finally {
      profile.free();
    }
  }, { full, stored, profileKey });
  await page.reload();
  await enterMainHub(page);
}

test("제작·뽑기를 보관하고 배치한 기물만 출정 시 소모한다", async ({ page }, testInfo) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await seedPreparation(page);
  const hub = page.getByRole("main", { name: "메인 허브" });
  const board = page.getByRole("group", { name: "출정 준비 보드 1~2랭크" });
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  await button("제작대").click();
  await page.getByRole("searchbox", { name: "기물 검색" }).fill("pawn");
  await page.getByRole("button", { name: "폰 · 해금 70 C", exact: true }).click();
  const pawn = page.getByRole("button", { name: "제작하기 (70 C)" });
  await expect(pawn).toBeEnabled();
  const detail = page.getByRole("region", { name: "선택 기물" });
  await expect(detail).toContainText("획득 3 / 3 · 해금");
  await testInfo.attach("데스크톱 제작 전", { body: await page.screenshot(), contentType: "image/png" });

  await pawn.press("Enter");
  await expect(page.getByRole("dialog", { name: "제작 완료" })).toContainText("인벤토리에 보관됨");
  await button("확인").click();
  await button("출정 보드").click();
  await button("d1 퀸").press("Enter");
  await button("기물 교체").click();
  await button("폰 #1").click();
  await expect(page.getByRole("dialog")).toContainText("배치 위치: d1");
  await button("합류 확인").click();
  await button("← 메인 화면으로 돌아가기").click();
  await expect(board.getByRole("button", { name: "d1 폰" })).toBeVisible();
  await page.getByRole("button", { name: "로비 뽑기로 이동" }).click();
  await page.getByRole("button", { name: "기물 뽑기 · 80 C" }).click();
  const prize = page.getByRole("dialog", { name: "기물 획득" });
  await expect(prize).toContainText("제작 해금 진척도 +1");
  await expect(prize).toContainText("인벤토리에 보관됨");
  await expect(prize).toContainText("티어");
  const name = await prize.getByRole("heading", { level: 3 }).innerText();
  await prize.getByRole("button", { name: "확인" }).click();
  await expect(page.getByRole("button", { name: "기물 뽑기 · 150 C" })).toBeVisible();
  await expect(hub.getByLabel("메타 재화")).toHaveText("1,850 C");
  await expect(hub).toContainText("이번 출정 뽑기 1회");
  await expect(hub).toContainText("보유 기물 2기");

  await page.reload();
  await enterMainHub(page);
  await expect(board.getByRole("button", { name: "d1 폰" })).toBeVisible();
  await expect(button("a2 빈칸")).toBeVisible();
  await button("보관함 1기").click();
  await expect(button(`${name} #2`)).toBeVisible();
  await button("← 메인 화면으로 돌아가기").click();
  await expect(hub).toContainText("추가 기물 1기");
  await page.getByRole("button", { name: "로비 뽑기", exact: true }).click();
  await expect(page.getByRole("button", { name: "기물 뽑기 · 150 C" })).toBeVisible();
  await page.getByRole("button", { name: "출정 보드", exact: true }).click();
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(board).toBeInViewport();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
  await testInfo.attach("모바일 출정 준비", { body: await page.screenshot(), contentType: "image/png" });

  await startExpeditionFromHub(page);
  await expect.poll(() => page.evaluate((key) => {
    const save = JSON.parse(localStorage.getItem(key)!);
    return [save.starting_position.slots.length, save.draw_count, save.lobby_inventory.map((piece: { id: number }) => piece.id)];
  }, profileKey)).toEqual([2, 0, [2]]);
  await page.getByRole("button", { name: "원정 포기", exact: true }).click();
  await page.getByRole("button", { name: "원정 포기 확정" }).click();
  const settlement = page.getByRole("region", { name: /원정 정산/ });
  await expect(page.getByTestId("settlement-total")).toHaveText("0 C");
  await expect(settlement).toContainText("도달 층수 1층");

  await page.reload();
  await enterMainHub(page);
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(page.getByTestId("settlement-total")).toHaveText("0 C");
  await page.getByRole("button", { name: /로비로 돌아가기/ }).click();
  await expect(hub.getByLabel("메타 재화")).toHaveText("1,850 C");
  await expect(hub.getByLabel("최고 도달 층수")).toContainText("1층");
  await expect(board.getByRole("button", { name: "d1 퀸" })).toBeVisible();
  await page.getByRole("button", { name: "로비 뽑기", exact: true }).click();
  await expect(page.getByRole("button", { name: "기물 뽑기 · 80 C" })).toBeEnabled();
});

test("보드가 가득 차도 뽑기를 허용하고 배치 해제 저장 실패를 복구한다", async ({ page }, testInfo) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 390, height: 844 });
  await seedPreparation(page, true);
  const board = page.getByRole("group", { name: "출정 준비 보드 1~2랭크" });
  const draw = page.getByRole("button", { name: "기물 뽑기 · 80 C" });
  const goDraw = page.getByRole("button", { name: "로비 뽑기", exact: true });
  await goDraw.click();
  await draw.click();
  await expect(page.getByRole("dialog")).toContainText("인벤토리에 보관됨");
  await testInfo.attach("모바일 뽑기 결과", { body: await page.screenshot(), contentType: "image/png" });
  await page.getByRole("button", { name: "확인", exact: true }).click();
  await page.getByRole("button", { name: "출정 보드", exact: true }).click();
  const before = await page.evaluate((key) => localStorage.getItem(key), profileKey);
  await board.getByRole("button", { name: "a2 폰" }).click();
  await page.getByRole("button", { name: "선택 취소" }).click();
  expect(await page.evaluate((key) => localStorage.getItem(key), profileKey)).toBe(before);

  await page.evaluate((key) => {
    const write = Storage.prototype.setItem;
    Storage.prototype.setItem = function (name, value) {
      if (name === key) {
        Storage.prototype.setItem = write;
        throw new Error("fixture storage failure");
      }
      write.call(this, name, value);
    };
  }, profileKey);

  await board.getByRole("button", { name: "a2 폰" }).click();
  await page.getByRole("button", { name: "배치 해제" }).click();
  await expect(page.getByRole("alert")).toContainText("저장에 실패");
  await expect(board.getByRole("button", { name: "a2 폰" })).toBeVisible();
  expect(await page.evaluate((key) => localStorage.getItem(key), profileKey)).toBe(before);
  await page.getByRole("button", { name: "배치 해제" }).click();
  await expect(board.getByRole("button", { name: "a2 빈칸" })).toBeVisible();
  await expect(page.getByRole("button", { name: "보관함 2기" })).toBeVisible();
});

test("개발자 원정 패배 결과에 정산과 새 제작 해금을 표시한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await page.evaluate(async (key) => {
    const { default: init, WebGame, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    profile.developer_add_discoveries("pawn", 2);
    const game = WebGame.start_expedition(12, profile, "discovery-fixture", 0, true);
    try {
      const save = JSON.parse(game.export_state());
      save.current.phase = { type: "defeat" };
      save.current.recruited_pieces.push({ piece_id: 3_000_000, piece: "pawn", source: "rest" });
      save.current.next_recruit_id = 3_000_001;
      localStorage.setItem(key, profile.export_state());
      localStorage.setItem("chesslayer.run.v2", JSON.stringify({ run: JSON.stringify(save) }));
    } finally {
      game.free();
      profile.free();
    }
  }, profileKey);
  await page.reload();
  await enterMainHub(page);
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  const progress = page.getByRole("region", { name: "기물 해금 진척도" });
  await expect(page.getByTestId("settlement-total")).toHaveText("+20 C");
  await expect(progress).toContainText("제작 해금!");
  await expect(progress).toContainText("2 → 3 / 3");
  await page.getByRole("button", { name: /로비로 돌아가기/ }).click();
  await page.getByRole("button", { name: "제작대", exact: true }).click();
  await page.getByRole("searchbox", { name: "기물 검색" }).fill("pawn");
  await expect(page.getByRole("region", { name: "선택 기물" })).toContainText("획득 3 / 3 · 해금");
});

test("출정 보드와 제작대에서 우클릭 메뉴를 막고 I 키로 프로필 변경 없이 상세정보를 연다", async ({ page }) => {
  await seedPreparation(page);
  const before = await page.evaluate((key) => localStorage.getItem(key), profileKey);
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  for (const [source, name] of [[button("e1 킹 로얄"), "킹"], [button("나이트 · 잠김 0/3"), "나이트"]] as const) {
    await page.evaluate(() => {
      document.addEventListener("contextmenu", (event) => {
        document.body.dataset.menuBlocked = String(event.defaultPrevented);
      }, { once: true });
    });
    await source.click({ button: "right" });
    await expect(page.locator("body")).toHaveAttribute("data-menu-blocked", "true");
    await expect(page.locator(".piece-inspection-overlay")).toHaveCount(0);
    if (name === "킹") {
      await expect(page.locator('.board-annotation-mark[data-cell="60"]')).toHaveCount(1);
      await page.mouse.down({ button: "right" });
      await button("h2 빈칸").hover();
      await page.mouse.up({ button: "right" });
      await expect(page.locator('.board-annotation-arrow[data-from="60"][data-to="55"]')).toHaveCount(1);
      await source.hover();
    }
    await page.keyboard.press("i");
    const detail = page.getByRole("dialog", { name: `${name} 상세정보` });
    await expect(detail.getByRole("heading", { name: "행마법" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(detail).toHaveCount(0);
    await expect(source).toBeFocused();
    if (name === "킹") {
      await source.click();
      await expect(button("기물 교체")).toHaveCount(0);
      await button("제작대").click();
    }
  }
  await button("3티어").click();
  await expect(button("룩 · 잠김 0/5")).toBeVisible();
  await expect(button("폰 · 해금 70 C")).toHaveCount(0);
  await button("해금됨").click();
  await expect(page.getByRole("group", { name: "제작 기물" }).getByRole("button")).toHaveCount(1);
  expect(await page.evaluate((key) => localStorage.getItem(key), profileKey)).toBe(before);
  await button("제작하기 (70 C)").click();
  await button("인벤토리 보기").click();
  await button("배치 위치 선택").click();
  await expect(button("e1 킹 로얄")).toBeDisabled();
  await button("h2 빈칸").click();
  await button("합류 확인").click();
  await expect(button("h2 폰")).toBeVisible();
  await expect(page.getByLabel("메타 재화")).toHaveText("1,930 C");
});

test("제물 환급과 강화는 확정할 때만 소모하고 최종 단계와 제물 부족을 안내한다", async ({ page }, testInfo) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await seedPreparation(page);
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  await button("제작대").click();
  await button("해금됨").click();
  for (let i = 0; i < 5; i++) {
    await button("제작하기 (70 C)").click();
    await button("확인").click();
  }
  const saved = () => page.evaluate((key) => JSON.parse(localStorage.getItem(key)!), profileKey);
  const before = await saved();
  await button("인벤토리").click();
  await button("제물방").click();
  await button("폰 #4").click();
  await button("폰 #5").click();
  await expect(page.getByText("예상 환급액 +40 C")).toBeVisible();
  await button("제물 바치기").click();
  await page.keyboard.press("Escape");
  await expect(button("제물 바치기")).toBeFocused();
  expect(await saved()).toEqual(before);
  await button("제물 바치기").click();
  await button("제물 확정").click();
  await expect(page.getByRole("status")).toContainText("환급 완료 · +40 C");
  await expect(page.getByLabel("메타 재화")).toHaveText("1,690 C");
  await button("강화방").click();
  await button("폰 #1").click();
  await button("바운싱 폰").click();
  await button("폰 #2").click();
  await button("폰 #3").click();
  const capture = async (stage: string) => {
    for (const width of [1440, 390]) {
      await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
      await page.screenshot({ path: testInfo.outputPath(stage + width + ".png") });
    }
  };
  await capture("강화 전");
  await button("강화 실행").click();
  await button("강화 확정").click();
  await expect(button("바운싱 폰 #1")).toBeVisible();
  await expect(page.getByRole("status")).toContainText("강화 완료 · 폰 → 바운싱 폰");
  await capture("강화 후");
  const after = await saved();
  expect(after.lobby_inventory).toHaveLength(1);
  expect(after.discovery_counts.bouncing_pawn).toBe(1);
  expect(Number(after.revision)).toBe(Number(before.revision) + 2);
  await button("바운싱 폰 #1").click();
  await expect(page.getByText(/제물이 부족합니다/)).toBeVisible();
  await expect(button("강화 실행")).toBeDisabled();
  await button("← 메인 화면으로 돌아가기").click();
  await button("제작대").click();
  await button("해금됨").click();
  await button("제작하기 (70 C)").click();
  await button("확인").click();
  await button("제작하기 (70 C)").click();
  await button("인벤토리 보기").click();
  await button("강화방").click();
  await button("바운싱 폰 #1").click();
  await button("완전탄성체").click();
  await button("폰 #6").click();
  await button("폰 #7").click();
  await button("강화 실행").click();
  await button("강화 확정").click();
  await button("완전탄성체 #1").click();
  await expect(page.getByText("최종 단계 기물입니다.")).toBeVisible();
  await expect(button("강화 실행")).toBeDisabled();
});

test("인벤토리 4탭의 8×8 보드와 기물 상세정보를 유지한다", async ({ page }, testInfo) => {
  await seedPreparation(page, false, 3);
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  const grid = page.getByRole("group", { name: "보유 기물" });
  await button("인벤토리").click();
  for (const width of [1440, 390]) {
    await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
    let size: number | undefined;
    for (const room of ["인벤토리", "합류", "제물방", "강화방"]) {
      await button(room).click();
      await expect(button(room)).toHaveAttribute("aria-pressed", "true");
      await expect(grid.locator(".meta-square")).toHaveCount(64);
      const rect = (await grid.boundingBox())!;
      size ??= rect.width;
      expect(rect.width).toBeCloseTo(size, 0);
      expect(rect.height).toBeCloseTo(size, 0);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
      await page.screenshot({ path: testInfo.outputPath(room + width + ".png"), fullPage: true });
    }
  }
  await button("인벤토리").click();
  const pawn = button("폰 #1");
  for (const click of ["left", "right"] as const) {
    if (click === "right") {
      await page.evaluate(() => {
        document.addEventListener("contextmenu", (event) => {
          document.body.dataset.menuBlocked = String(event.defaultPrevented);
        }, { once: true });
      });
    }
    await pawn.click({ button: click });
    if (click === "right") {
      await expect(page.locator("body")).toHaveAttribute("data-menu-blocked", "true");
      await expect(page.locator(".piece-inspection-overlay")).toHaveCount(0);
      await page.keyboard.press("i");
    }
    const detail = page.getByRole("dialog", { name: "폰 상세정보" });
    await expect(detail.getByRole("heading", { name: "행마법" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(detail).toHaveCount(0);
    await expect(pawn).toBeFocused();
  }
});

test("합류 보드 양방향 드래그와 취소, 로얄 보호, 저장 횟수를 확인한다", async ({ page }, testInfo) => {
  await seedPreparation(page, false, 2);
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  const revision = () => page.evaluate((key) => Number(JSON.parse(localStorage.getItem(key)!).revision), profileKey);
  const arrow = page.locator(".expedition-recruit-arrow-stroke");
  const drag = async (from: string, to: string) => {
    const target = (await button(to).boundingBox())!;
    await button(from).hover();
    await page.mouse.down();
    await page.mouse.move(target.x + target.width / 2, target.y + target.height / 2, { steps: 8 });
  };
  await button("인벤토리").click();
  await button("합류").click();
  const before = await revision();
  await drag("e1 킹 로얄", "폰 #2");
  await expect(arrow).toHaveCount(0);
  await page.mouse.up();
  await drag("폰 #1", "e1 킹 로얄");
  await page.mouse.up();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await drag("폰 #1", "a2 빈칸");
  await expect(arrow).toHaveAttribute("d", / C /);
  await page.mouse.up();
  const dialog = page.getByRole("dialog", { name: /합류시키시겠습니까/ });
  await expect(dialog).toContainText("배치 위치: a2");
  await expect(arrow).toBeVisible();
  await expect(button("취소")).toBeFocused();
  await page.screenshot({ path: testInfo.outputPath("합류확인.png") });
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(arrow).toHaveCount(0);
  expect(await revision()).toBe(before);
  await drag("폰 #1", "a2 빈칸");
  await page.mouse.up();
  await button("합류 확인").click();
  await expect(page.getByRole("status")).toContainText("a2 합류 완료");
  await expect(button("폰 #1")).toHaveCount(0);
  expect(await revision()).toBe(before + 1);
  await drag("a2 폰", "폰 #2");
  await expect(arrow).toBeVisible();
  await expect(page.getByText("놓아서 인벤토리로 되돌리기")).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath("반환.png") });
  await page.mouse.up();
  await expect(page.getByRole("status")).toContainText("인벤토리로 반환했습니다.");
  await expect(button("폰 #1")).toBeVisible();
  await expect(button("a2 빈칸")).toBeVisible();
  expect(await revision()).toBe(before + 2);
});

test.describe("모바일 합류", () => {
  test.use({ hasTouch: true, viewport: { width: 390, height: 844 } });

  test("탭으로 교체를 취소하고 다시 확정한 뒤 기본 기물로 복귀한다", async ({ page }, testInfo) => {
    await seedPreparation(page, false, 1);
    const button = (name: string) => page.getByRole("button", { name, exact: true });
    await button("인벤토리").tap();
    await button("합류").tap();
    await button("폰 #1").tap();
    await button("d1 퀸").tap();
    await expect(button("합류 확인")).toBeInViewport();
    await page.screenshot({ path: testInfo.outputPath("모바일 교체.png") });
    await button("취소").tap();
    await expect(button("d1 퀸")).toBeVisible();
    await button("폰 #1").tap();
    await button("d1 퀸").tap();
    await button("합류 확인").tap();
    await expect(page.getByRole("status")).toBeInViewport();
    await expect(page.getByText("보유 기물 0기")).toBeVisible();
    await button("d1 폰").tap();
    await button("인벤토리로 반환").tap();
    await expect(button("d1 퀸")).toBeVisible();
    await expect(button("폰 #1")).toBeVisible();
    await expect(page.getByRole("status")).toBeInViewport();
    await page.screenshot({ path: testInfo.outputPath("모바일 반환.png") });
  });
});
