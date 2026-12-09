import { expect, test } from "@playwright/test";
import type { Command, Snapshot } from "../src/types";

test("영웅 부대 선택, 원정 현황, 카드·행마권 없는 전투 HUD가 capabilities 기반으로 동작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  await page.getByRole("button", { name: "새 게임 시작" }).click();
  const heroCard = page.locator('button.character[data-squad-id="hero"]');
  await expect(heroCard).toBeVisible();
  await expect(heroCard).toContainText("영웅 부대");
  await expect(heroCard).toContainText("퀸과 킹");
  await heroCard.click();
  await page.getByRole("button", { name: "런 시작" }).click();

  await expect(page.locator('main.act-map-screen[data-game-mode="hero"]')).toBeVisible();
  await expect(page.getByRole("button", { name: "기물 성장" })).toHaveCount(0);

  await page.getByRole("button", { name: "원정 현황" }).click();
  const statusDialog = page.getByRole("dialog", { name: "원정 현황" });
  await expect(statusDialog).toBeVisible();
  await expect(statusDialog.getByRole("heading", { name: /보유 카드/ })).toHaveCount(0);
  await expect(statusDialog.getByRole("heading", { name: /보유 소모품/ })).toBeVisible();
  const formation = statusDialog.getByRole("group", { name: "다음 전투 시작 아군 배치" });
  await expect(formation.getByRole("button", { name: /아군/ })).toHaveCount(2);
  await expect(formation.getByRole("button", { name: "d1 아군 퀸" })).toBeEnabled();
  await expect(formation.getByRole("button", { name: "e1 아군 킹" })).toBeEnabled();
  await statusDialog.getByRole("button", { name: "원정 현황 닫기" }).click();

  await page.locator('.map-node[data-row="0"]:not(:disabled)').first().click();
  await expect(page.locator('main[data-phase="combat"][data-game-mode="hero"][data-has-cards="false"]')).toBeVisible();
  await expect(page.locator(".hand")).toHaveCount(0);
  const allies = page.locator(".board .piece.owner-0");
  await expect(allies).toHaveCount(2);
  await expect(allies.locator(".piece-stats").filter({ hasText: "↪" })).toHaveCount(0);
  const royal = allies.and(page.locator(".royal-piece"));
  await expect(royal).toHaveAttribute("data-cell", "60");
  await expect(page.getByRole("button", { name: "기물 성장" })).toHaveCount(0);
  const endTurn = page.getByRole("button", { name: "턴 종료", exact: true });
  await expect(endTurn).toBeEnabled();
  await expect(page.getByTestId("mana-readout").locator("strong")).toHaveText("3");
  await expect(page.locator(".ammo-resource")).toBeVisible();

  const e1 = page.locator('.board .square[data-square="e1"]');
  await e1.click({ button: "right" });
  const detail = page.getByRole("dialog", { name: "킹 상세정보" });
  await expect(detail).toBeVisible();
  await expect(detail).not.toContainText("행마권");
  await detail.getByRole("button", { name: "닫기" }).click();
  await expect(detail).toHaveCount(0);
  await e1.click();
  const inspector = page.getByRole("region", { name: "아군 기물 정보" });
  await expect(inspector).toBeVisible();
  await expect(inspector).not.toContainText("행마권");

  const f1 = page.locator('.board .square[data-square="f1"]');
  await expect(f1).toHaveAttribute("data-mana-cost", "3");
  await expect(f1.getByText("마나 3")).toBeVisible();
  await f1.click();
  await expect(page.getByTestId("mana-readout").locator("strong")).toHaveText("0");
  await expect(page.getByTestId("turn")).toContainText("나의 턴");
  await expect(endTurn).toBeEnabled();

  await page.reload();
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(royal).toHaveAttribute("data-cell", "61");
  await expect(page.getByTestId("mana-readout").locator("strong")).toHaveText("0");
});

