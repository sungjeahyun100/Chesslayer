import { expect, test } from "@playwright/test";
import { combatPlan, combatPresentationSteps } from "../src/game/combatPlan";
import { statusChanges } from "../src/game/statusVisuals";
import type { CombatEvent, Piece, Snapshot } from "../src/types";
import { startSimulator } from "./helpers/uiRuns";

const piece = (id: number, key: string, cell: number, ward = false): Piece => ({
  id, key, cell, ward, kind: id, owner: id === 1 ? 0 : 1,
  name: key, description: "", square: "", royal: false, self_defense: false,
  temporary_upgrade: false, limiter: null, absorbed_moves: [], statuses: [], dice_roll: null,
});
const state = (pieces: Piece[], log: string[] = []): Snapshot =>
  ({ phase: "combat", pieces, log } as Snapshot);

test("status feedback follows actual simultaneous changes, not piece movement", () => {
  const before = state([piece(1, "king", 52), { ...piece(2, "king", 4, true), statuses: ["광기 1", "죄책감 2"] }]);
  const after = { ...state([piece(1, "king", 44), { ...piece(2, "king", 12), ward: false,
    statuses: ["광기 2", "민첩 1"] }]), combat_events: [{ kind: "status_triggered" as const,
      piece_id: 2, cell: 12, status: "ward" as const }] };
  expect(statusChanges(before, after)).toEqual([
    { pieceId: 2, cell: 12, kind: "ward", event: "trigger" },
    { pieceId: 2, cell: 12, kind: "madness", event: "stack" },
    { pieceId: 2, cell: 12, kind: "agility", event: "apply" },
    { pieceId: 2, cell: 12, kind: "guilt", event: "remove" },
  ]);
  expect(statusChanges(before, state([{ ...before.pieces[0], cell: 44 }, before.pieces[1]]))).toEqual([]);
  const lower = state([{ ...before.pieces[1], statuses: ["광기 1", "죄책감 1"] }]);
  expect(statusChanges(state([before.pieces[1]]), lower)).toEqual([]);
});

test("death threshold trigger is reported even when the piece disappears", () => {
  const before = state([{ ...piece(1, "king", 52), statuses: ["죽음의 문턱"] }]);
  const after = { ...state([]), combat_events: [{ kind: "status_triggered" as const,
    piece_id: 1, cell: 52, status: "death_threshold" as const }] };
  expect(statusChanges(before, after)).toEqual([{ pieceId: 1, cell: 52, kind: "death_threshold", event: "trigger" }]);
});

test("the presentation plan follows the engine result for a guarded capture and a missed shot", () => {
  const attacker = piece(1, "knight", 52);
  const guarded = piece(2, "king", 36, true);
  const before = state([attacker, guarded]);
  const after = state([attacker, { ...guarded, ward: false }], ["가호: 공격을 막았습니다."]);
  const capture = combatPlan(before, after, { type: "move", from: 52, to: 36 });
  expect(capture).toMatchObject({ kind: "return", result: "ward" });
  const corpse = combatPlan(state([attacker, { ...guarded, ward: false }]), state([attacker, { ...guarded, key: "corpse", ward: false }]),
    { type: "move", from: 52, to: 36 });
  expect(corpse).toMatchObject({ kind: "return", result: "corpse" });

  const shooter = piece(1, "machine_gun_drone", 52);
  const target = piece(2, "king", 36);
  const shot = combatPlan(state([shooter, target]), state([shooter, target], ["사격 빗나감"]),
    { type: "special_action", from: 52, to: 36 });
  expect(shot).toMatchObject({ kind: "tracer", result: "miss" });
  const newShooter = { ...shooter, key: "new_variant" };
  expect(combatPlan(state([newShooter, target]), state([newShooter, target], ["사격 빗나감"]),
    { type: "enemy_ability_selected", from: 52, ability: "shoot", targets: [36] })).toMatchObject({ kind: "tracer", result: "miss" });
  const fullLog = Array.from({ length: 60 }, (_, index) => `이전 기록 ${index}`);
  const capped = combatPlan(state([shooter, target], fullLog),
    state([shooter, target], [...fullLog.slice(1), "사격 빗나감"]),
    { type: "special_action", from: 52, to: 36 });
  expect(capped?.result).toBe("miss");
  const pistol = combatPlan(state([piece(1, "pistol_infantry", 52), target]),
    state([piece(1, "pistol_infantry", 52)]), { type: "special_action", from: 52, to: 36 });
  expect(pistol).toMatchObject({ kind: "tracer", count: 1, result: "hit" });
  const mortar = combatPlan(state([piece(1, "mortar", 52), target]),
    state([piece(1, "mortar", 52)]), { type: "special_action", from: 52, to: 36 });
  expect(mortar).toMatchObject({ kind: "mortar" });
  const boss = piece(1, "tribal_dictator", 52);
  expect(combatPlan(state([boss, target]), state([boss, target]),
    { type: "enemy_step_selected", from: 52, index: 0 }, { enemyTarget: 36 })).toBeNull();
  expect(combatPlan(state([boss, target]), state([boss, target], ["부족의 독재자: 3갈래 샷건 발사"]),
    { type: "enemy_step_selected", from: 52, index: 0 }, { enemyTarget: 36 }))
    .toBeNull();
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
  const plan = combatPlan(state([boss, ...targets]), after,
    { type: "enemy_step_selected", from: 28, index: 0 });
  expect(plan).toMatchObject({ kind: "shotgun", origin: 28, target: 20, blast: event.area, shotgun: event });
  expect(plan?.victims?.map((victim) => victim.id)).toEqual([1]);
  expect(plan?.blast).not.toContain(4); // The second ray stops at its first blocker.
});

