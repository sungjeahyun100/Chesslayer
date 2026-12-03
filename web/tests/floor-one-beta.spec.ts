import { expect, test, type Page } from "@playwright/test";
import { checkExperimentalBuild } from "../src/buildEnv";
import { combatPresentationSteps } from "../src/game/combatPlan";
import { statusVisuals } from "../src/game/statusVisuals";
import type { CombatEvent, Piece, Snapshot } from "../src/types";

const BETA_SAVE_KEY = "chesslayer.floor_one_beta.run.v1";

async function legacyBetaStart(page: Page): Promise<string> {
  return page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const fresh = WebGame.start_run_with_mode("avenger", 19, 1, "{}", "floor_one_beta");
    const header = JSON.parse(fresh.save());
    fresh.free();
    delete header.floor_one_beta_map;
    return JSON.stringify(header);
  });
}

const makePiece = (id: number, key: string, cell: number, owner = 1): Piece => ({
  id, key, cell, owner, kind: id, name: key, description: "", square: "",
  royal: id === 100, ward: false, self_defense: false, temporary_upgrade: false,
  limiter: null, absorbed_moves: [], statuses: [], dice_roll: null,
});
const makeState = (pieces: Piece[], combat_events: CombatEvent[] = []): Snapshot =>
  ({ phase: "combat", pieces, log: [], combat_events } as unknown as Snapshot);

test("실험 빌드 판별은 공개 빌드에서 베타 진입점을 숨기고 실험·개발 빌드에서만 표시한다", () => {
  expect(checkExperimentalBuild({ DEV: false })).toBe(false);
  expect(checkExperimentalBuild({ DEV: false, VITE_BUILD_BRANCH: "develop" })).toBe(false);
  expect(checkExperimentalBuild({ DEV: false, VITE_BUILD_BRANCH: "main" })).toBe(false);
  expect(checkExperimentalBuild({ DEV: true })).toBe(true);
  expect(checkExperimentalBuild({ DEV: false, VITE_BUILD_BRANCH: "version/v1.0.0" })).toBe(true);
  expect(checkExperimentalBuild({ DEV: false, VITE_BUILD_BRANCH: "hotfix/beta-ui" })).toBe(true);
  expect(checkExperimentalBuild({ DEV: false, VITE_EXPERIMENTAL_BUILD: "true" })).toBe(true);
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
  const phoenix = makePiece(100, "nova_phoenix", 48, 1);
  const rook = makePiece(1, "rook", 56, 0);
  const egg: Piece = { ...makePiece(100, "divine_egg", 56, 1), hatch_turns_remaining: 1 };
  const transformEvents: CombatEvent[] = [
    { kind: "action_resolved", action_id: "reaction", effect_id: "nova_phoenix_to_egg", actor_id: 100, from: 56, targets: [{ cell: 56, piece_id: 100 }], destination: 56, result: "none", path: [56], area: [] },
    { kind: "action_resolved", action_id: "move", effect_id: "take_move", actor_id: 100, from: 48, targets: [{ cell: 56, piece_id: 1 }], destination: 56, result: "hit", path: [48, 56], area: [] },
  ];
  const phoenixSteps = combatPresentationSteps(makeState([phoenix, rook]), makeState([egg], transformEvents));
  expect(phoenixSteps.map((s) => s.plan.kind)).toEqual(["move", "form_change"]);
  expect(phoenixSteps[0].after.pieces.find((p) => p.id === 100)?.key).toBe("nova_phoenix");
  expect(phoenixSteps[1].plan).toMatchObject({ kind: "form_change", effectId: "nova_phoenix_to_egg", origin: 56, toPiece: { key: "divine_egg" } });

  // Egg hatch -> phoenix in same cell + orthogonal blast hits.
  const knight = makePiece(2, "knight", 57, 0);
  const revived = makePiece(100, "nova_phoenix", 56, 1);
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
    toPiece: { key: "nova_phoenix" },
  });
  expect(hatchSteps[0].plan.victims?.map((v) => v.id)).toEqual([2]);

  // Egg blast where egg itself is destroyed (destination: null).
  const blastOnlyEvent: CombatEvent = { ...hatchEvent, effect_id: "divine_egg_blast", destination: null };
  const blastSteps = combatPresentationSteps(makeState([egg, knight]), makeState([], [blastOnlyEvent]));
  expect(blastSteps[0].plan).toMatchObject({ kind: "form_change", effectId: "divine_egg_blast", toPiece: undefined });
});

