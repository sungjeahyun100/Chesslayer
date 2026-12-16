import { expect, test } from "@playwright/test";
import { combatPresentationSteps, disclosedEnemyMove } from "../src/game/combatPlan";
import { idleInput, inputPolicy } from "../src/game/inputState";
import type { CompendiumSquad } from "../src/Compendium";
import type { CombatEvent, Piece, Snapshot } from "../src/types";
import { startSimulator } from "./helpers/uiRuns";

const CAMPAIGN_SAVE_KEY = "chesslayer.run.v1";

const makePiece = (
  id: number,
  key: string,
  cell: number,
  owner = 1,
  stats?: Partial<NonNullable<Piece["stats"]>>,
): Piece => ({
  id,
  key,
  cell,
  owner,
  kind: id,
  name: key,
  description: "",
  square: "",
  royal: id === 100 || id === 1,
  ward: false,
  self_defense: false,
  temporary_upgrade: false,
  limiter: null,
  absorbed_moves: [],
  statuses: [],
  dice_roll: null,
  stats: stats
    ? { health: 3, max_health: 3, attack: 1, move_rights: 1, disarmed: false, name: null, ...stats }
    : undefined,
});

const makeState = (
  pieces: Piece[],
  combat_events: CombatEvent[] = [],
  extra: Partial<Snapshot> = {},
): Snapshot =>
  ({ phase: "combat", turn: 1, pieces, log: [], combat_events, ...extra } as unknown as Snapshot);

