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
  const mana = page.getByTestId("mana-readout").locator("strong");
  await expect(mana).toHaveText("4");
  await expect(page.locator(".ammo-resource")).toBeVisible();

  const e1 = page.locator('.board .square[data-square="e1"]');
  await e1.click({ button: "right" });
  const detail = page.getByRole("dialog", { name: "킹 상세정보" });
  await expect(detail).toBeVisible();
  await expect(detail).not.toContainText("행마권");
  await expect(detail.locator(".inspection-stat.mana svg.mana-icon")).toBeVisible();
  await expect(detail.locator(".inspection-stat").filter({ hasText: "행마 마나" }).locator("strong")).toHaveText("3");
  await expect(detail.locator(".inspection-mana-note")).toHaveCount(0);
  await detail.getByRole("button", { name: "닫기" }).click();
  await expect(detail).toHaveCount(0);

  const enemyCell = Number(await page.locator(".board .piece.owner-1").first().getAttribute("data-cell"));
  const enemySquare = page.locator(".board .square").nth(enemyCell);
  await enemySquare.click();
  const enemyInspector = page.getByRole("region", { name: "적 기물 정보" });
  await expect(enemyInspector).toBeVisible();
  await expect(enemyInspector.locator(".piece-mana-cost svg.mana-icon")).toBeVisible();
  await expect(enemyInspector.locator(".piece-mana-cost")).toContainText(/행마 마나 \d+ \(영입 후 아군 사용 시\)/);
  await enemySquare.click({ button: "right" });
  const enemyDetail = page.getByRole("dialog", { name: /상세정보/ });
  await expect(enemyDetail).toBeVisible();
  await expect(enemyDetail.locator(".inspection-stat.mana svg.mana-icon")).toBeVisible();
  await expect(enemyDetail.locator(".inspection-stat.mana")).toContainText("영입 시 행마 마나");
  await expect(enemyDetail.locator(".inspection-stat.mana strong")).toHaveText(/^\d+$/);
  await expect(enemyDetail.locator(".inspection-mana-note")).toContainText(/영입하여 아군으로 사용할 때 행마당 마나 \d+ 소비/);
  await expect(enemyDetail.getByRole("heading", { name: "행마법" })).toBeVisible();
  await expect(enemyDetail.getByRole("heading", { name: "특수능력" })).toBeVisible();
  await expect(enemyDetail.getByRole("heading", { name: "상태이상" })).toBeVisible();
  await enemyDetail.getByRole("button", { name: "닫기" }).click();
  await expect(enemyDetail).toHaveCount(0);

  await e1.click();
  const inspector = page.getByRole("region", { name: "아군 기물 정보" });
  await expect(inspector).toBeVisible();
  await expect(inspector).not.toContainText("행마권");

  const f1 = page.locator('.board .square[data-square="f1"]');
  await expect(f1).toHaveAttribute("data-mana-cost", "3");
  await expect(f1.getByText("마나 3")).toBeVisible();

  await page.locator('.board .square[data-square="d1"]').click();
  const d2 = page.locator('.board .square[data-square="d2"]');
  await expect(d2).toHaveAttribute("data-mana-cost", "3");
  await expect(d2.getByText("마나 3")).toBeVisible();
  await expect(inspector).toContainText("행마 마나 3");
  await d2.click();
  await expect(mana).toHaveText("1");
  await expect(page.getByTestId("turn")).toContainText("나의 턴");
  await expect(endTurn).toBeEnabled();
  await e1.click();
  await expect(inspector).toContainText("행마 마나 3");
  await expect(f1).not.toHaveAttribute("data-mana-cost", "3");

  await page.reload();
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(page.locator('.board .piece.owner-0[data-cell="51"]')).toBeVisible();
  await expect(mana).toHaveText("1");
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
    Reflect.set(window, "submittedCommands", commands);
    Reflect.set(window, "queenId", queen.id);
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
      export_state: () => JSON.stringify(state),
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
  await expect(dialog.locator(".hero-recruit-detail .hero-recruit-mana svg.mana-icon")).toBeVisible();
  await expect(dialog.locator(".hero-recruit-detail")).toContainText("영입 시 행마 마나 2");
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

  const { commands, queenId } = await page.evaluate(() => ({
    commands: Reflect.get(window, "submittedCommands"),
    queenId: Reflect.get(window, "queenId"),
  }));
  expect(commands).toEqual([
    { type: "end_turn" },
    { type: "claim_reward_offer", id: 1 },
    { type: "mode", game_mode: "hero", command: { type: "recruit", offer_id: 2, cell: 48, replace_id: null } },
    { type: "mode", game_mode: "hero", command: { type: "recruit", offer_id: 3, cell: 59, replace_id: queenId } },
    { type: "continue_reward" },
  ]);
});

