import { cellSquareName } from "../board/boardCoords";
import type {
  CardDefinition,
  EventEffect,
  EventKind,
  EventOffer,
  EventPiece,
  HiddenSubtype,
  Piece,
  Relic,
  RestOption,
  RouletteOutcome,
  Snapshot,
} from "../types";

export interface DrawCandidateItem {
  id: string;
  label: string;
  sublabel?: string;
  kind: "piece" | "card" | "relic" | "gold" | "status" | "penalty" | "upgrade";
  pieceKey?: string;
  card?: CardDefinition;
  cardInstanceId?: number;
  relic?: Relic;
  goldDelta?: number;
  tone?: "good" | "bad" | "neutral";
}

export type EventPresentationStep =
  | {
      kind: "card_deal";
      cards: CardDefinition[];
      durationMs: number;
    }
  | {
      kind: "roulette_spin";
      outcome: RouletteOutcome;
      durationMs: number;
    }
  | {
      kind: "container_open";
      style: "crate" | "vault";
      label: string;
      durationMs: number;
    }
  | {
      kind: "fate_category_draw";
      heading: string;
      candidates: DrawCandidateItem[];
      winnerIndex: number;
      durationMs: number;
    }
  | {
      kind: "target_draw";
      subject: "piece" | "card" | "relic" | "upgrade";
      heading: string;
      candidates: DrawCandidateItem[];
      winnerIndex: number;
      durationMs: number;
    }
  | {
      kind: "meal_scene";
      hungryPieces: EventPiece[];
      durationMs: number;
    }
  | {
      kind: "effect";
      effect: EventEffect;
      durationMs: number;
    }
  | {
      kind: "effect_batch";
      batchKind: "card_burn" | "hunger_clear";
      effects: EventEffect[];
      durationMs: number;
    }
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

export interface EventPresentationPlan {
  sequence: number;
  instanceId: number;
  eventKind: EventKind;
  subtype: HiddenSubtype | null;
  mode: "entry" | "resolve";
  beforeSnapshot: Snapshot;
  committedSnapshot: Snapshot;
  steps: EventPresentationStep[];
}

export interface ActiveEventPresentation {
  plan: EventPresentationPlan;
  stepIndex: number;
}

export interface DrawTickSchedule {
  ticks: { timeMs: number; index: number }[];
  landAtMs: number;
  closeupAtMs: number;
}

export function computeDrawTickSchedule(
  candidateCount: number,
  winnerIndex: number,
  totalMs: number,
): DrawTickSchedule {
  if (candidateCount <= 1) {
    return {
      ticks: [{ timeMs: 120, index: 0 }],
      landAtMs: Math.round(totalMs * 0.45),
      closeupAtMs: Math.round(totalMs * 0.55),
    };
  }
  const safeWinner = ((winnerIndex % candidateCount) + candidateCount) % candidateCount;
  const appearMs = Math.min(200, Math.round(totalMs * 0.12));
  const landAtMs = Math.round(totalMs * 0.72);
  const closeupAtMs = Math.round(totalMs * 0.78);
  const spinSpan = Math.max(240, landAtMs - appearMs);
  const stepsCount = Math.max(candidateCount + 4, Math.min(18, candidateCount * 2 + 4));
  const startIndex =
    (((safeWinner - (stepsCount - 1)) % candidateCount) + candidateCount) % candidateCount;

  // Use cumulative easing weights so step intervals start fast and decelerate smoothly.
  const weights: number[] = [];
  let sum = 0;
  for (let i = 0; i < stepsCount - 1; i++) {
    const progress = (i + 1) / (stepsCount - 1);
    const weight = 0.35 + Math.pow(progress, 2.2) * 2.4;
    weights.push(weight);
    sum += weight;
  }

  const ticks: { timeMs: number; index: number }[] = [
    { timeMs: appearMs, index: startIndex },
  ];
  let elapsed = 0;
  for (let i = 0; i < weights.length; i++) {
    elapsed += (weights[i] / sum) * spinSpan;
    ticks.push({
      timeMs: Math.round(appearMs + elapsed),
      index: (startIndex + i + 1) % candidateCount,
    });
  }
  // Ensure the final tick lands exactly on the engine-determined winner.
  ticks[ticks.length - 1] = { timeMs: landAtMs, index: safeWinner };

  return { ticks, landAtMs, closeupAtMs };
}

