import type { EncounterEntry } from "../encounters";
import type { NodeKind } from "../types";
import type {
  DebugModeCatalog,
  DebugPieceEntry,
  DebugStatusEntry,
  EditorMapNode,
  EditorNodeSpec,
  EditorRosterPiece,
  ScenarioState,
  StarterSquad,
} from "./types";

export const MAP_LANES = 7;
export const BOSS_LANE = 3;

export function allocatePieceId(existing: { id: number }[]): number {
  const used = new Set(existing.map((piece) => piece.id));
  for (let id = 1; id < 100; id++) {
    if (!used.has(id)) return id;
  }
  for (let id = 200; id < 1_000_000; id++) {
    if (!used.has(id)) return id;
  }
  return 3_000_000;
}

export function createNodeUid(): string {
  return `n_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 7)}`;
}

export function createDefaultMapNodes(supportedNodes: NodeKind[]): EditorMapNode[] {
  const has = (kind: NodeKind) => supportedNodes.includes(kind);
  const startNode: EditorMapNode = {
    uid: createNodeUid(),
    row: 0,
    lane: 3,
    kind: has("combat") ? "combat" : supportedNodes[0] ?? "combat",
    nextUids: [],
    spec: null,
  };
  const leftMid: EditorMapNode = {
    uid: createNodeUid(),
    row: 1,
    lane: 1,
    kind: has("event") ? "event" : has("rest") ? "rest" : "combat",
    nextUids: [],
    spec: null,
  };
  const rightMid: EditorMapNode = {
    uid: createNodeUid(),
    row: 1,
    lane: 5,
    kind: has("shop") ? "shop" : "combat",
    nextUids: [],
    spec: null,
  };
  const preBoss: EditorMapNode = {
    uid: createNodeUid(),
    row: 2,
    lane: 3,
    kind: has("elite") ? "elite" : has("rest") ? "rest" : "combat",
    nextUids: [],
    spec: null,
  };
  const bossNode: EditorMapNode = {
    uid: createNodeUid(),
    row: 3,
    lane: BOSS_LANE,
    kind: has("boss") ? "boss" : "combat",
    nextUids: [],
    spec: null,
  };
  startNode.nextUids = [leftMid.uid, rightMid.uid];
  leftMid.nextUids = [preBoss.uid];
  rightMid.nextUids = [preBoss.uid];
  preBoss.nextUids = [bossNode.uid];
  return [startNode, leftMid, rightMid, preBoss, bossNode];
}

export function createDefaultRoster(
  squad: StarterSquad,
  pieceCatalog: DebugPieceEntry[],
): { roster: EditorRosterPiece[]; kingId: number } {
  const royalKinds = new Set(pieceCatalog.filter((entry) => entry.royal).map((entry) => entry.kind));
  const roster: EditorRosterPiece[] = squad.pieces.map((piece) => ({
    id: piece.id,
    kind: piece.kind,
    file: piece.cell % 8,
    rank: Math.floor(piece.cell / 8),
    alive: true,
  }));
  const royal = roster.find((piece) => piece.alive && royalKinds.has(piece.kind)) ?? roster[0];
  return { roster, kingId: royal?.id ?? 0 };
}

export function createDefaultScenario(
  squad: StarterSquad,
  pieceCatalog: DebugPieceEntry[],
  modeCatalog: DebugModeCatalog,
): ScenarioState {
  const { roster, kingId } = createDefaultRoster(squad, pieceCatalog);
  return {
    squadId: squad.id,
    floor: 1,
    seed: 1,
    gold: 100,
    ammo: null,
    deck: [...squad.deck],
    relics: [...squad.relics],
    inventory: {},
    roster,
    kingId,
    statuses: {},
    carriedHealth: {},
    carriedAttack: {},
    ppongttaPiece: null,
    flags: {
      clearedStages: 0,
      bossesDefeated: 0,
      cardsBurned: 0,
      reinforcementUsed: false,
      hungerProtectionUsed: false,
      nextBattlePenalty: false,
      ambushed: false,
      lastEvent: null,
    },
    useCustomMap: true,
    mapRows: 4,
    bossPolicy: "victory",
    mapNodes: createDefaultMapNodes(modeCatalog.nodes),
  };
}

export interface MapValidationResult {
  valid: boolean;
  missingStartRow: boolean;
  unreachableUids: Set<string>;
  bossConflictRows: Set<number>;
  messages: string[];
}

