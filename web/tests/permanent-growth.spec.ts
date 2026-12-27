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

test("계약서가 없는 v3 프로필에서 무상 편성하고 새로고침 후 던전에 입장한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  const legacyProfile = JSON.parse(await createSeededProfileJson(page, ["knight", "rook"], 0, 0));
  legacyProfile.header.schema_version = 3;
  delete legacyProfile.starting_position.developer_modified;
  const seededProfile = JSON.stringify(legacyProfile);
  await page.evaluate(
    ({ key, value }) => localStorage.setItem(key, value),
    { key: PROFILE_KEY, value: seededProfile },
  );
  await page.reload();

  await enterMainHub(page);
  await expect(page.getByLabel("영구 재화")).toHaveCount(0);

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

  const joinDialog = page.getByRole("dialog", { name: "기물 합류 확인" });
  await expect(joinDialog).toBeVisible();
  await expect(joinDialog).toContainText("나이트");
  await expect(joinDialog).toContainText("B1");
  await expect(joinDialog).not.toContainText("계약서");
  await joinDialog.getByRole("button", { name: "취소" }).click();
  await expect(joinDialog).toHaveCount(0);
  expect(await page.evaluate((key) => localStorage.getItem(key), PROFILE_KEY)).toBe(seededProfile);
  await expect(b1Cell).toHaveAttribute("aria-label", /빈 칸/);

  // 2) 다시 b1 클릭 -> 나이트 선택 -> 합류 확정 -> 무상 배치
  await b1Cell.click();
  await joinPicker.locator('.hub-join-picker-item[data-owned-piece-id="1"]').click();
  await expect(joinDialog).toBeVisible();
  await joinDialog.getByRole("button", { name: "합류 확정" }).click();
  await expect(b1Cell).toHaveAttribute("aria-label", /나이트/);

  // 3) 빈 칸으로(d1 퀸 -> d2) 드래그 이동: 취소 후 다시 확정
  await dragFromTo(page, d1Cell, d2Cell);
  const moveDialog = page.getByRole("dialog", { name: "위치 이동 확인" });
  await expect(moveDialog).toBeVisible();
  await expect(moveDialog).toContainText("D1 → D2");
  await expect(moveDialog).not.toContainText("교환서");
  await moveDialog.getByRole("button", { name: "취소" }).click();
  await expect(d1Cell).toHaveAttribute("aria-label", /퀸/);

  await dragFromTo(page, d1Cell, d2Cell);
  await moveDialog.getByRole("button", { name: "이동 확정" }).click();
  await expect(d2Cell).toHaveAttribute("aria-label", /퀸/);
  await expect(d1Cell).toHaveAttribute("aria-label", /빈 칸/);

  // 4) 기물 교환(b1 나이트 <-> e1 킹): 로얄 유지
  await dragFromTo(page, b1Cell, e1Cell);
  const swapDialog = page.getByRole("dialog", { name: "위치 교환 확인" });
  await expect(swapDialog).toBeVisible();
  await expect(swapDialog).toContainText("나이트 (B1)");
  await expect(swapDialog).toContainText("킹 (E1)");
  await swapDialog.getByRole("button", { name: "교환 확정" }).click();
  await expect(b1Cell).toHaveAttribute("aria-label", /킹.*로얄/);
  await expect(e1Cell).toHaveAttribute("aria-label", /나이트/);

  // 5) 로얄은 교환 후에도 교체와 배치 해제 대상에서 제외된다.
  await b1Cell.click();
  await expect(page.getByRole("button", { name: "배치 해제" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "보유 기물로 교체" })).toHaveCount(0);
  await page.keyboard.press("Escape");

  // 6) 메인 허브 보드 우클릭 시 공용 기물 상세창 표시
  await d2Cell.click({ button: "right" });
  const inspection = page.getByRole("dialog", { name: "퀸 상세정보" });
  await expect(inspection).toBeVisible();
  await expect(inspection.getByRole("heading", { name: "행마법" })).toBeVisible();
  await expect(inspection.getByTestId("inspection-move-mana")).toContainText("3");
  await inspection.getByRole("button", { name: "닫기" }).click();
  await expect(inspection).toHaveCount(0);

  // 7) 배치된 나이트를 룩으로 교체하고 기본 퀸을 인벤토리로 반환한다.
  await e1Cell.click();
  await page.getByRole("button", { name: "보유 기물로 교체" }).click();
  const replacePicker = page.getByRole("dialog", { name: "기물 교체 선택" });
  await replacePicker.getByRole("button", { name: /룩/ }).click();
  const replaceDialog = page.getByRole("dialog", { name: "기물 교체 확인" });
  await expect(replaceDialog).toContainText("나이트");
  await replaceDialog.getByRole("button", { name: "교체 확정" }).click();
  await expect(e1Cell).toHaveAttribute("aria-label", /룩/);

  await d2Cell.click();
  await page.getByRole("button", { name: "배치 해제" }).click();
  await expect(d2Cell).toHaveAttribute("aria-label", /빈 칸/);

  await page.reload();
  expect(await page.evaluate((key) => localStorage.getItem(key), RUN_KEY)).toBeNull();
  await enterMainHub(page);
  await expect(b1Cell).toHaveAttribute("aria-label", /킹.*로얄/);
  await expect(d2Cell).toHaveAttribute("aria-label", /빈 칸/);
  await expect(e1Cell).toHaveAttribute("aria-label", /룩/);
  await d2Cell.click();
  await expect(joinPicker.getByRole("button", { name: /나이트/ })).toBeVisible();
  await expect(joinPicker.getByRole("button", { name: /퀸/ })).toBeVisible();
  await joinPicker.getByRole("button", { name: "닫기" }).click();

  const profileBeforeRun = await page.evaluate((key) => localStorage.getItem(key), PROFILE_KEY);
  expect(JSON.parse(profileBeforeRun!).currencies).toEqual(legacyProfile.currencies);

  // 8) 던전 선택 화면에서 오프닝 입장 -> 변경된 시작 포지션이 전투 보드에 배치됨
  await page.getByRole("button", { name: /^던전/ }).click();
  await expect(page.locator(".dungeon-select-screen")).toBeVisible();
  await page.locator('.dungeon-card[data-dungeon-id="opening"] button').click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
  await page.locator('.map-node:enabled[data-kind="combat"]').first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();

  await expect(page.locator('.board [data-square="b1"].square')).toHaveAttribute("aria-label", /킹/);
  await expect(page.locator('.board [data-square="d2"].square')).toHaveAttribute("aria-label", /빈 칸/);
  await expect(page.locator('.board [data-square="e1"].square')).toHaveAttribute("aria-label", /룩/);
  await expect(page.locator('.board [data-square="d1"].square')).toHaveAttribute("aria-label", /빈 칸/);

  // 전투 중 이동이 영구 프로필을 변경하지 않는다.
  await page.locator('.board [data-square="e1"].square').click();
  await page.locator('.board [data-square="e2"].square').click();
  await expect(page.locator('.board [data-square="e2"].square')).toHaveAttribute("aria-label", /룩/);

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

test("배치 해제 저장 실패 시 슬롯과 인벤토리를 되돌리고 재시도할 수 있다", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  const seededProfile = await createSeededProfileJson(page, [], 0, 0);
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

  const queenCell = page.locator('.hub-board-square[data-square="d1"]');
  const returnButton = page.getByRole("button", { name: "배치 해제" });
  await queenCell.click();
  await returnButton.click();

  await expect(page.locator('.main-hub-screen [role="alert"]')).toContainText("되돌렸습니다");
  await expect(page.locator(".hub-side-menu")).toContainText("보유 0기");
  await expect(page.locator('.hub-board-square[data-square="d1"]')).toHaveAttribute("aria-label", /퀸/);
  expect(await page.evaluate((k) => localStorage.getItem(k), PROFILE_KEY)).toBe(seededProfile);

  // 저장 복구 후 재시도하면 정상 반영된다.
  await page.evaluate(() => {
    const orig = (window as unknown as { __origSetItem?: typeof Storage.prototype.setItem })
      .__origSetItem;
    if (orig) Storage.prototype.setItem = orig;
  });

  await returnButton.click();
  await expect(queenCell).toHaveAttribute("aria-label", /빈 칸/);
  await expect(page.locator(".hub-side-menu")).toContainText("보유 1기");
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
  await enterMainHub(page);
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

  await expect(page.getByLabel("영구 재화")).toHaveCount(0);

  await expect(page.locator(".hub-side-menu")).toContainText("인벤토리");
  await expect(page.locator(".hub-side-menu")).toContainText("보유 0기");
  await expect(page.locator(".hub-profile-card")).toHaveCount(0);
  await expect(page.locator(".hub-inventory-dock")).toHaveCount(0);

  await expect(page.locator('.hub-board-square[data-square="d1"]')).toHaveAttribute("aria-label", /퀸/);
  await expect(page.locator('.hub-board-square[data-square="e1"]')).toHaveAttribute("aria-label", /킹.*로얄/);
  await expect(page.locator(".hub-board-square.has-living")).toHaveCount(2);
});