function pieceToDrawItem(
  piece: EventPiece,
  tone: DrawCandidateItem["tone"] = "neutral",
): DrawCandidateItem {
  return {
    id: `piece-${piece.id}`,
    label: piece.name,
    kind: "piece",
    pieceKey: piece.key,
    tone,
  };
}

function offerToCategoryItem(
  offer: EventOffer,
  index: number,
): DrawCandidateItem {
  switch (offer.kind) {
    case "gold": {
      const positive = offer.delta >= 0;
      return {
        id: `offer-gold-${index}-${offer.delta}`,
        label: positive ? `+${offer.delta} 골드` : `${offer.delta} 골드`,
        sublabel: positive ? "골드 획득" : "골드 손실",
        kind: "gold",
        goldDelta: offer.delta,
        tone: positive ? "good" : "bad",
      };
    }
    case "card_gain":
      return {
        id: `offer-card-gain-${index}`,
        label: "전술 카드 획득",
        sublabel: "부대 카드 풀 추첨",
        kind: "card",
        tone: "good",
      };
    case "card_burn":
      return {
        id: `offer-card-burn-${index}`,
        label: "덱 카드 소각",
        sublabel: `${offer.cards.length}장 중 무작위 1장`,
        kind: "card",
        tone: "bad",
      };
    case "relic_gain":
      return {
        id: `offer-relic-gain-${index}`,
        label: "유물 획득",
        sublabel: `${offer.relics.length}종 중 무작위 1개`,
        kind: "relic",
        tone: "good",
      };
    case "piece_loss":
      return {
        id: `offer-piece-loss-${index}`,
        label: "아군 기물 제거",
        sublabel: `비로얄 ${offer.pieces.length}기 중 1기`,
        kind: "piece",
        tone: "bad",
      };
    case "piece_upgrade":
      return {
        id: `offer-piece-upgrade-${index}`,
        label: "아군 기물 강화",
        sublabel: `강화 후보 ${offer.pieces.length}기 중 1기`,
        kind: "upgrade",
        tone: "good",
      };
    case "piece_status":
      return {
        id: `offer-piece-status-${index}`,
        label: "죽음의 문턱",
        sublabel: "상태이상 부여",
        kind: "status",
        tone: "bad",
      };
    case "next_battle_penalty":
      return {
        id: `offer-penalty-${index}`,
        label: "전투 자원 감소",
        sublabel: `마나 ${offer.mana_delta}, 손패 ${offer.hand_delta}`,
        kind: "penalty",
        tone: "bad",
      };
    case "hunger_clear":
      return {
        id: `offer-hunger-${index}`,
        label: "허기 해제",
        sublabel: "부대 식사",
        kind: "status",
        tone: "good",
      };
    case "battle":
      return {
        id: `offer-battle-${index}`,
        label: "전투 돌입",
        kind: "status",
        tone: "bad",
      };
  }
}

function matchOfferIndexForEffect(
  offers: EventOffer[],
  effect: EventEffect,
): number {
  const index = offers.findIndex((offer) => {
    if (effect.kind === "gold" && offer.kind === "gold") {
      return offer.delta === effect.requested_delta;
    }
    return offer.kind === effect.kind;
  });
  return index >= 0 ? index : 0;
}

function buildPieceDrawStep(
  heading: string,
  pieces: EventPiece[],
  winnerId: number,
  tone: DrawCandidateItem["tone"] = "neutral",
): EventPresentationStep | null {
  if (pieces.length === 0) return null;
  const candidates = pieces.map((piece) => pieceToDrawItem(piece, tone));
  const winnerIndex = Math.max(
    0,
    pieces.findIndex((piece) => piece.id === winnerId),
  );
  return {
    kind: "target_draw",
    subject: "piece",
    heading,
    candidates,
    winnerIndex,
    durationMs: pieces.length > 1 ? 1700 : 1050,
  };
}

function buildUpgradePathStep(
  offers: EventOffer[],
  effect: Extract<EventEffect, { kind: "piece_upgrade" }>,
): EventPresentationStep | null {
  const upgradeOffer = offers.find(
    (offer): offer is Extract<EventOffer, { kind: "piece_upgrade" }> =>
      offer.kind === "piece_upgrade",
  );
  const candidateEntry = upgradeOffer?.pieces.find(
    (item) => item.piece.id === effect.before.id,
  );
  if (!candidateEntry || candidateEntry.upgrades.length <= 1) return null;
  const candidates: DrawCandidateItem[] = candidateEntry.upgrades.map((up) => ({
    id: `upgrade-${up.kind}-${up.key}`,
    label: up.name,
    kind: "upgrade",
    pieceKey: up.key,
    tone: "good",
  }));
  const winnerIndex = Math.max(
    0,
    candidateEntry.upgrades.findIndex((up) => up.kind === effect.after.kind),
  );
  return {
    kind: "target_draw",
    subject: "upgrade",
    heading: `${effect.before.name} 강화 경로 추첨`,
    candidates,
    winnerIndex,
    durationMs: 1150,
  };
}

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

