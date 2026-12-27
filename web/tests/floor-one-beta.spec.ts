import { expect, test } from "@playwright/test";
import { combatPresentationSteps } from "../src/game/combatPlan";
import { statusVisuals } from "../src/game/statusVisuals";
import type { CombatEvent, Piece, Snapshot } from "../src/types";
import { enterMainHub } from "./helpers/uiRuns";

const CAMPAIGN_SAVE_KEY = "chesslayer.run.v2";

const makePiece = (id: number, key: string, cell: number, owner = 1): Piece => ({
  id, key, cell, owner, kind: id, name: key, description: "", square: "",
  royal: id === 100, ward: false, self_defense: false, absorbed_moves: [], statuses: [], dice_roll: null,
});
const makeState = (pieces: Piece[], combat_events: CombatEvent[] = []): Snapshot =>
  ({ phase: "combat", pieces, log: [], combat_events } as unknown as Snapshot);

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

test("모노 던전의 15단계 지도와 보스 노드가 저장되고 이어진다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  const { saved: monoSave, bossName } = await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const game = WebGame.start_dungeon(19, "mono");
    const saved = game.export_state();
    const bossName = (JSON.parse(game.snapshot()) as Snapshot).map.nodes.find((node) => node.kind === "boss")!.name;
    game.free();
    return { saved, bossName };
  });

  await page.evaluate(([key, run]) => localStorage.setItem(key, run), [CAMPAIGN_SAVE_KEY, monoSave]);
  await page.reload();
  await enterMainHub(page);
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();

  await expect(page.locator(".map-heading h1")).toHaveText("모노");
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
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  const encounter = await page.locator(".battle-heading h1").innerText();
  await expect(page.getByRole("group", { name: "체스 보드" })).toBeVisible();

  await page.reload();
  await enterMainHub(page);
  await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expect(page.locator(".battle-heading h1")).toHaveText(encounter);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
});

test("킬러 퀸 표식 미리보기와 점화 연출이 동작한다", async ({ page }) => {
  await page.goto("/expedition-debugger.html");

  const planted = await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const pawn = { file: 3, rank: 6 };
    const game = WebGame.start_expedition_debugger(JSON.stringify({
      floor: 3, seed: 51,
      roster: { upsert: [{ id: 200, kind: 1, origin: pawn, position: pawn }] },
      statuses: [{ id: 200, status: "explosive", stacks: 1 }],
    }));
    try {
      game.debug_enter_node("elite", 54);
      const marked = JSON.parse(game.inspect_enemy(3));
      const ignite = marked.effects?.find((effect: { effect_id: string }) => effect.effect_id === "ignite_explosives");
      return { saved: game.export_state(), ignite };
    } finally {
      game.free();
    }
  });

  expect(planted.ignite?.area).toEqual([43, 50, 51, 52, 59]);

  await page.evaluate(([key, run]) => localStorage.setItem(key, run), ["chesslayer.expedition-debugger.run.v2", planted.saved]);
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await expect(page.locator(".combat-effects")).toHaveCount(0);

  await page.locator(".board .square").nth(3).click();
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
    await page.evaluate(([key, run]) => localStorage.setItem(key, run), ["chesslayer.expedition-debugger.run.v2", planted.saved]);
    await page.reload();
    await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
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
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const game = WebGame.start_expedition_debugger(JSON.stringify({
      floor: 3, seed: 19, carried_attack: { 4: 5 },
    }));
    try {
      const before = JSON.parse(game.debug_enter_node("boss", 62)) as Snapshot;
      const hit = before.moves.find((move) => move.from === 59 && move.to === 3);
      if (!hit) throw new Error("불사조를 포획할 행마가 없습니다.");
      const preBodyKillSave = game.export_state();
      const after = JSON.parse(game.dispatch(JSON.stringify({ type: "move", from: hit.from, to: hit.to }))) as Snapshot;
      const egg = after.pieces.find((piece) => piece.id === 100);
      if (!egg) throw new Error("불사조가 알로 변환되지 않았습니다.");
      return { eggSave: game.export_state(), eggTurns: egg.hatch_turns_remaining, eggHealth: egg.stats?.health, preBodyKillSave };
    } finally {
      game.free();
    }
  });

  const restoreDebugSave = async (saved: string) => {
    await page.evaluate((value) => {
      localStorage.setItem("chesslayer.expedition-debugger.run.v2", value);
    }, saved);
    await page.reload();
    await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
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
  await expect(page.locator(".square.effect-preview-area")).toHaveCount(3);

  for (let turn = 0; turn < setup.eggTurns!; turn++) {
    await page.getByRole("button", { name: "턴 종료", exact: true }).click();
    await expect(page.getByTestId("turn")).toContainText("나의 턴");
  }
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
    const snap = JSON.parse(WebGame.restore_state(saved).snapshot());
    const boss = snap.pieces.find((p: { id: number }) => p.id === 100);
    const move = snap.moves.find((m: { to: number }) => m.to === boss.cell);
    return { from: move.from, to: move.to };
  }, setup.preBodyKillSave!);
  await page.locator(".board .square").nth(attackerCell.from).click();
  await page.locator(".board .square").nth(attackerCell.to).click();
  await expect(page.locator(".battle-inline-notice")).toHaveText("부화 전에 알을 파괴하면 승리");
  await expect(page.locator(".hatch-badge")).toHaveText("부화까지 적 턴 종료 2회");
});

test("세 기본 던전의 지도와 전투 헤더에 같은 이름을 표시한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  for (const [dungeonId, name] of [["opening", "오프닝"], ["poly", "폴리"], ["mono", "모노"]] as const) {
    await page.evaluate(async ([key, id]) => {
      const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
      await init();
      const game = WebGame.start_dungeon(19, id);
      localStorage.setItem(key, game.export_state());
      game.free();
    }, [CAMPAIGN_SAVE_KEY, dungeonId] as const);
    await page.reload();
    await enterMainHub(page);
    await page.getByRole("button", { name: "저장된 원정 이어하기" }).click();
    await expect(page.locator(".map-heading h1")).toHaveText(name);
    await page.locator('.map-node[data-row="0"][data-kind="combat"]:enabled').first().click();
    await expect(page.locator(".battle-heading .eyebrow")).toContainText(name);
  }
});