test("1층 모노피스 몬스터 8종의 연출 계획은 effect_id와 엔진 이벤트만으로 결정된다", () => {
  const actor = { ...makePiece(100, "unknown_key", 4, 1), name: "임의의 적" };
  const king = makePiece(1, "king", 60, 0);
  const pawn = { ...makePiece(12, "pawn", 51, 0), royal: false };
  const pawn2 = { ...makePiece(13, "pawn", 52, 0), royal: false };

  // 1. 순간이동자: 위치 쉬프트 (슬라이딩 아님, 두 기물 동시 재등장)
  const shiftEvent: CombatEvent = {
    kind: "action_resolved", action_id: "position_shift", effect_id: "position_shift",
    actor_id: 100, from: 4, targets: [{ cell: 60, piece_id: 1 }], destination: 60,
    result: "none", path: [4], area: [],
    relocations: [{ piece_id: 100, from: 4, to: 60 }, { piece_id: 1, from: 60, to: 4 }],
  };
  const shiftSteps = combatPresentationSteps(
    makeState([actor, king]),
    makeState([{ ...actor, cell: 60 }, { ...king, cell: 4 }], [shiftEvent]),
  );
  expect(shiftSteps).toHaveLength(1);
  expect(shiftSteps[0].plan.kind).toBe("position_shift");
  expect(shiftSteps[0].plan.relocations?.map((r) => [r.piece.id, r.from, r.to])).toEqual([
    [100, 4, 60],
    [1, 60, 4],
  ]);

  // 2. 유령 임산부: 이동 시 시체 생성 + 불평등 교환
  const corpseMoveEvent: CombatEvent = {
    kind: "action_resolved", action_id: "move", effect_id: "take_move",
    actor_id: 100, from: 4, targets: [{ cell: 20, piece_id: null }], destination: 20,
    result: "none", path: [4, 12, 20], area: [],
    corpse_changes: [{ piece_id: 2000000, cell: 4, change: "created" }],
  };
  const corpse = { ...makePiece(2000000, "corpse", 4, 2), royal: false };
  const ghostMoveSteps = combatPresentationSteps(
    makeState([actor, pawn]),
    makeState([{ ...actor, cell: 20 }, corpse, pawn], [corpseMoveEvent]),
  );
  expect(ghostMoveSteps).toHaveLength(1);
  expect(ghostMoveSteps[0].plan).toMatchObject({
    kind: "move",
    path: [4, 12, 20],
    corpseChanges: [{ piece_id: 2000000, cell: 4, change: "created" }],
  });

  const exchangeEvent: CombatEvent = {
    kind: "action_resolved", action_id: "unequal_exchange", effect_id: "unequal_exchange",
    actor_id: 100, from: 20, targets: [], destination: 20, result: "hit", path: [20], area: [4],
    hits: [{ cell: 51, piece_id: 12, hp_before: 1, hp_after: 0 }],
    corpse_changes: [{ piece_id: 2000000, cell: 4, change: "consumed" }],
    removals: [{ piece_id: 12, cell: 51 }],
  };
  const exchangeSteps = combatPresentationSteps(
    makeState([{ ...actor, cell: 20 }, corpse, pawn]),
    makeState([{ ...actor, cell: 20 }], [exchangeEvent]),
  );
  expect(exchangeSteps).toHaveLength(1);
  expect(exchangeSteps[0].plan).toMatchObject({
    kind: "unequal_exchange",
    effectId: "unequal_exchange",
    corpseChanges: [{ piece_id: 2000000, cell: 4, change: "consumed" }],
    hits: [{ cell: 51, piece_id: 12, hp_before: 1, hp_after: 0 }],
  });
  expect(exchangeSteps[0].plan.victims?.map((v) => v.id)).toEqual([12]);

  // 3. 혈귀: 흡혈 (피해 + 초과 체력 회복 / 가호 무효)
  const vampHitEvent: CombatEvent = {
    kind: "action_resolved", action_id: "vampirism", effect_id: "vampirism",
    actor_id: 100, from: 36, targets: [{ cell: 51, piece_id: 12 }], destination: 36,
    result: "hit", path: [36], area: [],
    hits: [{ cell: 51, piece_id: 12, hp_before: 1, hp_after: 0 }, { cell: 36, piece_id: 100, hp_before: 3, hp_after: 5 }],
    removals: [{ piece_id: 12, cell: 51 }],
  };
  const vampSteps = combatPresentationSteps(
    makeState([{ ...actor, cell: 36 }, pawn]),
    makeState([{ ...actor, cell: 36 }], [vampHitEvent]),
  );
  expect(vampSteps).toHaveLength(1);
  expect(vampSteps[0].plan).toMatchObject({ kind: "vampirism", result: "hit", origin: 36, target: 51 });
  expect(vampSteps[0].plan.victims?.map((v) => v.id)).toEqual([12]);

  const vampWardEvent: CombatEvent = { ...vampHitEvent, result: "ward", hits: undefined, removals: undefined };
  const vampWardSteps = combatPresentationSteps(
    makeState([{ ...actor, cell: 36 }, { ...pawn, ward: true }]),
    makeState([{ ...actor, cell: 36 }, pawn], [vampWardEvent]),
  );
  expect(vampWardSteps[0].plan).toMatchObject({ kind: "vampirism", result: "ward" });

  // 4. 은신비숍: concealed_impact & 무음 이동
  const concealedHit: CombatEvent = {
    kind: "concealed_impact",
    targets: [{ cell: 51, piece_id: 12 }],
    result: "hit",
    hits: [{ cell: 51, piece_id: 12, hp_before: 1, hp_after: 0 }],
    removals: [{ piece_id: 12, cell: 51 }],
  };
  const concealedHitSteps = combatPresentationSteps(
    makeState([pawn], [], { concealed_enemies: [{ id: 100, kind: 107, key: "stealth_bishop", name: "은신비숍", description: "", royal: true, effect_id: "conceal_position" }] }),
    makeState([], [concealedHit], { turn: 0, concealed_enemies: [{ id: 100, kind: 107, key: "stealth_bishop", name: "은신비숍", description: "", royal: true, effect_id: "conceal_position" }] }),
  );
  expect(concealedHitSteps).toHaveLength(1);
  expect(concealedHitSteps[0].plan).toMatchObject({ kind: "concealed_impact", target: 51 });
  expect(concealedHitSteps[0].plan.actor).toBeUndefined();

  const silentSteps = combatPresentationSteps(
    makeState([pawn], [], { turn: 1, concealed_enemies: [{ id: 100, kind: 107, key: "stealth_bishop", name: "은신비숍", description: "", royal: true, effect_id: "conceal_position" }] }),
    makeState([pawn], [], { turn: 0, concealed_enemies: [{ id: 100, kind: 107, key: "stealth_bishop", name: "은신비숍", description: "", royal: true, effect_id: "conceal_position" }] }),
  );
  expect(silentSteps).toHaveLength(1);
  expect(silentSteps[0].plan.kind).toBe("concealed_shift");

  const concealedEntry = {
    id: 100, kind: 107, key: "stealth_bishop", name: "은신비숍",
    description: "", royal: true, effect_id: "conceal_position" as const,
  };
  const bishop = makePiece(100, "stealth_bishop", 43, 1, { health: 1, max_health: 1, attack: 1, move_rights: 0 });
  const rook = { ...makePiece(10, "rook", 59, 0), royal: false };
  const knight = { ...makePiece(11, "knight", 43, 0), royal: false };
  const watcher = { ...makePiece(14, "pawn", 36, 0), royal: false };

  // 4-1. 은신 → 공개 (적 턴 무음 이동 b5 → d3): 현재 공개된 칸에서만 단일 등장 연출
  const revealOnEnemyTurnBefore = makeState([pawn], [], { turn: 1, concealed_enemies: [concealedEntry] });
  const revealOnEnemyTurnAfter = makeState([pawn, bishop], [], { turn: 0 });
  const revealSteps = combatPresentationSteps(revealOnEnemyTurnBefore, revealOnEnemyTurnAfter);
  expect(revealSteps).toHaveLength(1);
  expect(revealSteps[0].plan).toMatchObject({ kind: "stealth_reveal", origin: 43, target: 43 });
  expect(revealSteps[0].plan.path).toBeUndefined();
  expect(revealSteps[0].plan.stealthPieces?.map((p) => [p.id, p.cell])).toEqual([[100, 43]]);
  expect(disclosedEnemyMove(revealOnEnemyTurnBefore, revealOnEnemyTurnAfter)).toBeNull();

  // 4-2. 은신 → 공개 (아군 이동으로 시야 확보 d3 → f2, d5 공개)
  const allyMoveEvent: CombatEvent = {
    kind: "action_resolved", action_id: "move", effect_id: "take_move",
    actor_id: 11, from: 43, targets: [{ cell: 53, piece_id: null }], destination: 53,
    result: "none", path: [43, 53], area: [],
  };
  const revealOnAllyMove = combatPresentationSteps(
    makeState([rook, knight], [], { turn: 0, concealed_enemies: [concealedEntry] }),
    makeState([rook, { ...knight, cell: 53 }, { ...bishop, cell: 27 }], [allyMoveEvent], { turn: 1 }),
  );
  expect(revealOnAllyMove.map((s) => s.plan.kind)).toEqual(["move", "stealth_reveal"]);
  expect(revealOnAllyMove[0].after.pieces.some((p) => p.id === 100)).toBe(false);
  expect(revealOnAllyMove[1].plan).toMatchObject({ kind: "stealth_reveal", origin: 27, target: 27 });
  expect(revealOnAllyMove[1].plan.path).toBeUndefined();

  // 4-3. 은신 → 공개 (concealed_impact + 공개)
  const revealWithImpactBefore = makeState([pawn], [], { turn: 1, concealed_enemies: [concealedEntry] });
  const revealWithImpactAfter = makeState([bishop], [concealedHit], { turn: 0 });
  const revealWithImpactSteps = combatPresentationSteps(revealWithImpactBefore, revealWithImpactAfter);
  expect(revealWithImpactSteps.map((s) => s.plan.kind)).toEqual(["concealed_impact", "stealth_reveal"]);
  expect(revealWithImpactSteps[0].after.pieces.some((p) => p.id === 100)).toBe(false);
  expect(revealWithImpactSteps[1].plan).toMatchObject({ kind: "stealth_reveal", origin: 43, target: 43 });
  expect(revealWithImpactSteps[1].plan.path).toBeUndefined();
  expect(disclosedEnemyMove(revealWithImpactBefore, revealWithImpactAfter)).toBeNull();

  // 4-4. 공개 → 은신 (적 턴 d3 → b5): 마지막 공개 칸에서만 소멸, concealed_shift 미발생
  const hideOnEnemyTurnBefore = makeState([pawn, bishop], [], { turn: 1 });
  const hideOnEnemyTurnAfter = makeState([pawn], [], { turn: 0, concealed_enemies: [concealedEntry] });
  const hideSteps = combatPresentationSteps(hideOnEnemyTurnBefore, hideOnEnemyTurnAfter);
  expect(hideSteps).toHaveLength(1);
  expect(hideSteps[0].plan).toMatchObject({ kind: "stealth_hide", origin: 43, target: 43 });
  expect(hideSteps[0].plan.path).toBeUndefined();
  expect(hideSteps[0].plan.stealthPieces?.map((p) => [p.id, p.cell])).toEqual([[100, 43]]);
  expect(disclosedEnemyMove(hideOnEnemyTurnBefore, hideOnEnemyTurnAfter)).toBeNull();

  // 4-5. 공개 → 은신 (아군 이동으로 시야 차단)
  const blockSightEvent: CombatEvent = {
    kind: "action_resolved", action_id: "move", effect_id: "take_move",
    actor_id: 11, from: 53, targets: [{ cell: 43, piece_id: null }], destination: 43,
    result: "none", path: [53, 43], area: [],
  };
  const hideOnAllyMove = combatPresentationSteps(
    makeState([rook, { ...knight, cell: 53 }, { ...bishop, cell: 27 }], [], { turn: 0 }),
    makeState([rook, { ...knight, cell: 43 }], [blockSightEvent], { turn: 1, concealed_enemies: [concealedEntry] }),
  );
  expect(hideOnAllyMove.map((s) => s.plan.kind)).toEqual(["move", "stealth_hide"]);
  expect(hideOnAllyMove[1].plan).toMatchObject({ kind: "stealth_hide", origin: 27, target: 27 });
  expect(hideOnAllyMove[1].plan.path).toBeUndefined();

  // 4-6. 공개 → 은신 (d5에서 유일한 관측자 e4 포획: concealed_impact + 재은신)
  const ambushHit: CombatEvent = {
    kind: "concealed_impact",
    targets: [{ cell: 36, piece_id: 14 }],
    result: "hit",
    hits: [{ cell: 36, piece_id: 14, hp_before: 1, hp_after: 0 }],
    removals: [{ piece_id: 14, cell: 36 }],
  };
  const ambushHideBefore = makeState([watcher, { ...bishop, cell: 27 }], [], { turn: 1 });
  const ambushHideAfter = makeState([], [ambushHit], { turn: 0, concealed_enemies: [concealedEntry] });
  const ambushHideSteps = combatPresentationSteps(ambushHideBefore, ambushHideAfter);
  expect(ambushHideSteps.map((s) => s.plan.kind)).toEqual(["concealed_impact", "stealth_hide"]);
  expect(ambushHideSteps[0].plan).toMatchObject({ kind: "concealed_impact", target: 36 });
  expect(ambushHideSteps[1].plan).toMatchObject({ kind: "stealth_hide", origin: 27, target: 27 });
  expect(ambushHideSteps[1].plan.path).toBeUndefined();
  expect(disclosedEnemyMove(ambushHideBefore, ambushHideAfter)).toBeNull();

  // 4-7. 공개 유지 + 엔진 공개 이동 (d3 → e2 action_resolved)
  const disclosedMoveEvent: CombatEvent = {
    kind: "action_resolved", action_id: "move", effect_id: "take_move",
    actor_id: 100, from: 43, targets: [{ cell: 52, piece_id: null }], destination: 52,
    result: "none", path: [43, 52], area: [],
  };
  const disclosedBefore = makeState([pawn, bishop], [], { turn: 1 });
  const disclosedAfter = makeState([pawn, { ...bishop, cell: 52 }], [disclosedMoveEvent], { turn: 0 });
  const disclosedSteps = combatPresentationSteps(disclosedBefore, disclosedAfter);
  expect(disclosedSteps.map((s) => s.plan.kind)).toEqual(["move"]);
  expect(disclosedEnemyMove(disclosedBefore, disclosedAfter)).toEqual({ from: 43, to: 52 });

  // 4-8. 공개 유지 + 숨은 중간 경로 생략 (a6 → d3, action_resolved 없음)
  const jumpBefore = makeState([pawn, { ...bishop, cell: 16 }], [], { turn: 1 });
  const jumpAfter = makeState([pawn, bishop], [], { turn: 0 });
  const jumpSteps = combatPresentationSteps(jumpBefore, jumpAfter);
  expect(jumpSteps.map((s) => s.plan.kind)).toEqual(["stealth_hide", "stealth_reveal"]);
  expect(jumpSteps[0].plan).toMatchObject({ kind: "stealth_hide", origin: 16, target: 16 });
  expect(jumpSteps[0].plan.path).toBeUndefined();
  expect(jumpSteps[0].after.pieces.some((p) => p.id === 100)).toBe(false);
  expect(jumpSteps[1].plan).toMatchObject({ kind: "stealth_reveal", origin: 43, target: 43 });
  expect(jumpSteps[1].plan.path).toBeUndefined();
  expect(disclosedEnemyMove(jumpBefore, jumpAfter)).toBeNull();

  // 5. 태풍: 소용돌이 & 연행
  const whirlwindEvent: CombatEvent = {
    kind: "action_resolved", action_id: "whirlwind", effect_id: "whirlwind",
    actor_id: 100, from: 4, targets: [], destination: 4, result: "none", path: [4], area: [51, 52],
    relocations: [{ piece_id: 12, from: 51, to: 52 }, { piece_id: 13, from: 52, to: 51 }],
  };
  const whirlwindSteps = combatPresentationSteps(
    makeState([actor, king, pawn, pawn2]),
    makeState([actor, king, { ...pawn, cell: 52 }, { ...pawn2, cell: 51 }], [whirlwindEvent]),
  );
  expect(whirlwindSteps).toHaveLength(1);
  expect(whirlwindSteps[0].plan.kind).toBe("whirlwind");
  expect(whirlwindSteps[0].plan.relocations).toHaveLength(2);

  const escortEvent: CombatEvent = {
    kind: "action_resolved", action_id: "escort", effect_id: "escort",
    actor_id: 100, from: 4, targets: [{ cell: 51, piece_id: 12 }, { cell: 12, piece_id: null }],
    destination: 4, result: "none", path: [4], area: [],
    relocations: [{ piece_id: 12, from: 51, to: 12 }],
  };
  const escortSteps = combatPresentationSteps(
    makeState([actor, pawn]),
    makeState([actor, { ...pawn, cell: 12 }], [escortEvent]),
  );
  expect(escortSteps[0].plan).toMatchObject({ kind: "escort", target: 12 });

  // 6. 4차원 게릴라의 개방, 진입, 자력 복귀와 외곽 이동 후 강제 복귀
  const subspaceCells = [{ cell: 69, file: 4, rank: -1 }];
  const openEvents: CombatEvent[] = [
    { kind: "space_expansion", actor_id: 100, remaining: 2, phase: "started" },
    { kind: "action_resolved", action_id: "space_expansion", effect_id: "space_expansion", actor_id: 100, from: 4, targets: [], destination: 4, result: "none", path: [4], area: [64, 69] },
  ];
  const openSteps = combatPresentationSteps(
    makeState([actor]),
    makeState([actor], openEvents, { subspace: { actor_id: 100, remaining: 2, cells: subspaceCells } }),
  );
  expect(openSteps).toHaveLength(1);
  expect(openSteps[0].plan).toMatchObject({ kind: "space_expansion_open", subspaceRemaining: 2, blast: [64, 69] });

  const inside = makeState([{ ...actor, cell: 69 }], [], { subspace: { actor_id: 100, remaining: 1, cells: subspaceCells } });
  const move = (from: number, to: number): CombatEvent => ({
    kind: "action_resolved", action_id: "move", effect_id: "take_move", actor_id: 100, from,
    targets: [{ cell: to, piece_id: null }], destination: to, result: "none", path: [from, to], area: [],
  });
  const entry = combatPresentationSteps(openSteps[0].after, { ...inside, combat_events: [move(4, 69)] });
  expect(entry[0].plan).toMatchObject({ kind: "move", path: [4, 69], subspaceTransition: "enter" });
  const exit = combatPresentationSteps(inside, makeState([actor], [
    move(69, 4),
    { kind: "space_expansion", actor_id: 100, remaining: 0, phase: "ended" },
  ]));
  expect(exit[0].plan).toMatchObject({ kind: "move", path: [69, 4], subspaceTransition: "exit" });
  expect(exit[1].plan.kind).toBe("space_expansion_close");
  const moveThenCollapse: CombatEvent[] = [
    move(68, 69),
    { kind: "space_expansion", actor_id: 100, remaining: 0, phase: "ended", relocations: [{ piece_id: 100, from: 69, to: 3 }] },
  ];
  const collapseSteps = combatPresentationSteps(
    makeState([{ ...actor, cell: 68 }], [], { subspace: { actor_id: 100, remaining: 1, cells: subspaceCells } }),
    makeState([{ ...actor, cell: 3 }], moveThenCollapse),
  );
  expect(collapseSteps.map((s) => s.plan.kind)).toEqual(["move", "space_expansion_close"]);
  expect(collapseSteps[0].after.subspace).toBeDefined();
  expect(collapseSteps[0].after.pieces.find((p) => p.id === 100)?.cell).toBe(69);
  expect(collapseSteps[1].plan.relocations?.map((r) => [r.from, r.to])).toEqual([[69, 3]]);

  // 7. 더 월드: 시간정지 발동 병합 & 해제
  const tsStartEvents: CombatEvent[] = [
    { kind: "time_stop", actor_id: 100, remaining: 3, phase: "started" },
    { kind: "action_resolved", action_id: "time_stop", effect_id: "time_stop", actor_id: 100, from: 4, targets: [], destination: 4, result: "none", path: [4], area: [] },
  ];
  const tsStartSteps = combatPresentationSteps(
    makeState([actor]),
    makeState([actor], tsStartEvents, { time_stop: { actor_id: 100, frozen_owner: 0, remaining: 3 } }),
  );
  expect(tsStartSteps).toHaveLength(1);
  expect(tsStartSteps[0].plan).toMatchObject({ kind: "time_stop_start", timeStopRemaining: 3 });

  const tsEndSteps = combatPresentationSteps(
    makeState([actor], [], { time_stop: { actor_id: 100, frozen_owner: 0, remaining: 1 } }),
    makeState([actor], [{ kind: "time_stop", actor_id: 100, remaining: 0, phase: "ended" }]),
  );
  expect(tsEndSteps).toHaveLength(1);
  expect(tsEndSteps[0].plan.kind).toBe("time_stop_end");

  // 8. 더 핸드: 공간 삭제 & 소멸
  const erasureEvent: CombatEvent = {
    kind: "action_resolved", action_id: "space_erasure", effect_id: "space_erasure",
    actor_id: 100, from: 4, targets: [{ cell: 60, piece_id: 1 }, { cell: 12, piece_id: null }],
    destination: 4, result: "none", path: [4], area: [],
    relocations: [{ piece_id: 1, from: 60, to: 12 }],
  };
  const erasureSteps = combatPresentationSteps(
    makeState([actor, king]),
    makeState([actor, { ...king, cell: 12 }], [erasureEvent]),
  );
  expect(erasureSteps[0].plan).toMatchObject({ kind: "space_erasure", target: 12 });

  const annihilationEvent: CombatEvent = {
    kind: "action_resolved", action_id: "annihilation", effect_id: "annihilation",
    actor_id: 100, from: 4, targets: [], destination: 4, result: "hit", path: [4],
    area: [3, 5, 11, 12, 13],
    removals: [{ piece_id: 1, cell: 12 }],
  };
  const annihilationSteps = combatPresentationSteps(
    makeState([actor, { ...king, cell: 12 }]),
    makeState([actor], [annihilationEvent]),
  );
  expect(annihilationSteps[0].plan.kind).toBe("annihilation");
  expect(annihilationSteps[0].plan.victims?.map((v) => v.id)).toEqual([1]);
});

