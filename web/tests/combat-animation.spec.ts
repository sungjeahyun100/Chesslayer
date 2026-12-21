import { expect, test } from "@playwright/test";
import { combatPresentationSteps } from "../src/game/combatPlan";
import { statusChanges } from "../src/game/statusVisuals";
import type { CombatEvent, Piece, Snapshot } from "../src/types";
import { startAtNode, startSimulator } from "./helpers/uiRuns";

const piece = (id: number, key: string, cell: number, ward = false): Piece => ({
  id, key, cell, ward, kind: id, owner: id === 1 ? 0 : 1,
  name: key, description: "", square: "", royal: false, self_defense: false, absorbed_moves: [], statuses: [], dice_roll: null,
});
const state = (pieces: Piece[], combat_events: CombatEvent[] = [], log: string[] = []): Snapshot =>
  ({ phase: "combat", pieces, log, combat_events } as Snapshot);
const status = (id: string, stacks = 1) => ({ id, stacks, label: "Translated status" });
type ActionEvent = Extract<CombatEvent, { kind: "action_resolved" }>;
const action = (details: Partial<ActionEvent>): ActionEvent => ({
  kind: "action_resolved", action_id: "move", effect_id: "take", actor_id: 1, from: 52,
  targets: [{ cell: 36, piece_id: 2 }], destination: 52, result: "hit", path: [52, 36], area: [36], ...details,
});
const firstPlan = (before: Snapshot, after: Snapshot) => combatPresentationSteps(before, after)[0]?.plan;

test("status feedback follows actual simultaneous changes, not piece movement", () => {
  const before = state([piece(1, "king", 52), { ...piece(2, "king", 4, true), statuses: [status("madness"), status("guilt", 2)] }]);
  const after = { ...state([piece(1, "king", 44), { ...piece(2, "king", 12), ward: false,
    statuses: [status("madness", 2), status("blessing")] }]), combat_events: [{ kind: "status_triggered" as const,
      piece_id: 2, cell: 12, status: "ward" as const }] };
  expect(statusChanges(before, after)).toEqual([
    { pieceId: 2, cell: 12, kind: "ward", event: "trigger" },
    { pieceId: 2, cell: 12, kind: "blessing", event: "apply" },
    { pieceId: 2, cell: 12, kind: "madness", event: "stack" },
    { pieceId: 2, cell: 12, kind: "guilt", event: "remove" },
  ]);
  expect(statusChanges(before, state([{ ...before.pieces[0], cell: 44 }, before.pieces[1]]))).toEqual([]);
  const lower = state([{ ...before.pieces[1], statuses: [status("madness"), status("guilt")] }]);
  expect(statusChanges(state([before.pieces[1]]), lower)).toEqual([]);
});

test("death threshold trigger is reported even when the piece disappears", () => {
  const before = state([{ ...piece(1, "king", 52), statuses: [status("death_threshold")] }]);
  const after = { ...state([]), combat_events: [{ kind: "status_triggered" as const,
    piece_id: 1, cell: 52, status: "death_threshold" as const }] };
  expect(statusChanges(before, after)).toEqual([{ pieceId: 1, cell: 52, kind: "death_threshold", event: "trigger" }]);
});

test("the presentation plan follows the engine result for a guarded capture and a missed shot", () => {
  const attacker = piece(1, "knight", 52);
  const guarded = piece(2, "king", 36, true);
  const before = state([attacker, guarded]);
  const after = state([attacker, { ...guarded, ward: false }], [action({ result: "ward" })]);
  expect(firstPlan(before, after)).toMatchObject({ kind: "return", result: "ward" });
  const corpse = state([attacker, { ...guarded, key: "corpse", ward: false }], [action({ result: "corpse" })]);
  expect(firstPlan(before, corpse)).toMatchObject({ kind: "return", result: "corpse" });

  const remote = state([{ ...attacker, cell: 28 }], [action({ destination: 28, path: [52, 28] })]);
  expect(firstPlan(before, remote)).toMatchObject({ kind: "move", target: 28, impactCell: 36, victim: { id: 2 } });

  const target = piece(2, "king", 36);
  function shot(key: string, result: "hit" | "miss") {
    const shooter = piece(1, key, 52);
    const remaining = result === "hit" ? [shooter] : [shooter, target];
    const after = state(remaining, [action({ action_id: "shoot", effect_id: "direct_shot", result })], ["Unrelated log"]);
    return firstPlan(state([shooter, target]), after);
  }
  expect(shot("machine_gun_drone", "miss")).toMatchObject({ kind: "tracer", result: "miss", count: 10 });
  expect(shot("new_variant", "miss")).toMatchObject({ kind: "tracer", result: "miss" });
  expect(shot("pistol_infantry", "hit")).toMatchObject({ kind: "tracer", count: 1, result: "hit" });
  expect(shot("mortar", "hit")).toMatchObject({ kind: "mortar" });
  const boss = piece(1, "tribal_dictator", 52);
  const bossState = state([boss, target], [], ["부족의 독재자: 3갈래 샷건 발사", "사격 빗나감"]);
  expect(firstPlan(bossState, bossState)).toBeUndefined();
});

