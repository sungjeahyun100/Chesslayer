import { expect, test, type Locator, type Page } from "@playwright/test";
import { enterMainHub } from "./helpers/uiRuns";

const PROFILE_KEY = "chesslayer.profile.v1";
const RUN_KEY = "chesslayer.run.v2";

async function createSeededProfileJson(
  page: Page,
  pieces: string[],
  joinContracts: number,
  positionSwaps: number,
) {
  return page.evaluate(
    async ({ pieces, joinContracts, positionSwaps }) => {
      const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
      await init();
      const profile = new WebProfile();
      try {
        profile.apply_reward_grant(
          JSON.stringify({
            grant_id: "e2e-seed",
            pieces: pieces.map((key) => ({ key })),
            join_contracts: joinContracts,
            position_swaps: positionSwaps,
          }),
        );
        return profile.export_state();
      } finally {
        profile.free();
      }
    },
    { pieces, joinContracts, positionSwaps },
  );
}

async function dragFromTo(page: Page, from: Locator, to: Locator) {
  const fromBox = await from.boundingBox();
  const toBox = await to.boundingBox();
  expect(fromBox).not.toBeNull();
  expect(toBox).not.toBeNull();
  const sx = fromBox!.x + fromBox!.width / 2;
  const sy = fromBox!.y + fromBox!.height / 2;
  const tx = toBox!.x + toBox!.width / 2;
  const ty = toBox!.y + toBox!.height / 2;
  await page.mouse.move(sx, sy);
  await page.mouse.down();
  await page.mouse.move(sx + 16, sy + 16, { steps: 3 });
  await page.mouse.move(tx, ty, { steps: 6 });
  await page.mouse.up();
}