test("1층 리워크 베타의 15단계 지도와 신성 불사조 노드가 저장되고 이어진다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await page.evaluate(() => localStorage.setItem("chesslayer.run.v1", "existing-campaign"));

  await expect(page.getByRole("region", { name: "일반 원정" })).toBeVisible();
  await expect(page.getByRole("region", { name: "무한 모드" })).toBeVisible();
  const betaSection = page.getByRole("region", { name: "1층 리워크 베타" });
  await expect(betaSection).toBeVisible();
  await betaSection.getByRole("button", { name: /1층 리워크 베타 시작/ }).click();

  await expect(page.locator("main.selection-page")).toHaveAttribute("data-mode", "floor_one_beta");
  await page.locator('button.character[data-squad-id="avenger"]').click();
  await page.getByRole("button", { name: /1층 리워크 베타 시작/ }).click();

  await expect(page.locator("h1")).toHaveText("1층 리워크 베타");
  await expect(page.locator('.map-node[data-row="8"][data-kind="treasure"]').first()).toBeAttached();
  await expect(page.locator('.map-node[data-row="14"][data-kind="rest"]').first()).toBeAttached();
  const boss = page.getByRole("button", { name: /별도 보스 노드.*신성 불사조/ });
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

  await page.reload();
  await page.getByRole("button", { name: /1층 리워크 베타 이어하기/ }).click();
  await expect(boss).toHaveAttribute("data-row", "15");
  expect(await readPaths()).toEqual(paths);

  await page.locator('.map-node[data-row="0"][data-kind="combat"]:enabled').first().click();
  await expect(page.locator('main[data-phase="combat"]')).toHaveAttribute("data-mode", "floor_one_beta");
  const encounter = await page.locator(".battle-heading h1").innerText();
  await expect(page.getByRole("group", { name: "체스 보드" })).toBeVisible();

  await page.reload();
  await expect(page.evaluate(() => localStorage.getItem("chesslayer.run.v1"))).resolves.toBe("existing-campaign");
  await page.getByRole("button", { name: /1층 리워크 베타 이어하기/ }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expect(page.locator(".battle-heading h1")).toHaveText(encounter);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
});

test("이전 베타 이어하기에서 킬러 퀸 표식 미리보기와 점화 연출이 동작한다", async ({ page }) => {
  await page.goto("/");

  // Construct deterministic seed-19 beta save right after Killer Queen plants explosive on d2(51).
  const planted = await page.evaluate(async (legacyStart) => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const game = WebGame.restore(legacyStart);
    const send = (cmd: object) => JSON.parse(game.dispatch(JSON.stringify(cmd)));
    send({ type: "select_node", id: 0 });
    send({ type: "end_turn" });
    const insp = JSON.parse(game.inspect_enemy(3));
    const idx = insp.moves.findIndex((m: { to: number }) => m.to === 43);
    send({ type: "enemy_step_selected", from: 3, index: idx });
    send({ type: "end_turn" });
    send({ type: "enemy_ability_selected", from: 43, ability: "plant_explosive", targets: [51] });
    const afterPlantInsp = JSON.parse(game.inspect_enemy(43));
    const ignite = afterPlantInsp.effects?.find((e: { effect_id: string }) => e.effect_id === "ignite_explosives");
    return { saved: game.save(), ignite, markedCell: 51, kqCell: 43 };
  }, await legacyBetaStart(page));
  expect(planted.ignite?.area).toEqual([43, 50, 51, 52, 59]);

  // Resume from that saved state: persistent explosive mark is shown immediately with no past animation.
  await page.evaluate(([key, run]) => localStorage.setItem(key, JSON.stringify({ run, developerRun: false })), [BETA_SAVE_KEY, planted.saved]);
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.reload();
  await page.getByRole("button", { name: /1층 리워크 베타 이어하기/ }).click();
  await expect(page.locator(".combat-effects")).toHaveCount(0);

  await page.locator(".board .square").nth(planted.kqCell).click();
  await expect(page.locator(".enemy-piece-info")).toBeVisible();
  await expect(page.locator(".enemy-move-dot").first()).toBeVisible();
  await page.keyboard.press("Escape");

  const explosiveBadge = page.locator('.board-status-explosive[data-status="explosive"]');
  await expect(explosiveBadge).toBeVisible();

  // Hovering the explosive badge shows the exact engine-reported ignition preview range (dashed preview).
  await explosiveBadge.hover();
  await expect(page.locator(".square.effect-preview-area")).toHaveCount(planted.ignite.area.length);
  for (const cell of planted.ignite.area as number[]) {
    await expect(page.locator(".board .square").nth(cell)).toHaveClass(/effect-preview-area/);
  }
  await expect(page.locator(".square.effect-preview-center")).toHaveCount(planted.ignite.targets.length);

  // Clicking/selecting the marked piece also maintains the preview range.
  await page.locator(".board .square").nth(planted.markedCell).click();
  await expect(page.locator(".square.effect-preview-area")).toHaveCount(planted.ignite.area.length);

  // Ending turn triggers Killer Queen's confirmed ignition (or enemy action) and settles on the committed board.
  // Verify skipping with Escape and reduced motion produce the exact same final board.
  const reducedRun = async (reduced: boolean) => {
    await page.emulateMedia({ reducedMotion: reduced ? "reduce" : "no-preference" });
    await page.evaluate(([key, run]) => localStorage.setItem(key, JSON.stringify({ run, developerRun: false })), [BETA_SAVE_KEY, planted.saved]);
    await page.reload();
    await page.getByRole("button", { name: /1층 리워크 베타 이어하기/ }).click();
    await page.getByRole("button", { name: "턴 종료", exact: true }).click();
    if (!reduced) {
      // Wait briefly for enemy worker + animation, then press Escape to skip if animating.
      await page.waitForTimeout(80);
      await page.keyboard.press("Escape");
    }
    await expect(page.locator(".combat-effects")).toHaveCount(0);
    // Wait until either player's turn returns or battle rewards open.
    await expect(page.locator('[data-testid="turn"]:has-text("나의 턴"), dialog.battle-rewards')).toBeVisible();
    return page.locator(".board .piece").evaluateAll((els) =>
      els.map((el) => `${el.getAttribute("data-piece-id")}@${el.getAttribute("data-cell")}`).sort(),
    );
  };
  const boardNormalSkip = await reducedRun(false);
  const boardReduced = await reducedRun(true);
  expect(boardNormalSkip).toEqual(boardReduced);
});