function buildHeroEventPresentationPlan(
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

export function buildEventPresentationPlan(
  before: Snapshot | null,
  next: Snapshot,
  sequence: number,
  reducedMotion: boolean,
): EventPresentationPlan | null {
  if (reducedMotion || !before || !next.event) {
    return null;
  }

  if (next.event.hero) {
    return buildHeroEventPresentationPlan(before, next, sequence);
  }

  if (next.phase !== "event") {
    return null;
  }

  const event = next.event;
  const isEntry =
    before.phase !== "event" || before.event?.instance_id !== event.instance_id;

  if (isEntry) {
    if (
      event.kind === "lucky_day" &&
      event.stage === "choosing" &&
      event.entry_draw?.kind === "cards" &&
      event.entry_draw.selected.length > 0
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
            kind: "card_deal",
            cards: event.entry_draw.selected,
            durationMs: Math.min(
              1350,
              420 + event.entry_draw.selected.length * 55,
            ),
          },
        ],
      };
    }

    if (
      event.kind === "random_burn" &&
      event.stage === "resolved" &&
      event.entry_draw?.kind === "card_burn" &&
      event.entry_draw.selected &&
      event.result?.effects[0]
    ) {
      const candidates: DrawCandidateItem[] = event.entry_draw.candidates.map(
        (card) => ({
          id: `card-${card.id}`,
          label: card.definition.name,
          sublabel: `#${card.id}`,
          kind: "card",
          card: card.definition,
          cardInstanceId: card.id,
          tone: "bad",
        }),
      );
      const selectedId = event.entry_draw.selected.id;
      const winnerIndex = Math.max(
        0,
        event.entry_draw.candidates.findIndex((card) => card.id === selectedId),
      );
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
            kind: "target_draw",
            subject: "card",
            heading: "소각 대상 카드 추첨",
            candidates,
            winnerIndex,
            durationMs: candidates.length > 1 ? 1850 : 1100,
          },
          {
            kind: "effect",
            effect: event.result.effects[0],
            durationMs: 1200,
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

  if (!isResolve || !event.result) {
    return null;
  }

  const result = event.result;
  if (result.choice_id === "leave") {
    return null;
  }

  const steps: EventPresentationStep[] = [];
  const offers = result.offers;
  const effects = result.effects;

  switch (event.kind) {
    case "roulette": {
      const outcome =
        result.roulette ??
        (effects[0]?.kind === "piece_upgrade" ? "success" : "failure");
      steps.push({ kind: "roulette_spin", outcome, durationMs: 1850 });
      const effect = effects[0];
      if (effect?.kind === "piece_loss") {
        const lossOffer = offers.find(
          (o): o is Extract<EventOffer, { kind: "piece_loss" }> =>
            o.kind === "piece_loss",
        );
        const draw = buildPieceDrawStep(
          "제거 대상 기물 추첨",
          lossOffer?.pieces ?? [effect.before],
          effect.before.id,
          "bad",
        );
        if (draw) steps.push(draw);
        steps.push({ kind: "effect", effect, durationMs: 1200 });
      } else if (effect?.kind === "piece_upgrade") {
        const upOffer = offers.find(
          (o): o is Extract<EventOffer, { kind: "piece_upgrade" }> =>
            o.kind === "piece_upgrade",
        );
        const draw = buildPieceDrawStep(
          "강화 대상 기물 추첨",
          upOffer?.pieces.map((p) => p.piece) ?? [effect.before],
          effect.before.id,
          "good",
        );
        if (draw) steps.push(draw);
        const pathDraw = buildUpgradePathStep(offers, effect);
        if (pathDraw) steps.push(pathDraw);
        steps.push({ kind: "effect", effect, durationMs: 1200 });
      }
      break;
    }

    case "lucky_day": {
      if (effects[0]) {
        steps.push({ kind: "effect", effect: effects[0], durationMs: 1150 });
      }
      break;
    }

    case "unlucky_day": {
      const effect = effects[0];
      if (effect?.kind === "piece_status") {
        const statusOffer = offers.find(
          (o): o is Extract<EventOffer, { kind: "piece_status" }> =>
            o.kind === "piece_status",
        );
        const draw = buildPieceDrawStep(
          "죽음의 문턱 대상 추첨",
          statusOffer?.pieces ?? [effect.piece],
          effect.piece.id,
          "bad",
        );
        if (draw) steps.push(draw);
      }
      if (effect) {
        steps.push({ kind: "effect", effect, durationMs: 1150 });
      }
      break;
    }

    case "hidden": {
      if (event.subtype === "hidden_warehouse") {
        steps.push({
          kind: "container_open",
          style: "vault",
          label: "봉인된 창고 개방",
          durationMs: 950,
        });
        if (effects[0]) {
          steps.push({ kind: "effect", effect: effects[0], durationMs: 1200 });
        }
      } else if (event.subtype === "suspicious_contract") {
        const loss = effects.find(
          (e): e is Extract<EventEffect, { kind: "piece_loss" }> =>
            e.kind === "piece_loss",
        );
        const relic = effects.find(
          (e): e is Extract<EventEffect, { kind: "relic_gain" }> =>
            e.kind === "relic_gain",
        );
        if (loss) {
          const lossOffer = offers.find(
            (o): o is Extract<EventOffer, { kind: "piece_loss" }> =>
              o.kind === "piece_loss",
          );
          const draw = buildPieceDrawStep(
            "계약 희생 기물 추첨",
            lossOffer?.pieces ?? [loss.before],
            loss.before.id,
            "bad",
          );
          if (draw) steps.push(draw);
          steps.push({ kind: "effect", effect: loss, durationMs: 1150 });
        }
        if (relic) {
          steps.push({ kind: "effect", effect: relic, durationMs: 1150 });
        }
      } else if (event.subtype === "secret_weapon") {
        const upgrade = effects.find(
          (e): e is Extract<EventEffect, { kind: "piece_upgrade" }> =>
            e.kind === "piece_upgrade",
        );
        if (upgrade) {
          const upOffer = offers.find(
            (o): o is Extract<EventOffer, { kind: "piece_upgrade" }> =>
              o.kind === "piece_upgrade",
          );
          const draw = buildPieceDrawStep(
            "강화 대상 기물 추첨",
            upOffer?.pieces.map((p) => p.piece) ?? [upgrade.before],
            upgrade.before.id,
            "good",
          );
          if (draw) steps.push(draw);
          const pathDraw = buildUpgradePathStep(offers, upgrade);
          if (pathDraw) steps.push(pathDraw);
          steps.push({ kind: "effect", effect: upgrade, durationMs: 1200 });
        }
      } else if (event.subtype === "twist_of_fate") {
        const effect = effects[0];
        if (effect) {
          if (offers.length > 1) {
            steps.push({
              kind: "fate_category_draw",
              heading: "운명의 갈래 추첨",
              candidates: offers.map(offerToCategoryItem),
              winnerIndex: matchOfferIndexForEffect(offers, effect),
              durationMs: 1650,
            });
          }
          if (effect.kind === "piece_loss") {
            const lossOffer = offers.find(
              (o): o is Extract<EventOffer, { kind: "piece_loss" }> =>
                o.kind === "piece_loss",
            );
            const draw = buildPieceDrawStep(
              "제거 대상 기물 추첨",
              lossOffer?.pieces ?? [effect.before],
              effect.before.id,
              "bad",
            );
            if (draw) steps.push(draw);
          } else if (effect.kind === "piece_upgrade") {
            const upOffer = offers.find(
              (o): o is Extract<EventOffer, { kind: "piece_upgrade" }> =>
                o.kind === "piece_upgrade",
            );
            const draw = buildPieceDrawStep(
              "강화 대상 기물 추첨",
              upOffer?.pieces.map((p) => p.piece) ?? [effect.before],
              effect.before.id,
              "good",
            );
            if (draw) steps.push(draw);
            const pathDraw = buildUpgradePathStep(offers, effect);
            if (pathDraw) steps.push(pathDraw);
          } else if (effect.kind === "card_burn") {
            const burnOffer = offers.find(
              (o): o is Extract<EventOffer, { kind: "card_burn" }> =>
                o.kind === "card_burn",
            );
            if (burnOffer && burnOffer.cards.length > 0) {
              steps.push({
                kind: "target_draw",
                subject: "card",
                heading: "소각 대상 카드 추첨",
                candidates: burnOffer.cards.map((card) => ({
                  id: `card-${card.id}`,
                  label: card.definition.name,
                  sublabel: `#${card.id}`,
                  kind: "card",
                  card: card.definition,
                  cardInstanceId: card.id,
                  tone: "bad",
                })),
                winnerIndex: Math.max(
                  0,
                  burnOffer.cards.findIndex((c) => c.id === effect.card.id),
                ),
                durationMs: burnOffer.cards.length > 1 ? 1650 : 1050,
              });
            }
          }
          steps.push({ kind: "effect", effect, durationMs: 1200 });
        }
      }
      break;
    }

    case "supplies": {
      const effect = effects[0];
      steps.push({
        kind: "container_open",
        style: "crate",
        label: "보급품 상자 개봉",
        durationMs: 950,
      });
      if (effect) {
        if (offers.length > 1) {
          steps.push({
            kind: "fate_category_draw",
            heading: "보상 유형 추첨",
            candidates: offers.map(offerToCategoryItem),
            winnerIndex: matchOfferIndexForEffect(offers, effect),
            durationMs: 1500,
          });
        }
        steps.push({ kind: "effect", effect, durationMs: 1200 });
      }
      break;
    }

    case "disposal": {
      if (effects[0]) {
        steps.push({ kind: "effect", effect: effects[0], durationMs: 1150 });
      }
      break;
    }

    case "double_burn": {
      if (effects.length > 0) {
        steps.push({
          kind: "effect_batch",
          batchKind: "card_burn",
          effects,
          durationMs: 1300,
        });
      }
      break;
    }

    case "restaurant": {
      const hungerOffer = offers.find(
        (o): o is Extract<EventOffer, { kind: "hunger_clear" }> =>
          o.kind === "hunger_clear",
      );
      steps.push({
        kind: "meal_scene",
        hungryPieces: hungerOffer?.pieces ?? [],
        durationMs: 950,
      });
      if (effects.length > 0) {
        steps.push({
          kind: "effect_batch",
          batchKind: "hunger_clear",
          effects,
          durationMs: 1250,
        });
      }
      break;
    }
  }

  if (steps.length === 0) return null;

  return {
    sequence,
    instanceId: event.instance_id,
    eventKind: event.kind,
    subtype: event.subtype,
    mode: "resolve",
    beforeSnapshot: before,
    committedSnapshot: next,
    steps,
  };
}

