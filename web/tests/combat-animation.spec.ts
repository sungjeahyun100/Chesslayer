import { expect, test } from "@playwright/test";
import {
  buildReflectionMotion,
  combatPresentationSteps,
  combatTiming,
  computeCombatBoardShake,
  REFLECTION_MAX_MOVE_MS,
  REFLECTION_MIN_MOVE_MS,
} from "../src/game/combatPlan";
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
  expect(shot("mortar", "hit")).toMatchObject({
    kind: "blast_shot",
    vfxProfile: { kind: "ExplosiveArc", shells: 1, recoil: "standard" },
    blastShot: { mode: "arc", armCells: [] },
  });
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
    const king = { file: 0, rank: 7 };
    const queen = { file: 4, rank: 3 };
    const game = WebGame.start_expedition_debugger(JSON.stringify({
      floor: 1, seed: 5,
      roster: {
        replace_all: true, king_id: 5,
        upsert: [
          { id: 5, kind: pieces.find((piece) => piece.key === "king")!.kind, origin: king, position: king },
          { id: 200, kind: pieces.find((piece) => piece.key === "queen")!.kind, origin: queen, position: queen },
        ],
      },
    }));
    try {
      game.debug_enter_node("combat", 23);
      localStorage.setItem("chesslayer.expedition-debugger.run.v2", game.export_state());
    } finally {
      game.free();
    }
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
  const fire = page.getByRole("button", { name: /박격포 곡사/ });

  await outOfRange.click();
  await expect(fire).toHaveAttribute("data-cooldown", "3");
  await shooter.click();
  await expect(fire).toHaveAttribute("data-mana-cost", "0");
  await fire.click();
  await expect(target.locator(".aim-target")).toHaveText("80%");
  await page.keyboard.press("Escape");
  await expect(target.locator(".aim-target")).toHaveCount(0);

  await shooter.click();
  await fire.click();
  await target.click();
  await shooter.hover();
  await page.keyboard.press("i");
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

test("buildReflectionMotion compresses collinear paths, schedules bounces, and clamps dynamic duration", () => {
  // c1(58) -> d2(51) -> e3(44) -> f4(37) -> g5(30) -> h6(23) -> g7(14) -> f8(5) -> e7(12)
  const path = [58, 51, 44, 37, 30, 23, 14, 5, 12];
  const motion = buildReflectionMotion(path, [
    { cell: 23, surface: "edge" },
    { cell: 5, surface: "edge" },
  ]);
  expect(motion).not.toBeNull();
  expect(motion!.waypoints).toEqual([58, 23, 5, 12]);
  expect(motion!.segments).toHaveLength(3);
  expect(motion!.bounces).toHaveLength(2);
  expect(motion!.bounces[0].triggerProgress).toBeGreaterThan(0);
  expect(motion!.bounces[0].dwellEndT).toBeGreaterThan(motion!.bounces[0].dwellStartT);
  expect(motion!.bounces[1].dwellEndT).toBeGreaterThan(motion!.bounces[1].dwellStartT);
  expect(motion!.bounces[1].triggerProgress).toBeGreaterThan(motion!.bounces[0].dwellEndT);
  expect(motion!.bounces[1].triggerProgress).toBeLessThan(1);
  expect(motion!.segments[1].startT).toBeGreaterThanOrEqual(motion!.bounces[0].dwellEndT);
  expect(motion!.segments[2].startT).toBeGreaterThanOrEqual(motion!.bounces[1].dwellEndT);
  expect(motion!.moveDuration).toBeGreaterThanOrEqual(REFLECTION_MIN_MOVE_MS);
  expect(motion!.moveDuration).toBeLessThanOrEqual(REFLECTION_MAX_MOVE_MS);
  // Edge contact point pushed slightly toward right edge (x > 7.5) and top edge (y < 0.5).
  expect(motion!.bounces[0].contactPoint.x).toBeGreaterThan(7.5);
  expect(motion!.bounces[1].contactPoint.y).toBeLessThan(0.5);

  // bouncing_knightrider: d4(35) -> e6(20) -> f8(5) [edge bounce] -> h7(15)
  const kr = buildReflectionMotion([35, 20, 5, 15], [{ cell: 5, surface: "edge" }]);
  expect(kr!.waypoints).toEqual([35, 5, 15]);
  expect(kr!.segments).toHaveLength(2);
  expect(kr!.bounces[0].contactPoint.y).toBeLessThan(0.5);

  // bouncing_tempest_rook: d4(35) -> c3(42) [non-bounce bend] -> b3(41) -> a3(40) [edge bounce] -> a4(32) -> a5(24) -> a6(16)
  const tempest = buildReflectionMotion(
    [35, 42, 41, 40, 32, 24, 16],
    [{ cell: 40, surface: "edge" }],
  );
  expect(tempest!.waypoints).toEqual([35, 42, 40, 16]);
  expect(tempest!.segments).toHaveLength(3);
  expect(tempest!.bounces).toHaveLength(1);
  expect(tempest!.bounces[0].cell).toBe(40);
  expect(tempest!.bounces[0].waypointIndex).toBe(2);

  // elastic_body marks post-bounce segments freeTinted = true.
  const freeMotion = buildReflectionMotion(
    [35, 36, 37],
    [{ cell: 35, wall: 27, surface: "elastic_body" }],
  );
  expect(freeMotion!.segments.every((seg) => seg.freeTinted)).toBe(true);
  expect(freeMotion!.moveDuration).toBe(REFLECTION_MIN_MOVE_MS);

  // Non-bouncing move keeps 110ms timing; bouncing move uses dynamic duration.
  const rook = piece(1, "bouncing_rook", 35);
  const plain = firstPlan(
    state([rook]),
    state([{ ...rook, cell: 37 }], [action({ from: 35, destination: 37, result: "none", targets: [{ cell: 37, piece_id: null }], path: [35, 36, 37], area: [] })]),
  );
  expect(plain?.impact).toBe(combatTiming.move);
  expect(plain?.bounces).toBeUndefined();

  const reflected = firstPlan(
    state([rook]),
    state([{ ...rook, cell: 37 }], [action({
      from: 35, destination: 37, result: "none",
      targets: [{ cell: 37, piece_id: null }],
      path: [35, 36, 37],
      bounces: [{ cell: 35, wall: 27, surface: "elastic_body" }],
      area: [],
    })]),
  );
  expect(reflected?.impact).toBeGreaterThanOrEqual(REFLECTION_MIN_MOVE_MS);
  expect(reflected?.impact).toBeLessThanOrEqual(REFLECTION_MAX_MOVE_MS);
  expect(reflected?.reflectionSegments?.every((seg) => seg.freeTinted)).toBe(true);
});