test("제물방에서 배치 기물의 능력을 3기 제물로 재추첨하고 제물 소멸과 결과를 복원한다", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/");

  const seededProfile = await page.evaluate(async (key) => {
    const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    try {
      profile.apply_reward_grant(JSON.stringify({
        grant_id: "reroll-fixture",
        pieces: [
          { key: "knight", random_abilities: ["max_mana_plus_1"] },
          { key: "pawn" },
          { key: "rook", random_abilities: ["move_mana_plus_3", "attack_plus_2", "health_plus_1"] },
          { key: "bishop" },
          { key: "pawn" },
        ],
      }));
      profile.use_join_contract(1n, 57);
      profile.use_join_contract(3n, 62);
      const saved = profile.export_state();
      localStorage.setItem(key, saved);
      return saved;
    } finally {
      profile.free();
    }
  }, PROFILE_KEY);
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

  const rerollTab = page.getByRole("tab", { name: "제물방 · 재추첨" });
  await rerollTab.click();
  await expect(invScreen).toHaveAttribute("data-room-mode", "sacrifice");
  await expect(page.getByLabel("보유 조각")).toHaveCount(0);
  await expect(page.getByRole("button", { name: /계약서.*교환/ })).toHaveCount(0);

  const altar = page.locator(".sacrifice-altar-layout");
  await expect(altar).toBeVisible();
  await expect(altar).toHaveAttribute("data-sacrifice-step", "target");

  const knight = altar.locator('.sacrifice-piece-tile[data-owned-piece-id="1"]');
  const pawn1 = altar.locator('.sacrifice-piece-tile[data-owned-piece-id="2"]');
  const rook = altar.locator('.sacrifice-piece-tile[data-owned-piece-id="3"]');
  const bishop = altar.locator('.sacrifice-piece-tile[data-owned-piece-id="4"]');
  const pawn2 = altar.locator('.sacrifice-piece-tile[data-owned-piece-id="5"]');
  const currentAbilities = page.getByRole("region", { name: "현재 랜덤 특수능력" });
  const executeBtn = altar.locator(".sacrifice-execute-btn");
  const confirmation = page.getByRole("alertdialog", { name: "랜덤 특수능력 재추첨 확인" });
  const confirm = confirmation.getByRole("button", { name: "제물 소멸 및 재추첨 확정" });

  await expect(executeBtn).toBeDisabled();

  // 우클릭으로 공용 기물 상세창 표시 확인
  await rook.click({ button: "right" });
  const inspection = page.getByRole("dialog", { name: "룩 상세정보" });
  await expect(inspection.getByTestId("inspection-move-mana")).toContainText("6");
  await expect(inspection.locator(".inspection-stat").filter({ hasText: "체력" })).toContainText("2/2");
  await expect(inspection.locator(".inspection-stat").filter({ hasText: "공격력" })).toContainText("3");
  await expect(inspection.locator('[data-random-ability="move_mana_plus_3"]')).toContainText("행마 마나 소비량");
  await inspection.getByRole("button", { name: "닫기" }).click();

  // 우측 제단 규칙 카드에 전체 초기화 문구 강조 확인
  await expect(page.getByRole("region", { name: "재추첨 결과" })).toContainText(
    "항상 기존 능력 전체가 초기화되고, 바친 제물 수만큼만 새로 부여됩니다.",
  );

  // 페널티 톤 + 능력 3개 보유 기물(룩)에 제물 1기만 올렸을 때 감소 경고/소멸 예정 배지 검증
  await rook.click();
  await expect(currentAbilities).toContainText("마나 소비량이 3 증가합니다 (페널티)");
  await expect(currentAbilities.locator('[data-ability-slot="0"]')).toHaveClass(/is-penalty/);
  await pawn1.click();
  await expect(currentAbilities.locator('[data-ability-slot="0"]')).toHaveClass(/is-will-replace/);
  await expect(currentAbilities.locator('[data-ability-slot="0"]')).toContainText("교체 예정");
  await expect(currentAbilities.locator('[data-ability-slot="1"]')).toHaveClass(/is-will-be-lost/);
  await expect(currentAbilities.locator('[data-ability-slot="1"]')).toContainText("소멸 예정");
  await expect(currentAbilities.locator('[data-ability-slot="2"]')).toHaveClass(/is-will-be-lost/);
  await expect(currentAbilities.locator('[data-ability-slot="2"]')).toContainText("소멸 예정");
  await expect(altar.locator(".sacrifice-reduction-warning")).toContainText(
    "주의: 현재 능력 3개가 모두 초기화되고 1개만 남습니다.",
  );
  await expect(executeBtn).toHaveClass(/is-reduction-warning/);
  await expect(executeBtn).toHaveText("제물 1기 바쳐 능력 1개로 전체 교체 (기존 2개 소멸)");

  await executeBtn.click();
  await expect(confirmation).toContainText(
    "기존 보유 능력은 모두 초기화되며, 바친 제물 수(1기)만큼만 새로 추첨됩니다.",
  );
  const lossBox = confirmation.getByRole("region", { name: "능력 감소 경고" });
  await expect(lossBox).toContainText("능력 수가 3개 → 1개로 줄어듭니다.");
  await expect(lossBox).toContainText("무거운 행마 (+3)");
  await expect(lossBox).toContainText("공격력 증가 (+2)");
  await expect(lossBox).toContainText("체력 증가 (+1)");
  await page.keyboard.press("Escape");
  await expect(confirmation).not.toBeVisible();

  // 대상 변경 -> 배치된 나이트 선택 -> 자동으로 제물 선택 단계 이동 (제물 1기 유지)
  await page.getByRole("button", { name: "대상 변경" }).click();
  await expect(altar).toHaveAttribute("data-sacrifice-step", "target");
  await knight.click();
  await expect(altar).toHaveAttribute("data-sacrifice-step", "sacrifice");
  await expect(knight).toBeDisabled();
  await expect(rook).toBeDisabled();
  await expect(currentAbilities).toContainText("마나 증폭");
  await expect(currentAbilities).toContainText("최대 마나량이 1 증가");

  // 기존 제물(폰 #2) 해제 후 미배치 제물 3기 투입 -> 교체 예정(1) + 새 능력 부여(2) 확인
  await altar.locator('[data-sacrifice-slot="0"]').click();
  await expect(executeBtn).toBeDisabled();
  await pawn1.click();
  await bishop.click();
  await pawn2.click();
  await expect(page.getByRole("tab", { name: "2. 제물 선택 (3/3)" })).toBeVisible();
  await expect(currentAbilities.locator(".is-reroll-targeted")).toHaveCount(3);
  await expect(currentAbilities.locator('[data-ability-slot="0"]')).toContainText("교체 예정");
  await expect(currentAbilities.locator('[data-ability-slot="1"]')).toContainText("새 능력 부여");
  await expect(currentAbilities.locator('[data-ability-slot="2"]')).toContainText("새 능력 부여");
  await expect(altar.locator('[data-sacrifice-slot="0"]')).toHaveAttribute("data-occupied-piece-id", "2");
  await expect(altar.locator('[data-sacrifice-slot="1"]')).toHaveAttribute("data-occupied-piece-id", "4");
  await expect(altar.locator('[data-sacrifice-slot="2"]')).toHaveAttribute("data-occupied-piece-id", "5");

  // 제물 슬롯 클릭 해제 및 재투입
  await altar.locator('[data-sacrifice-slot="1"]').click();
  await expect(page.getByRole("tab", { name: "2. 제물 선택 (2/3)" })).toBeVisible();
  await expect(currentAbilities.locator(".is-reroll-targeted")).toHaveCount(2);
  await bishop.click();
  await expect(page.getByRole("tab", { name: "2. 제물 선택 (3/3)" })).toBeVisible();

  // 확인 다이얼로그 Escape 취소 시 상태 미변경
  await expect(executeBtn).toHaveText("제물 3기 바쳐 능력 3개로 전체 교체");
  await expect(executeBtn).not.toHaveClass(/is-reduction-warning/);
  await executeBtn.click();
  await expect(confirmation).toContainText("영구 소멸");
  await expect(confirmation).toContainText(
    "기존 보유 능력은 모두 초기화되며, 바친 제물 수(3기)만큼만 새로 추첨됩니다.",
  );
  await expect(confirmation.getByRole("region", { name: "능력 감소 경고" })).toHaveCount(0);
  await expect(confirmation).toContainText("폰 (#2)");
  await expect(confirmation).toContainText("비숍 (#4)");
  await expect(confirmation).toContainText("폰 (#5)");
  await expect(confirmation.getByRole("button", { name: "취소" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(confirmation).not.toBeVisible();
  await expect(executeBtn).toBeFocused();
  expect(await page.evaluate((key) => localStorage.getItem(key), PROFILE_KEY)).toBe(seededProfile);

  // 한 번만 저장 실패를 주입해 제물 소멸과 능력 변경이 함께 롤백되는지 확인
  await page.evaluate((profileKey) => {
    const setItem = Storage.prototype.setItem;
    Storage.prototype.setItem = function (key, value) {
      if (key === profileKey) {
        Storage.prototype.setItem = setItem;
        throw new DOMException("QuotaExceeded", "QuotaExceededError");
      }
      setItem.call(this, key, value);
    };
  }, PROFILE_KEY);
  await executeBtn.click();
  await confirm.click();
  await expect(confirmation).not.toBeVisible();
  await expect(page.getByRole("alert")).toContainText("되돌렸습니다");
  await expect(currentAbilities).toContainText("마나 증폭");
  await expect(pawn1).toBeVisible();
  await expect(bishop).toBeVisible();
  await expect(pawn2).toBeVisible();
  expect(await page.evaluate((key) => localStorage.getItem(key), PROFILE_KEY)).toBe(seededProfile);

  // 실제 3기 제물 재추첨 확정
  await executeBtn.click();
  await confirm.click();
  const result = page.getByRole("region", { name: "재추첨 결과" });
  await expect(result.getByRole("heading", { name: "재추첨 완료" })).toBeVisible();
  await expect(result.getByRole("region", { name: "변경 전" })).toContainText("마나 증폭");
  const newAbilityItems = result.getByRole("region", { name: "변경 후" }).locator("li");
  await expect(newAbilityItems).toHaveCount(3);
  const newAbilityNames = await newAbilityItems.locator("strong").allTextContents();
  expect(newAbilityNames).toHaveLength(3);
  for (const name of newAbilityNames) {
    await expect(currentAbilities).toContainText(name.trim());
  }
  await expect(result).toContainText("폰 (#2)");
  await expect(result).toContainText("비숍 (#4)");
  await expect(result).toContainText("폰 (#5)");

  // 제물 3기 제거 & 대상 유지 & 제물 슬롯 초기화 확인
  await expect(pawn1).toHaveCount(0);
  await expect(bishop).toHaveCount(0);
  await expect(pawn2).toHaveCount(0);
  await expect(page.getByRole("tab", { name: "2. 제물 선택 (0/3)" })).toBeVisible();
  await expect(page.getByText("제물로 바칠 다른 미배치 기물이 없습니다.")).toBeVisible();

  // 데스크톱 및 모바일 가로 넘침 없음 확인
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth),
  ).toBe(false);
  await page.setViewportSize({ width: 390, height: 844 });
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth),
  ).toBe(false);
  await page.setViewportSize({ width: 1440, height: 900 });

  // 강화방 모드로 전환 -> 보드에서 룩 선택 가능 확인
  await page.getByRole("tab", { name: "강화방" }).click();
  await expect(invScreen).toHaveAttribute("data-room-mode", "enhancement");
  await page.locator('.inventory-board-square[data-owned-piece-id="3"]').click();
  await expect(page.locator(".sacrifice-detail-panel")).toContainText("룩");
  await expect(page.locator(".permanent-upgrade-screen")).toBeVisible();

  // 새로고침 후 제물 3기 제거와 새 능력 3개 유지 확인
  await page.reload();
  await enterMainHub(page);
  await page.getByRole("button", { name: /인벤토리/ }).click();
  await rerollTab.click();
  await knight.click();
  for (const name of newAbilityNames) {
    await expect(currentAbilities).toContainText(name.trim());
  }
  await expect(pawn1).toHaveCount(0);
  await expect(bishop).toHaveCount(0);
  await expect(pawn2).toHaveCount(0);
  await expect(page.getByText("제물로 바칠 다른 미배치 기물이 없습니다.")).toBeVisible();
});

