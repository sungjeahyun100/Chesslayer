import { expect, test } from "@playwright/test";
import { combatPresentationSteps } from "../src/game/combatPlan";
import { statusVisuals } from "../src/game/statusVisuals";
import type { CombatEvent, Piece, Snapshot } from "../src/types";

const BETA_SAVE_KEY = "chesslayer.floor_one_beta.run.v1";
const CAMPAIGN_SAVE_KEY = "chesslayer.run.v1";

const makePiece = (id: number, key: string, cell: number, owner = 1): Piece => ({
  id, key, cell, owner, kind: id, name: key, description: "", square: "",
  royal: id === 100, ward: false, self_defense: false, temporary_upgrade: false,
  limiter: null, absorbed_moves: [], statuses: [], dice_roll: null,
});
const makeState = (pieces: Piece[], combat_events: CombatEvent[] = []): Snapshot =>
  ({ phase: "combat", pieces, log: [], combat_events } as unknown as Snapshot);

test("메인 메뉴에서 독립 1층 리워크 베타를 제거하고 기존 베타 저장을 보존하며 3층 원정 안내를 표시한다", async ({ page }) => {
  const legacyBetaSave = JSON.stringify({ run: "{\"version\":29,\"mode\":\"floor_one_beta\"}", developerRun: false });
  await page.addInitScript(([key, value]) => localStorage.setItem(key, value), [BETA_SAVE_KEY, legacyBetaSave]);
  await page.goto("/");

  await expect(page.getByRole("region", { name: "일반 원정" })).toBeVisible();
  await expect(page.getByRole("region", { name: "무한 모드" })).toBeVisible();
  await expect(page.getByRole("region", { name: "1층 리워크 베타" })).toHaveCount(0);
  await expect(page.locator(".beta-tag")).toHaveCount(0);
  await expect(page.getByRole("button", { name: /1층 리워크 베타/ })).toHaveCount(0);
  await expect(page.locator(".home-copy")).toContainText("세 층과 최종 결전의 원정");
  await expect(page.locator(".home-copy")).toContainText("세 층을 지나 마지막 왕관까지");
  await expect(page.locator(".home-copy")).not.toContainText("네 층");
  expect(await page.evaluate((key) => localStorage.getItem(key), BETA_SAVE_KEY)).toBe(legacyBetaSave);

  await page.getByRole("button", { name: "새 게임 시작" }).click();
  await expect(page.locator("main.selection-page")).toHaveAttribute("data-mode", "campaign");
  await page.locator('button.character[data-squad-id="avenger"]').click();
  await page.getByRole("button", { name: "런 시작" }).click();
  await page.getByRole("button", { name: "층 전환 연출 건너뛰기" }).click();
  await expect(page.locator('.map-node[data-row="0"]')).not.toHaveCount(0);
  expect(await page.evaluate((key) => localStorage.getItem(key), BETA_SAVE_KEY)).toBe(legacyBetaSave);
});