test("시간정지 중에는 행동·카드 입력이 막히고 턴 종료와 적 정보 조회만 허용된다", () => {
  const gate = { modalOpen: false, presentationBusy: false };
  const stopped = inputPolicy(
    { phase: "combat", turn: 0, effect_choice: null, time_stop: { actor_id: 100, frozen_owner: 0, remaining: 3 } },
    idleInput,
    gate,
  );
  expect(stopped.act).toBe(false);
  expect(stopped.endTurn).toBe(true);
  expect(stopped.inspect).toBe(true);
  expect(stopped.board).toBe(true);

  const normal = inputPolicy({ phase: "combat", turn: 0, effect_choice: null }, idleInput, gate);
  expect(normal.act).toBe(true);
  expect(normal.endTurn).toBe(true);

  const enemyStopped = inputPolicy(
    { phase: "combat", turn: 0, effect_choice: null, time_stop: { actor_id: 5, frozen_owner: 1, remaining: 2 } },
    idleInput,
    gate,
  );
  expect(enemyStopped.act).toBe(true);
  expect(enemyStopped.item).toBe(true);
  expect(enemyStopped.endTurn).toBe(true);
});

test("신규 8종 몬스터 기물 에셋이 양 진영 모두 존재하며 누락되지 않는다", async ({ page }) => {
  await page.goto("/");
  const keys = [
    "teleporter", "pregnant_ghost", "vampire", "stealth_bishop",
    "typhoon", "dimensional_guerrilla", "the_world", "the_hand",
  ];
  const missing = await page.evaluate(async (monsterKeys) => {
    const { pieceImage } = await import("/src/PieceImage.tsx");
    return monsterKeys.filter((key) => !pieceImage(key, 0) || !pieceImage(key, 1));
  }, keys);
  expect(missing).toEqual([]);
});