test("강화방에서 기물 테크트리를 열고 드래그·클릭으로 최대 3기 재료를 투입해 영구 강화를 실행한다", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  // 1: commando (target), 2: queen (score 9), 3: rook (score 5), 4: bishop (score 3), 5: pawn (score 1)
  const seededProfile = await createSeededProfileJson(
    page,
    ["commando", "queen", "rook", "bishop", "pawn"],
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

  // 대상 기물(돌격 특전대원 #1) 클릭 -> 나이트 계열 테크트리 오픈
  await page.locator('.inventory-board-square[data-owned-piece-id="1"]').click();
  const upgradeScreen = page.locator(".permanent-upgrade-screen");
  await expect(upgradeScreen).toBeVisible();

  // 가드맨 노드 클릭 -> 강화하기 -> 영구 강화 메뉴 오픈
  await upgradeScreen.getByRole("button", { name: "가드맨 · 강화 가능" }).click();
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

  if (targetAfter.piece === "guardsman") {
    // 성공 시 랜덤 특성 1종 이상 보유 + 트리 성공 토스트 표시
    expect(targetAfter.random_abilities.length).toBeGreaterThanOrEqual(1);
    await expect(upgradeScreen.locator(".expedition-upgrade-toast.is-success")).toBeVisible();
  } else {
    // 실패 시 대상 기물과 특성 유지 + 실패 안내 표시
    expect(targetAfter.piece).toBe("commando");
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
  const joinDialog = page.getByRole("dialog", { name: "기물 합류 확인" });
  await expect(joinDialog).toBeVisible();
  await expect(joinDialog).toContainText("나이트");
  await expect(joinDialog).toContainText("B1");
  await joinDialog.getByRole("button", { name: "취소" }).click();
  await expect(joinDialog).toHaveCount(0);
  await expect(b1Cell).toHaveAttribute("aria-label", /빈 칸/);

  // 2) 다시 드래그 앤 드롭 -> 합류 확정 -> 부대 보드 배치 & 인벤토리 배치됨 표시 갱신
  await dragFromTo(page, knightSlot, b1Cell);
  await expect(joinDialog).toBeVisible();
  await joinDialog.getByRole("button", { name: "합류 확정" }).click();
  await expect(b1Cell).toHaveAttribute("aria-label", /나이트/);
  await expect(knightSlot).toHaveClass(/is-deployed/);

  // 3) 로얄 칸은 막히고, 비로얄 칸에는 드래그로 무상 교체할 수 있다.
  const e1Cell = page.locator('.inventory-squad-panel .hub-board-square[data-square="e1"]');
  await rookSlot.click();
  await expect(e1Cell).toHaveAttribute("aria-label", /로얄 교체 불가/);
  await e1Cell.click();
  await expect(page.locator(".hub-hint-banner")).toContainText("로얄 기물은 교체할 수 없습니다");
  const replaceDialog = page.getByRole("dialog", { name: "기물 교체 확인" });
  await expect(replaceDialog).toHaveCount(0);
  await dragFromTo(page, rookSlot, b1Cell);
  await replaceDialog.getByRole("button", { name: "교체 확정" }).click();
  await expect(b1Cell).toHaveAttribute("aria-label", /룩/);
  await expect(rookSlot).toHaveClass(/is-deployed/);
  await expect(knightSlot).not.toHaveClass(/is-deployed/);

  // 3-1) 부대 보드의 비로얄 기물을 인벤토리 보드로 드래그해 되돌린다.
  await dragFromTo(page, b1Cell, invBoard);
  await expect(b1Cell).toHaveAttribute("aria-label", /빈 칸/);
  await expect(rookSlot).not.toHaveClass(/is-deployed/);
  await expect(page.locator(".hub-hint-banner")).toContainText("인벤토리로 돌려보냈습니다");

  // 3-2) 로얄 기물은 인벤토리 보드로 드래그해도 반환되지 않는다.
  await dragFromTo(page, e1Cell, invBoard);
  await expect(e1Cell).toHaveAttribute("aria-label", /킹/);
  await expect(page.locator(".hub-hint-banner")).toContainText("로얄 기물은 인벤토리로 되돌릴 수 없습니다");

  // 3-3) 인벤토리의 배치된 기물을 눌러 선택하고 빈 인벤토리 칸을 눌러 되돌린다.
  await dragFromTo(page, knightSlot, b1Cell);
  await joinDialog.getByRole("button", { name: "합류 확정" }).click();
  await expect(b1Cell).toHaveAttribute("aria-label", /나이트/);
  await expect(knightSlot).toHaveClass(/is-deployed/);

  await knightSlot.click();
  await expect(b1Cell).toHaveClass(/is-swap-origin/);
  await expect(page.getByRole("button", { name: "배치 해제" })).toBeVisible();
  await page.locator('.inventory-board-square[aria-label="선택한 기물을 인벤토리로 되돌리기"]').first().click();
  await expect(b1Cell).toHaveAttribute("aria-label", /빈 칸/);
  await expect(knightSlot).not.toHaveClass(/is-deployed/);

  // 4) 모바일 뷰포트(390x844)에서도 가로 넘침 없이 두 보드가 모두 표시됨을 확인
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(invBoard).toBeVisible();
  await expect(squadBoard).toBeVisible();
  const mobileOverflow = await page.evaluate(
    () => document.documentElement.scrollWidth > window.innerWidth,
  );
  expect(mobileOverflow).toBe(false);
});