test("킬러 퀸과 신성 불사조 연출 계획은 몬스터 이름이 아니라 effect_id와 엔진 결과로 분기한다", () => {
  const queen = { ...makePiece(100, "unknown_actor", 43, 1), name: "임의의 적" };
  const pawn = { ...makePiece(12, "pawn", 51, 0), name: "폰" };
  const plantEvent: CombatEvent = {
    kind: "action_resolved", action_id: "plant_explosive", effect_id: "plant_explosive",
    actor_id: 100, from: 43, targets: [{ cell: 51, piece_id: 12 }],
    destination: 43, result: "none", path: [43], area: [],
  };
  const plantedPawn: Piece = { ...pawn, statuses: [{ id: "explosive", stacks: 1, label: "폭발물" }] };
  const plantSteps = combatPresentationSteps(makeState([queen, pawn]), makeState([queen, plantedPawn], [plantEvent]));
  expect(plantSteps).toHaveLength(1);
  expect(plantSteps[0].plan).toMatchObject({ kind: "plant_explosive", effectId: "plant_explosive", origin: 43, centers: [51] });
  expect(statusVisuals(plantedPawn).map((s) => s.kind)).toContain("explosive");

  const igniteEvent: CombatEvent = {
    kind: "action_resolved", action_id: "ignite_explosives", effect_id: "ignite_explosives",
    actor_id: 100, from: 43, targets: [{ cell: 51, piece_id: 12 }],
    destination: null, result: "hit", path: [43], area: [43, 50, 51, 52, 59],
    hits: [
      { cell: 43, piece_id: 100, hp_before: 3, hp_after: 0 },
      { cell: 51, piece_id: 12, hp_before: 1, hp_after: 0 },
    ],
  };
  const igniteSteps = combatPresentationSteps(makeState([queen, plantedPawn]), makeState([], [igniteEvent]));
  expect(igniteSteps).toHaveLength(1);
  expect(igniteSteps[0].plan).toMatchObject({
    kind: "ignite_explosives", effectId: "ignite_explosives", centers: [51],
    blast: [43, 50, 51, 52, 59], hits: igniteEvent.hits,
  });
  expect(igniteSteps[0].plan.victims?.map((v) => v.id)).toEqual([100, 12]);

  // Self-defense capture on Phoenix: engine logs reaction before move; presentation stages move then transform at 56.
  const phoenix = { ...makePiece(100, "nova_phoenix", 48, 1), kind: 102, layer: 0, image_key: "nova_phoenix" };
  const rook = makePiece(1, "rook", 56, 0);
  const egg: Piece = { ...phoenix, cell: 56, layer: 1, image_key: "divine_egg", hatch_turns_remaining: 1 };
  const transformEvents: CombatEvent[] = [
    { kind: "action_resolved", action_id: "reaction", effect_id: "nova_phoenix_to_egg", actor_id: 100, from: 56, targets: [{ cell: 56, piece_id: 100 }], destination: 56, result: "none", path: [56], area: [] },
    { kind: "action_resolved", action_id: "move", effect_id: "take_move", actor_id: 100, from: 48, targets: [{ cell: 56, piece_id: 1 }], destination: 56, result: "hit", path: [48, 56], area: [] },
  ];
  const phoenixSteps = combatPresentationSteps(makeState([phoenix, rook]), makeState([egg], transformEvents));
  expect(phoenixSteps.map((s) => s.plan.kind)).toEqual(["move", "form_change"]);
  expect(phoenixSteps[0].after.pieces.find((p) => p.id === 100)?.image_key).toBe("nova_phoenix");
  expect(phoenixSteps[1].plan).toMatchObject({ kind: "form_change", effectId: "nova_phoenix_to_egg", origin: 56, toPiece: { kind: 102, layer: 1, image_key: "divine_egg" } });

  // Egg hatch -> phoenix in same cell + orthogonal blast hits.
  const knight = makePiece(2, "knight", 57, 0);
  const revived = { ...phoenix, cell: 56 };
  const hatchEvent: CombatEvent = {
    kind: "action_resolved", action_id: "reaction", effect_id: "divine_egg_hatch",
    actor_id: 100, from: 56, targets: [{ cell: 56, piece_id: 100 }],
    destination: 56, result: "none", path: [56], area: [57, 48],
    hits: [{ cell: 57, piece_id: 2, hp_before: 1, hp_after: 0 }],
  };
  const hatchSteps = combatPresentationSteps(makeState([egg, knight]), makeState([revived], [hatchEvent]));
  expect(hatchSteps).toHaveLength(1);
  expect(hatchSteps[0].plan).toMatchObject({
    kind: "form_change", effectId: "divine_egg_hatch", origin: 56, blast: [57, 48],
    toPiece: { kind: 102, layer: 0, image_key: "nova_phoenix" },
  });
  expect(hatchSteps[0].plan.victims?.map((v) => v.id)).toEqual([2]);

  // Egg blast where egg itself is destroyed (destination: null).
  const blastOnlyEvent: CombatEvent = { ...hatchEvent, effect_id: "divine_egg_blast", destination: null };
  const blastSteps = combatPresentationSteps(makeState([egg, knight]), makeState([], [blastOnlyEvent]));
  expect(blastSteps[0].plan).toMatchObject({ kind: "form_change", effectId: "divine_egg_blast", toPiece: undefined });
});