test("적 정보 패널은 순간이동자·유령 임산부·혈귀·태풍·4차원 게릴라·더 핸드의 inspect_enemy 효과를 표시한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });

  // 순간이동자 (53)
  await startSimulator(page, { encounter: 53, deck: [], relics: [] });
  await expect(page.locator(".missing-piece")).toHaveCount(0);
  await page.locator(".board .square").nth(4).click();
  await expect(page.locator('[data-effect-note="position_shift"]')).toContainText("위치 쉬프트 가능");
  expect(await page.locator(".square.effect-preview-swap").count()).toBeGreaterThan(0);

  // 유령 임산부 (55)
  await startSimulator(page, { encounter: 55, deck: [], relics: [] });
  await expect(page.locator(".missing-piece")).toHaveCount(0);
  await page.locator(".board .square").nth(4).click();
  await expect(page.locator(".enemy-piece-info")).toContainText("유령 임산부");

  // 혈귀 (56)
  await startSimulator(page, { encounter: 56, deck: [], relics: [] });
  await expect(page.locator(".missing-piece")).toHaveCount(0);
  await page.locator(".board .square").nth(4).click();
  await expect(page.locator(".enemy-piece-info")).toContainText("혈귀");

  // 태풍 (58)
  await startSimulator(page, { encounter: 58, deck: [], relics: [] });
  await expect(page.locator(".missing-piece")).toHaveCount(0);
  await page.locator(".board .square").nth(4).click();
  await expect(page.locator('[data-effect-note="whirlwind"]')).toContainText("소용돌이 가능");
  await expect(page.locator('[data-effect-note="escort"]')).toContainText("연행 가능");
  expect(await page.locator(".square.effect-preview-whirlwind").count()).toBeGreaterThan(0);

  // 4차원 게릴라 (59)
  await startSimulator(page, { encounter: 59, deck: [], relics: [] });
  await expect(page.locator(".missing-piece")).toHaveCount(0);
  await page.locator(".board .square").nth(4).click();
  await expect(page.locator('[data-effect-note="space_expansion"]')).toContainText("공간 팽창 가능");
  await expect(page.locator(".board.effect-preview-subspace-ready")).toBeVisible();

  // 더 핸드 (61)
  await startSimulator(page, { encounter: 61, deck: [], relics: [] });
  await expect(page.locator(".missing-piece")).toHaveCount(0);
  await page.locator(".board .square").nth(4).click();
  await expect(page.locator('[data-effect-note="space_erasure"]')).toContainText("공간 삭제 가능");
});

