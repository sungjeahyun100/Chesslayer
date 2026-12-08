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
  await expect(page.getByRole("button", { name: "기물 성장" })).toBeVisible();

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

test("지도 상시 강화석 UI가 5종 보유 수량, 진화 성공/실패, 현자의 돌 변환, 경험 추출 및 비지도 차단을 처리한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const real = WebGame.start_game_mode("hero", 7, 1, JSON.stringify({
      highest_floor: 0, unlocked_squads: [], final_unlocked: false, final_defeated: false,
    }), "campaign");
    const base: Snapshot = JSON.parse(real.snapshot());
    real.free();

    const standard = WebGame.start_game_mode("avenger", 7, 1, "{}", "campaign");
    const standardRoster: Snapshot["rest_options"] = JSON.parse(standard.snapshot()).rest_options;
    standard.free();
    const pawn = { ...standardRoster.find((piece) => piece.origin === 48)!, id: 3_000_000 };
    const growth = base.mode_state?.custom as Record<string, unknown>;
    const tempestEdge = base.upgrade_paths.find((path) => path.from === pawn.kind && path.key === "tempest")!;

    let quantities: Record<string, number> = {
      imperfect_evolution_stone: 5,
      perfect_evolution_stone: 1,
      philosophers_stone: 1,
      imperfect_extraction_stone: 1,
      extraction_stone: 1,
    };
    let pawnUpgraded = false;
    let imperfectAttempt = 0;
    let phase: Snapshot["phase"] = "map";
    let logs = [...base.log];
    const commands: Command[] = [];

    const itemDefs: Record<string, { name: string; description: string }> = {
      imperfect_evolution_stone: { name: "불완전한 진화석", description: "1개 50%, 2개 80%, 3개 95% 확률로 기물을 한 단계 강화합니다." },
      perfect_evolution_stone: { name: "완전한 진화석", description: "기물을 한 단계 확정 강화합니다." },
      philosophers_stone: { name: "현자의 돌", description: "현자의 돌 1개와 불완전한 진화석 4개를 완전한 진화석 1개로 변환합니다." },
      imperfect_extraction_stone: { name: "불완전한 경험 추출석", description: "강화 기록을 초기화하고 거슬러 오른 단계마다 불완전한 진화석 3개를 얻습니다." },
      extraction_stone: { name: "경험 추출석", description: "강화 기록을 초기화하고 거슬러 오른 단계마다 완전한 진화석 1개를 얻습니다." },
    };

    const buildSnapshot = (): Snapshot => {
      const restOptions = [...base.rest_options, pawnUpgraded
        ? { ...pawn, kind: tempestEdge.to, key: tempestEdge.to_key, name: tempestEdge.to_name, upgrades: [tempestEdge.key] }
        : pawn];
      const onMap = phase === "map";
      const inventory = Object.entries(quantities)
        .filter(([, qty]) => qty > 0)
        .map(([id, quantity]) => {
          let targets: Snapshot["inventory"][number]["targets"] = [];
          if (onMap && id === "philosophers_stone" && (quantities.imperfect_evolution_stone ?? 0) >= 4) {
            targets = [{ type: "none" }];
          } else if (onMap && (id === "imperfect_extraction_stone" || id === "extraction_stone") && pawnUpgraded) {
            targets = [{ type: "piece", id: pawn.id }];
          }
          return {
            id,
            name: itemDefs[id].name,
            description: itemDefs[id].description,
            image: id,
            quantity,
            usable: targets.length > 0,
            targets,
          };
        });
      return {
        ...base,
        phase,
        capabilities: { ...base.capabilities, can_end_turn: phase === "combat" },
        pieces: phase === "combat" ? base.next_battle_pieces : base.pieces,
        rest_options: restOptions,
        inventory,
        log: logs,
        mode_state: onMap
          ? {
            custom: {
              ...growth,
              extractions: pawnUpgraded
                ? [{ piece_id: pawn.id, root_name: pawn.name, acquired: [tempestEdge.to], imperfect: 3, perfect: 1 }]
                : [],
            },
          }
          : undefined,
      };
    };

    WebGame.start_game_mode = () => ({
      set_developer_mode() {},
      free() {},
      save: () => JSON.stringify({ commands, pawnId: pawn.id, tempestKind: tempestEdge.to }),
      snapshot: () => JSON.stringify(buildSnapshot()),
      dispatch(payload: string) {
        const command: Command = JSON.parse(payload);
        commands.push(command);
        if (command.type === "mode") {
          const inner = command.command as { type: string; piece_id: number; target: number; stone: "imperfect" | "perfect"; count: number };
          if (inner.type === "evolve") {
            if (inner.stone === "imperfect") {
              quantities.imperfect_evolution_stone -= inner.count;
              imperfectAttempt += 1;
              if (imperfectAttempt === 1) {
                logs = [...logs, `${pawn.name} 강화 실패 · 불완전한 진화석 ${inner.count}개 소모`];
              } else {
                pawnUpgraded = true;
                logs = [...logs, `불완전한 진화석: ${pawn.name} → ${tempestEdge.to_name} 강화`];
              }
            } else {
              quantities.perfect_evolution_stone -= 1;
              pawnUpgraded = true;
              logs = [...logs, `완전한 진화석: ${pawn.name} → ${tempestEdge.to_name} 강화`];
            }
          }
        } else if (command.type === "use_item") {
          if (command.id === "philosophers_stone") {
            quantities.philosophers_stone -= 1;
            quantities.imperfect_evolution_stone -= 4;
            quantities.perfect_evolution_stone += 1;
            logs = [...logs, "소모품 사용: 현자의 돌"];
          } else if (command.id === "imperfect_extraction_stone") {
            quantities.imperfect_extraction_stone -= 1;
            quantities.imperfect_evolution_stone += 3;
            pawnUpgraded = false;
            logs = [
              ...logs,
              `경험 추출 · ${tempestEdge.to_name} → ${pawn.name} · 불완전한 진화석 3개 획득`,
              "소모품 사용: 불완전한 경험 추출석",
            ];
          } else if (command.id === "extraction_stone") {
            quantities.extraction_stone -= 1;
            quantities.perfect_evolution_stone += 1;
            pawnUpgraded = false;
            logs = [
              ...logs,
              `경험 추출 · ${tempestEdge.to_name} → ${pawn.name} · 완전한 진화석 1개 획득`,
              "소모품 사용: 경험 추출석",
            ];
          }
        } else if (command.type === "select_node") {
          phase = "combat";
        } else {
          throw new Error(`Unexpected command: ${payload}`);
        }
        return JSON.stringify(buildSnapshot());
      },
    }) as unknown as InstanceType<typeof WebGame>;
  });

  await page.getByRole("button", { name: "새 게임 시작" }).click();
  await page.locator('button.character[data-squad-id="hero"]').click();
  await page.getByRole("button", { name: "런 시작" }).click();

  await page.getByRole("button", { name: "기물 성장" }).click();
  const growth = page.getByRole("dialog", { name: "기물 성장 · 강화석" });
  await expect(growth).toBeVisible();

  // All 5 stone quantities & SVG icons are displayed at the top
  const summary = growth.getByRole("region", { name: "보유 강화석 현황" });
  await expect(summary.locator(".hero-stone-chip")).toHaveCount(5);
  await expect(summary.locator('[data-item-id="imperfect_evolution_stone"]')).toContainText("5개");
  await expect(summary.locator('[data-item-id="perfect_evolution_stone"]')).toContainText("1개");
  await expect(summary.locator('[data-item-id="philosophers_stone"]')).toContainText("1개");
  await expect(summary.locator('[data-item-id="imperfect_extraction_stone"]')).toContainText("1개");
  await expect(summary.locator('[data-item-id="extraction_stone"]')).toContainText("1개");
  await expect(summary.locator("img.item-icon")).toHaveCount(5);

  // Philosopher's stone conversion works when >= 4 imperfect stones, then disables when insufficient
  const convertButton = growth.getByRole("button", { name: /완전한 진화석 1개로 변환/ });
  await expect(convertButton).toBeEnabled();
  await convertButton.click();
  await expect(summary.locator('[data-item-id="imperfect_evolution_stone"]')).toContainText("1개");
  await expect(summary.locator('[data-item-id="perfect_evolution_stone"]')).toContainText("2개");
  await expect(summary.locator('[data-item-id="philosophers_stone"]')).toContainText("0개");
  await expect(convertButton).toBeDisabled();

  // Select the pawn to evolve and attempt imperfect evolution (1 stone 50%) -> failure feedback
  const pawnOptionValue = await growth.getByLabel("성장 기물").locator("option", { hasText: /^폰 ·/ }).first().getAttribute("value");
  await growth.getByLabel("성장 기물").selectOption(pawnOptionValue!);
  await growth.getByRole("button", { name: /템페스트 폰/ }).first().click();
  await growth.getByLabel(/불완전한 진화석 1개 · 50%/).check();
  await growth.getByRole("button", { name: "강화 실행" }).click();
  const result = growth.locator(".hero-growth-result");
  await expect(result).toHaveAttribute("data-result", "failure");
  await expect(result).toContainText("강화 실패");
  await expect(summary.locator('[data-item-id="imperfect_evolution_stone"]')).toContainText("0개");

  // Perfect evolution (100%) succeeds and unlocks extraction target
  await growth.getByLabel(/완전한 진화석 1개 · 100% 확정/).check();
  await growth.getByRole("button", { name: "강화 실행" }).click();
  await expect(result).toHaveAttribute("data-result", "success");
  await expect(result).toContainText("템페스트 폰 강화");

  // Imperfect extraction previews 3 imperfect stones and shows the extraction result line
  const extractionTargets = growth.getByRole("group", { name: "경험 추출 대상 기물" });
  await expect(extractionTargets.getByRole("button")).toHaveCount(1);
  await expect(extractionTargets).toContainText("템페스트 폰");
  const imperfectExtractBtn = growth.getByRole("button", { name: /불완전한 경험 추출석 사용.*불완전한 진화석 3개 반환/ });
  await expect(imperfectExtractBtn).toBeEnabled();
  await imperfectExtractBtn.click();
  await expect(result).toContainText("경험 추출");
  await expect(result).toContainText("불완전한 진화석 3개 획득");
  await expect(summary.locator('[data-item-id="imperfect_evolution_stone"]')).toContainText("3개");

  // Re-evolve with imperfect 3 stones (95% succeeds on 2nd attempt) and test perfect extraction (1 perfect stone)
  await growth.getByRole("button", { name: /템페스트 폰/ }).first().click();
  await growth.getByLabel(/불완전한 진화석 3개 · 95%/).check();
  await growth.getByRole("button", { name: "강화 실행" }).click();
  await expect(result).toHaveAttribute("data-result", "success");

  const perfectExtractBtn = growth.getByRole("button", { name: /^경험 추출석 사용.*완전한 진화석 1개 반환/ });
  await expect(perfectExtractBtn).toBeEnabled();
  await perfectExtractBtn.click();
  await expect(result).toContainText("완전한 진화석 1개 획득");
  await expect(summary.locator('[data-item-id="perfect_evolution_stone"]')).toContainText("2개");

  // Close dialog and enter combat -> items are disabled in non-map phase with clear message
  await growth.getByRole("button", { name: "닫기 ×" }).click();
  await page.locator('.map-node[data-row="0"]:not(:disabled)').first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expect(page.getByRole("button", { name: "기물 성장" })).toHaveCount(0);
  const combatInventory = page.getByRole("region", { name: "소모품" });
  await expect(combatInventory.getByRole("button", { name: /완전한 진화석/ })).toBeDisabled();
  await expect(combatInventory).toContainText("현재 단계에서는 사용할 수 없습니다.");

  const saved = await page.evaluate(() => JSON.parse(localStorage.getItem("chesslayer.run.v1")!));
  expect(saved.commands).toEqual([
    { type: "use_item", id: "philosophers_stone", target: { type: "none" } },
    { type: "mode", game_mode: "hero", command: { type: "evolve", piece_id: saved.pawnId, target: saved.tempestKind, stone: "imperfect", count: 1 } },
    { type: "mode", game_mode: "hero", command: { type: "evolve", piece_id: saved.pawnId, target: saved.tempestKind, stone: "perfect", count: 1 } },
    { type: "use_item", id: "imperfect_extraction_stone", target: { type: "piece", id: saved.pawnId } },
    { type: "mode", game_mode: "hero", command: { type: "evolve", piece_id: saved.pawnId, target: saved.tempestKind, stone: "imperfect", count: 3 } },
    { type: "use_item", id: "extraction_stone", target: { type: "piece", id: saved.pawnId } },
    { type: "select_node", id: expect.any(Number) },
  ]);
});