test("shotgun presentation uses all engine rays and individual results without inferring from a log or target marker", () => {
  const boss = piece(100, "tribal_dictator", 28);
  const targets = [piece(1, "pawn", 19), piece(2, "king", 12, true), piece(3, "rook", 21)];
  const event: CombatEvent = { kind: "shotgun", actor_id: 100, from: 28, toward: 20,
    area: [19, 20, 12, 21], rays: [
      { direction: [-1, -1], cells: [19] },
      { direction: [0, -1], cells: [20, 12] },
      { direction: [1, -1], cells: [21] },
    ], hits: [
      { cell: 19, piece_id: 1, result: "hit" },
      { cell: 12, piece_id: 2, result: "ward" },
      { cell: 21, piece_id: 3, result: "miss" },
    ] };
  const after = { ...state([boss, { ...targets[1], ward: false }, targets[2]]), combat_events: [event] };
  const plan = firstPlan(state([boss, ...targets]), after);
  expect(plan).toMatchObject({ kind: "shotgun", origin: 28, target: 20, blast: event.area, shotgun: event });
  expect(plan?.victims?.map((victim) => victim.id)).toEqual([1]);
  expect(plan?.blast).not.toContain(4); // The second ray stops at its first blocker.
});

test("a real hit and automatic hook play in order without revealing the pulled square before the chain arrives", () => {
  const shooter = piece(13, "rifleman", 52);
  const boss = piece(100, "tribal_dictator", 4);
  const before = { ...state([shooter, boss]), turn: 0 };
  const shoot = action({ actor_id: 13, action_id: "shoot", effect_id: "direct_shot", targets: [{ cell: 4, piece_id: 100 }], path: [52, 4], area: [4] });
  const after: Snapshot = { ...state([{ ...shooter, cell: 11 }, boss]), turn: 1, combat_events: [
    shoot, { kind: "chain_pull", boss_id: 100, boss_cell: 4, piece_id: 13, from: 52, to: 11 },
  ] };
  const steps = combatPresentationSteps(before, after);
  expect(steps.map((step) => step.plan.kind)).toEqual(["tracer", "chain"]);
  expect(steps[0].after.pieces.find((entry) => entry.id === 13)?.cell).toBe(52);
  expect(steps[1].plan).toMatchObject({ origin: 4, chain: { from: 52, to: 11, piece: { id: 13 } } });
  expect(steps[1].after).toBe(after);
  expect(before.pieces[0].cell).toBe(52);
  const missed = state([shooter, boss], [action({ ...shoot, result: "miss" })]);
  expect(combatPresentationSteps(before, missed).map((step) => step.plan.kind)).toEqual(["tracer"]);
});

test("행마 애니메이션 중에는 입력이 잠기고 끝나면 확정된 칸이 표시된다", async ({ page }) => {
  await startSimulator(page, { encounter: 0 });
  const queen = page.locator('.board [data-square="d1"]');
  await queen.click();
  const destination = page.locator('.board [data-square="d2"]');
  await expect(destination).toHaveAttribute("data-legal", "true");
  await page.clock.install();
  await page.clock.pauseAt(new Date());
  await destination.click();
  await expect(page.locator(".combat-moving-piece")).toBeVisible();
  await expect(page.locator(".board .square:enabled")).toHaveCount(0);
  await page.clock.runFor(1000);
  await expect(page.locator(".combat-moving-piece")).toHaveCount(0);
  await expect(destination).toHaveAccessibleName(/백 퀸/);
  await expect(destination).toBeEnabled();
});