test("은신비숍은 보드에 위치·경로·최근 이동 흔적을 노출하지 않고 사이드바 은신 정보만 표시한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await startSimulator(page, { encounter: 57, deck: [], relics: [] });

  await expect(page.getByTestId("concealed-enemy-info")).toBeVisible();
  await expect(page.getByTestId("concealed-enemy-info")).toContainText("은신비숍");
  await expect(page.getByTestId("concealed-enemy-info")).toContainText("움직임과 위치가 숨겨져 있습니다");
  await expect(page.locator(".piece.owner-1")).toHaveCount(0);
  await expect(page.locator(".missing-piece")).toHaveCount(0);

  // 적 턴이 끝나도 last-enemy-move가 노출되지 않아야 한다.
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await expect(page.getByTestId("turn")).toContainText("나의 턴");
  await expect(page.locator(".square.last-enemy-move")).toHaveCount(0);
  await expect(page.locator(".piece.owner-1")).toHaveCount(0);
});

test("은신비숍은 시야 공개·재은신 연출에서 숨은 좌표와 경로를 노출하지 않고 공개 중에는 일반 적 조회를 사용한다", async ({ page }) => {
  await page.goto("/battle-simulator.html");
  await page.waitForSelector('select[aria-label="플레이어 부대"]');

  await page.evaluate(async () => {
    const { default: init, WebGame, compendium } = await import("/src/wasm/chesslayer_web.js");
    await init();

    const sim = WebGame.start_simulator(JSON.stringify({
      squad: "avenger", encounter: 1005, seed: 1, deck: [], relics: [], upgrades: [],
    }));
    const template = JSON.parse(sim.snapshot());
    sim.free();

    const ally = template.pieces.find((p: Piece) => p.owner === 0) ?? template.pieces[0];
    const concealedMeta = template.concealed_enemies?.[0] ?? {
      id: 100, kind: 107, key: "stealth_bishop", name: "은신비숍",
      description: "킹과 비숍의 행마를 사용합니다. 플레이어 기물의 시야에 들어오면 모습을 드러냅니다.",
      royal: true, effect_id: "conceal_position",
    };
    const entries: CompendiumSquad[] = JSON.parse(compendium());
    const definition = entries.find((mode) => mode.id === template.game_mode)
      ?.pieces.find((piece) => piece.kind === concealedMeta.kind);
    if (!definition?.presentation) throw new Error("은신비숍 표시 데이터가 없습니다.");
    const bishopPiece = (cell: number, square: string): Piece => ({
      id: concealedMeta.id,
      kind: concealedMeta.kind,
      key: concealedMeta.key,
      name: concealedMeta.name,
      description: concealedMeta.description,
      presentation: definition.presentation,
      owner: 1,
      cell,
      square,
      royal: true,
      ward: false,
      self_defense: false,
      temporary_upgrade: false,
      limiter: null,
      absorbed_moves: [],
      statuses: [],
      dice_roll: null,
      class: "minor",
      score: 3,
      stats: { health: 1, max_health: 1, attack: 1, move_rights: 0, disarmed: false, name: null },
    });
    const makeSnap = (overrides: Partial<Snapshot>): Snapshot => ({
      ...structuredClone(template),
      pieces: [structuredClone(ally)],
      moves: [],
      hand: [],
      abilities: [],
      combat_events: [],
      enemy_intents: [{ type: "move" }],
      ...overrides,
    });

    // 0: 초기 은신, 1: 적 턴, 2: 은신→공개(d3=43), 3: 적 턴, 4: 공개 유지 공개 이동(d3→c4=34), 5: 적 턴, 6: 공개→은신(c4→b5 비공개)
    const timeline: Snapshot[] = [
      makeSnap({ turn: 0, concealed_enemies: [concealedMeta] }),
      makeSnap({ turn: 1, concealed_enemies: [concealedMeta] }),
      makeSnap({ turn: 0, pieces: [structuredClone(ally), bishopPiece(43, "d3")], concealed_enemies: undefined }),
      makeSnap({ turn: 1, pieces: [structuredClone(ally), bishopPiece(43, "d3")], concealed_enemies: undefined }),
      makeSnap({
        turn: 0,
        pieces: [structuredClone(ally), bishopPiece(34, "c4")],
        concealed_enemies: undefined,
        combat_events: [{
          kind: "action_resolved", action_id: "move", effect_id: "take_move",
          actor_id: 100, from: 43, targets: [{ cell: 34, piece_id: null }], destination: 34,
          result: "none", path: [43, 34], area: [],
        }],
      }),
      makeSnap({ turn: 1, pieces: [structuredClone(ally), bishopPiece(34, "c4")], concealed_enemies: undefined }),
      makeSnap({ turn: 0, concealed_enemies: [concealedMeta] }),
    ];

    WebGame.start_simulator = () => {
      let step = 0;
      return {
        session_id: 1n,
        get state_revision() { return BigInt(step); },
        battle_search_request: (id: bigint) => JSON.stringify({
          ticket: { session_id: "1", revision: String(step), request_id: String(id) },
        }),
        snapshot: () => JSON.stringify(timeline[step]),
        dispatch: () => {
          step = Math.min(step + 1, timeline.length - 1);
          return JSON.stringify(timeline[step]);
        },
        inspect_enemy: (cell: number) => {
          const current = timeline[step];
          const found = current.pieces.find((p) => p.owner === 1 && p.cell === cell);
          if (!found) throw new Error("해당 칸에 적 기물이 없습니다.");
          return JSON.stringify({
            piece_id: found.id,
            cell,
            moves: cell === 43
              ? [{ to: 34, captures: [], route: null }]
              : cell === 34
                ? [{ to: 43, captures: [], route: null }]
                : [],
            effects: [],
          });
        },
        export_state: () => JSON.stringify(timeline[step]),
        free: () => {},
        set_developer_mode: () => {},
      } as unknown as WebGame;
    };

    class StubWorker {
      onmessage: ((event: MessageEvent) => void) | null = null;
      onerror: ((event: ErrorEvent) => void) | null = null;
      postMessage(request: string) {
        queueMicrotask(() => {
          const { ticket } = JSON.parse(request);
          const recommendation = { type: "enemy_piece_step_selected", piece_id: 100, index: 0 };
          this.onmessage?.({ data: { ticket, recommendation } } as MessageEvent);
        });
      }
      terminate() {}
    }
    (window as unknown as { Worker: typeof Worker }).Worker = StubWorker as unknown as typeof Worker;
  });

  await page.getByRole("button", { name: "전투 시작" }).click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();

  // 1) 초기 은신 상태: 보드에 기물 없음, 안개 오버레이 없음, 숨은 칸 b5는 빈 칸, 사이드바 좌표 없는 은신 정보
  await expect(page.locator(".piece.owner-1")).toHaveCount(0);
  await expect(page.getByTestId("concealed-enemy-info")).toBeVisible();
  await expect(page.getByTestId("concealed-enemy-info")).toContainText("은신비숍");
  await expect(page.locator('.board [data-square="b5"]')).toHaveAttribute("aria-label", "b5 빈 칸");
  expect(await page.locator('.board [data-square="b5"]').getAttribute("title")).toBeNull();

  // 2) 은신 → 공개 (d3=43): 단일 칸 등장 연출만 재생되고 출발 칸·경로 없음
  await page.clock.install();
  await page.clock.pauseAt(new Date());
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await page.clock.runFor(700);

  await expect(page.locator('.combat-effects[data-plan-kind="stealth_reveal"]')).toBeVisible();
  await expect(page.locator('.combat-stealth-slot.reveal[data-cell="43"]')).toBeVisible();
  await expect(page.locator(".combat-stealth-slot")).toHaveCount(1);
  await expect(page.locator(".combat-moving-piece")).toHaveCount(0);
  await expect(page.locator(".combat-projectiles")).toHaveCount(0);

  await page.clock.runFor(450);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
  await expect(page.locator('.piece.owner-1[data-cell="43"]')).toBeVisible();
  await expect(page.getByTestId("concealed-enemy-info")).toHaveCount(0);
  await expect(page.locator(".square.last-enemy-move")).toHaveCount(0);

  // 공개 상태에서는 일반 적 기물 조회와 이동 후보 표시를 그대로 사용
  await page.locator('.board [data-square="d3"]').click();
  await expect(page.getByLabel("적 기물 정보")).toContainText("은신비숍");
  await expect(page.getByLabel("적 기물 정보")).toContainText("킹 + 비숍");
  await expect(page.locator('.board [data-square="c4"]')).toHaveAttribute("data-enemy-move", "true");

  // 3) 이미 공개된 상태 + 엔진 공개 이동 (d3=43 → c4=34)
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await page.clock.runFor(1100);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
  await expect(page.locator('.piece.owner-1[data-cell="34"]')).toBeVisible();
  await expect(page.locator(".square.last-enemy-move")).toHaveCount(2);
  await expect(page.locator('.board [data-square="d3"]')).toHaveClass(/last-enemy-move/);
  await expect(page.locator('.board [data-square="c4"]')).toHaveClass(/last-enemy-move/);

  // 공개 상태에서 c4를 조회한 뒤 재은신 시 표식·패널이 함께 사라지는지 확인
  await page.locator('.board [data-square="c4"]').click();
  await expect(page.getByLabel("적 기물 정보")).toBeVisible();

  // 4) 공개 → 은신 (c4=34 → b5 비공개): 마지막 공개 칸(34)에서만 사라짐, 숨은 도착점 b5·최근 이동 흔적 없음
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await page.clock.runFor(700);

  await expect(page.locator('.combat-effects[data-plan-kind="stealth_hide"]')).toBeVisible();
  await expect(page.locator('.combat-stealth-slot.hide[data-cell="34"]')).toBeVisible();
  await expect(page.locator(".combat-stealth-slot")).toHaveCount(1);
  await expect(page.locator('.combat-stealth-slot[data-cell="25"]')).toHaveCount(0);
  await expect(page.locator(".combat-moving-piece")).toHaveCount(0);

  await page.clock.runFor(450);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
  await expect(page.locator(".piece.owner-1")).toHaveCount(0);
  await expect(page.getByTestId("concealed-enemy-info")).toBeVisible();
  await expect(page.locator(".square.last-enemy-move")).toHaveCount(0);
  await expect(page.getByLabel("적 기물 정보")).toHaveCount(0);
  await expect(page.locator(".square.enemy-move")).toHaveCount(0);
  await expect(page.locator('.board [data-square="b5"]')).toHaveAttribute("aria-label", "b5 빈 칸");
  expect(await page.locator('.board [data-square="b5"]').getAttribute("title")).toBeNull();
  await expect(page.getByTestId("concealed-enemy-info")).not.toContainText("b5");
});

