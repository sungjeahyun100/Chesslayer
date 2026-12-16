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

  const knightItem = page.locator('.hub-inventory-item[data-owned-piece-id="1"]');
  const d1Cell = page.locator('.hub-board-square[data-square="d1"]');
  const b1Cell = page.locator('.hub-board-square[data-square="b1"]');
  const d2Cell = page.locator('.hub-board-square[data-square="d2"]');
  const e1Cell = page.locator('.hub-board-square[data-square="e1"]');

  // 1) 드래그 중 방향 화살표 및 배치 가능 칸 표시 확인, 점유 칸(d1) 드롭 시 차단되고 계약서 미소모
  const itemBox = await knightItem.boundingBox();
  const b1Box = await b1Cell.boundingBox();
  expect(itemBox && b1Box).toBeTruthy();
  await page.mouse.move(itemBox!.x + itemBox!.width / 2, itemBox!.y + itemBox!.height / 2);
  await page.mouse.down();
  await page.mouse.move(b1Box!.x + b1Box!.width / 2, b1Box!.y + b1Box!.height / 2, { steps: 6 });
  await expect(page.locator(".expedition-recruit-arrow")).toBeVisible();
  await expect(b1Cell).toHaveAttribute("data-valid-target", "empty");
  await expect(d1Cell).not.toHaveAttribute("data-valid-target");
  const d1Box = await d1Cell.boundingBox();
  await page.mouse.move(d1Box!.x + d1Box!.width / 2, d1Box!.y + d1Box!.height / 2, { steps: 4 });
  await page.mouse.up();
  await expect(page.getByRole("dialog", { name: "합류 계약서 사용 확인" })).toHaveCount(0);
  await expect(page.getByTestId("join-contracts-count")).toHaveText("1장");

  // 2) 빈 칸(b1)에 드롭 시 확인창 표시 -> 취소 시 기존 상태 유지
  await dragFromTo(page, knightItem, b1Cell);
  const joinDialog = page.getByRole("dialog", { name: "합류 계약서 사용 확인" });
  await expect(joinDialog).toBeVisible();
  await expect(joinDialog).toContainText("나이트");
  await expect(joinDialog).toContainText("B1");
  await expect(joinDialog).toContainText("합류 계약서 1장 소모");
  await joinDialog.getByRole("button", { name: "취소" }).click();
  await expect(joinDialog).toHaveCount(0);
  await expect(page.getByTestId("join-contracts-count")).toHaveText("1장");
  await expect(b1Cell).toHaveAttribute("aria-label", /빈 칸/);

  // 3) 다시 b1에 드롭 후 합류 확정 -> 백엔드 반영 및 계약서 1장 소모
  await dragFromTo(page, knightItem, b1Cell);
  await expect(joinDialog).toBeVisible();
  await joinDialog.getByRole("button", { name: "합류 확정" }).click();
  await expect(page.getByTestId("join-contracts-count")).toHaveText("0장");
  await expect(b1Cell).toHaveAttribute("aria-label", /나이트/);

  // 4) 위치 교환서로 빈 칸(d1 퀸 -> d2) 이동: 취소 후 다시 확정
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

  // 5) 위치 교환서로 기물 교환(b1 나이트 <-> e1 킹): 로얄 유지
  await dragFromTo(page, b1Cell, e1Cell);
  await expect(swapDialog).toBeVisible();
  await expect(swapDialog).toContainText("나이트 (B1)");
  await expect(swapDialog).toContainText("킹 (E1)");
  await swapDialog.getByRole("button", { name: "교환 확정" }).click();
  await expect(page.getByTestId("position-swaps-count")).toHaveText("0장");
  await expect(b1Cell).toHaveAttribute("aria-label", /킹.*로얄/);
  await expect(e1Cell).toHaveAttribute("aria-label", /나이트/);

  // 6) 재화 부족(위치 교환서 0장) 시 안내 표시 및 교환창 미열림
  await b1Cell.click();
  await expect(page.locator(".hub-hint-banner")).toContainText("위치 교환서가 부족합니다");

  // 7) 메인 허브 보드 우클릭 시 공용 기물 상세창 표시
  await d2Cell.click({ button: "right" });
  const inspection = page.getByRole("dialog", { name: "퀸 상세정보" });
  await expect(inspection).toBeVisible();
  await expect(inspection.getByRole("heading", { name: "행마법" })).toBeVisible();
  await expect(inspection.getByTestId("inspection-move-mana")).toContainText("3");
  await inspection.getByRole("button", { name: "닫기" }).click();
  await expect(inspection).toHaveCount(0);

  // 8) 새로고침 후에도 영구 프로필 유지 & 원정 슬롯 비어 있음
  await page.reload();
  expect(await page.evaluate((k) => localStorage.getItem(k), RUN_KEY)).toBeNull();
  await enterMainHub(page);
  await expect(page.locator('.hub-board-square[data-square="b1"]')).toHaveAttribute("aria-label", /킹.*로얄/);
  await expect(page.locator('.hub-board-square[data-square="d2"]')).toHaveAttribute("aria-label", /퀸/);
  await expect(page.locator('.hub-board-square[data-square="e1"]')).toHaveAttribute("aria-label", /나이트/);

  const profileBeforeRun = await page.evaluate((k) => localStorage.getItem(k), PROFILE_KEY);

  // 9) 던전 선택 화면에서 오프닝 입장 -> 변경된 시작 포지션이 전투 보드에 배치됨
  await page.getByRole("button", { name: /던전 선택/ }).click();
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
  const knightItem = page.locator('.hub-inventory-item[data-owned-piece-id="1"]');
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

  const dock = page.locator(".hub-inventory-dock");
  await expect(dock).toContainText("보유 0기");
  await expect(dock).toContainText("영구 인벤토리에 보관 중인 기물이 없습니다.");

  await expect(page.locator('.hub-board-square[data-square="d1"]')).toHaveAttribute("aria-label", /퀸/);
  await expect(page.locator('.hub-board-square[data-square="e1"]')).toHaveAttribute("aria-label", /킹.*로얄/);
  await expect(page.locator(".hub-board-square.has-living")).toHaveCount(2);
});