test("pt-bouncing-walls 프리셋에서 벽·탄성체 반사 궤적선과 반사 링이 재생되고 정리된다", async ({ page }) => {
  await page.goto("/expedition-debugger.html");
  await page.getByRole("button", { name: /전투 프리셋 보드/ }).click();
  await page.getByRole("searchbox").fill("반사와 탄성체");
  await page.getByRole("button", { name: "아군으로 바로 시작" }).click();
  await expect(page.getByRole("region", { name: "프리셋 제어" })).toContainText("반사와 탄성체 · 아군");

  // 1) bouncing_rook(d4) -> f4 bouncing off elastic_body(d5)
  const rook = page.locator('.board [data-square="d4"]');
  const f4 = page.locator('.board [data-square="f4"]');
  await rook.click();
  await expect(f4).toHaveAttribute("data-legal", "true");
  await page.clock.install();
  await page.clock.pauseAt(new Date());
  await f4.click();
  await page.clock.runFor(35);
  await expect(page.locator(".combat-reflection-svg")).toBeVisible();
  await expect(page.locator('.combat-bounce-ring.is-free[data-surface="elastic_body"]')).toBeVisible();
  await page.clock.runFor(85);
  await expect(page.locator(".combat-reflection-trail.is-free").first()).toBeAttached();
  await page.clock.runFor(1000);
  await expect(page.locator(".combat-reflection-svg")).toHaveCount(0);
  await expect(page.locator(".combat-bounce-ring")).toHaveCount(0);
  await expect(f4).toHaveAccessibleName(/바운싱 룩/);

  // 2) bouncing_bishop(a3) -> g7 bouncing off top edge(f8)
  const bishop = page.locator('.board [data-square="a3"]');
  const g7 = page.locator('.board [data-square="g7"]');
  await bishop.click();
  await expect(g7).toHaveAttribute("data-legal", "true");
  await g7.click();
  await page.clock.runFor(100);
  await expect(page.locator(".combat-reflection-trail").first()).toBeVisible();
  await page.clock.runFor(130);
  await expect(page.locator('.combat-bounce-ring[data-surface="edge"]')).toBeVisible();
  await page.clock.runFor(1000);
  await expect(page.locator(".combat-reflection-svg")).toHaveCount(0);
  await expect(page.locator(".combat-bounce-ring")).toHaveCount(0);
  await expect(g7).toHaveAccessibleName(/바운싱 비숍/);
});

test("prefers-reduced-motion 환경에서 반사 이동은 연출 DOM 없이 즉시 완료된다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/expedition-debugger.html");
  await page.getByRole("button", { name: /전투 프리셋 보드/ }).click();
  await page.getByRole("searchbox").fill("반사와 탄성체");
  await page.getByRole("button", { name: "아군으로 바로 시작" }).click();
  const bishop = page.locator('.board [data-square="a3"]');
  const g7 = page.locator('.board [data-square="g7"]');
  await bishop.click();
  await g7.click();
  await expect(page.locator(".combat-reflection-trail")).toHaveCount(0);
  await expect(page.locator(".combat-bounce-ring")).toHaveCount(0);
  await expect(page.locator(".combat-moving-piece")).toHaveCount(0);
  await expect(g7).toHaveAccessibleName(/바운싱 비숍/);
});