test("은신비숍 공개·은신 저장 이어하기는 reduced motion 없이도 등장·재은신 연출을 재생하지 않는다", async ({ page }) => {
  await page.goto("/");
  const baseSave = await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const real = WebGame.start_run_with_mode("avenger", 1, 1, "{}", "campaign");
    const saved = real.export_state();
    real.free();
    return saved;
  });

  for (const mode of ["revealed", "concealed"] as const) {
    await page.evaluate(([saveKey, saved]) => {
      localStorage.setItem(saveKey, saved);
    }, [CAMPAIGN_SAVE_KEY, baseSave]);
    await page.reload();

    await page.evaluate(async ([saved, resumeMode]) => {
      const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
      await init();
      const sim = WebGame.start_simulator(JSON.stringify({
        squad: "avenger", encounter: 1005, seed: 1, deck: [], relics: [], upgrades: [],
      }));
      const template = JSON.parse(sim.snapshot());
      sim.free();

      const ally = template.pieces.find((p: Piece) => p.owner === 0) ?? template.pieces[0];
      const concealedMeta = template.concealed_enemies?.[0] ?? {
        id: 100, kind: 107, key: "stealth_bishop", name: "은신비숍",
        description: "킹과 비숍의 행마를 사용합니다. 플레이어 기물의 시야에 들어오면 모습을 드러냅니다.",
        royal: true, effect_id: "conceal_position",
      };
      const restoredSnapshot: Snapshot = {
        ...structuredClone(template),
        mode: "campaign",
        turn: 0,
        pieces: resumeMode === "revealed"
          ? [structuredClone(ally), {
              id: concealedMeta.id, kind: concealedMeta.kind, key: concealedMeta.key,
              name: concealedMeta.name, description: concealedMeta.description,
              owner: 1, cell: 43, square: "d3", royal: true,
              ward: false, self_defense: false, temporary_upgrade: false,
              limiter: null, absorbed_moves: [], statuses: [], dice_roll: null,
              class: "minor", score: 3,
              stats: { health: 1, max_health: 1, attack: 1, move_rights: 0, disarmed: false, name: null },
            }]
          : [structuredClone(ally)],
        concealed_enemies: resumeMode === "concealed" ? [concealedMeta] : undefined,
        combat_events: [],
        moves: [],
        hand: [],
        abilities: [],
        enemy_intents: [{ type: "move" }],
      };

      WebGame.restore_slot = () => ({
        snapshot: () => JSON.stringify(restoredSnapshot),
        export_state: () => saved,
        free: () => {},
        set_developer_mode: () => {},
        dispatch: () => JSON.stringify(restoredSnapshot),
        inspect_enemy: () => { throw new Error("not needed"); },
      }) as unknown as WebGame;
    }, [baseSave, mode]);

    await page.getByRole("region", { name: "일반 원정" }).getByRole("button", { name: /이어하기/ }).click();
    await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
    await expect(page.locator(".combat-effects")).toHaveCount(0);
    await expect(page.locator(".square.last-enemy-move")).toHaveCount(0);

    if (mode === "revealed") {
      await expect(page.locator('.piece.owner-1[data-cell="43"]')).toBeVisible();
      await expect(page.getByTestId("concealed-enemy-info")).toHaveCount(0);
    } else {
      await expect(page.getByTestId("concealed-enemy-info")).toBeVisible();
      await expect(page.locator(".piece.owner-1")).toHaveCount(0);
    }

    await page.goto("/");
  }
});