test("a real hit and automatic hook play in order without revealing the pulled square before the chain arrives", () => {
  const shooter = piece(13, "rifleman", 52);
  const boss = piece(100, "tribal_dictator", 4);
  const before = { ...state([shooter, boss]), turn: 0 };
  const after: Snapshot = { ...state([{ ...shooter, cell: 11 }, boss], ["소총수 사격 명중 (80%)."]),
    turn: 1, combat_events: [{ kind: "chain_pull", boss_id: 100, boss_cell: 4, piece_id: 13, from: 52, to: 11 }] };
  const steps = combatPresentationSteps(before, after, { type: "special_action", from: 52, to: 4 });
  expect(steps.map((step) => step.plan.kind)).toEqual(["tracer", "chain"]);
  expect(steps[0].after.pieces.find((entry) => entry.id === 13)?.cell).toBe(52);
  expect(steps[1].plan).toMatchObject({ origin: 4, chain: { from: 52, to: 11, piece: { id: 13 } } });
  expect(steps[1].after).toBe(after);
  expect(before.pieces[0].cell).toBe(52);
  const missed = { ...before, turn: 1, log: ["사격 빗나감"], combat_events: [] };
  expect(combatPresentationSteps(before, missed, { type: "special_action", from: 52, to: 4 })
    .map((step) => step.plan.kind)).toEqual(["tracer"]);
});

test("행마 애니메이션 중에는 입력이 잠기고 끝나면 확정된 칸이 표시된다", async ({ page }) => {
  await startSimulator(page, { deck: ["pawn_order"], relics: [] });
  const pawn = page.locator('.board [data-square="a2"]');
  await page.locator(".hand [data-card-id]").click();
  await pawn.click();
  await pawn.click();
  const destination = page.locator('.board [data-square="a3"]');
  await expect(destination).toHaveAttribute("data-legal", "true");
  await page.clock.install();
  await page.clock.pauseAt(new Date());
  await destination.click();
  await expect(page.locator(".combat-moving-piece")).toBeVisible();
  await expect(page.locator(".board .square:enabled")).toHaveCount(0);
  await page.clock.runFor(1000);
  await expect(page.locator(".combat-moving-piece")).toHaveCount(0);
  await expect(destination).toHaveAccessibleName(/백 폰/);
  await expect(destination).toBeEnabled();
});

test("실전 전투에서 능력 대상으로 표시된 칸을 선택해 자폭한다", async ({ page }) => {
  await startSimulator(page, { deck: ["major_order"], relics: [], upgrades: { 2: 72 } });
  const from = page.locator('.board [data-square="b1"]');
  await expect(from).toHaveAccessibleName(/수류탄 드론/);
  await page.locator(".hand [data-card-id]").click();
  await from.click();
  await from.click();

  await page.getByRole("button", { name: /십자포화 자폭/ }).click();
  await expect(from).toHaveClass(/blast-preview/);
  await expect(from).not.toHaveAttribute("data-legal", "true");
  await from.click();
  await expect(from).toHaveAccessibleName(/빈 칸/);
});