test("정규 3층의 15단계 지도와 보스 노드가 저장되고 이어진다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  const { saved: floorThreeSave, bossName } = await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const game = WebGame.start_run_with_mode("avenger", 19, 3, "{}", "campaign");
    const saved = game.save();
    const bossName = (JSON.parse(game.snapshot()) as Snapshot).map.nodes.find((node) => node.kind === "boss")!.name;
    game.free();
    return { saved, bossName };
  });

  await page.evaluate(([key, run]) => localStorage.setItem(key, run), [CAMPAIGN_SAVE_KEY, floorThreeSave]);
  await page.reload();
  await page.getByRole("region", { name: "일반 원정" }).getByRole("button", { name: /이어하기/ }).click();

  await expect(page.locator(".map-heading .eyebrow")).toContainText("3층");
  await expect(page.locator('.map-node[data-row="8"][data-kind="treasure"]').first()).toBeAttached();
  await expect(page.locator('.map-node[data-row="14"][data-kind="rest"]').first()).toBeAttached();
  const boss = page.getByRole("button", { name: /별도 보스 노드/ });
  await expect(boss).toHaveAccessibleName(`별도 보스 노드 · 보스 · ${bossName} · 아직 선택 불가`);
  await expect(boss).toHaveAttribute("data-row", "15");
  await expect(boss).toBeDisabled();
  await expect(page.locator(".map-progress")).toContainText("/ 16개 지점 완료");

  const readPaths = () => page.locator(".map-node").evaluateAll((nodes) => nodes.map((node) => ({
    id: Number(node.getAttribute("data-node-id")),
    row: Number(node.getAttribute("data-row")),
    lane: Number(node.getAttribute("data-lane")),
    kind: node.getAttribute("data-kind"),
    next: node.getAttribute("data-next"),
  })));
  const paths = await readPaths();
  expect([...new Set(paths.map((node) => node.row))]).toEqual(Array.from({ length: 16 }, (_, row) => row));

  await page.locator('.map-node[data-row="0"][data-kind="combat"]:enabled').first().click();
  await expect(page.locator('main[data-phase="combat"]')).toHaveAttribute("data-mode", "campaign");
  const encounter = await page.locator(".battle-heading h1").innerText();
  await expect(page.getByRole("group", { name: "체스 보드" })).toBeVisible();

  await page.reload();
  await page.getByRole("region", { name: "일반 원정" }).getByRole("button", { name: /이어하기/ }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expect(page.locator(".battle-heading h1")).toHaveText(encounter);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
});