test("4차원 게릴라의 아공간은 외곽 36칸을 표시하고 64칸 보드를 유지하며 저장·이어하기 시 재재생 없이 복원된다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");

  const setup = await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();

    // 3층 첫 전투를 끝내고 연결된 4차원 게릴라 노드에 진입한다.
    const campaign = WebGame.start_run("avenger", 7, 3, "{}");
    campaign.set_developer_mode(true);
    const send = (cmd: object) => JSON.parse(campaign.dispatch(JSON.stringify(cmd)));
    const moveEnemy = (from: number, to: number) => {
      const { moves } = JSON.parse(campaign.inspect_enemy(from));
      const index = moves.findIndex((move: { to: number }) => move.to === to);
      return send({ type: "enemy_step_selected", from, index });
    };
    send({ type: "developer_set_upgrade", id: 2, target: 85 });
    const opening: Snapshot = send({ type: "select_node", id: 3 });
    const order = opening.hand.find((card) => card.definition.kind === "major_order")!;
    send({ type: "play_card", id: order.id, target: 2 });
    send({ type: "move", from: 57, to: 42 });
    send({ type: "end_turn" });
    moveEnemy(3, 27);
    send({ type: "use_ability", from: 42, ability: "self_destruct", targets: [42] });
    send({ type: "continue_reward" });
    send({ type: "select_node", id: 7 });

    send({ type: "end_turn" });
    moveEnemy(4, 3);
    send({ type: "end_turn" });
    moveEnemy(3, 4);
    const subspaceClosedSave = campaign.export_state();
    send({ type: "end_turn" });
    const afterOpen = send({ type: "enemy_ability_selected", from: 4, ability: "space_expansion", targets: [] });
    const subspaceOpenSave = campaign.export_state();

    send({ type: "end_turn" });
    const afterMove = moveEnemy(4, 67);
    const insideSave = campaign.export_state();
    send({ type: "end_turn" });
    const afterCollapse = moveEnemy(67, 68);
    campaign.free();

    // 2) 정규 3층 일반전 1단계에서 은신비숍(stealth_bishop) 시드 저장 상태 생성
    let stealthSave: string | null = null;
    for (let seed = 1; seed <= 50; seed++) {
      const game = WebGame.start_run_with_mode("avenger", seed, 3, "{}", "campaign");
      const firstNode = JSON.parse(game.snapshot()).map.nodes.find((n: { row: number; available: boolean }) => n.row === 0 && n.available);
      if (firstNode) {
        const snap = JSON.parse(game.dispatch(JSON.stringify({ type: "select_node", id: firstNode.id })));
        if (snap.concealed_enemies?.some((e: { key: string }) => e.key === "stealth_bishop")) {
          game.dispatch(JSON.stringify({ type: "end_turn" }));
          game.dispatch(JSON.stringify({ type: "enemy_piece_step_selected", piece_id: 100, index: 0 }));
          stealthSave = game.export_state();
          game.free();
          break;
        }
      }
      game.free();
    }
    return { afterOpen, afterMove, afterCollapse, subspaceClosedSave, subspaceOpenSave, insideSave, stealthSave };
  });

  expect(setup.afterOpen.subspace?.cells).toHaveLength(36);
  expect(setup.afterOpen.subspace?.remaining).toBe(2);
  expect(setup.afterMove.subspace?.remaining).toBe(1);
  expect(setup.afterMove.pieces.find((p: { id: number }) => p.id === 100)?.cell).toBe(67);
  expect(setup.afterCollapse.subspace).toBeUndefined();
  expect(setup.afterCollapse.combat_events).toContainEqual(expect.objectContaining({
    kind: "space_expansion", phase: "ended", relocations: [{ piece_id: 100, from: 68, to: 2 }],
  }));
  expect(setup.stealthSave).not.toBeNull();

  // 은신비숍 저장 이어하기 시 지속 상태 복원 & 애니메이션 미재생
  await page.evaluate(([key, run]) => localStorage.setItem(key, run), [CAMPAIGN_SAVE_KEY, setup.stealthSave!]);
  await page.reload();
  await page.getByRole("region", { name: "일반 원정" }).getByRole("button", { name: /이어하기/ }).click();
  await expect(page.getByTestId("concealed-enemy-info")).toBeVisible();
  await expect(page.locator(".piece.owner-1")).toHaveCount(0);
  await expect(page.locator(".combat-effects")).toHaveCount(0);

  // 아공간 개방 전후 동일 화면 레이아웃에서 보드 폭 측정해 레이아웃 안정성·36칸 아공간·재재생 없음 검증
  await page.goto("/");
  await page.evaluate(([key, run]) => localStorage.setItem(key, run), [CAMPAIGN_SAVE_KEY, setup.subspaceClosedSave]);
  await page.reload();
  await page.getByRole("region", { name: "일반 원정" }).getByRole("button", { name: /이어하기/ }).click();
  await expect(page.locator(".board .square")).toHaveCount(64);
  const initialBox = await page.locator(".board-frame").boundingBox();
  expect(initialBox).not.toBeNull();
  const endTurn = page.getByRole("button", { name: "턴 종료", exact: true });
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await expect(page.getByTestId("enemy-intent")).toContainText("공간 팽창");
  await endTurn.click();
  await expect(page.getByTestId("subspace-status")).toContainText("남은 2수");
  await expect(page.locator(".combat-effects")).toHaveCount(0);

  await page.goto("/");
  await page.evaluate(([key, run]) => localStorage.setItem(key, run), [CAMPAIGN_SAVE_KEY, setup.subspaceOpenSave]);
  await page.reload();
  await page.getByRole("region", { name: "일반 원정" }).getByRole("button", { name: /이어하기/ }).click();

  await expect(page.locator(".board .square")).toHaveCount(64);
  await expect(page.locator(".subspace-cell")).toHaveCount(36);
  await expect(page.getByTestId("subspace-status")).toContainText("남은 2수");
  await expect(page.locator(".combat-effects")).toHaveCount(0);
  await expect(page.locator(".subspace-cell.legal")).toHaveCount(0);
  const expandedBox = await page.locator(".board-frame").boundingBox();
  expect(Math.abs((expandedBox?.width ?? 0) - initialBox!.width)).toBeLessThan(2);

  await expect(page.getByTestId("enemy-intent")).toContainText("행마");
  await endTurn.click();
  const guerrilla = page.locator('.board .piece[data-piece-id="100"]');
  await expect(guerrilla).toHaveAttribute("data-subspace-piece", "true");
  await expect(page.getByTestId("subspace-status")).toContainText("남은 1수");
  const entered = await guerrilla.getAttribute("data-cell");
  await expect(page.locator(`[data-subspace-cell="${entered}"]`)).toHaveAttribute("data-last-enemy-move", "true");

  await page.evaluate(([key, run]) => localStorage.setItem(key, run), [CAMPAIGN_SAVE_KEY, setup.insideSave]);
  await page.reload();
  await page.getByRole("region", { name: "일반 원정" }).getByRole("button", { name: /이어하기/ }).click();
  await expect(guerrilla).toHaveAttribute("data-cell", "67");
  await expect(page.locator(".combat-effects")).toHaveCount(0);
  const cell = page.locator('[data-subspace-cell="67"]');
  await expect(cell).toHaveAccessibleName(/아공간\(2,-1\) 4차원 게릴라/);
  const pieceBox = await guerrilla.boundingBox();
  expect(pieceBox).toEqual(await cell.boundingBox());
  const badgeBox = await page.getByTestId("subspace-status").boundingBox();
  expect(badgeBox!.x).toBeGreaterThan(pieceBox!.x + pieceBox!.width);
  await cell.click();
  await expect(page.locator(".enemy-piece-info")).toContainText("아공간 체류 중");
  await expect(page.locator('[data-subspace-cell="68"]')).toHaveAttribute("data-enemy-move", "true");
  await endTurn.click();
  await expect(page.getByTestId("subspace-ring")).toHaveCount(0);
  await expect(page.getByTestId("subspace-status")).toHaveCount(0);
  await expect(page.locator(".combat-effects")).toHaveCount(0);
  await expect(guerrilla).toHaveCount(1);
  await expect(guerrilla).not.toHaveAttribute("data-subspace-piece", "true");
});