test("penetrating shot plans sync rays, sequential contact timings, and work for any actor key", () => {
  // 1) 1-ray chained penetration (ap_tank-style): primary hit -> 2 rear hits -> miss stop
  const ap = piece(1, "ap_tank", 51);
  const t0 = piece(2, "pawn", 35);
  const t1 = piece(3, "pawn", 27);
  const t2 = piece(4, "pawn", 19);
  const t3 = piece(5, "rook", 11);
  const apEvent = action({
    action_id: "shoot",
    effect_id: "penetrating_shot",
    actor_id: 1,
    from: 51,
    destination: 51,
    targets: [{ cell: 35, piece_id: 2 }],
    path: [51, 35],
    area: [27, 19, 11],
    result: "hit",
    penetration_rays: [
      {
        direction: [0, -1],
        cells: [27, 19, 11],
        contacts: [
          { cell: 27, piece_id: 3, result: "hit", removed: true },
          { cell: 19, piece_id: 4, result: "hit", removed: true },
          { cell: 11, piece_id: 5, result: "miss", removed: false },
        ],
      },
    ],
  });
  const apPlan = firstPlan(state([ap, t0, t1, t2, t3]), state([ap, t3], [apEvent]));
  expect(apPlan?.kind).toBe("penetrating_shot");
  expect(apPlan?.penetration).toBeDefined();
  expect(apPlan!.penetration!.flightEndMs).toBe(apPlan!.penetration!.breachAtMs);
  expect(apPlan!.impact).toBe(apPlan!.penetration!.breachAtMs);
  expect(apPlan!.penetration!.rayStartMs).toBeGreaterThan(apPlan!.penetration!.breachAtMs);
  expect(apPlan!.penetration!.hitstopMs).toBeGreaterThanOrEqual(30);
  expect(apPlan!.penetration!.hitstopMs).toBeLessThanOrEqual(50);
  expect(apPlan!.penetration!.shatterMs).toBeGreaterThanOrEqual(180);
  expect(apPlan!.penetration!.shatterMs).toBeLessThanOrEqual(250);
  expect(apPlan!.penetration!.trailFadeMs).toBe(200);
  expect(apPlan!.penetration!.scorchMs).toBeGreaterThanOrEqual(500);
  expect(apPlan!.penetration!.scorchMs).toBeLessThanOrEqual(800);
  expect(apPlan!.duration).toBeLessThanOrEqual(combatTiming.penetrationMaxTotal);
  expect(apPlan!.penetration!.rays).toHaveLength(1);
  const apContacts = apPlan!.penetration!.rays[0].contacts;
  expect(apContacts.map((c) => c.result)).toEqual(["hit", "hit", "miss"]);
  const primaryToSecondaryGap = apContacts[0].hitAtMs - apPlan!.penetration!.breachAtMs;
  expect(primaryToSecondaryGap).toBeGreaterThanOrEqual(80);
  expect(primaryToSecondaryGap).toBeLessThanOrEqual(120);
  expect(apContacts[0].hitAtMs).toBeLessThan(apContacts[1].hitAtMs);
  expect(apContacts[1].hitAtMs).toBeLessThan(apContacts[2].hitAtMs);
  expect(apPlan!.victims?.map((v) => v.id)).toEqual([2, 3, 4]);

  // 2) 3-ray fragment penetration played by a non-tank actor (e.g. absorbed ability)
  const boss = piece(1, "tribal_dictator", 51);
  const s1 = piece(3, "pawn", 27);
  const s2 = piece(4, "pawn", 11);
  const l1 = piece(5, "pawn", 26);
  const r1 = piece(6, "pawn", 28);
  const fragEvent = action({
    action_id: "shoot",
    effect_id: "penetrating_shot",
    actor_id: 1,
    from: 51,
    destination: 51,
    targets: [{ cell: 35, piece_id: 2 }],
    path: [51, 35],
    area: [27, 19, 11, 26, 28],
    result: "hit",
    penetration_rays: [
      {
        direction: [0, -1],
        cells: [27, 19, 11],
        contacts: [
          { cell: 27, piece_id: 3, result: "hit", removed: true },
          { cell: 11, piece_id: 4, result: "hit", removed: true },
        ],
      },
      {
        direction: [-1, -1],
        cells: [26, 17, 8],
        contacts: [{ cell: 26, piece_id: 5, result: "hit", removed: true }],
      },
      {
        direction: [1, -1],
        cells: [28],
        contacts: [{ cell: 28, piece_id: 6, result: "miss", removed: false }],
      },
    ],
  });
  const fragPlan = firstPlan(state([boss, t0, s1, s2, l1, r1]), state([boss, r1], [fragEvent]));
  expect(fragPlan?.kind).toBe("penetrating_shot");
  expect(fragPlan?.penetration?.rays).toHaveLength(3);
  expect(fragPlan?.victims?.map((v) => v.id)).toEqual([2, 3, 4, 5]);
  expect(fragPlan?.duration).toBeLessThanOrEqual(combatTiming.penetrationMaxTotal);

  // 3) Primary miss / ward produces zero rays
  for (const res of ["miss", "ward"] as const) {
    const blockedEvent = action({
      action_id: "shoot",
      effect_id: "penetrating_shot",
      actor_id: 1,
      from: 51,
      destination: 51,
      targets: [{ cell: 35, piece_id: 2 }],
      path: [51, 35],
      area: [],
      result: res,
      penetration_rays: [],
    });
    const blockedPlan = firstPlan(state([ap, t0]), state([ap, t0], [blockedEvent]));
    expect(blockedPlan?.kind).toBe("penetrating_shot");
    expect(blockedPlan?.result).toBe(res);
    expect(blockedPlan?.penetration?.hitstopMs).toBe(0);
    expect(blockedPlan?.penetration?.rays).toEqual([]);
    expect(blockedPlan?.victims).toEqual([]);
  }
});