test("정규 3층 킬러 퀸 표식 미리보기와 점화 연출이 동작한다", async ({ page }) => {
  await page.goto("/");

  const planted = await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    // Node 2 on this campaign seed announces move, plant, move, then ignite.
    const game = WebGame.restore(JSON.stringify({
      version: 32, character: "avenger", game_mode: "avenger", seed: 51, floor: 3,
      campaign_route: "three_floors", progress: {}, commands: [], legacy_arbiter_steps: 0,
      enemy_intent_history: "patterns",
    }));
    try {
      const send = (cmd: object) => game.dispatch(JSON.stringify(cmd));
      const { map } = JSON.parse(game.snapshot()) as Snapshot;
      const node = map.nodes.find((node) => node.id === 2 && node.available && node.name === "킬러 퀸");
      if (!node) throw new Error("Could not find the opening Killer Queen encounter");
      send({ type: "select_node", id: node.id });

      const moveEnemy = (from: number, to: number) => {
        send({ type: "end_turn" });
        const moves = JSON.parse(game.inspect_enemy(from)).moves as { to: number }[];
        const index = moves.findIndex((move) => move.to === to);
        if (index < 0) throw new Error(`Missing Killer Queen move ${from} -> ${to}`);
        send({ type: "enemy_step_selected", from, index });
      };
      moveEnemy(3, 43);
      send({ type: "end_turn" });
      send({ type: "enemy_ability_selected", from: 43, ability: "plant_explosive", targets: [51] });
      moveEnemy(43, 36);

      const marked = JSON.parse(game.inspect_enemy(36));
      const ignite = marked.effects?.find((effect: { effect_id: string }) => effect.effect_id === "ignite_explosives");
      return { saved: game.save(), ignite };
    } finally {
      game.free();
    }
  });

  expect(planted.ignite?.area).toEqual([43, 50, 51, 52, 59]);

  await page.evaluate(([key, run]) => localStorage.setItem(key, run), [CAMPAIGN_SAVE_KEY, planted.saved]);
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.reload();
  await page.getByRole("region", { name: "일반 원정" }).getByRole("button", { name: /이어하기/ }).click();
  await expect(page.locator(".combat-effects")).toHaveCount(0);

  await page.locator(".board .square").nth(36).click();
  await expect(page.locator(".enemy-piece-info")).toBeVisible();
  await expect(page.locator(".enemy-move-dot").first()).toBeVisible();
  await page.keyboard.press("Escape");

  const explosiveBadge = page.locator('.board-status-explosive[data-status="explosive"]');
  await expect(explosiveBadge).toBeVisible();

  await explosiveBadge.hover();
  await expect(page.locator(".square.effect-preview-area")).toHaveCount(planted.ignite.area.length);
  for (const cell of planted.ignite.area as number[]) {
    await expect(page.locator(".board .square").nth(cell)).toHaveClass(/effect-preview-area/);
  }
  await expect(page.locator(".square.effect-preview-center")).toHaveCount(planted.ignite.targets.length);

  await page.locator(".board .square").nth(51).click();
  await expect(page.locator(".square.effect-preview-area")).toHaveCount(planted.ignite.area.length);

  const reducedRun = async (reduced: boolean) => {
    await page.emulateMedia({ reducedMotion: reduced ? "reduce" : "no-preference" });
    await page.evaluate(([key, run]) => localStorage.setItem(key, run), [CAMPAIGN_SAVE_KEY, planted.saved]);
    await page.reload();
    await page.getByRole("region", { name: "일반 원정" }).getByRole("button", { name: /이어하기/ }).click();
    await page.getByRole("button", { name: "턴 종료", exact: true }).click();
    if (!reduced) {
      await expect(page.locator('.combat-effects[data-effect-id="ignite_explosives"]')).toBeVisible();
      await page.keyboard.press("Escape");
    }
    await expect(page.locator(".combat-effects")).toHaveCount(0);
    await expect(page.getByTestId("turn")).toContainText("나의 턴");
    return page.locator(".board .piece").evaluateAll((els) =>
      els.map((el) => `${el.getAttribute("data-piece-id")}@${el.getAttribute("data-cell")}`).sort(),
    );
  };
  const boardNormalSkip = await reducedRun(false);
  const boardReduced = await reducedRun(true);
  expect(boardNormalSkip).toEqual(boardReduced);
});