test("더 월드의 시간정지는 턴 종료만 허용하고 카드 드로우를 멈추며 3수 후 정상 복원된다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/expedition-debugger.html");

  const timeStopSave = await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const game = WebGame.start_expedition_debugger(JSON.stringify({
      squad: "avenger", seed: 11, floor: 3, gold: 0,
      deck: ["pawn_order", "pawn_order", "pawn_order", "pawn_order", "pot_of_greed", "pot_of_greed"],
      relics: [], upgrades: [],
    }));
    game.debug_enter_node("elite", 60);
    const send = (cmd: object) => JSON.parse(game.dispatch(JSON.stringify(cmd)));
    send({ type: "end_turn" });
    const afterStop = send({ type: "enemy_ability_selected", from: 4, ability: "time_stop", targets: [] });
    localStorage.setItem("chesslayer.expedition-debugger.run.v1", game.export_state());
    game.free();
    return afterStop;
  });

  expect(timeStopSave.time_stop).toEqual({ actor_id: 100, frozen_owner: 0, remaining: 3 });

  await page.reload();
  await page.getByRole("button", { name: "진행 중 원정 이어하기" }).click();

  await expect(page.getByTestId("time-stop-status")).toContainText("남은 3수");
  await expect(page.locator('.battle-area[data-time-stop="active"]')).toBeVisible();
  await expect(page.getByTestId("time-stop-hand-note")).toBeVisible();
  await expect(page.getByRole("button", { name: "턴 종료", exact: true })).toBeEnabled();
  await expect(page.locator(".combat-effects")).toHaveCount(0);

  // 아군 기물은 시간정지 중 선택·행마가 비활성화되고 안내 툴팁이 제공된다.
  const allySquare = page.locator('.board [data-square="a2"]');
  await expect(allySquare).toHaveAttribute("title", /시간정지 중에는 턴 종료만 할 수 있습니다/);
  await allySquare.click();
  await expect(page.locator(".square.selected")).toHaveCount(0);
  await expect(page.locator(".square.legal")).toHaveCount(0);

  // 시간정지 중에도 적 기물 정보 조회가 가능하다.
  const enemyCell = Number(await page.locator(".piece.owner-1").getAttribute("data-cell"));
  await page.locator(".board .square").nth(enemyCell).click();
  await expect(page.locator(".enemy-piece-info")).toBeVisible();

  // 시간정지 동안 턴을 넘겨도 드로우 파일이 줄지 않고, 3수 종료 후 드로우와 조작이 복원된다.
  const frozenDraw = Number(await page.getByTestId("draw-count").innerText());
  for (let remaining = 3; remaining >= 1; remaining--) {
    await expect(page.getByTestId("time-stop-status")).toContainText(`남은 ${remaining}수`);
    await page.getByRole("button", { name: "턴 종료", exact: true }).click();
    await expect(page.getByTestId("turn")).toContainText("나의 턴");
    if (remaining > 1) {
      expect(Number(await page.getByTestId("draw-count").innerText())).toBe(frozenDraw);
    }
  }
  await expect(page.getByTestId("time-stop-status")).toHaveCount(0);
  await expect(page.locator('.battle-area[data-time-stop="active"]')).toHaveCount(0);
  await expect(page.locator(".hand .playing-card")).toHaveCount(5);
  await expect(page.locator(".hand .playing-card").first()).toBeEnabled();
  await allySquare.click();
  await expect(allySquare).toHaveClass(/selected/);
});