test("메인 허브에서 합류 계약서와 위치 교환서 드래그 앤 드롭, 상세창, 던전 입장이 동작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  const seededProfile = await createSeededProfileJson(page, ["knight"], 1, 2);
  await page.evaluate(
    ({ key, value }) => localStorage.setItem(key, value),
    { key: PROFILE_KEY, value: seededProfile },
  );
  await page.reload();

  await enterMainHub(page);
  await expect(page.getByTestId("join-contracts-count")).toHaveText("1장");
  await expect(page.getByTestId("position-swaps-count")).toHaveText("2장");

  const d1Cell = page.locator('.hub-board-square[data-square="d1"]');
  const b1Cell = page.locator('.hub-board-square[data-square="b1"]');
  const d2Cell = page.locator('.hub-board-square[data-square="d2"]');
  const e1Cell = page.locator('.hub-board-square[data-square="e1"]');

  // 시작 포지션 보드는 초기 두 랭크(1~2랭크, 16칸)만 표시
  await expect(page.locator(".hub-board-frame .hub-board-square")).toHaveCount(16);
  await expect(page.locator('.hub-board-square[data-square="d3"]')).toHaveCount(0);

  // 1) 빈 칸(b1) 클릭 -> 기물 합류 선택 팝오버에서 나이트 선택 -> 취소 시 기존 상태 유지
  await b1Cell.click();
  const joinPicker = page.getByRole("dialog", { name: "기물 합류 선택" });
  await expect(joinPicker).toBeVisible();
  await joinPicker.locator('.hub-join-picker-item[data-owned-piece-id="1"]').click();

  const joinDialog = page.getByRole("dialog", { name: "합류 계약서 사용 확인" });
  await expect(joinDialog).toBeVisible();
  await expect(joinDialog).toContainText("나이트");
  await expect(joinDialog).toContainText("B1");
  await expect(joinDialog).toContainText("합류 계약서 1장 소모");
  await joinDialog.getByRole("button", { name: "취소" }).click();
  await expect(joinDialog).toHaveCount(0);
  await expect(page.getByTestId("join-contracts-count")).toHaveText("1장");
  await expect(b1Cell).toHaveAttribute("aria-label", /빈 칸/);

  // 2) 다시 b1 클릭 -> 나이트 선택 -> 합류 확정 -> 백엔드 반영 및 계약서 1장 소모
  await b1Cell.click();
  await joinPicker.locator('.hub-join-picker-item[data-owned-piece-id="1"]').click();
  await expect(joinDialog).toBeVisible();
  await joinDialog.getByRole("button", { name: "합류 확정" }).click();
  await expect(page.getByTestId("join-contracts-count")).toHaveText("0장");
  await expect(b1Cell).toHaveAttribute("aria-label", /나이트/);

  // 3) 위치 교환서로 빈 칸(d1 퀸 -> d2) 드래그 이동: 취소 후 다시 확정
  await dragFromTo(page, d1Cell, d2Cell);
  const swapDialog = page.getByRole("dialog", { name: "위치 교환서 사용 확인" });
  await expect(swapDialog).toBeVisible();
  await expect(swapDialog).toContainText("D1 → D2");
  await expect(swapDialog).toContainText("위치 교환서 1장 소모");
  await swapDialog.getByRole("button", { name: "취소" }).click();
  await expect(d1Cell).toHaveAttribute("aria-label", /퀸/);
  await expect(page.getByTestId("position-swaps-count")).toHaveText("2장");

  await dragFromTo(page, d1Cell, d2Cell);
  await swapDialog.getByRole("button", { name: "이동 확정" }).click();
  await expect(page.getByTestId("position-swaps-count")).toHaveText("1장");
  await expect(d2Cell).toHaveAttribute("aria-label", /퀸/);
  await expect(d1Cell).toHaveAttribute("aria-label", /빈 칸/);

  // 4) 위치 교환서로 기물 교환(b1 나이트 <-> e1 킹): 로얄 유지
  await dragFromTo(page, b1Cell, e1Cell);
  await expect(swapDialog).toBeVisible();
  await expect(swapDialog).toContainText("나이트 (B1)");
  await expect(swapDialog).toContainText("킹 (E1)");
  await swapDialog.getByRole("button", { name: "교환 확정" }).click();
  await expect(page.getByTestId("position-swaps-count")).toHaveText("0장");
  await expect(b1Cell).toHaveAttribute("aria-label", /킹.*로얄/);
  await expect(e1Cell).toHaveAttribute("aria-label", /나이트/);

  // 5) 재화 부족(위치 교환서 0장) 시 안내 표시 및 교환창 미열림
  await b1Cell.click();
  await expect(page.locator(".hub-hint-banner")).toContainText("위치 교환서가 부족합니다");

  // 6) 메인 허브 보드 우클릭 시 공용 기물 상세창 표시
  await d2Cell.click({ button: "right" });
  const inspection = page.getByRole("dialog", { name: "퀸 상세정보" });
  await expect(inspection).toBeVisible();
  await expect(inspection.getByRole("heading", { name: "행마법" })).toBeVisible();
  await expect(inspection.getByTestId("inspection-move-mana")).toContainText("3");
  await inspection.getByRole("button", { name: "닫기" }).click();
  await expect(inspection).toHaveCount(0);

  // 7) 새로고침 후에도 영구 프로필 유지 & 원정 슬롯 비어 있음
  await page.reload();
  expect(await page.evaluate((k) => localStorage.getItem(k), RUN_KEY)).toBeNull();
  await enterMainHub(page);
  await expect(page.locator('.hub-board-square[data-square="b1"]')).toHaveAttribute("aria-label", /킹.*로얄/);
  await expect(page.locator('.hub-board-square[data-square="d2"]')).toHaveAttribute("aria-label", /퀸/);
  await expect(page.locator('.hub-board-square[data-square="e1"]')).toHaveAttribute("aria-label", /나이트/);

  const profileBeforeRun = await page.evaluate((k) => localStorage.getItem(k), PROFILE_KEY);

  // 8) 던전 선택 화면에서 오프닝 입장 -> 변경된 시작 포지션이 전투 보드에 배치됨
  await page.getByRole("button", { name: /^던전/ }).click();
  await expect(page.locator(".dungeon-select-screen")).toBeVisible();
  await page.locator('.dungeon-card[data-dungeon-id="opening"] button').click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
  await page.locator('.map-node:enabled[data-kind="combat"]').first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();

  await expect(page.locator('.board [data-square="b1"].square')).toHaveAttribute("aria-label", /킹/);
  await expect(page.locator('.board [data-square="d2"].square')).toHaveAttribute("aria-label", /퀸/);
  await expect(page.locator('.board [data-square="e1"].square')).toHaveAttribute("aria-label", /나이트/);
  await expect(page.locator('.board [data-square="d1"].square')).toHaveAttribute("aria-label", /빈 칸/);

  // 전투 중 이동이 영구 프로필을 변경하지 않는다.
  await page.locator('.board [data-square="d2"].square').click();
  await page.locator('.board [data-square="d3"].square').click();
  await expect(page.locator('.board [data-square="d3"].square')).toHaveAttribute("aria-label", /퀸/);

  const stored = await page.evaluate(
    ({ pKey, rKey }) => ({
      profile: localStorage.getItem(pKey),
      run: localStorage.getItem(rKey),
    }),
    { pKey: PROFILE_KEY, rKey: RUN_KEY },
  );
  expect(stored.profile).toBe(profileBeforeRun);
  expect(stored.run).not.toBeNull();
});