test("신성 불사조 변환·알 카운트·한 줄 안내·이어하기·부화 및 베타 클리어 화면이 동작한다", async ({ page }) => {
  await page.goto("/");

  // Build deterministic seed-19 beta states up to node 1 (Nova Phoenix) matching chesslayer-web contract test.
  const setup = await page.evaluate(async (legacyStart) => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const game = WebGame.restore(legacyStart);
    const send = (cmd: object) => JSON.parse(game.dispatch(JSON.stringify(cmd)));
    const moveEnemy = (from: number, to: number) => {
      send({ type: "end_turn" });
      const insp = JSON.parse(game.inspect_enemy(from));
      const idx = insp.moves.findIndex((m: { to: number }) => m.to === to);
      return send({ type: "enemy_step_selected", from, index: idx });
    };

    // Node 0: Killer Queen self-ignites -> reward -> continue_reward -> Node 1 (Nova Phoenix).
    send({ type: "select_node", id: 0 });
    moveEnemy(3, 43);
    send({ type: "end_turn" });
    send({ type: "enemy_ability_selected", from: 43, ability: "plant_explosive", targets: [51] });
    send({ type: "end_turn" });
    send({ type: "enemy_ability_selected", from: 43, ability: "ignite_explosives", targets: [43] });
    send({ type: "continue_reward" });
    send({ type: "select_node", id: 1 });

    // Move Nova Phoenix to d2(51) via a5(24) so player pieces can attack and defeat both forms cleanly,
    // AND build the self-defense egg-hatch branch separately.
    const selfDefGame = WebGame.restore(game.save());
    const sdSend = (cmd: object) => JSON.parse(selfDefGame.dispatch(JSON.stringify(cmd)));
    const sdMove = (from: number, to: number) => {
      sdSend({ type: "end_turn" });
      const insp = JSON.parse(selfDefGame.inspect_enemy(from));
      const idx = insp.moves.findIndex((m: { to: number }) => m.to === to);
      return sdSend({ type: "enemy_step_selected", from, index: idx });
    };
    for (const [from, to] of [[3, 24], [24, 32], [32, 40], [40, 48]]) sdMove(from, to);
    const beforeSelfDefSave = selfDefGame.save();
    const eggSnap = sdMove(48, 56);
    const eggPiece = eggSnap.pieces.find((p: { id: number }) => p.id === 100);
    const eggSave = selfDefGame.save();

    // Branch 2: bring Nova Phoenix onto d2(51)/e2(52) where living e1 King(60), c1/f1 Bishops(58,61), g1 Knight(62) defeat body -> egg -> victory.
    moveEnemy(3, 24);
    let snap = moveEnemy(24, 51);
    let preBodyKillSave: string | null = null;
    let victorySave: string | null = null;
    let guard = 0;
    while (guard++ < 100 && snap.phase === "combat") {
      const boss = snap.pieces.find((p: { id: number }) => p.id === 100);
      if (snap.turn === 1) {
        if (!boss || boss.key === "divine_egg") {
          snap = send({ type: "enemy_step_selected", from: null, index: null });
        } else {
          // Keep Phoenix on d2(51) or c3(42) (never orthogonally adjacent to e1 King).
          const insp = JSON.parse(game.inspect_enemy(boss.cell));
          const preferredTo = boss.cell === 51 ? 42 : 51;
          const idx = insp.moves.findIndex((m: { to: number }) => m.to === preferredTo);
          snap = send({ type: "enemy_step_selected", from: boss.cell, index: idx >= 0 ? idx : 0 });
        }
        continue;
      }
      const hitMove = snap.moves.find((m: { to: number }) => boss && m.to === boss.cell);
      if (hitMove) {
        if (boss.key === "nova_phoenix" && boss.stats.health <= 1) preBodyKillSave = game.save();
        snap = send({ type: "move", from: hitMove.from, to: hitMove.to });
        continue;
      }
      // Play move-granting order cards on pieces directly attacking boss's current square.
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
    if (snap.mode === "floor_one_beta" && snap.phase === "victory") victorySave = game.save();
    return {
      beforeSelfDefSave, eggSave, eggTurns: eggPiece.hatch_turns_remaining, eggHealth: eggPiece.stats.health,
      preBodyKillSave, victorySave,
    };
  }, await legacyBetaStart(page));

  // 1) Resume in Egg state -> persistent countdown & HP rendered from snapshot, NO replayed transform animation or notice.
  await page.evaluate(([key, run]) => localStorage.setItem(key, JSON.stringify({ run, developerRun: false })), [BETA_SAVE_KEY, setup.eggSave]);
  await page.reload();
  await page.getByRole("button", { name: /1층 리워크 베타 이어하기/ }).click();
  await expect(page.locator(".hatch-badge")).toHaveText(`부화까지 적 턴 종료 ${setup.eggTurns}회`);
  await expect(page.locator(".piece.owner-1.royal-piece .piece-stats")).toContainText(`♥${setup.eggHealth}`);
  await expect(page.locator(".battle-inline-notice")).toHaveCount(0);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
  await expect(page.locator(".missing-piece")).toHaveCount(0);

  // Inspecting the egg shows engine hatch blast preview area and countdown note.
  const eggCell = await page.locator(".piece.owner-1.royal-piece").getAttribute("data-cell");
  await page.locator(".board .square").nth(Number(eggCell)).click();
  await expect(page.locator(".enemy-piece-info")).toContainText(`부화까지 적 턴 종료 ${setup.eggTurns}회`);
  await expect(page.locator(".square.effect-preview-area")).toHaveCount(2);

  // 2) End turn -> Egg hatches in-place into Nova Phoenix with HP 2.
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await expect(page.getByTestId("turn")).toContainText("나의 턴");
  await expect(page.locator(".hatch-badge")).toHaveCount(0);
  await expect(page.locator('.piece-image[data-piece-key="nova_phoenix"]')).toBeVisible();
  await expect(page.locator(".piece.owner-1.royal-piece .piece-stats")).toContainText("♥2");

  // 3) Live first transform (Nova Phoenix -> Divine Egg): check 1-line notice and persistent egg badge.
  expect(setup.preBodyKillSave).not.toBeNull();
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.evaluate(([key, run]) => localStorage.setItem(key, JSON.stringify({ run, developerRun: false })), [BETA_SAVE_KEY, setup.preBodyKillSave!]);
  await page.reload();
  await page.getByRole("button", { name: /1층 리워크 베타 이어하기/ }).click();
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

  // 4) Clear screen for 1F Rework Beta (distinct from campaign/endless).
  expect(setup.victorySave).not.toBeNull();
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.evaluate(([key, run]) => localStorage.setItem(key, JSON.stringify({ run, developerRun: false })), [BETA_SAVE_KEY, setup.victorySave!]);
  await page.reload();
  await page.getByRole("button", { name: /1층 리워크 베타 이어하기/ }).click();
  await expect(page.locator('main[data-phase="victory"]')).toHaveAttribute("data-mode", "floor_one_beta");
  await expect(page.locator(".outcome h2")).toHaveText("1층 리워크 베타 클리어");
  await expect(page.getByTestId("beta-outcome")).toBeVisible();
  await expect(page.getByRole("button", { name: /1층 리워크 베타 다시 시작/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /메인 메뉴로/ })).toBeVisible();
});