export function validateEditorMap(nodes: EditorMapNode[]): MapValidationResult {
  const byUid = new Map(nodes.map((node) => [node.uid, node]));
  const startNodes = nodes.filter((node) => node.row === 0);
  const missingStartRow = startNodes.length === 0;

  const reachable = new Set<string>();
  const stack = startNodes.map((node) => node.uid);
  while (stack.length > 0) {
    const current = stack.pop()!;
    if (reachable.has(current)) continue;
    reachable.add(current);
    const node = byUid.get(current);
    if (!node) continue;
    for (const nextUid of node.nextUids) {
      const target = byUid.get(nextUid);
      if (target && target.row > node.row && !reachable.has(nextUid)) {
        stack.push(nextUid);
      }
    }
  }
  const unreachableUids = new Set(
    nodes.filter((node) => !reachable.has(node.uid)).map((node) => node.uid),
  );

  const rowGroups = new Map<number, EditorMapNode[]>();
  for (const node of nodes) {
    const group = rowGroups.get(node.row) ?? [];
    group.push(node);
    rowGroups.set(node.row, group);
  }
  const bossConflictRows = new Set<number>();
  for (const [row, group] of rowGroups) {
    if (group.some((node) => node.kind === "boss") && group.length > 1) {
      bossConflictRows.add(row);
    }
  }

  const messages: string[] = [];
  if (missingStartRow) {
    messages.push("출발 지점(맨 아래 1단계)에 지점을 하나 이상 놓아주세요.");
  }
  if (!missingStartRow && unreachableUids.size > 0) {
    messages.push("출발 지점에서 길이 이어지지 않은 지점이 있어요.");
  }
  if (bossConflictRows.size > 0) {
    messages.push("보스 지점은 한 단계에 단독으로 배치해야 겹치지 않아요.");
  }

  return {
    valid: messages.length === 0 && nodes.length > 0,
    missingStartRow,
    unreachableUids,
    bossConflictRows,
    messages,
  };
}

function serializeSpec(
  kind: NodeKind,
  spec: EditorNodeSpec | null,
  modeCatalog: DebugModeCatalog,
  encounters: EncounterEntry[],
  rosterIds: Set<number>,
  pieceCatalog: DebugPieceEntry[],
): Record<string, unknown> | undefined {
  if (!spec) return undefined;
  const cardSet = new Set(modeCatalog.cards.map((card) => card.kind));
  const relicSet = new Set(modeCatalog.relics.map((relic) => relic.kind));
  const itemSet = new Set(modeCatalog.items.map((item) => item.id));
  const eventSet = new Set(modeCatalog.events.map((event) => event.id));
  const pieceSet = new Set(pieceCatalog.map((piece) => piece.kind));

  if ((kind === "combat" || kind === "elite" || kind === "boss") && spec.type === "battle") {
    const expectedTier = kind === "combat" ? "normal" : kind;
    const validEncounter =
      spec.encounter !== null &&
      encounters.some((entry) => entry.index === spec.encounter && entry.tier === expectedTier)
        ? spec.encounter
        : null;
    const rewards = spec.rewards
      ?.filter((reward) => {
        if (reward.type === "card") return cardSet.has(reward.kind);
        if (reward.type === "relic") return relicSet.has(reward.relic);
        return itemSet.has(reward.id) && reward.quantity > 0;
      })
      .map((reward) =>
        reward.type === "card"
          ? { type: "card", kind: reward.kind }
          : reward.type === "relic"
            ? { type: "relic", relic: reward.relic }
            : { type: "item", id: reward.id, quantity: Math.max(1, Math.floor(reward.quantity)) },
      );
    const out: Record<string, unknown> = { type: "battle" };
    if (validEncounter !== null) out.encounter = validEncounter;
    if (rewards && rewards.length > 0) out.rewards = rewards;
    if (spec.rules_floor !== null) out.rules_floor = spec.rules_floor;
    if (spec.arbiter !== null) out.arbiter = spec.arbiter;
    if (Object.keys(out).length === 1) return undefined;
    return out;
  }

  if (kind === "event" && spec.type === "event") {
    if (!eventSet.has(spec.kind)) return undefined;
    return { type: "event", kind: spec.kind };
  }

  if (kind === "shop" && spec.type === "shop") {
    const offers = spec.offers
      .filter((offer) => {
        const p = offer.product;
        if (p.type === "card") return cardSet.has(p.kind);
        if (p.type === "relic") return relicSet.has(p.relic);
        if (p.type === "item") return itemSet.has(p.id) && p.quantity > 0;
        return rosterIds.has(p.id) && pieceSet.has(p.target);
      })
      .map((offer) => ({
        product:
          offer.product.type === "item"
            ? { type: "item", id: offer.product.id, quantity: Math.max(1, Math.floor(offer.product.quantity)) }
            : offer.product,
        price: Math.max(0, Math.floor(offer.price)),
      }));
    return { type: "shop", offers };
  }

  if (kind === "treasure" && spec.type === "treasure") {
    if (!relicSet.has(spec.relic)) return undefined;
    return { type: "treasure", relic: spec.relic };
  }

  return undefined;
}