test("전투 종료 보상(금화·강화석)과 포획 기물 8x2 영입(드래그·교체 확인·로얄 잠금·패스)이 동작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const real = WebGame.start_game_mode("hero", 42, 1, JSON.stringify({
      highest_floor: 0, unlocked_squads: [], final_unlocked: false, final_defeated: false,
    }), "campaign");
    const mapSnap: Snapshot = JSON.parse(real.snapshot());
    real.free();

    const queen = mapSnap.rest_options.find((piece) => piece.key === "queen")!;
    const king = mapSnap.rest_options.find((piece) => piece.key === "king")!;
    const combatStart: Snapshot = {
      ...mapSnap,
      phase: "combat",
      gold: 0,
      turn: 0,
      capabilities: { ...mapSnap.capabilities, can_end_turn: true },
      pieces: mapSnap.next_battle_pieces,
      moves: [],
      mode_state: undefined,
    };

    const restOptions = mapSnap.rest_options;
    const placements = Array.from({ length: 16 }, (_, idx) => 48 + idx)
      .filter((cell) => cell !== king.origin)
      .map((cell) => {
        const resident = restOptions.find((piece) => piece.origin === cell);
        return { cell, replace_id: resident?.id ?? null };
      });

    let state: Snapshot = combatStart;
    const commands: Command[] = [];
    const rewardState = (): Snapshot => ({
      ...mapSnap,
      phase: "reward",
      gold: 14,
      capabilities: { ...mapSnap.capabilities, can_end_turn: false },
      rest_options: restOptions,
      can_continue_reward: true,
      reward_continuation: "map",
      can_claim_upgrade: false,
      mode_state: { custom: { recruit_placements: placements } },
      reward_offers: [
        {
          id: 1,
          claimed: false,
          can_claim: true,
          reward: {
            type: "custom",
            definition: {
              kind: "hero_growth_item",
              name: "불완전한 진화석",
              description: "1개 50%, 2개 80%, 3개 95% 확률로 기물을 한 단계 강화합니다.",
              image: "imperfect_evolution_stone",
              data: { item_id: "imperfect_evolution_stone", quantity: 1 },
            },
          },
        },
        {
          id: 2,
          claimed: false,
          can_claim: true,
          reward: {
            type: "custom",
            definition: {
              kind: "hero_recruit",
              name: "폰",
              description: "전진과 대각선 포획을 수행하는 기본 기물입니다.",
              image: "pawn",
              data: { piece_kind: 0 },
            },
          },
        },
        {
          id: 3,
          claimed: false,
          can_claim: true,
          reward: {
            type: "custom",
            definition: {
              kind: "hero_recruit",
              name: "비숍",
              description: "대각선으로 이동하는 기물입니다.",
              image: "bishop",
              data: { piece_kind: 2 },
            },
          },
        },
        {
          id: 4,
          claimed: false,
          can_claim: true,
          reward: {
            type: "custom",
            definition: {
              kind: "hero_recruit",
              name: "나이트",
              description: "L자로 도약하는 기물입니다.",
              image: "knight",
              data: { piece_kind: 1 },
            },
          },
        },
      ],
    });

    WebGame.start_game_mode = () => ({
      set_developer_mode() {},
      free() {},
      save: () => JSON.stringify({ commands, queenId: queen.id }),
      snapshot: () => JSON.stringify(state),
      dispatch(payload: string) {
        const command: Command = JSON.parse(payload);
        commands.push(command);
        if (command.type === "end_turn") {
          state = rewardState();
        } else if (command.type === "claim_reward_offer") {
          state = {
            ...state,
            reward_offers: state.reward_offers.map((offer) =>
              offer.id === command.id ? { ...offer, claimed: true, can_claim: false } : offer,
            ),
          };
        } else if (command.type === "mode") {
          const inner = command.command as { type: string; offer_id: number; cell: number; replace_id: number | null };
          if (inner.type === "recruit") {
            state = {
              ...state,
              reward_offers: state.reward_offers.map((offer) =>
                offer.id === inner.offer_id ? { ...offer, claimed: true, can_claim: false } : offer,
              ),
            };
          }
        } else if (command.type === "continue_reward") {
          state = { ...mapSnap, phase: "map", gold: 14 };
        } else {
          throw new Error(`Unexpected command: ${payload}`);
        }
        return JSON.stringify(state);
      },
    }) as unknown as InstanceType<typeof WebGame>;
  });

  await page.getByRole("button", { name: "새 게임 시작" }).click();
  await page.locator('button.character[data-squad-id="hero"]').click();
  await page.getByRole("button", { name: "런 시작" }).click();

  // Combat -> Reward transition captures victory gold delta (+14)
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "전투 승리" });
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".reward-gold-banner")).toContainText("+14 금화");

  // Item reward card displays real SVG icon, name, and quantity badge
  const stoneReward = dialog.getByRole("button", { name: /불완전한 진화석 1개/ });
  await expect(stoneReward.locator("img.item-icon")).toBeVisible();
  await stoneReward.click();
  await expect(stoneReward).toContainText("획득 완료");

  // 8x2 recruit board shows all 16 squares and locks the royal square (e1)
  const board = dialog.getByRole("group", { name: "아군 1~2랭크 영입 배치 보드" });
  await expect(board.locator(".hero-recruit-square")).toHaveCount(16);
  const royalSquare = board.locator('.hero-recruit-square[data-square="e1"]');
  await expect(royalSquare).toBeDisabled();
  await expect(royalSquare).toHaveAttribute("data-slot-kind", "royal");
  await expect(royalSquare).toContainText("교체 불가");

  // Drag-and-drop candidate onto empty square a2 recruits immediately
  const pawnOffer = dialog.getByRole("group", { name: "포획 기물" }).getByRole("button", { name: /폰/ });
  const emptySquare = board.locator('.hero-recruit-square[data-square="a2"]');
  await expect(emptySquare).toHaveAttribute("data-slot-kind", "empty");
  await pawnOffer.dragTo(emptySquare);
  await expect(pawnOffer).toBeDisabled();
  await expect(pawnOffer).toContainText("영입 완료");

  // Click candidate -> click non-royal square d1 shows replacement confirmation
  const bishopOffer = dialog.getByRole("group", { name: "포획 기물" }).getByRole("button", { name: /비숍/ });
  await bishopOffer.click();
  const queenSquare = board.locator('.hero-recruit-square[data-square="d1"]');
  await expect(queenSquare).toHaveAttribute("data-slot-kind", "replace");
  await queenSquare.click();
  await expect(dialog.locator(".hero-recruit-confirm.is-replace")).toContainText("퀸");
  await dialog.getByRole("button", { name: /퀸 교체 확정/ }).click();
  await expect(bishopOffer).toBeDisabled();

  // Pass remaining candidate and continue to map
  await dialog.getByRole("button", { name: "영입 패스" }).click();
  await expect(dialog.locator(".hero-recruit-help")).toContainText("건너뛰었습니다");
  await expect(board).toHaveCount(0);
  await dialog.getByRole("button", { name: "영입 다시 보기" }).click();
  await expect(board).toBeVisible();
  await dialog.getByRole("button", { name: /다음으로 진행/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();

  const saved = await page.evaluate(() => JSON.parse(localStorage.getItem("chesslayer.run.v1")!));
  expect(saved.commands).toEqual([
    { type: "end_turn" },
    { type: "claim_reward_offer", id: 1 },
    { type: "mode", game_mode: "hero", command: { type: "recruit", offer_id: 2, cell: 48, replace_id: null } },
    { type: "mode", game_mode: "hero", command: { type: "recruit", offer_id: 3, cell: 59, replace_id: saved.queenId } },
    { type: "continue_reward" },
  ]);
});