test("재화 부족 상태에서 미배치 영구 기물의 합류 불가 표현과 안내가 동작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  const seededProfile = await createSeededProfileJson(page, ["knight"], 0, 0);
  await page.evaluate(
    ({ key, value }) => localStorage.setItem(key, value),
    { key: PROFILE_KEY, value: seededProfile },
  );
  await page.reload();
  await enterMainHub(page);

  await expect(page.getByTestId("join-contracts-count")).toHaveText("0장");
  await page.locator('.hub-board-square[data-square="b1"]').click();
  const joinPicker = page.getByRole("dialog", { name: "기물 합류 선택" });
  await expect(joinPicker).toBeVisible();
  await expect(joinPicker.getByRole("status")).toContainText("합류 계약서가 부족합니다");
  const knightItem = joinPicker.locator('.hub-join-picker-item[data-owned-piece-id="1"]');
  await expect(knightItem).toHaveAttribute("data-shortage", "true");
  await expect(knightItem).toContainText("계약서 부족");
  await knightItem.click();
  await expect(page.locator(".hub-hint-banner")).toContainText("합류 계약서가 부족합니다");
});

test("영구 프로필 저장 실패 시 메모리 상태를 되돌리고 이후 재시도로 복구할 수 있다", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  const seededProfile = await createSeededProfileJson(page, [], 0, 1);
  await page.evaluate(
    ({ key, value }) => localStorage.setItem(key, value),
    { key: PROFILE_KEY, value: seededProfile },
  );
  await page.reload();
  await enterMainHub(page);

  // localStorage.setItem 실패 주입
  await page.evaluate((profileKey) => {
    const orig = Storage.prototype.setItem;
    (window as unknown as { __origSetItem?: typeof orig }).__origSetItem = orig;
    Storage.prototype.setItem = function (key, value) {
      if (key === profileKey) {
        throw new DOMException("QuotaExceeded", "QuotaExceededError");
      }
      orig.call(this, key, value);
    };
  }, PROFILE_KEY);

  await page.locator('.hub-board-square[data-square="d1"]').click();
  await page.locator('.hub-board-square[data-square="d2"]').click();
  await page.getByRole("dialog", { name: "위치 교환서 사용 확인" }).getByRole("button", { name: "이동 확정" }).click();

  await expect(page.locator('.main-hub-screen [role="alert"]')).toContainText("되돌렸습니다");
  await expect(page.getByTestId("position-swaps-count")).toHaveText("1장");
  await expect(page.locator('.hub-board-square[data-square="d1"]')).toHaveAttribute("aria-label", /퀸/);
  expect(await page.evaluate((k) => localStorage.getItem(k), PROFILE_KEY)).toBe(seededProfile);

  // 저장 복구 후 재시도하면 정상 반영된다.
  await page.evaluate(() => {
    const orig = (window as unknown as { __origSetItem?: typeof Storage.prototype.setItem })
      .__origSetItem;
    if (orig) Storage.prototype.setItem = orig;
  });

  await page.locator('.hub-board-square[data-square="d1"]').click();
  await page.locator('.hub-board-square[data-square="d2"]').click();
  await page.getByRole("dialog", { name: "위치 교환서 사용 확인" }).getByRole("button", { name: "이동 확정" }).click();

  await expect(page.getByTestId("position-swaps-count")).toHaveText("0장");
  await expect(page.locator('.hub-board-square[data-square="d2"]')).toHaveAttribute("aria-label", /퀸/);
});

