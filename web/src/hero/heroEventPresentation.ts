import { cellSquareName } from "../board/boardCoords";
import type { EventPresentationPlan } from "../events/eventPresentation";
import type { EventEffect, EventPiece, Piece, RestOption, Snapshot } from "../types";

export type HeroEventPresentationStep =
  | {
      kind: "hero_stone_gain";
      itemId: string;
      count: number;
      durationMs: number;
    }
  | {
      kind: "hero_sacrifice_mark";
      sacrificed: EventPiece[];
      durationMs: number;
    }
  | {
      kind: "hero_sacrifice_incinerate";
      sacrificed: EventPiece[];
      durationMs: number;
    }
  | {
      kind: "hero_sacrifice_reward";
      count: number;
      stonesGained: number;
      durationMs: number;
    }
  | {
      kind: "hero_ambush_roulette";
      candidates: EventPiece[];
      winner: EventPiece;
      durationMs: number;
    }
  | {
      kind: "hero_ambush_matchup";
      participant: EventPiece;
      startCell: number;
      enemy: EventPiece;
      durationMs: number;
    }
  | {
      kind: "hero_ambush_defeat";
      target: EventPiece;
      durationMs: number;
    }
  | {
      kind: "hero_minefield_roulette";
      candidates: EventPiece[];
      target: EventPiece;
      durationMs: number;
    }
  | {
      kind: "hero_minefield_explode";
      target: EventPiece;
      durationMs: number;
    };

function toEventPieceFromBoard(piece: Piece): EventPiece {
  return {
    id: piece.id,
    kind: piece.kind,
    key: piece.image_key ?? piece.key,
    name: piece.name,
    cell: piece.cell,
  };
}

function extractNonRoyalCandidates(before: Snapshot, ensured: EventPiece): EventPiece[] {
  const candidates = before.next_battle_pieces
    .filter((piece) => !piece.royal)
    .map(toEventPieceFromBoard);
  if (!candidates.some((piece) => piece.id === ensured.id)) {
    candidates.push(ensured);
  }
  return candidates;
}

function reconstructPreDeathBoard(
  before: Snapshot | null,
  next: Snapshot,
  target: EventPiece,
): { next_battle_pieces: Piece[]; rest_options: RestOption[] } {
  if (before && before.next_battle_pieces.some((piece) => piece.id === target.id)) {
    return {
      next_battle_pieces: before.next_battle_pieces,
      rest_options: before.rest_options,
    };
  }
  if (target.cell === null || next.next_battle_pieces.some((piece) => piece.id === target.id)) {
    return {
      next_battle_pieces: next.next_battle_pieces,
      rest_options: next.rest_options,
    };
  }
  const restOpt = next.rest_options.find((opt) => opt.id === target.id);
  const syntheticPiece: Piece = {
    id: target.id,
    kind: target.kind,
    name: target.name,
    key: target.key,
    image_key: target.key,
    description: restOpt?.description ?? "",
    owner: 0,
    cell: target.cell,
    square: cellSquareName(target.cell),
    royal: false,
    ward: restOpt?.ward ?? false,
    self_defense: false,
    temporary_upgrade: false,
    limiter: null,
    absorbed_moves: [],
    statuses: restOpt?.statuses ?? [],
    dice_roll: null,
    can_act: false,
  };
  return {
    next_battle_pieces: [...next.next_battle_pieces, syntheticPiece],
    rest_options: next.rest_options.map((opt) =>
      opt.id === target.id ? { ...opt, dead: false, cell: target.cell } : opt,
    ),
  };
}