test("pt-penetration-tanks 프리셋에서 철갑·파편 관통 연출이 재생되고 정리된다", async ({ page }) => {
  await page.goto("/expedition-debugger.html");
  await page.getByRole("button", { name: /전투 프리셋 보드/ }).click();
  await page.getByRole("searchbox").fill("관통탄과 파편탄");
  await page.getByRole("button", { name: "아군으로 바로 시작" }).click();
  await expect(page.getByRole("region", { name: "프리셋 제어" })).toContainText("관통탄과 파편탄 · 아군");

  // Trigger AP tank (f4 -> f5)
  const apTank = page.locator('.board [data-square="f4"]');
  const apTarget = page.locator('.board [data-square="f5"]');
  const apSkill = page.getByRole("button", { name: /고속 철갑 관통/ });
  await apTank.click();
  await apSkill.click();
  await expect(apTarget).toHaveClass(/targetable/);

  await page.clock.install();
  await page.clock.pauseAt(new Date());
  await apTarget.click();
  // Mid-flight (~45ms): short blaster bolt in flight + tank recoil
  await page.clock.runFor(45);
  await expect(page.locator('.combat-effects[data-plan-kind="penetrating_shot"]')).toBeVisible();
  await expect(page.locator(".combat-penetrating-bolt").first()).toBeVisible();
  await expect(page.locator(".piece.combat-recoil")).toHaveCount(1);
  // Primary impact (~105ms): single-cell clipped explosion + axial board shake
  await page.clock.runFor(60);
  const apImpact = page.locator(".combat-penetrating-cell-impact").first();
  await expect(apImpact).toBeVisible();
  await expect(apImpact).toHaveCSS("overflow", "hidden");
  await expect(page.locator(".board-stage")).toHaveAttribute("data-board-shake", "primary");
  const sqBox = (await apTarget.boundingBox())!;
  const impactBox = (await apImpact.boundingBox())!;
  expect(Math.abs(impactBox.width - sqBox.width)).toBeLessThanOrEqual(2);
  expect(Math.abs(impactBox.height - sqBox.height)).toBeLessThanOrEqual(2);
  // Follow-up penetration phase (~185ms): slipstream line + shatter shards
  await page.clock.runFor(80);
  await expect(page.locator(".combat-penetrating-slipstream").first()).toBeAttached();
  await expect(page.locator(".combat-penetrating-shard").first()).toBeVisible();
  // Floor scorch lingers past shatter/explosion (~480ms)
  await page.clock.runFor(295);
  await expect(page.locator(".combat-penetrating-scorch").first()).toBeVisible();
  // Complete teardown
  await page.clock.runFor(1100);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
  await expect(page.locator(".board-stage")).not.toHaveAttribute("data-board-shake");

  // Restart preset and trigger Fragment tank (c4 -> c6)
  await page.getByRole("region", { name: "프리셋 제어" }).getByText("다시 시작").click();
  const fragTank = page.locator('.board [data-square="c4"]');
  const fragTarget = page.locator('.board [data-square="c6"]');
  const fragSkill = page.getByRole("button", { name: /다방향 파편 관통/ });
  await fragTank.click();
  await fragSkill.click();
  await expect(fragTarget).toHaveClass(/targetable/);

  await fragTarget.click();
  // Mid-flight (~45ms): short blaster bolt in flight + tank recoil
  await page.clock.runFor(45);
  await expect(page.locator('.combat-effects[data-plan-kind="penetrating_shot"]')).toBeVisible();
  await expect(page.locator(".combat-penetrating-bolt").first()).toBeVisible();
  await expect(page.locator(".piece.combat-recoil")).toHaveCount(1);
  // Primary impact (~110ms): single-cell clipped explosion
  await page.clock.runFor(65);
  const fragImpact = page.locator(".combat-penetrating-cell-impact").first();
  await expect(fragImpact).toBeVisible();
  await expect(fragImpact).toHaveCSS("overflow", "hidden");
  const fragSqBox = (await fragTarget.boundingBox())!;
  const fragImpactBox = (await fragImpact.boundingBox())!;
  expect(Math.abs(fragImpactBox.width - fragSqBox.width)).toBeLessThanOrEqual(2);
  expect(Math.abs(fragImpactBox.height - fragSqBox.height)).toBeLessThanOrEqual(2);
  // Follow-up penetration phase (~190ms): slipstream + shatter shards
  await page.clock.runFor(80);
  await expect(page.locator(".combat-penetrating-slipstream").first()).toBeAttached();
  await expect(page.locator(".combat-penetrating-shard").first()).toBeVisible();
  // Floor scorch lingers past shatter/explosion (~480ms)
  await page.clock.runFor(290);
  await expect(page.locator(".combat-penetrating-scorch").first()).toBeVisible();
  // Complete teardown
  await page.clock.runFor(1100);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
  await expect(page.locator(".board-stage")).not.toHaveAttribute("data-board-shake");
});