test("휴식 허브에서 8x8 보드 상호작용, 영입 드래그·미리보기·화살표·취소/교체/확정 및 완료 상태 유지가 동작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/expedition-debugger.html");
  await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();

  await page.evaluate(async () => {
    const { default: init, WebGame, expedition_debug_piece_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const catalog = JSON.parse(expedition_debug_piece_catalog()) as Array<{ kind: number; key: string }>;
    const kindOf = (key: string) => catalog.find((p) => p.key === key)!.kind;
    const config = {
      squad: "hero",
      seed: 17,
      floor: 1,
      gold: 12,
      roster: {
        upsert: [
          { id: 200, kind: kindOf("pawn"), origin: { file: 0, rank: 6 }, position: { file: 0, rank: 6 } }, // a2 pawn
          { id: 201, kind: kindOf("rook"), origin: { file: 1, rank: 6 }, position: { file: 1, rank: 6 } }, // b2 rook
          { id: 202, kind: kindOf("bishop"), origin: { file: 2, rank: 6 }, position: { file: 2, rank: 6 } }, // c2 bishop
        ],
      },
      dead: [200, 201, 202],
      inventory: {
        imperfect_evolution_stone: 3,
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
    localStorage.setItem("chesslayer.expedition-debugger.run.v1", game.export_state());
    game.free();
  });

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await page.locator(".map-node-slot.is-available .map-node").first().click();

  const hub = page.getByRole("region", { name: "영웅 부대 휴식 허브" });
  await expect(hub).toBeVisible();

  // 8x8 보드(64칸) 및 다음 전투 시작 포지션(퀸 d1, 킹 e1) 표시
  const board = hub.getByRole("group", { name: "영웅 부대 8x8 배치 보드" });
  await expect(board.locator(".hero-board-square")).toHaveCount(64);
  await expect(board.locator('.piece[data-piece-id="4"]')).toHaveAttribute("data-cell", "59"); // d1 Queen
  await expect(board.locator('.piece[data-piece-id="5"]')).toHaveAttribute("data-cell", "60"); // e1 King

  // 보드 기물 호버 시 간략 정보 표시 & 우클릭 상세정보 호출
  const d1 = board.locator('.hero-board-square[data-square="d1"]');
  await d1.hover();
  await expect(hub.locator(".hero-rest-hover-card")).toContainText("퀸");
  await d1.click({ button: "right" });
  const queenDetail = page.getByRole("dialog", { name: "퀸 상세정보" });
  await expect(queenDetail).toBeVisible();
  await expect(queenDetail.locator(".inspection-stat.mana svg.mana-icon")).toBeVisible();
  await expect(queenDetail.locator(".inspection-stat.mana strong")).toHaveText("3");
  await queenDetail.getByRole("button", { name: "닫기" }).click();
  await expect(queenDetail).toHaveCount(0);

  // 영입 후보 3종 기물 아이콘 표시 + 호버 간략 정보 + 우클릭 상세정보
  const offers = hub.getByRole("group", { name: "영입 가능한 기물 후보" }).locator(".hero-recruit-icon-btn");
  await expect(offers).toHaveCount(3);
  const firstOffer = offers.first();
  await firstOffer.hover();
  await expect(hub.locator(".hero-recruit-hover-card")).toBeVisible();
  await firstOffer.click({ button: "right" });
  const offerDetail = page.getByRole("dialog", { name: /상세정보/ });
  await expect(offerDetail).toBeVisible();
  await expect(offerDetail.locator(".inspection-stat.mana svg.mana-icon")).toBeVisible();
  await expect(offerDetail.locator(".inspection-stat.mana strong")).toHaveText(/^\d+$/);
  await offerDetail.getByRole("button", { name: "닫기" }).click();

  // 전사 고스트 관리: 룩(b2, 부활 13G > 12G) 자리 비우기, 폰(a2, 부활 7G) 부활
  await board.locator('.hero-board-square[data-square="b2"]').click();
  const ghostPop = hub.getByRole("dialog", { name: "사망 기물 관리" });
  await expect(ghostPop).toBeVisible();
  await expect(ghostPop.getByRole("button", { name: /부활/ })).toBeDisabled();
  await ghostPop.getByRole("button", { name: "자리 비우기" }).click();
  await expect(board.locator('.hero-board-square[data-square="b2"]')).toHaveClass(/is-vacant/);

  await board.locator('.hero-board-square[data-square="a2"]').click();
  await expect(ghostPop.getByRole("button", { name: "부활 (7G)" })).toBeEnabled();
  await ghostPop.getByRole("button", { name: "부활 (7G)" }).click();
  await expect(board.locator('.hero-board-square[data-square="a2"]')).toHaveClass(/has-living/);

  // 드래그 Helper (PointerEvent 기반 실제 드래그 중 화살표·미리보기 검증 포함)
  async function dragOfferTo(offerLocator: ReturnType<typeof offers.nth>, squareLocator: ReturnType<typeof board.locator>, assertDuringDrag?: () => Promise<void>) {
    const from = await offerLocator.boundingBox();
    const to = await squareLocator.boundingBox();
    if (!from || !to) throw new Error("Missing bounding box for drag");
    await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
    await page.mouse.down();
    await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 6 });
    if (assertDuringDrag) await assertDuringDrag();
    await page.mouse.up();
  }

  // 유효하지 않은 칸(d4, 로얄 e1)에 드롭 시 확인 팝오버 미표시
  await dragOfferTo(firstOffer, board.locator('.hero-board-square[data-square="d4"]'), async () => {
    await expect(page.locator(".hero-recruit-arrow")).toBeVisible();
    await expect(page.locator(".hero-recruit-drag-ghost")).toBeVisible();
    await expect(board.locator('.hero-board-square[data-square="d4"]')).toHaveClass(/is-recruit-dimmed/);
  });
  await expect(hub.getByRole("dialog", { name: "영입 확인" })).toHaveCount(0);

  await dragOfferTo(firstOffer, board.locator('.hero-board-square[data-square="e1"]'), async () => {
    await expect(board.locator('.hero-board-square[data-square="e1"]')).toHaveClass(/is-royal-locked-hover/);
  });
  await expect(hub.getByRole("dialog", { name: "영입 확인" })).toHaveCount(0);

  // 빈 칸 b2에 드래그 -> 화살표·미리보기 + "이 위치에 해당 기물을 영입하시겠습니까?" -> 취소 시 상태·기회 유지
  const b2 = board.locator('.hero-board-square[data-square="b2"]');
  await dragOfferTo(firstOffer, b2, async () => {
    await expect(page.locator(".hero-recruit-arrow")).toBeVisible();
    await expect(board.locator('.hero-recruit-preview[data-preview-cell="49"]')).toBeVisible();
  });
  const recruitConfirm = hub.getByRole("dialog", { name: "영입 확인" });
  await expect(recruitConfirm).toContainText("이 위치에 해당 기물을 영입하시겠습니까?");
  await recruitConfirm.getByRole("button", { name: "취소" }).click();
  await expect(recruitConfirm).toHaveCount(0);
  await expect(b2).toHaveClass(/is-vacant/);
  await expect(hub).toContainText("무료 1회");

  // 기존 기물 칸(a2 폰)에 드래그 -> "기존 기물을 이 기물로 교체하시겠습니까?" + 전후 아이콘 비교 -> 결정
  const secondOffer = offers.nth(1);
  const a2 = board.locator('.hero-board-square[data-square="a2"]');
  await dragOfferTo(secondOffer, a2);
  await expect(recruitConfirm).toContainText("기존 기물을 이 기물로 교체하시겠습니까?");
  await expect(recruitConfirm.locator(".hero-recruit-compare")).toContainText("폰");
  await recruitConfirm.getByRole("button", { name: "결정" }).click();

  // 영입 완료 상태: 3개 아이콘 모두 유지, 영입된 후보 완료 표시, 나머지 잠금, 안내 문구 표시
  await expect(offers).toHaveCount(3);
  await expect(secondOffer).toHaveAttribute("data-recruited", "true");
  await expect(firstOffer).toHaveAttribute("data-locked", "true");
  await expect(offers.nth(2)).toHaveAttribute("data-locked", "true");
  await expect(hub).toContainText("이번 휴식의 영입 기회를 사용했습니다");

  // 강화 트리에 진입했다가 복귀해도 영입 완료 상태 유지
  await a2.click();
  const upgradeScreen = page.getByRole("region", { name: /강화 트리$/ });
  await expect(upgradeScreen).toBeVisible();
  await upgradeScreen.getByRole("button", { name: "허브로 돌아가기" }).click();
  await expect(upgradeScreen).toHaveCount(0);
  await expect(secondOffer).toHaveAttribute("data-recruited", "true");
  await expect(hub).toContainText("이번 휴식의 영입 기회를 사용했습니다");
});