export function pendingEventDisplaySnapshot(
  before: Snapshot,
  next: Snapshot,
  planOrMode: EventPresentationPlan | "entry" | "resolve",
): Snapshot {
  const mode = typeof planOrMode === "string" ? planOrMode : planOrMode.mode;
  const plan = typeof planOrMode === "string" ? null : planOrMode;

  if (plan?.eventKind === "hero_ambush" && next.phase === "combat") {
    return {
      ...next,
      phase: "event",
      next_battle_pieces: before.next_battle_pieces,
      rest_options: before.rest_options,
      ppongtta_options: [],
    };
  }

  if (plan?.eventKind === "hero_ambush" && next.phase === "event") {
    const defeatStep = plan.steps.find(
      (step): step is Extract<EventPresentationStep, { kind: "hero_ambush_defeat" }> =>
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

  if (plan?.eventKind === "hero_minefield" && next.event?.hero?.service === "minefield") {
    const explodeStep = plan.steps.find(
      (step): step is Extract<EventPresentationStep, { kind: "hero_minefield_explode" }> =>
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

  if (plan?.eventKind === "hero_enhancement") {
    return {
      ...next,
      inventory: before.inventory,
      ppongtta_options: [],
    };
  }

  if (plan?.eventKind === "hero_sacrifice") {
    return {
      ...next,
      next_battle_pieces: before.next_battle_pieces,
      rest_options: before.rest_options,
      inventory: before.inventory,
      ppongtta_options: [],
    };
  }

  if (mode === "entry") {
    return next;
  }
  return {
    ...next,
    gold: before.gold,
    deck: before.deck,
    deck_count: before.deck_count,
    relics: before.relics,
    pieces: before.pieces,
    next_battle_pieces: before.next_battle_pieces,
    rest_options: before.rest_options,
    ppongtta_options: [],
  };
}