test("blast shot plans HE direct and double-barrel arc with cross timings, edge clamping, and miss/ward fallback", () => {
  // 1) HE Tank direct blast (e4=36 -> e6=20) hitting enemy center + ally/enemy orthogonal arms
  const he = piece(1, "he_tank", 36);
  const centerEnemy = piece(2, "pawn", 20);
  const northEnemy = piece(3, "rook", 12);
  const westAlly = { ...piece(4, "pawn", 19), owner: 0 as const };
  const heEvent = action({
    action_id: "shoot",
    effect_id: "blast_shot",
    actor_id: 1,
    from: 36,
    destination: 36,
    targets: [{ cell: 20, piece_id: 2 }],
    path: [36, 20],
    area: [20, 21, 19, 28, 12],
    result: "hit",
  });
  const hePlan = firstPlan(
    state([he, centerEnemy, northEnemy, westAlly]),
    state([he], [heEvent]),
  );
  expect(hePlan?.kind).toBe("blast_shot");
  expect(hePlan?.blastShot?.mode).toBe("direct");
  expect(hePlan?.blastShot?.hitstopMs).toBeGreaterThanOrEqual(30);
  expect(hePlan?.blastShot?.hitstopMs).toBeLessThanOrEqual(50);
  const heGap = hePlan!.blastShot!.crossAtMs - hePlan!.blastShot!.centerHitAtMs;
  expect(heGap).toBeGreaterThanOrEqual(60);
  expect(heGap).toBeLessThanOrEqual(80);
  expect(hePlan!.blastShot!.shatterMs).toBeGreaterThanOrEqual(180);
  expect(hePlan!.blastShot!.shatterMs).toBeLessThanOrEqual(250);
  expect(hePlan!.blastShot!.scorchMs).toBeGreaterThanOrEqual(500);
  expect(hePlan!.blastShot!.scorchMs).toBeLessThanOrEqual(800);
  expect(hePlan!.blastShot!.armCells).toHaveLength(4);
  const northArm = hePlan!.blastShot!.armCells.find((a) => a.cell === 12)!;
  const westArm = hePlan!.blastShot!.armCells.find((a) => a.cell === 19)!;
  expect(northArm.dir.y).toBeCloseTo(-1, 2);
  expect(westArm.dir.x).toBeCloseTo(-1, 2);
  expect(westArm.piece?.owner).toBe(0);
  expect(hePlan!.victims?.map((v) => v.id).sort((a, b) => a - b)).toEqual([2, 3, 4]);

  // 2) Double Barrel parabolic arc (g4=38 -> h6=23, right edge -> 3 in-bounds arms)
  const db = piece(10, "double_barrel", 38);
  const edgeTarget = piece(11, "pawn", 23);
  const edgeNorth = piece(12, "rook", 15);
  const dbEvent = action({
    action_id: "shoot",
    effect_id: "blast_shot",
    actor_id: 10,
    from: 38,
    destination: 38,
    targets: [{ cell: 23, piece_id: 11 }],
    path: [38, 23],
    area: [23, 22, 31, 15],
    result: "hit",
  });
  const dbPlan = firstPlan(state([db, edgeTarget, edgeNorth]), state([db], [dbEvent]));
  expect(dbPlan?.kind).toBe("blast_shot");
  expect(dbPlan?.blastShot?.mode).toBe("double_arc");
  expect(dbPlan?.blastShot?.shell2LaunchMs).toBeGreaterThanOrEqual(30);
  expect(dbPlan?.blastShot?.shell2LaunchMs).toBeLessThanOrEqual(50);
  const dbImpactGap = dbPlan!.blastShot!.centerHitAtMs - dbPlan!.blastShot!.firstHitAtMs;
  expect(dbImpactGap).toBeGreaterThanOrEqual(40);
  expect(dbImpactGap).toBeLessThanOrEqual(60);
  expect(dbPlan?.blastShot?.hitstopMs).toBeGreaterThanOrEqual(40);
  expect(dbPlan?.blastShot?.hitstopMs).toBeLessThanOrEqual(60);
  const dbCrossGap = dbPlan!.blastShot!.crossAtMs - dbPlan!.blastShot!.centerHitAtMs;
  expect(dbCrossGap).toBeGreaterThanOrEqual(60);
  expect(dbCrossGap).toBeLessThanOrEqual(80);
  expect(dbPlan!.blastShot!.armCells).toHaveLength(3);
  expect(dbPlan!.blastShot!.armCells.every((a) => a.cell >= 0 && a.cell < 64 && a.cell !== 23)).toBe(true);

  // 3) Miss / ward produces no cross blast, no hitstop, shorter duration
  for (const res of ["miss", "ward"] as const) {
    const blockedEvent = action({
      action_id: "shoot",
      effect_id: "blast_shot",
      actor_id: 1,
      from: 36,
      destination: 36,
      targets: [{ cell: 20, piece_id: 2 }],
      path: [36, 20],
      area: [],
      result: res,
    });
    const blockedPlan = firstPlan(state([he, centerEnemy]), state([he, centerEnemy], [blockedEvent]));
    expect(blockedPlan?.kind).toBe("blast_shot");
    expect(blockedPlan?.result).toBe(res);
    expect(blockedPlan?.blastShot?.hitstopMs).toBe(0);
    expect(blockedPlan?.blastShot?.armCells).toEqual([]);
    expect(blockedPlan?.duration).toBeLessThan(hePlan!.duration);
  }
});