test("적 Worker가 선택한 소총 사격이 탄도 애니메이션으로 표시된다", async ({ page }) => {
  await page.goto("/expedition-debugger.html");
  await page.evaluate(async () => {
    const { default: init, WebGame, expedition_debug_piece_catalog } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const pieces = JSON.parse(expedition_debug_piece_catalog()) as { key: string; kind: number }[];
    const pawn = { file: 4, rank: 2 };
    for (let seed = 1; seed <= 16; seed++) {
      const game = WebGame.start_expedition_debugger(JSON.stringify({
        floor: 1, seed,
        roster: { upsert: [{ id: 200, kind: pieces.find((piece) => piece.key === "pawn")!.kind, origin: pawn, position: pawn }] },
      }));
      try {
        const state = JSON.parse(game.debug_enter_node("combat", 23)) as Snapshot;
        if (state.enemy_intents.some((intent) => intent.type === "ability" && intent.ability === "shoot")) {
          localStorage.setItem("chesslayer.expedition-debugger.run.v2", game.export_state());
          return;
        }
      } finally {
        game.free();
      }
    }
    throw new Error("소총 사격을 예고하는 시작 전투를 찾지 못했습니다.");
  });
  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await expect(page.locator(".combat-effects .combat-projectiles")).toBeVisible();
  await expect(page.getByTestId("turn")).toContainText("나의 턴");
});

test("박격포병 검사에 기본 쿨타임과 발사 후 남은 쿨타임이 표시된다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await startAtNode(page, "combat", {
    encounter: 3,
    pieces: [{ key: "mortar", file: 0, rank: 6 }, { key: "mortar", file: 7, rank: 7 }],
  });
  const outOfRange = page.locator('.board [data-square="h1"]');
  const shooter = page.locator('.board [data-square="a2"]');
  const target = page.locator('.board [data-square="a7"]');
  const inspector = page.getByRole("region", { name: "아군 기물 정보" });

  await outOfRange.click();
  await expect(inspector).toContainText("기본 쿨타임 3턴");
  await shooter.click();
  const fire = inspector.getByRole("button", { name: /박격포 곡사/ });
  await expect(fire.locator(".ability-meta-chip.mana")).toHaveText("능력 마나 0");
  await fire.click();
  await expect(target.locator(".aim-target")).toHaveText("80%");
  await page.keyboard.press("Escape");
  await expect(target.locator(".aim-target")).toHaveCount(0);

  await shooter.click();
  await fire.click();
  await target.click();
  await shooter.click({ button: "right" });
  const detail = page.getByRole("dialog", { name: "박격포병 상세정보" });
  await expect(detail.locator(".ability-cost-pill.cooldown strong")).toHaveText("3턴");
  await expect(detail.locator(".ability-cost-pill.cooldown-remaining strong")).toHaveText("3턴");
  await expect(detail.locator(".ability-cost-pill.mana strong")).toHaveText("0");
});

test("실전 전투에서 능력 대상으로 표시된 칸을 선택해 자폭한다", async ({ page }) => {
  await startAtNode(page, "combat", { encounter: 0, pieces: [{ key: "drone", file: 1, rank: 7 }] });
  const from = page.locator('.board [data-square="b1"]');
  await expect(from).toHaveAccessibleName(/수류탄 드론/);
  await from.click();

  await page.getByRole("button", { name: /십자포화 자폭/ }).click();
  await expect(from).toHaveClass(/blast-preview/);
  await expect(from).not.toHaveAttribute("data-legal", "true");
  const previewCount = await page.locator(".square.blast-preview").count();
  await page.clock.install();
  await page.clock.pauseAt(new Date());
  await from.click();
  await expect(page.locator(".combat-explosion.blast")).toBeVisible();
  await expect(page.locator(".combat-blast-cell")).toHaveCount(previewCount);
  await page.clock.runFor(1000);
  await expect(from).toHaveAccessibleName(/빈 칸/);
});