export function buildHeroEventPresentationPlan(
  before: Snapshot,
  next: Snapshot,
  sequence: number,
): EventPresentationPlan | null {
  const event = next.event;
  if (!event?.hero) return null;
  const hero = event.hero;

  if (
    next.phase === "combat" &&
    event.kind === "hero_ambush" &&
    hero.service === "duel" &&
    hero.won === null &&
    (before.phase !== "combat" || before.event?.instance_id !== event.instance_id)
  ) {
    const candidates = extractNonRoyalCandidates(before, hero.participant);
    return {
      sequence,
      instanceId: event.instance_id,
      eventKind: event.kind,
      subtype: event.subtype,
      mode: "entry",
      beforeSnapshot: before,
      committedSnapshot: next,
      steps: [
        {
          kind: "hero_ambush_roulette",
          candidates,
          winner: hero.participant,
          durationMs: candidates.length > 1 ? 1650 : 900,
        },
        {
          kind: "hero_ambush_matchup",
          participant: hero.participant,
          startCell: hero.start_cell,
          enemy: hero.enemy,
          durationMs: 1150,
        },
      ],
    };
  }

  if (next.phase !== "event") return null;

  const isEntry =
    before.phase !== "event" || before.event?.instance_id !== event.instance_id;

  if (isEntry) {
    if (
      event.kind === "hero_enhancement" &&
      event.stage === "choosing" &&
      hero.service === "enhance" &&
      hero.stones_gained > 0
    ) {
      return {
        sequence,
        instanceId: event.instance_id,
        eventKind: event.kind,
        subtype: event.subtype,
        mode: "entry",
        beforeSnapshot: before,
        committedSnapshot: next,
        steps: [
          {
            kind: "hero_stone_gain",
            itemId: "perfect_evolution_stone",
            count: hero.stones_gained,
            durationMs: 1100,
          },
        ],
      };
    }

    if (
      event.kind === "hero_minefield" &&
      event.stage === "resolved" &&
      hero.service === "minefield"
    ) {
      const lossEffect = event.result?.effects.find(
        (effect): effect is Extract<EventEffect, { kind: "piece_loss" }> =>
          effect.kind === "piece_loss",
      );
      const target = lossEffect?.before ?? hero.target;
      const candidates = extractNonRoyalCandidates(before, target);
      return {
        sequence,
        instanceId: event.instance_id,
        eventKind: event.kind,
        subtype: event.subtype,
        mode: "resolve",
        beforeSnapshot: before,
        committedSnapshot: next,
        steps: [
          {
            kind: "hero_minefield_roulette",
            candidates,
            target,
            durationMs: candidates.length > 1 ? 1650 : 900,
          },
          {
            kind: "hero_minefield_explode",
            target,
            durationMs: 1050,
          },
        ],
      };
    }

    if (
      before.phase === "combat" &&
      event.kind === "hero_ambush" &&
      event.stage === "resolved" &&
      hero.service === "duel" &&
      hero.won === false
    ) {
      const lossEffect = event.result?.effects.find(
        (effect): effect is Extract<EventEffect, { kind: "piece_loss" }> =>
          effect.kind === "piece_loss",
      );
      const target = lossEffect?.before ?? hero.participant;
      return {
        sequence,
        instanceId: event.instance_id,
        eventKind: event.kind,
        subtype: event.subtype,
        mode: "resolve",
        beforeSnapshot: before,
        committedSnapshot: next,
        steps: [
          {
            kind: "hero_ambush_defeat",
            target,
            durationMs: 1150,
          },
        ],
      };
    }

    return null;
  }

  const isResolve =
    before.phase === "event" &&
    before.event?.instance_id === event.instance_id &&
    before.event.stage === "choosing" &&
    event.stage === "resolved";

  if (
    isResolve &&
    event.kind === "hero_sacrifice" &&
    hero.service === "sacrifice" &&
    hero.sacrificed.length > 0
  ) {
    return {
      sequence,
      instanceId: event.instance_id,
      eventKind: event.kind,
      subtype: event.subtype,
      mode: "resolve",
      beforeSnapshot: before,
      committedSnapshot: next,
      steps: [
        {
          kind: "hero_sacrifice_mark",
          sacrificed: hero.sacrificed,
          durationMs: 600,
        },
        {
          kind: "hero_sacrifice_incinerate",
          sacrificed: hero.sacrificed,
          durationMs: 900,
        },
        {
          kind: "hero_sacrifice_reward",
          count: hero.count,
          stonesGained: hero.stones_gained,
          durationMs: 950,
        },
      ],
    };
  }

  return null;
}

export function pendingHeroEventDisplaySnapshot(
  before: Snapshot,
  next: Snapshot,
  plan: EventPresentationPlan,
): Snapshot | null {
  if (plan.eventKind === "hero_ambush" && next.phase === "combat") {
    return {
      ...next,
      phase: "event",
      next_battle_pieces: before.next_battle_pieces,
      rest_options: before.rest_options,
      ppongtta_options: [],
    };
  }

  if (plan.eventKind === "hero_ambush" && next.phase === "event") {
    const defeatStep = plan.steps.find(
      (step): step is Extract<HeroEventPresentationStep, { kind: "hero_ambush_defeat" }> =>
        step.kind === "hero_ambush_defeat",
    );
    const target =
      defeatStep?.target ??
      (next.event?.hero?.service === "duel" ? next.event.hero.participant : null);
    const board = target
      ? reconstructPreDeathBoard(null, next, target)
      : { next_battle_pieces: next.next_battle_pieces, rest_options: next.rest_options };
    return {
      ...next,
      next_battle_pieces: board.next_battle_pieces,
      rest_options: board.rest_options,
      ppongtta_options: [],
    };
  }

  if (plan.eventKind === "hero_minefield" && next.event?.hero?.service === "minefield") {
    const explodeStep = plan.steps.find(
      (step): step is Extract<HeroEventPresentationStep, { kind: "hero_minefield_explode" }> =>
        step.kind === "hero_minefield_explode",
    );
    const board = reconstructPreDeathBoard(before, next, explodeStep?.target ?? next.event.hero.target);
    return {
      ...next,
      next_battle_pieces: board.next_battle_pieces,
      rest_options: board.rest_options,
      ppongtta_options: [],
    };
  }

  if (plan.eventKind === "hero_enhancement") {
    return {
      ...next,
      inventory: before.inventory,
      ppongtta_options: [],
    };
  }

  if (plan.eventKind === "hero_sacrifice") {
    return {
      ...next,
      next_battle_pieces: before.next_battle_pieces,
      rest_options: before.rest_options,
      inventory: before.inventory,
      ppongtta_options: [],
    };
  }

  return null;
}