test("pt-blast-mortar 프리셋에서 고폭탄·쌍열포 십자 폭발 연출이 재생되고 정리된다", async ({ page }) => {
  await page.goto("/expedition-debugger.html");
  await page.getByRole("button", { name: /전투 프리셋 보드/ }).click();
  await page.getByRole("searchbox").fill("박격포와 폭발탄");
  await page.getByRole("button", { name: "아군으로 바로 시작" }).click();
  await expect(page.getByRole("region", { name: "프리셋 제어" })).toContainText("박격포와 폭발탄 · 아군");

  // Trigger HE tank (d4 -> d6, arm hits d7)
  const heTank = page.locator('.board [data-square="d4"]');
  const heTarget = page.locator('.board [data-square="d6"]');
  const heSkill = page.getByRole("button", { name: /고폭탄 사격/ });
  await heTank.click();
  await heSkill.click();
  await expect(heTarget).toHaveClass(/targetable/);

  await page.clock.install();
  await page.clock.pauseAt(new Date());
  await heTarget.click();
  // Mid-flight (~45ms): HE shell + recoil
  await page.clock.runFor(45);
  await expect(page.locator('.combat-effects[data-plan-kind="blast_shot"]')).toBeVisible();
  await expect(page.locator(".combat-he-shell").first()).toBeAttached();
  await expect(page.locator(".piece.combat-recoil")).toHaveCount(1);
  // 1st beat (~110ms): center explosion clipped to d6 + primary shake
  await page.clock.runFor(65);
  const heCenter = page.locator('.combat-blast-cell-impact[data-cell="19"]');
  await expect(heCenter).toBeVisible();
  await expect(heCenter).toHaveCSS("overflow", "hidden");
  await expect(page.locator(".board-stage")).toHaveAttribute("data-board-shake", "primary");
  const heSqBox = (await heTarget.boundingBox())!;
  const heCenterBox = (await heCenter.boundingBox())!;
  expect(Math.abs(heCenterBox.width - heSqBox.width)).toBeLessThanOrEqual(2);
  expect(Math.abs(heCenterBox.height - heSqBox.height)).toBeLessThanOrEqual(2);
  // 2nd beat (~175ms): cross arm impact in d7 (cell 11) + shatter + secondary shake
  await page.clock.runFor(65);
  await expect(page.locator('.combat-blast-cell-impact[data-cell="11"]')).toBeVisible();
  await expect(page.locator(".combat-penetrating-shard").first()).toBeVisible();
  await expect(page.locator(".board-stage")).toHaveAttribute("data-board-shake", "secondary");
  // Floor scorch lingers (~460ms)
  await page.clock.runFor(285);
  await expect(page.locator(".combat-penetrating-scorch").first()).toBeVisible();
  // Complete teardown
  await page.clock.runFor(1100);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
  await expect(page.locator(".board-stage")).not.toHaveAttribute("data-board-shake");

  // Restart preset and trigger Double Barrel (b4 -> a6, left board edge -> 3 in-bounds arms)
  await page.getByRole("region", { name: "프리셋 제어" }).getByText("다시 시작").click();
  const dbTank = page.locator('.board [data-square="b4"]');
  const dbTarget = page.locator('.board [data-square="a6"]');
  const dbSkill = page.getByRole("button", { name: /쌍열 곡사 포격/ });
  await dbTank.click();
  await dbSkill.click();
  await expect(dbTarget).toHaveClass(/targetable/);

  await dbTarget.click();
  // Mid-flight (~60ms): heavy recoil + arcing shells + ground shadows
  await page.clock.runFor(60);
  await expect(page.locator('.combat-effects[data-plan-kind="blast_shot"]')).toBeVisible();
  await expect(page.locator(".piece.combat-recoil-heavy")).toHaveCount(1);
  await expect(page.locator(".combat-arc-shell").first()).toBeAttached();
  await expect(page.locator(".combat-arc-shadow").first()).toBeAttached();
  // 1st beat (~245ms): crater center impact clipped to a6 (cell 16) + vertical primary shake
  await page.clock.runFor(185);
  const dbCenter = page.locator('.combat-blast-cell-impact[data-cell="16"][data-variant="blast_crater"]');
  await expect(dbCenter).toBeVisible();
  await expect(dbCenter).toHaveCSS("overflow", "hidden");
  await expect(page.locator(".board-stage")).toHaveAttribute("data-board-shake", "primary");
  const dbSqBox = (await dbTarget.boundingBox())!;
  const dbCenterBox = (await dbCenter.boundingBox())!;
  expect(Math.abs(dbCenterBox.width - dbSqBox.width)).toBeLessThanOrEqual(2);
  expect(Math.abs(dbCenterBox.height - dbSqBox.height)).toBeLessThanOrEqual(2);
  // 2nd beat (~320ms): 1 center + 3 in-bounds arms (4 total) + shatter + secondary shake
  await page.clock.runFor(75);
  await expect(page.locator(".combat-blast-cell-impact")).toHaveCount(4);
  await expect(page.locator(".combat-penetrating-shard").first()).toBeVisible();
  await expect(page.locator(".board-stage")).toHaveAttribute("data-board-shake", "secondary");
  // Floor scorch lingers (~650ms)
  await page.clock.runFor(330);
  await expect(page.locator(".combat-penetrating-scorch").first()).toBeVisible();
  // Complete teardown
  await page.clock.runFor(1100);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
  await expect(page.locator(".board-stage")).not.toHaveAttribute("data-board-shake");
});