test("휴식 허브에서 시작 기물 영입(1회), 고스트 슬롯 부활(35%)·자리 비우기, 전용 강화 공간 연속 사용·미리보기 및 명시적 종료가 동작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/expedition-debugger.html");
  await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();

  await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const config = {
      squad: "hero",
      seed: 17,
      floor: 1,
      gold: 12,
      roster: {
        upsert: [
          { id: 200, kind: 1, origin: { file: 0, rank: 6 }, position: { file: 0, rank: 6 } }, // a2 pawn (revive 7G)
          { id: 201, kind: 4, origin: { file: 1, rank: 6 }, position: { file: 1, rank: 6 } }, // b2 rook (revive 13G)
          { id: 202, kind: 3, origin: { file: 2, rank: 6 }, position: { file: 2, rank: 6 } }, // c2 bishop (stays dead)
        ],
      },
      dead: [200, 201, 202],
      inventory: {
        imperfect_evolution_stone: 4,
        perfect_evolution_stone: 1,
        philosophers_stone: 1,
      },
      map: {
        nodes: [
          { id: 0, row: 0, lane: 3, kind: "rest", next: [1] },
          { id: 1, row: 1, lane: 3, kind: "combat", next: [] },
        ],
        boss_policy: "victory",
      },
    };
    const game = WebGame.start_expedition_debugger(JSON.stringify(config));
    localStorage.setItem("chesslayer.expedition-debugger.run.v1", game.save());
    game.free();
  });

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(page.locator('main.act-map-screen[data-game-mode="hero"]')).toBeVisible();
  await expect(page.getByRole("button", { name: "기물 성장" })).toHaveCount(0);

  // 지도 상태에서 강화석 사용 불가 확인 (읽기 전용 요약 표시, 사용 버튼 없음)
  const mapInventory = page.getByRole("region", { name: "소모품" });
  await expect(mapInventory).toContainText("불완전한 진화석");
  await expect(mapInventory.getByRole("button")).toHaveCount(0);

  // 휴식 노드 진입 -> 허브형 정비소
  await page.locator(".map-node-slot.is-available .map-node").first().click();
  const hub = page.getByRole("region", { name: "영웅 부대 휴식 공간" });
  await expect(hub).toBeVisible();
  await expect(hub.getByRole("heading", { name: "휴식 공간 · 정비소" })).toBeVisible();

  // 1) 고스트 슬롯: 금화 부족 시 비활성화 + 필요 금액 표시, 자리 비우기
  const rookGhost = hub.locator('.hero-rest-slot.is-dead[data-piece-id="201"]');
  await expect(rookGhost).toBeVisible();
  await rookGhost.click();
  const ghostPanel = hub.getByRole("region", { name: "사망 기물 관리" });
  await expect(ghostPanel).toContainText("13G");
  await expect(ghostPanel.getByRole("button", { name: /부활.*13G 필요/ })).toBeDisabled();
  await ghostPanel.getByRole("button", { name: "자리 비우기" }).click();
  await expect(hub.locator('.hero-rest-slot[data-square="b2"]')).toHaveClass(/is-empty/);

  // 2) 고스트 슬롯: 충분한 금화로 부활 (7G 소모 -> 잔액 5G, 허브 유지)
  const pawnGhost = hub.locator('.hero-rest-slot.is-dead[data-piece-id="200"]');
  await pawnGhost.click();
  await expect(ghostPanel.getByRole("button", { name: "부활 (7G)" })).toBeEnabled();
  await ghostPanel.getByRole("button", { name: "부활 (7G)" }).click();
  await expect(hub.locator('.hero-rest-slot[data-square="a2"]')).not.toHaveClass(/is-dead/);
  await expect(hub.locator(".hero-rest-gold")).toContainText("5G");

  // 3) 시작 기물 3종 중 1기 영입 후 완료 상태 비활성화 (허브 유지)
  const offers = hub.getByRole("group", { name: "시작 기물 영입 후보" }).getByRole("button");
  await expect(offers).toHaveCount(3);
  await offers.first().click();
  await hub.getByRole("button", { name: "영입 확정" }).click();
  await expect(hub).toContainText("영입 완료");
  for (let i = 0; i < 3; i++) {
    await expect(offers.nth(i)).toBeDisabled();
  }

  // 4) 전용 강화 공간 진입 (보유 6개)
  await hub.getByRole("button", { name: "기물 강화 (보유 6)" }).click();
  const enhance = page.locator(".hero-enhance-space");
  await expect(enhance).toBeVisible();

  // 사망 기물(비숍 #202)은 강화 대상에서 비활성화
  const deadBishopBtn = enhance.locator('.hero-enhance-piece[data-piece-id="202"]');
  await expect(deadBishopBtn).toBeDisabled();
  await expect(deadBishopBtn).toContainText("전사 · 강화 불가");

  // 방금 부활한 폰(#200)을 선택하여 진화 미리보기 확인 및 연속 강화 실행 (보유 0개까지 소모해도 화면 유지)
  await enhance.locator('.hero-enhance-piece[data-piece-id="200"]').click();
  await enhance.getByRole("button", { name: /템페스트 폰/ }).first().click();
  const preview = enhance.getByRole("region", { name: "강화 적용 결과 미리보기" });
  await expect(preview).toContainText("폰");
  await expect(preview).toContainText("템페스트 폰");
  await expect(preview).toContainText("0강");
  await expect(preview).toContainText("1강");

  // 현자의 돌 변환: 불완전한 4 + 현자의 돌 1 -> 완전한 진화석 +1 (총 완전한 진화석 2개)
  await enhance.getByRole("button", { name: /완전한 진화석 1개로 변환/ }).click();
  await expect(enhance.locator('[data-item-id="perfect_evolution_stone"]')).toContainText("2개");
  await expect(enhance).toBeVisible();

  // 완전한 진화석으로 연속 강화 (부활한 폰 1차 + 템페스트 폰->타이푼 폰 2차)
  await enhance.getByLabel(/완전한 진화석 1개 · 100% 확정/).check();
  await enhance.getByRole("button", { name: "강화 실행" }).click();
  await expect(enhance.locator(".hero-growth-result")).toHaveAttribute("data-result", "success");
  await expect(enhance).toBeVisible();

  await enhance.getByRole("button", { name: /태풍 폰/ }).first().click();
  await expect(preview).toContainText("완전한 진화석 1개");
  await enhance.getByRole("button", { name: "강화 실행" }).click();
  await expect(enhance.locator('[data-item-id="perfect_evolution_stone"]')).toContainText("0개");
  // 강화석 0개가 되어도 자동 종료되지 않음
  await expect(enhance).toBeVisible();

  // 명시적 버튼으로 허브 복귀 -> 보유 0개 비활성화 확인 -> 휴식 종료로 맵 복귀
  await enhance.getByRole("button", { name: "강화 완료 / 허브로 돌아가기" }).click();
  await expect(hub).toBeVisible();
  await expect(hub.getByRole("button", { name: "기물 강화 (보유 0)" })).toBeDisabled();

  await hub.getByRole("button", { name: "휴식 종료 / 다음 노드로" }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("부대 슬롯이 가득 찬 휴식에서 영입 스킵(소량 금화)을 선택하고, 강화석 0개면 강화 버튼이 비활성화된다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/expedition-debugger.html");
  await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();

  await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const upsert: Array<{ id: number; kind: number; origin: { file: number; rank: number }; position: { file: number; rank: number } }> = [];
    let nextId = 200;
    for (let cell = 48; cell < 64; cell++) {
      if (cell === 59 || cell === 60) continue; // Queen and King already occupy d1, e1
      const pos = { file: cell % 8, rank: Math.floor(cell / 8) };
      upsert.push({ id: nextId++, kind: 1, origin: pos, position: pos });
    }
    const config = {
      squad: "hero",
      seed: 29,
      floor: 1,
      gold: 0,
      roster: { upsert },
      dead: [200],
      map: {
        nodes: [
          { id: 0, row: 0, lane: 3, kind: "rest", next: [1] },
          { id: 1, row: 1, lane: 3, kind: "combat", next: [] },
        ],
        boss_policy: "victory",
      },
    };
    const game = WebGame.start_expedition_debugger(JSON.stringify(config));
    localStorage.setItem("chesslayer.expedition-debugger.run.v1", game.save());
    game.free();
  });

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await page.locator(".map-node-slot.is-available .map-node").first().click();

  const hub = page.getByRole("region", { name: "영웅 부대 휴식 공간" });
  await expect(hub).toBeVisible();
  await expect(hub.getByRole("button", { name: "기물 강화 (보유 0)" })).toBeDisabled();
  await expect(hub).toContainText("부대 슬롯 가득 참");

  await hub.getByRole("button", { name: /영입 스킵 \(\+10G\)/ }).click();
  await expect(hub.locator(".hero-rest-gold")).toContainText("10G");
  await expect(hub).toContainText("스킵 완료");

  await hub.getByRole("button", { name: "휴식 종료 / 다음 노드로" }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});