test("원정 종료 시 원정 결과 화면에 백엔드 확정 결과와 영구 보상 여부를 표시하고 메인 허브로 복귀한다", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  const finalPhase = await page.evaluate(async ({ runKey }) => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const game = WebGame.start_dungeon(1, "opening");
    const snap0 = JSON.parse(game.snapshot());
    const firstNode = snap0.map.nodes.find((n: { row: number; available: boolean }) => n.row === 0 && n.available);
    game.dispatch(JSON.stringify({ type: "select_node", id: firstNode.id }));

    let phase = "combat";
    for (let step = 0; step < 60; step++) {
      const s = JSON.parse(game.snapshot());
      phase = s.phase;
      if (phase === "defeat" || phase === "victory") break;
      if (s.effect_choice?.targets?.length) {
        game.dispatch(JSON.stringify({ type: "resolve_effect", target: s.effect_choice.targets[0] }));
        continue;
      }
      if (s.phase === "combat") {
        if (s.turn === 0) {
          const king = s.pieces.find((p: { owner: number; royal: boolean }) => p.owner === 0 && p.royal);
          const kingMoves = s.moves.filter((m: { from: number }) => m.from === king?.cell);
          if (kingMoves.length > 0) {
            const forward = kingMoves.sort((a: { to: number }, b: { to: number }) => a.to - b.to)[0];
            game.dispatch(JSON.stringify({ type: "move", from: forward.from, to: forward.to }));
          }
          const afterMove = JSON.parse(game.snapshot());
          if (afterMove.phase === "combat" && afterMove.turn === 0 && !afterMove.effect_choice) {
            game.dispatch(JSON.stringify({ type: "end_turn" }));
          }
        } else {
          const rec = JSON.parse(game.recommend_enemy_battle());
          game.dispatch(JSON.stringify(rec ?? { type: "enemy_step_selected", from: null, index: null }));
        }
      }
    }
    localStorage.setItem(runKey, game.export_state());
    game.free();
    return phase;
  }, { runKey: RUN_KEY });

  expect(["defeat", "victory"]).toContain(finalPhase);

  await page.reload();
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();

  const outcome = page.locator(".outcome-result");
  await expect(outcome).toBeVisible();
  await expect(outcome).toContainText(/원정 성공|원정 실패/);
  await expect(outcome.getByLabel("원정 진행 결과")).toContainText("오프닝");
  await expect(outcome.getByRole("region", { name: "영구 획득 기물" })).toContainText(
    "이번 원정에서 영구 획득한 기물이 없습니다.",
  );
  await expect(outcome.getByRole("region", { name: "지급된 영구 재화" })).toContainText(
    "이번 원정에서 지급된 영구 재화가 없습니다.",
  );

  await outcome.getByRole("button", { name: /메인 허브로 돌아가기/ }).click();
  await expect(page.locator(".main-hub-screen")).toBeVisible();
});

test("신규 플레이어의 초기 프로필이 메인 허브에 올바르게 생성되고 표시된다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await enterMainHub(page);

  await expect(page.getByTestId("join-contracts-count")).toHaveText("0장");
  await expect(page.getByTestId("position-swaps-count")).toHaveText("0장");
  await expect(page.getByTestId("join-shards-count")).toHaveText("0개");
  await expect(page.getByTestId("position-shards-count")).toHaveText("0개");

  await expect(page.locator(".hub-side-menu")).toContainText("인벤토리");
  await expect(page.locator(".hub-side-menu")).toContainText("보유 0기");
  await expect(page.locator(".hub-profile-card")).toHaveCount(0);
  await expect(page.locator(".hub-inventory-dock")).toHaveCount(0);

  await expect(page.locator('.hub-board-square[data-square="d1"]')).toHaveAttribute("aria-label", /퀸/);
  await expect(page.locator('.hub-board-square[data-square="e1"]')).toHaveAttribute("aria-label", /킹.*로얄/);
  await expect(page.locator(".hub-board-square.has-living")).toHaveCount(2);
});