test("ranged VFX profiles strictly separate Tracer firearms from explosive categories", () => {
  const makeShot = (
    key: string,
    effectId: string,
    result: "hit" | "miss",
    area: number[] = [],
    from = 52,
    to = 28,
  ) => {
    const shooter = piece(1, key, from);
    const target = piece(2, "pawn", to);
    const after = state(
      result === "hit" ? [shooter] : [shooter, target],
      [action({
        action_id: "shoot",
        effect_id: effectId,
        from,
        destination: from,
        targets: [{ cell: to, piece_id: 2 }],
        path: [from, to],
        area,
        result,
      })],
    );
    return firstPlan(state([shooter, target]), after)!;
  };

  // Firearms -> Tracer with zero board shake
  for (const key of [
    "pistol_infantry",
    "tribal_dictator",
    "rifleman",
    "sniper",
    "marksman",
    "commando",
    "elite_commando",
    "special_commander",
    "machine_gun_drone",
  ]) {
    const plan = makeShot(key, "direct_shot", "hit", [28]);
    expect(plan.kind, key).toBe("tracer");
    expect(plan.vfxProfile?.kind, key).toBe("Tracer");
    expect(computeCombatBoardShake(plan, plan.impact + 10)).toEqual({ x: 0, y: 0, phase: null });
  }

  // Direct explosive: tank (single-cell) and he_tank (cross blast)
  const tankHit = makeShot("tank", "direct_shot", "hit", [28]);
  expect(tankHit.kind).toBe("blast_shot");
  expect(tankHit.vfxProfile).toEqual({ kind: "ExplosiveDirect", recoil: "standard" });
  expect(tankHit.blastShot?.mode).toBe("direct");
  expect(tankHit.blastShot?.armCells).toEqual([]);
  expect(computeCombatBoardShake(tankHit, tankHit.blastShot!.centerHitAtMs + 10).phase).toBe("primary");

  const tankMiss = makeShot("tank", "direct_shot", "miss", []);
  expect(tankMiss.blastShot?.hitstopMs).toBe(0);
  expect(tankMiss.victims).toEqual([]);
  expect(computeCombatBoardShake(tankMiss, tankMiss.blastShot!.centerHitAtMs + 10)).toEqual({ x: 0, y: 0, phase: null });

  const heHit = makeShot("he_tank", "blast_shot", "hit", [28, 20, 36, 27, 29]);
  expect(heHit.vfxProfile).toEqual({ kind: "ExplosiveDirect", recoil: "standard" });
  expect(heHit.blastShot?.mode).toBe("direct");
  expect(heHit.blastShot?.armCells).toHaveLength(4);

  // Penetrating explosive: ap_tank & fragment_tank
  for (const key of ["ap_tank", "fragment_tank"]) {
    const pen = makeShot(key, "penetrating_shot", "hit", []);
    expect(pen.kind, key).toBe("penetrating_shot");
    expect(pen.vfxProfile, key).toEqual({ kind: "ExplosivePenetrate", recoil: "standard" });
  }

  // Arc explosive: double_barrel (2 shells, heavy recoil), grenade_launcher_drone (1 shell, cross), mortar (1 shell, single-cell)
  const dbHit = makeShot("double_barrel", "blast_shot", "hit", [28, 20, 36, 27, 29], 51, 28);
  expect(dbHit.vfxProfile).toEqual({ kind: "ExplosiveArc", shells: 2, recoil: "heavy" });
  expect(dbHit.blastShot?.mode).toBe("double_arc");

  const glHit = makeShot("grenade_launcher_drone", "blast_shot", "hit", [28, 20, 36, 27, 29]);
  expect(glHit.kind).toBe("blast_shot");
  expect(glHit.vfxProfile).toEqual({ kind: "ExplosiveArc", shells: 1, recoil: "standard" });
  expect(glHit.blastShot?.mode).toBe("arc");
  expect(glHit.blastShot?.armCells).toHaveLength(4);
  expect(computeCombatBoardShake(glHit, glHit.blastShot!.centerHitAtMs + 10).phase).toBe("primary");
  expect(computeCombatBoardShake(glHit, glHit.blastShot!.crossAtMs + 10).phase).toBe("secondary");

  const glMiss = makeShot("grenade_launcher_drone", "blast_shot", "miss", []);
  expect(glMiss.blastShot?.hitstopMs).toBe(0);
  expect(glMiss.blastShot?.armCells).toEqual([]);
  expect(computeCombatBoardShake(glMiss, glMiss.blastShot!.centerHitAtMs + 10)).toEqual({ x: 0, y: 0, phase: null });

  const mortarHit = makeShot("mortar", "direct_shot", "hit", [28]);
  expect(mortarHit.kind).toBe("blast_shot");
  expect(mortarHit.vfxProfile).toEqual({ kind: "ExplosiveArc", shells: 1, recoil: "standard" });
  expect(mortarHit.blastShot?.mode).toBe("arc");
  expect(mortarHit.blastShot?.armCells).toEqual([]);
  expect(computeCombatBoardShake(mortarHit, mortarHit.blastShot!.centerHitAtMs + 10).phase).toBe("primary");

  const mortarMiss = makeShot("mortar", "direct_shot", "miss", []);
  expect(mortarMiss.blastShot?.hitstopMs).toBe(0);
  expect(mortarMiss.victims).toEqual([]);
  expect(computeCombatBoardShake(mortarMiss, mortarMiss.blastShot!.centerHitAtMs + 10)).toEqual({ x: 0, y: 0, phase: null });
});