test("보드 기물 좌클릭 강화 트리, 롤아웃, 집중 화면, 강화석 슬롯·확률·성공·실패·소모품 변환/추출 및 원정 복귀가 동작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/expedition-debugger.html");
  await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();

  const kinds = await page.evaluate(async () => {
    const { default: init, WebGame, expedition_debug_piece_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const catalog = JSON.parse(expedition_debug_piece_catalog()) as Array<{ kind: number; key: string }>;
    const kindOf = (key: string) => catalog.find((p) => p.key === key)!.kind;
    const pawnKind = kindOf("pawn");
    const tempestKind = kindOf("tempest_pawn");
    const typhoonKind = kindOf("typhoon_pawn");
    const axeKind = kindOf("axe_infantry");

    // 불완전한 진화석 1개(50%)가 1회차에 확실히 실패하는 시드를 결정론적으로 탐색
    let failSeed = 1;
    for (let s = 1; s <= 100; s += 1) {
      const probe = WebGame.start_expedition_debugger(JSON.stringify({
        squad: "hero",
        seed: s,
        floor: 1,
        roster: { upsert: [{ id: 200, kind: pawnKind, origin: { file: 0, rank: 6 }, position: { file: 0, rank: 6 } }] },
        inventory: { imperfect_evolution_stone: 1 },
        map: { nodes: [{ id: 0, row: 0, lane: 3, kind: "rest", next: [] }], boss_policy: "victory" },
      }));
      probe.dispatch(JSON.stringify({ type: "select_node", id: 0 }));
      const after = JSON.parse(probe.dispatch(JSON.stringify({
        type: "mode",
        game_mode: "hero",
        command: { type: "evolve", piece_id: 200, target: tempestKind, stone: "imperfect", count: 1 },
      }))) as Snapshot;
      const p = after.rest_options.find((item) => item.id === 200);
      probe.free();
      if (p && p.kind === pawnKind) {
        failSeed = s;
        break;
      }
    }

    const config = {
      squad: "hero",
      seed: failSeed,
      floor: 1,
      gold: 0,
      roster: {
        upsert: [{ id: 200, kind: pawnKind, origin: { file: 0, rank: 6 }, position: { file: 0, rank: 6 } }],
      },
      inventory: {
        imperfect_evolution_stone: 5,
        perfect_evolution_stone: 1,
        philosophers_stone: 1,
        extraction_stone: 1,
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
    localStorage.setItem("chesslayer.expedition-debugger.run.v1", game.export_state());
    game.free();
    return { pawnKind, tempestKind, typhoonKind, axeKind };
  });

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await page.locator(".map-node-slot.is-available .map-node").first().click();

  const hub = page.getByRole("region", { name: "영웅 부대 휴식 허브" });
  const board = hub.getByRole("group", { name: "영웅 부대 8x8 배치 보드" });

  // 폰(a2) 좌클릭 -> 전체 화면 강화 트리 진입
  await board.locator('.hero-board-square[data-square="a2"]').click();
  const screen = page.getByRole("region", { name: "폰 강화 트리", exact: true });
  await expect(screen).toBeVisible();

  // 노드 상태 확인: 현재 기물(폰), 즉시 강화 가능(템페스트 폰), 선행 조건 미충족 잠금(태풍 폰)
  await expect(screen.locator(`.ut-node[data-ut-kind="${kinds.pawnKind}"]`)).toHaveAttribute("data-ut-status", "current");
  await expect(screen.locator(`.ut-node[data-ut-kind="${kinds.tempestKind}"]`)).toHaveAttribute("data-ut-status", "available");
  await expect(screen.locator(`.ut-node[data-ut-kind="${kinds.typhoonKind}"]`)).toHaveAttribute("data-ut-status", "locked");

  // 기물 종류별 상세정보 비용 확인: 폰(1) vs 도끼 보병(2)
  await screen.locator(`.ut-node[data-ut-kind="${kinds.pawnKind}"]`).click();
  const pawnRollout = screen.getByRole("dialog", { name: "폰 강화 정보" });
  await pawnRollout.getByRole("button", { name: "상세 정보" }).click();
  const pawnDetail = page.getByRole("dialog", { name: "폰 상세정보" });
  await expect(pawnDetail.locator(".inspection-stat.mana svg.mana-icon")).toBeVisible();
  await expect(pawnDetail.locator(".inspection-stat.mana strong")).toHaveText("1");
  await pawnDetail.getByRole("button", { name: "닫기" }).click();
  await pawnRollout.getByRole("button", { name: "선택 패널 닫기" }).click();

  await screen.locator(`.ut-node[data-ut-kind="${kinds.axeKind}"]`).click();
  const axeRollout = screen.getByRole("dialog", { name: /강화 정보/ });
  await axeRollout.getByRole("button", { name: "상세 정보" }).click();
  const axeDetail = page.getByRole("dialog", { name: /상세정보/ });
  await expect(axeDetail.locator(".inspection-stat.mana svg.mana-icon")).toBeVisible();
  await expect(axeDetail.locator(".inspection-stat.mana strong")).toHaveText("2");
  await axeDetail.getByRole("button", { name: "닫기" }).click();
  await axeRollout.getByRole("button", { name: "선택 패널 닫기" }).click();

  // 잠긴 노드 클릭 -> 롤아웃 패널 표시 + 강화하기 버튼 비활성화 + 사유 표시
  await screen.locator(`.ut-node[data-ut-kind="${kinds.typhoonKind}"]`).click();
  const rolloutLocked = screen.getByRole("dialog", { name: "태풍 폰 강화 정보" });
  await expect(rolloutLocked).toBeVisible();
  await expect(rolloutLocked.getByRole("button", { name: "강화하기" })).toBeDisabled();
  await expect(rolloutLocked).toContainText("이전 강화 단계");

  // 다른 노드(템페스트 폰) 선택 -> 기존 패널 접히고 새 노드 옆에 롤아웃
  await screen.locator(`.ut-node[data-ut-kind="${kinds.tempestKind}"]`).click();
  await expect(rolloutLocked).toHaveCount(0);
  const rollout = screen.getByRole("dialog", { name: "템페스트 폰 강화 정보" });
  await expect(rollout).toBeVisible();
  await rollout.getByRole("button", { name: "강화하기" }).click();

  // 강화 집중 화면 진입 및 강화석 슬롯·확률 상호작용
  const focus = screen.getByRole("complementary", { name: "템페스트 폰 강화 집중 화면" });
  await expect(focus).toBeVisible();
  await expect(focus).toContainText("폰");
  await expect(focus).toContainText("템페스트 폰");

  const imperfectSlot0 = focus.locator('[data-stone-slot="0"]');
  const imperfectSlot1 = focus.locator('[data-stone-slot="1"]');
  const imperfectSlot2 = focus.locator('[data-stone-slot="2"]');
  const perfectSlot = focus.locator('[data-perfect-slot="true"]');

  // 불완전 진화석 1 -> 2 -> 3 슬롯 클릭 시 50% -> 80% -> 95%, 인벤토리는 미차감
  await imperfectSlot0.click();
  await expect(focus.locator(".hero-focus-chance")).toContainText("50%");
  await imperfectSlot1.click();
  await expect(focus.locator(".hero-focus-chance")).toContainText("80%");
  await imperfectSlot2.click();
  await expect(focus.locator(".hero-focus-chance")).toContainText("95%");
  await expect(screen.locator('[data-item-id="imperfect_evolution_stone"] .hero-consumable-qty')).toHaveText("5");

  // 완전 진화석 선택 시 불완전 선택 해제 + 100% 확정
  await perfectSlot.click();
  await expect(focus.locator(".hero-focus-chance")).toContainText("100%");
  await expect(imperfectSlot0).not.toHaveAttribute("data-filled", "true");

  // 불완전 진화석 다시 선택 시 완전 선택 해제 + 1개 제거 테스트
  await imperfectSlot0.click();
  await expect(perfectSlot).not.toHaveAttribute("data-filled", "true");
  await expect(focus.locator(".hero-focus-chance")).toContainText("50%");

  // ESC로 집중 화면 이탈 시 임시 투입 상태 초기화
  await page.keyboard.press("Escape");
  await expect(focus).toHaveCount(0);
  await rollout.getByRole("button", { name: "강화하기" }).click();
  await expect(focus.locator(".hero-focus-chance")).toContainText("0%");

  // 1) 강화 실패 사례: 불완전 1개 투입 후 실행 -> 실패 안내 + 진화석 소모(5->4) + 폰 상태 유지
  await imperfectSlot0.click();
  await focus.getByRole("button", { name: /강화 실행.*50%/ }).click();
  await expect(focus.locator(".hero-focus-result.is-failure")).toBeVisible();
  await expect(screen.locator('[data-item-id="imperfect_evolution_stone"] .hero-consumable-qty')).toHaveText("4");
  await expect(screen.locator(`.ut-node[data-ut-kind="${kinds.pawnKind}"]`)).toHaveAttribute("data-ut-status", "current");

  // 2) 강화 성공 사례 (100% 확정): 완전 진화석 투입 후 실행 -> 트리 복귀 + 태풍 폰 활성화 + 분기(도끼 보병) 비활성
  await perfectSlot.click();
  await focus.getByRole("button", { name: /강화 실행.*100% 확정/ }).click();
  await expect(focus).toHaveCount(0);
  const upgradedScreen = page.getByRole("region", { name: "템페스트 폰 강화 트리", exact: true });
  await expect(upgradedScreen).toBeVisible();
  await expect(upgradedScreen.locator(`.ut-node[data-ut-kind="${kinds.tempestKind}"]`)).toHaveAttribute("data-ut-status", "current");
  await expect(upgradedScreen.locator(`.ut-node[data-ut-kind="${kinds.pawnKind}"]`)).toHaveAttribute("data-ut-status", "passed");
  await expect(upgradedScreen.locator(`.ut-node[data-ut-kind="${kinds.typhoonKind}"]`)).toHaveAttribute("data-ut-status", "available");
  await expect(upgradedScreen.locator(`.ut-node[data-ut-kind="${kinds.axeKind}"]`)).toHaveAttribute("data-ut-status", "inactive_branch");

  // 3) 상단 소모품 바에서 현자의 돌 변환 (불완전 4 + 현자의 돌 1 -> 완전 1) 및 연속 2차 강화 (태풍 폰)
  await upgradedScreen.locator('[data-item-id="philosophers_stone"]').click();
  await upgradedScreen.getByRole("button", { name: /완전한 진화석 1개로 변환/ }).click();
  await expect(upgradedScreen.locator('[data-item-id="imperfect_evolution_stone"] .hero-consumable-qty')).toHaveText("0");
  await expect(upgradedScreen.locator('[data-item-id="perfect_evolution_stone"] .hero-consumable-qty')).toHaveText("1");

  await upgradedScreen.locator(`.ut-node[data-ut-kind="${kinds.typhoonKind}"]`).click();
  await upgradedScreen.getByRole("dialog", { name: "태풍 폰 강화 정보" }).getByRole("button", { name: "강화하기" }).click();
  await upgradedScreen.locator('[data-perfect-slot="true"]').click();
  await upgradedScreen.getByRole("button", { name: /강화 실행.*100% 확정/ }).click();

  const typhoonScreen = page.getByRole("region", { name: "태풍 폰 강화 트리", exact: true });
  await expect(typhoonScreen).toBeVisible();

  // 허브로 복귀 시 a2 시작 좌표에 태풍 폰이 반영되고 경험 추출석으로 초기화 가능
  await typhoonScreen.getByRole("button", { name: "허브로 돌아가기" }).click();
  await expect(board.locator('.hero-board-square[data-square="a2"]')).toHaveAttribute("aria-label", /태풍 폰/);

  await hub.locator('[data-item-id="extraction_stone"]').click();
  await hub.getByRole("button", { name: /태풍 폰 경험 추출/ }).click();
  await expect(board.locator('.hero-board-square[data-square="a2"]')).toHaveAttribute("aria-label", /a2 폰$/);
  await expect(hub.locator('[data-item-id="perfect_evolution_stone"] .hero-consumable-qty')).toHaveText("2");

  // 휴식 종료 -> 맵 복귀
  await hub.getByRole("button", { name: /휴식 종료/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("부대 슬롯이 가득 찬 휴식에서 영입 스킵(+10G)이 동작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/expedition-debugger.html");
  await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();

  await page.evaluate(async () => {
    const { default: init, WebGame, expedition_debug_piece_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const catalog = JSON.parse(expedition_debug_piece_catalog()) as Array<{ kind: number; key: string }>;
    const pawnKind = catalog.find((p) => p.key === "pawn")!.kind;
    const upsert: Array<{ id: number; kind: number; origin: { file: number; rank: number }; position: { file: number; rank: number } }> = [];
    let nextId = 200;
    for (let cell = 48; cell < 64; cell++) {
      if (cell === 59 || cell === 60) continue;
      const pos = { file: cell % 8, rank: Math.floor(cell / 8) };
      upsert.push({ id: nextId++, kind: pawnKind, origin: pos, position: pos });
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
    localStorage.setItem("chesslayer.expedition-debugger.run.v1", game.export_state());
    game.free();
  });

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await page.locator(".map-node-slot.is-available .map-node").first().click();

  const hub = page.getByRole("region", { name: "영웅 부대 휴식 허브" });
  await expect(hub).toBeVisible();
  await expect(hub).toContainText("슬롯 가득 참");

  await hub.getByRole("button", { name: /영입 스킵 \(\+10G\)/ }).click();
  await expect(page.locator(".expedition-gold")).toContainText("10");
  await expect(hub).toContainText("스킵 완료");

  await hub.getByRole("button", { name: /휴식 종료/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});