test("인벤토리는 기본 체스 보드를 재활용해 1:1 비율을 유지하고 제물방·강화방 모드를 전환한다", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  const seededProfile = await createSeededProfileJson(page, ["knight", "rook"], 0, 0);
  await page.evaluate(
    ({ key, value }) => localStorage.setItem(key, value),
    { key: PROFILE_KEY, value: seededProfile },
  );
  await page.reload();
  await enterMainHub(page);

  await page.locator(".hub-side-menu").getByRole("button", { name: /인벤토리/ }).click();
  const invScreen = page.locator(".inventory-screen");
  await expect(invScreen).toHaveAttribute("data-room-mode", "inventory");

  const board = page.locator(".inventory-board-frame .board");
  await expect(board).toBeVisible();

  // 모든 보드 칸이 정사각형 1:1 비율을 유지하는지 확인
  const squareBox = await page.locator(".inventory-board-frame .square").first().boundingBox();
  expect(squareBox).not.toBeNull();
  expect(Math.abs(squareBox!.width - squareBox!.height)).toBeLessThanOrEqual(1);

  // 보드 DOM 노드에 마커를 달아 모드 전환 시에도 동일 보드가 유지됨을 검증
  await board.evaluate((el) => {
    (window as unknown as { __invBoardRef?: Element }).__invBoardRef = el;
  });

  // 제물방 모드로 전환 -> 동일 보드 유지, 보드에서 직접 기물 선택해 제물 실행
  await page.getByRole("tab", { name: "제물방" }).click();
  await expect(invScreen).toHaveAttribute("data-room-mode", "sacrifice");
  expect(
    await board.evaluate((el) => (window as unknown as { __invBoardRef?: Element }).__invBoardRef === el),
  ).toBe(true);

  await page.locator('.inventory-board-square[data-owned-piece-id="1"]').click();
  await expect(page.locator(".sacrifice-detail-panel")).toContainText("나이트");
  await page.getByRole("button", { name: "제물 바치기 →" }).click();
  await page.getByRole("button", { name: /영구 소멸 확인/ }).click();
  await expect(page.locator(".sacrifice-reveal-card")).toContainText("나이트 제물 소멸");
  await expect(page.locator('.inventory-board-square[data-owned-piece-id="1"]')).toHaveCount(0);

  // 강화방 모드로 전환 -> 동일 보드 유지, 보드에서 룩 선택
  await page.getByRole("tab", { name: "강화방" }).click();
  await expect(invScreen).toHaveAttribute("data-room-mode", "enhancement");
  expect(
    await board.evaluate((el) => (window as unknown as { __invBoardRef?: Element }).__invBoardRef === el),
  ).toBe(true);

  await page.locator('.inventory-board-square[data-owned-piece-id="2"]').click();
  await expect(page.locator(".sacrifice-detail-panel")).toContainText("룩");
  await expect(page.locator(".permanent-upgrade-screen")).toBeVisible();
});