export function buildExpeditionDebugConfig(
  state: ScenarioState,
  modeCatalog: DebugModeCatalog,
  statusCatalog: DebugStatusEntry[],
  pieceCatalog: DebugPieceEntry[],
  encounters: EncounterEntry[],
): Record<string, unknown> {
  const cardSet = new Set(modeCatalog.cards.map((card) => card.kind));
  const relicSet = new Set(modeCatalog.relics.map((relic) => relic.kind));
  const itemSet = new Set(modeCatalog.items.map((item) => item.id));
  const eventSet = new Set(modeCatalog.events.map((event) => event.id));
  const statusMap = new Map(statusCatalog.map((status) => [status.id, status]));

  const rosterIds = new Set(state.roster.map((piece) => piece.id));
  const kingId = state.roster.some((piece) => piece.id === state.kingId && piece.alive)
    ? state.kingId
    : state.roster.find((piece) => piece.alive)?.id ?? state.kingId;

  const inventory: Record<string, number> = {};
  for (const [id, quantity] of Object.entries(state.inventory)) {
    if (itemSet.has(id) && quantity > 0) {
      inventory[id] = Math.floor(quantity);
    }
  }

  const statuses: { id: number; status: string; stacks: number; ignore_cap: boolean }[] = [];
  for (const [rawId, pieceStatuses] of Object.entries(state.statuses)) {
    const id = Number(rawId);
    if (!rosterIds.has(id)) continue;
    for (const [status, stacks] of Object.entries(pieceStatuses)) {
      if (stacks <= 0) continue;
      const def = statusMap.get(status);
      if (!def) continue;
      const clamped = Math.min(255, Math.floor(stacks));
      const ignoreCap = def.stacking.type === "unique" ? false : clamped > def.stacking.cap;
      statuses.push({ id, status, stacks: clamped, ignore_cap: ignoreCap });
    }
  }

  const carriedHealth: Record<number, [number, number]> = {};
  for (const [rawId, pair] of Object.entries(state.carriedHealth)) {
    const id = Number(rawId);
    if (!rosterIds.has(id) || !Array.isArray(pair)) continue;
    const max = Math.max(1, Math.floor(pair[1]));
    const hp = Math.min(max, Math.max(1, Math.floor(pair[0])));
    carriedHealth[id] = [hp, max];
  }

  const carriedAttack: Record<number, number> = {};
  for (const [rawId, attack] of Object.entries(state.carriedAttack)) {
    const id = Number(rawId);
    if (rosterIds.has(id) && Number.isFinite(attack) && attack !== 0) {
      carriedAttack[id] = Math.trunc(attack);
    }
  }

  const config: Record<string, unknown> = {
    squad: state.squadId,
    seed: (state.seed >>> 0),
    floor: Math.max(1, Math.floor(state.floor)),
    gold: Math.max(0, Math.floor(state.gold)),
    deck: state.deck.filter((kind) => cardSet.has(kind)),
    relics: state.relics.filter((kind) => relicSet.has(kind)),
    upgrades: [],
    dead: [],
    cleared_stages: Math.max(0, Math.floor(state.flags.clearedStages)),
    bosses_defeated: Math.max(0, Math.floor(state.flags.bossesDefeated)),
    ammo: state.ammo !== null ? Math.max(0, Math.floor(state.ammo)) : null,
    cards_burned: Math.max(0, Math.floor(state.flags.cardsBurned)),
    reinforcement_used: state.flags.reinforcementUsed,
    hunger_protection_used: state.flags.hungerProtectionUsed,
    next_battle_penalty: state.flags.nextBattlePenalty,
    ambushed: state.flags.ambushed,
    roster: {
      replace_all: true,
      upsert: state.roster.map((piece) => ({
        id: piece.id,
        kind: piece.kind,
        origin: { file: piece.file, rank: piece.rank },
        position: piece.alive ? { file: piece.file, rank: piece.rank } : null,
      })),
      remove: [],
      king_id: kingId,
    },
    inventory,
    statuses,
    carried_health: carriedHealth,
    carried_attack: carriedAttack,
  };

  if (state.flags.lastEvent && eventSet.has(state.flags.lastEvent)) {
    config.last_event = state.flags.lastEvent;
  }
  if (state.ppongttaPiece !== null && rosterIds.has(state.ppongttaPiece)) {
    config.ppongtta_piece = state.ppongttaPiece;
  }

  if (state.useCustomMap && state.mapNodes.length > 0) {
    const sorted = [...state.mapNodes].sort((a, b) => a.row - b.row || a.lane - b.lane);
    const uidToId = new Map(sorted.map((node, index) => [node.uid, index]));
    const nodes = sorted.map((node, index) => {
      const next = Array.from(
        new Set(
          node.nextUids
            .map((uid) => {
              const target = sorted.find((candidate) => candidate.uid === uid);
              if (!target || target.row <= node.row) return null;
              return uidToId.get(uid) ?? null;
            })
            .filter((id): id is number => id !== null),
        ),
      );
      const encoded: Record<string, unknown> = {
        id: index,
        row: node.row,
        lane: node.kind === "boss" ? BOSS_LANE : node.lane,
        kind: node.kind,
        next,
      };
      const spec = serializeSpec(node.kind, node.spec, modeCatalog, encounters, rosterIds, pieceCatalog);
      if (spec) encoded.spec = spec;
      return encoded;
    });
    config.map = {
      nodes,
      boss_policy: state.bossPolicy,
    };
  }

  return config;
}