test("신성 불사조 변환·알 카운트·한 줄 안내·복원·부화가 동작한다", async ({ page }) => {
  await page.goto("/expedition-debugger.html");

  const setup = await page.evaluate(async () => {
    const { default: init, WebGame, simulator_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const squads = JSON.parse(simulator_catalog()).squads as { id: string; deck: string[]; relics: string[] }[];
    const avenger = squads.find((s) => s.id === "avenger");
    const deck = avenger?.deck ?? [];
    const relics = avenger?.relics ?? [];

    const start = (seed: number, battleRelics: string[]) => {
      const game = WebGame.start_expedition_debugger(JSON.stringify({
        squad: "avenger", floor: 3, seed, gold: 0, deck, relics: battleRelics, upgrades: [],
      }));
      game.debug_enter_node("boss", 62);
      return game;
    };
    // Seed 11 grants self-defense to the rook on a1.
    const selfDefGame = start(11, relics);
    const sdSend = (cmd: object) => JSON.parse(selfDefGame.dispatch(JSON.stringify(cmd)));
    const sdMove = (from: number, to: number) => {
      sdSend({ type: "end_turn" });
      const insp = JSON.parse(selfDefGame.inspect_enemy(from));
      const idx = insp.moves.findIndex((m: { to: number }) => m.to === to);
      return sdSend({ type: "enemy_step_selected", from, index: idx });
    };
    for (const [from, to] of [[3, 24], [24, 32], [32, 40], [40, 48]]) sdMove(from, to);
    const eggSnap = sdMove(48, 56);
    const eggPiece = eggSnap.pieces.find((p: { id: number }) => p.id === 100);
    const eggSave = selfDefGame.save();
    selfDefGame.free();

    const game = start(19, []);
    const send = (cmd: object) => JSON.parse(game.dispatch(JSON.stringify(cmd)));
    const moveEnemy = (from: number, to: number) => {
      send({ type: "end_turn" });
      const insp = JSON.parse(game.inspect_enemy(from));
      const idx = insp.moves.findIndex((m: { to: number }) => m.to === to);
      return send({ type: "enemy_step_selected", from, index: idx });
    };
    moveEnemy(3, 24);
    let snap = moveEnemy(24, 51);
    let preBodyKillSave: string | null = null;
    let guard = 0;
    while (guard++ < 100 && snap.phase === "combat" && !preBodyKillSave) {
      const boss = snap.pieces.find((p: { id: number }) => p.id === 100);
      if (snap.turn === 1) {
        if (!boss || boss.image_key === "divine_egg") {
          snap = send({ type: "enemy_step_selected", from: null, index: null });
        } else {
          const insp = JSON.parse(game.inspect_enemy(boss.cell));
          const preferredTo = boss.cell === 51 ? 42 : 51;
          const idx = insp.moves.findIndex((m: { to: number }) => m.to === preferredTo);
          snap = send({ type: "enemy_step_selected", from: boss.cell, index: idx >= 0 ? idx : 0 });
        }
        continue;
      }
      const hitMove = snap.moves.find((m: { to: number }) => boss && m.to === boss.cell);
      if (hitMove) {
        if (boss.image_key === "nova_phoenix" && boss.stats.health <= 1) {
          preBodyKillSave = game.save();
          break;
        }
        snap = send({ type: "move", from: hitMove.from, to: hitMove.to });
        continue;
      }
      const attackers = boss?.cell === 51 ? [58, 60] : [49, 57];
      const playableCards = snap.hand.filter((c: { disabled_reason: string | null; definition: { kind: string; targeted: boolean; selection_mode: string; requires_name?: boolean }; targets: number[] }) =>
        !c.disabled_reason && !c.definition.requires_name && c.definition.selection_mode !== "multiple" && c.definition.selection_mode !== "upgrade"
        && (c.definition.kind.endsWith("_order") || c.definition.kind === "all_charge" || c.definition.kind === "pot_of_greed" || c.definition.kind === "steroids")
        && (!c.definition.targeted || c.targets.some((id: number) => snap.pieces.some((p: { id: number; owner: number; cell: number }) => p.id === id && p.owner === 0 && attackers.includes(p.cell)))));
      const card = playableCards[0];
      if (card) {
        const preferred = card.targets.find((id: number) => snap.pieces.some((p: { id: number; owner: number; cell: number }) => p.id === id && p.owner === 0 && attackers.includes(p.cell)));
        const target = card.definition.targeted ? preferred : undefined;
        snap = send(target === undefined ? { type: "play_card", id: card.id } : { type: "play_card", id: card.id, target });
        continue;
      }
      snap = send({ type: "end_turn" });
    }
    game.free();
    return { eggSave, eggTurns: eggPiece.hatch_turns_remaining, eggHealth: eggPiece.stats.health, preBodyKillSave };
  });

  const restoreDebugSave = async (saved: string) => {
    await page.reload();
    await page.getByText("스냅샷 · 재현", { exact: true }).click();
    await page.getByLabel("JSON 불러오기").setInputFiles({
      name: "phoenix.json",
      mimeType: "application/json",
      buffer: Buffer.from(JSON.stringify({ format: "chesslayer-expedition-debugger-v1", saved })),
    });
  };

  // Restoring an egg shows its live countdown without replaying the transformation.
  await restoreDebugSave(setup.eggSave);
  await expect(page.locator(".hatch-badge")).toHaveText(`부화까지 적 턴 종료 ${setup.eggTurns}회`);
  await expect(page.locator('.piece[data-piece-id="100"][data-piece-layer="1"] .piece-image[data-piece-key="divine_egg"]')).toBeVisible();
  await expect(page.locator(".piece.owner-1.royal-piece .piece-stats")).toContainText(`♥${setup.eggHealth}`);
  await expect(page.locator(".battle-inline-notice")).toHaveCount(0);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
  await expect(page.locator(".missing-piece")).toHaveCount(0);

  const eggCell = await page.locator(".piece.owner-1.royal-piece").getAttribute("data-cell");
  await page.locator(".board .square").nth(Number(eggCell)).click();
  await expect(page.locator(".enemy-piece-info")).toContainText(`부화까지 적 턴 종료 ${setup.eggTurns}회`);
  await expect(page.locator(".enemy-piece-info")).toContainText("이동 불가");
  await expect(page.locator(".square.effect-preview-area")).toHaveCount(2);

  // 2) End turn -> Egg hatches in-place into Nova Phoenix with HP 2.
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await expect(page.getByTestId("turn")).toContainText("나의 턴");
  await expect(page.locator(".hatch-badge")).toHaveCount(0);
  await expect(page.locator('.piece[data-piece-id="100"][data-piece-layer="0"] .piece-image[data-piece-key="nova_phoenix"]')).toBeVisible();
  await expect(page.locator(".piece.owner-1.royal-piece .piece-stats")).toContainText("♥2");

  // 3) Live first transform (Nova Phoenix -> Divine Egg): check 1-line notice and persistent egg badge.
  expect(setup.preBodyKillSave).not.toBeNull();
  await page.emulateMedia({ reducedMotion: "reduce" });
  await restoreDebugSave(setup.preBodyKillSave!);
  const attackerCell = await page.evaluate(async (saved) => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const snap = JSON.parse(WebGame.restore(saved).snapshot());
    const boss = snap.pieces.find((p: { id: number }) => p.id === 100);
    const move = snap.moves.find((m: { to: number }) => m.to === boss.cell);
    return { from: move.from, to: move.to };
  }, setup.preBodyKillSave!);
  await page.locator(".board .square").nth(attackerCell.from).click();
  await page.locator(".board .square").nth(attackerCell.to).click();
  await expect(page.locator(".battle-inline-notice")).toHaveText("부화 전에 알을 파괴하면 승리");
  await expect(page.locator(".hatch-badge")).toHaveText("부화까지 적 턴 종료 2회");
});

test("정규 원정 세 층의 지도와 전투 헤더에 같은 이름을 표시한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  for (const [floor, name] of [[1, "오프닝"], [2, "미들"], [3, "엔드"]] as const) {
    await page.evaluate(async ([key, startFloor]) => {
      const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
      await init();
      const game = WebGame.start_run_with_mode("avenger", 19, startFloor, "{}", "campaign");
      localStorage.setItem(key, game.save());
      game.free();
    }, [CAMPAIGN_SAVE_KEY, floor] as const);
    await page.reload();
    await page.getByRole("region", { name: "일반 원정" }).getByRole("button", { name: /이어하기/ }).click();
    await expect(page.locator(".map-heading h1")).toHaveText(name);
    await page.locator('.map-node[data-row="0"][data-kind="combat"]:enabled').first().click();
    await expect(page.locator(".battle-heading .eyebrow")).toContainText(`${floor}층 · ${name}`);
  }
});