test("강화방에서 기물 테크트리를 열고 드래그·클릭으로 최대 3기 재료를 투입해 영구 강화를 실행한다", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  // 1: knight (target), 2: queen (score 9), 3: rook (score 5), 4: bishop (score 3), 5: pawn (score 1)
  const seededProfile = await createSeededProfileJson(
    page,
    ["knight", "queen", "rook", "bishop", "pawn"],
    0,
    0,
  );
  await page.evaluate(
    ({ key, value }) => localStorage.setItem(key, value),
    { key: PROFILE_KEY, value: seededProfile },
  );
  await page.reload();
  await enterMainHub(page);

  await page.locator(".hub-side-menu").getByRole("button", { name: /인벤토리/ }).click();
  await page.getByRole("tab", { name: "강화방" }).click();

  // 대상 기물(나이트 #1) 클릭 -> 나이트 테크트리 오픈
  await page.locator('.inventory-board-square[data-owned-piece-id="1"]').click();
  const upgradeScreen = page.locator(".permanent-upgrade-screen");
  await expect(upgradeScreen).toBeVisible();

  // 나이트라이더 노드 클릭 -> 강화하기 -> 영구 강화 메뉴 오픈
  await upgradeScreen.getByRole("button", { name: "나이트라이더 · 강화 가능" }).click();
  await upgradeScreen.getByRole("button", { name: "강화하기" }).click();

  const focusPanel = upgradeScreen.locator(".permanent-focus-panel");
  await expect(focusPanel).toBeVisible();
  await expect(focusPanel.getByTestId("permanent-enhance-chance")).toHaveText("성공 확률 0%");

  // 1) 클릭-클릭으로 퀸(#2, 9점 * 2 = 18%)을 슬롯 0에 투입 -> 18%
  await focusPanel.locator('.permanent-material-square[data-material-piece-id="2"]').click();
  await focusPanel.locator('[data-material-slot="0"]').click();
  await expect(focusPanel.locator('[data-material-slot="0"]')).toHaveAttribute(
    "data-occupied-piece-id",
    "2",
  );
  await expect(focusPanel.getByTestId("permanent-enhance-chance")).toHaveText("성공 확률 18%");

  // 2) 드래그 앤 드롭으로 룩(#3, 5점 * 2 = 10%)을 슬롯 1에 투입 -> 28%
  await focusPanel
    .locator('.permanent-material-square[data-material-piece-id="3"]')
    .dragTo(focusPanel.locator('[data-material-slot="1"]'));
  await expect(focusPanel.locator('[data-material-slot="1"]')).toHaveAttribute(
    "data-occupied-piece-id",
    "3",
  );
  await expect(focusPanel.getByTestId("permanent-enhance-chance")).toHaveText("성공 확률 28%");

  // 3) 슬롯 클릭 후 보드 기물 클릭(역순 클릭-클릭)으로 비숍(#4, 3점 * 2 = 6%)을 슬롯 2에 투입 -> 34%
  await focusPanel.locator('[data-material-slot="2"]').click();
  await focusPanel.locator('.permanent-material-square[data-material-piece-id="4"]').click();
  await expect(focusPanel.locator('[data-material-slot="2"]')).toHaveAttribute(
    "data-occupied-piece-id",
    "4",
  );
  await expect(focusPanel.getByTestId("permanent-enhance-chance")).toHaveText("성공 확률 34%");

  // 강화 실행
  await focusPanel.getByTestId("permanent-enhance-execute").click();

  // 결과 확인: 재료 3기는 인벤토리에서 소멸하고 남은 기물은 2기(#1, #5)여야 함
  await expect
    .poll(async () => {
      const saved = await page.evaluate((key) => localStorage.getItem(key), PROFILE_KEY);
      if (!saved) return 0;
      const parsed = JSON.parse(saved);
      return parsed.inventory?.pieces?.length ?? 0;
    })
    .toBe(2);

  const savedAfter = await page.evaluate((key) => {
    const raw = localStorage.getItem(key);
    return raw ? JSON.parse(raw) : null;
  }, PROFILE_KEY);
  const targetAfter = savedAfter.inventory.pieces.find((p: { id: string }) => p.id === "1");
  expect(targetAfter).toBeTruthy();

  if (targetAfter.piece === "knightrider") {
    // 성공 시 랜덤 특성 1종 이상 보유 + 트리 성공 토스트 표시
    expect(targetAfter.random_abilities.length).toBeGreaterThanOrEqual(1);
    await expect(upgradeScreen.locator(".expedition-upgrade-toast.is-success")).toBeVisible();
  } else {
    // 실패 시 대상 기물과 특성 유지 + 실패 안내 표시
    expect(targetAfter.piece).toBe("knight");
    expect(targetAfter.random_abilities ?? []).toHaveLength(0);
    await expect(focusPanel.locator(".expedition-focus-result.is-failure")).toBeVisible();
  }
});