test("pt-blast-mortar 전차·박격포 및 pt-drones-fallout 유탄 드론이 통합 폭발 VFX로 재생된다", async ({ page }) => {
  await page.goto("/expedition-debugger.html");
  await page.getByRole("button", { name: /전투 프리셋 보드/ }).click();
  await page.getByRole("searchbox").fill("박격포와 폭발탄");
  await page.getByRole("button", { name: "아군으로 바로 시작" }).click();

  await page.clock.install();
  await page.clock.pauseAt(new Date());

  // 1) Basic tank (f4 -> f5): direct shell, recoil, single-cell clipped impact
  const tank = page.locator('.board [data-square="f4"]');
  const tankTarget = page.locator('.board [data-square="f5"]');
  await tank.click();
  await page.getByRole("button", { name: /전차 주포/ }).click();
  await expect(tankTarget).toHaveClass(/targetable/);
  await tankTarget.click();
  await page.clock.runFor(40);
  await expect(page.locator('.combat-effects[data-plan-kind="blast_shot"]')).toBeVisible();
  await expect(page.locator(".combat-he-shell")).toHaveCount(1);
  await expect(page.locator(".piece.combat-recoil")).toHaveCount(1);
  await page.clock.runFor(70);
  const tankImpact = page.locator('.combat-blast-cell-impact[data-cell="29"]');
  await expect(tankImpact).toBeVisible();
  await expect(tankImpact).toHaveCSS("overflow", "hidden");
  await expect(page.locator(".combat-blast-cell-impact")).toHaveCount(1);
  await page.clock.runFor(1100);
  await expect(page.locator(".combat-effects")).toHaveCount(0);

  // 2) Mortar (h4 -> h7): single parabolic arc shell + ground shadow + crater impact
  const mortar = page.locator('.board [data-square="h4"]');
  const mortarTarget = page.locator('.board [data-square="h7"]');
  await mortar.click();
  await page.getByRole("button", { name: /박격포 곡사/ }).click();
  await expect(mortarTarget).toHaveClass(/targetable/);
  await mortarTarget.click();
  await page.clock.runFor(60);
  await expect(page.locator('.combat-effects[data-plan-kind="blast_shot"]')).toBeVisible();
  await expect(page.locator(".combat-arc-shell")).toHaveCount(1);
  await expect(page.locator(".combat-arc-shadow")).toHaveCount(1);
  await expect(page.locator(".piece.combat-recoil")).toHaveCount(1);
  await page.clock.runFor(165);
  const mortarImpact = page.locator('.combat-blast-cell-impact[data-cell="15"]');
  await expect(mortarImpact).toBeVisible();
  await expect(mortarImpact).toHaveCSS("overflow", "hidden");
  await page.clock.runFor(1100);
  await expect(page.locator(".combat-effects")).toHaveCount(0);

  // 3) Grenade launcher drone in pt-drones-fallout (b4 -> b6): single arc shell + cross blast
});

test("pt-drones-fallout 유탄 드론이 단일 곡사 폭발 VFX로 재생된다", async ({ page }) => {
  await page.goto("/expedition-debugger.html");
  await page.getByRole("button", { name: /전투 프리셋 보드/ }).click();
  await page.getByRole("searchbox").fill("드론과 방사성 낙진");
  await page.getByRole("button", { name: "아군으로 바로 시작" }).click();
  const glDrone = page.locator('.board [data-square="b4"]');
  const glTarget = page.locator('.board [data-square="b6"]');
  await glDrone.click();
  await page.getByRole("button", { name: /유탄 발사/ }).click();
  await expect(glTarget).toHaveClass(/targetable/);
  await page.clock.install();
  await page.clock.pauseAt(new Date());
  await glTarget.click();
  await page.clock.runFor(60);
  await expect(page.locator('.combat-effects[data-plan-kind="blast_shot"]')).toBeVisible();
  await expect(page.locator(".combat-arc-shell")).toHaveCount(1);
  await expect(page.locator(".combat-arc-shadow")).toHaveCount(1);
  await page.clock.runFor(155);
  await expect(page.locator('.combat-blast-cell-impact[data-cell="17"]')).toBeVisible();
  await page.clock.runFor(120);
  const glResult = await page.locator('.combat-blast-cell-impact[data-cell="17"]').getAttribute("data-result");
  if (glResult === "hit") {
    expect(await page.locator(".combat-blast-cell-impact").count()).toBeGreaterThan(1);
  }
  await page.clock.runFor(1100);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
});