test("인벤토리 합류 탭에서 인벤토리 보드와 부대 보드를 나란히 띄워 드래그 앤 드롭으로 합류시킨다", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/");

  const seededProfile = await createSeededProfileJson(page, ["knight", "rook"], 1, 0);
  await page.evaluate(
    ({ key, value }) => localStorage.setItem(key, value),
    { key: PROFILE_KEY, value: seededProfile },
  );
  await page.reload();
  await enterMainHub(page);

  await page.locator(".hub-side-menu").getByRole("button", { name: /인벤토리/ }).click();
  const invScreen = page.locator(".inventory-screen");
  await expect(invScreen).toHaveAttribute("data-room-mode", "inventory");

  const invBoard = page.locator(".inventory-board-frame .board");
  await invBoard.evaluate((el) => {
    (window as unknown as { __invJoinBoardRef?: Element }).__invJoinBoardRef = el;
  });

  // 합류 탭 클릭 -> 동일 인벤토리 보드 유지 + 오른쪽에 부대 보드 표시
  await page.getByRole("tab", { name: "합류" }).click();
  await expect(invScreen).toHaveAttribute("data-room-mode", "join");
  expect(
    await invBoard.evaluate((el) => (window as unknown as { __invJoinBoardRef?: Element }).__invJoinBoardRef === el),
  ).toBe(true);

  const squadBoard = page.locator(".inventory-squad-panel .hub-board-frame .board");
  await expect(invBoard).toBeVisible();
  await expect(squadBoard).toBeVisible();
  await expect(page.getByTestId("inventory-join-contracts-count")).toHaveText("1장");

  // 두 보드 모두 정사각형(1:1) 비율 유지 확인
  const invSquareBox = await page.locator(".inventory-board-frame .square").first().boundingBox();
  const squadSquareBox = await page.locator(".inventory-squad-panel .hub-board-frame .square").first().boundingBox();
  expect(invSquareBox).not.toBeNull();
  expect(squadSquareBox).not.toBeNull();
  expect(Math.abs(invSquareBox!.width - invSquareBox!.height)).toBeLessThanOrEqual(1);
  expect(Math.abs(squadSquareBox!.width - squadSquareBox!.height)).toBeLessThanOrEqual(1);

  // 데스크톱 가로 넘침 없음 확인
  const desktopOverflow = await page.evaluate(
    () => document.documentElement.scrollWidth > window.innerWidth,
  );
  expect(desktopOverflow).toBe(false);

  const knightSlot = page.locator('.inventory-board-square[data-owned-piece-id="1"]');
  const rookSlot = page.locator('.inventory-board-square[data-owned-piece-id="2"]');
  const b1Cell = page.locator('.inventory-squad-panel .hub-board-square[data-square="b1"]');

  // 1) 인벤토리 나이트 -> 부대 보드 b1 드래그 앤 드롭 -> 취소 시 기존 상태 유지
  await dragFromTo(page, knightSlot, b1Cell);
  const joinDialog = page.getByRole("dialog", { name: "합류 계약서 사용 확인" });
  await expect(joinDialog).toBeVisible();
  await expect(joinDialog).toContainText("나이트");
  await expect(joinDialog).toContainText("B1");
  await joinDialog.getByRole("button", { name: "취소" }).click();
  await expect(joinDialog).toHaveCount(0);
  await expect(page.getByTestId("inventory-join-contracts-count")).toHaveText("1장");
  await expect(b1Cell).toHaveAttribute("aria-label", /빈 칸/);

  // 2) 다시 드래그 앤 드롭 -> 합류 확정 -> 부대 보드 배치 & 인벤토리 배치됨 표시 갱신
  await dragFromTo(page, knightSlot, b1Cell);
  await expect(joinDialog).toBeVisible();
  await joinDialog.getByRole("button", { name: "합류 확정" }).click();
  await expect(page.getByTestId("inventory-join-contracts-count")).toHaveText("0장");
  await expect(b1Cell).toHaveAttribute("aria-label", /나이트/);
  await expect(knightSlot).toHaveClass(/is-deployed/);

  // 3) 계약서 0장 상태에서 미배치 룩 클릭 -> 부족 안내 표시 및 확인 팝오버 미열림
  await rookSlot.click();
  await expect(page.locator(".hub-hint-banner")).toContainText("합류 계약서가 부족합니다");
  await expect(joinDialog).toHaveCount(0);

  // 4) 모바일 뷰포트(390x844)에서도 가로 넘침 없이 두 보드가 모두 표시됨을 확인
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(invBoard).toBeVisible();
  await expect(squadBoard).toBeVisible();
  const mobileOverflow = await page.evaluate(
    () => document.documentElement.scrollWidth > window.innerWidth,
  );
  expect(mobileOverflow).toBe(false);
});
