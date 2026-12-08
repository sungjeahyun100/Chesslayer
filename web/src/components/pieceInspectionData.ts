import type { CompendiumPiece } from "../Compendium";
import { isSubspaceCell } from "../board/boardCoords";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import { statusDefinitions, statusVisuals, type StatusKind } from "../game/statusVisuals";
import type { BossState, EnemyInspection, Piece, Snapshot } from "../types";
import {
  ACTIVE_ABILITY_META,
  MOVEMENT_ARCHETYPE_BY_KEY,
  MOVEMENT_NOTES_BY_KEY,
  PASSIVE_ABILITIES_BY_KEY,
  PURE_MOVEMENT_KEYS,
} from "./pieceAbilityCatalog";

export type FactionKey = "ally" | "enemy" | "neutral";

export interface UpgradeTierInfo {
  depth: number;
  label: string;
  temporary: boolean;
}

export interface InspectedAbility {
  id: string;
  kind: "active" | "passive";
  icon: string;
  name: string;
  description: string;
  condition?: string;
  availability?: string;
}

export interface InspectedStatus {
  id: string;
  icon: string;
  name: string;
  description: string;
  stackLabel?: string;
  remaining?: string;
  permanent: boolean;
  harmful: boolean;
}

export interface PieceInspectionData {
  showcase: {
    name: string;
    baseName: string | null;
    faction: { key: FactionKey; label: string };
    royal: boolean;
    coordinate: string;
    inSubspace: boolean;
    upgradeTier: UpgradeTierInfo | null;
    stats: Piece["stats"];
    classLabel: string | null;
    score: number | undefined;
    bossStats: {
      hp: number;
      ammo: number;
      maxAmmo: number;
      hookName: string | null;
    } | null;
  };
  movement: {
    summary: string;
    auxiliaryNote: string | null;
    baseCompendiumPiece: CompendiumPiece | null;
    activeCompendiumPiece: CompendiumPiece | null;
    diceLabel: string | null;
    movementGodActive: boolean;
    movementGodPiece: CompendiumPiece | null;
    absorbedPieces: { name: string; piece: CompendiumPiece | null }[];
  };
  abilities: InspectedAbility[];
  statuses: InspectedStatus[];
}

const DICE_NAMES = ["폰", "나이트", "비숍", "룩", "퀸", "킹"] as const;
const DICE_KEYS = ["pawn", "knight", "bishop", "rook", "queen", "king"] as const;

const CLASS_LABELS: Record<NonNullable<Piece["class"]>, string> = {
  pawn: "폰",
  minor: "마이너",
  major: "메이져",
  other: "별도",
};

const HARMFUL_STATUS_KINDS = new Set<string>([
  "guilt",
  "madness",
  "incapacitated",
  "weakness",
  "bell",
  "death_threshold",
  "explosive",
  "pest",
  "disarmed",
  "suppressed",
  "boss_hook",
]);

interface StatusRuleMeta {
  stackable?: boolean;
  stackUnit?: string;
  permanent?: boolean;
  remaining?: (stacks: number) => string | undefined;
  description?: string;
}

const STATUS_RULE_META: Partial<Record<StatusKind, StatusRuleMeta>> = {
  ingredient: { permanent: true },
  blessing: { permanent: true },
  hunger: { permanent: true },
  madness: { stackable: true, stackUnit: "중첩", permanent: true, remaining: (s) => `발동까지 ${Math.max(0, 3 - s)}중첩` },
  guilt: { stackable: true, stackUnit: "중첩", permanent: true, remaining: (s) => `발동까지 ${Math.max(0, 2 - s)}중첩` },
  agility: { stackable: true, stackUnit: "회", permanent: false, remaining: () => "진영 턴 종료 시 소멸" },
  weakness: { stackable: true, stackUnit: "단계", permanent: false, remaining: () => "다음 진영 턴 시작 시 발동" },
  incapacitated: { stackable: true, stackUnit: "턴", permanent: true, remaining: (s) => `남은 휴식 ${s}턴` },
  pest: { stackable: true, stackUnit: "중첩", permanent: false, remaining: (s) => `남은 ${s}턴` },
  corpse_bags: { stackable: true, stackUnit: "개", permanent: true },
  spirit_bomb: { permanent: true },
  excited: { permanent: true },
  movement_god: { permanent: false, remaining: () => "이번 턴 종료 시 소멸" },
  dining: { permanent: false, remaining: () => "다음 행동 시 소모" },
  death_threshold: { permanent: true },
  bell: { permanent: false, remaining: () => "다음 종소리 시 발동" },
  temporary: { permanent: true },
  aimed: { stackable: true, stackUnit: "%p", permanent: false, remaining: () => "다음 사격 시 소모" },
  propellant: { stackable: true, stackUnit: "%p", permanent: false, remaining: () => "다음 관통 사격 시 소모" },
  entrenched_pending: { permanent: false, remaining: () => "턴 유지 중" },
  entrenched_ready: { permanent: false, remaining: () => "방어 태세 활성" },
  suppressed: { permanent: false, remaining: () => "제압 해제 시까지" },
  reckless: { permanent: false, remaining: () => "돌격 종료 시까지" },
  ward: { permanent: true, remaining: () => "피격 1회 방어 시 소모" },
  explosive: { permanent: true, remaining: () => "점화 시 폭발" },
  arbiter: { permanent: true },
};

function computeUpgradeTier(
  piece: Piece,
  compendiumPieces: CompendiumPiece[],
  state: Snapshot,
): UpgradeTierInfo | null {
  const incoming = new Map<number, number[]>();
  const outgoing = new Set<number>();

  for (const edge of state.upgrade_paths ?? []) {
    outgoing.add(edge.from);
    const list = incoming.get(edge.to) ?? [];
    list.push(edge.from);
    incoming.set(edge.to, list);
  }
  for (const entry of compendiumPieces) {
    for (const edge of entry.upgrades) {
      outgoing.add(edge.from);
      const list = incoming.get(edge.to) ?? [];
      if (!list.includes(edge.from)) list.push(edge.from);
      incoming.set(edge.to, list);
    }
  }

  // BFS backward to find shortest distance to a root piece (a piece with no incoming upgrades).
  const visited = new Set<number>([piece.kind]);
  const queue: { kind: number; depth: number }[] = [{ kind: piece.kind, depth: 0 }];
  let minDepth = Infinity;

  while (queue.length > 0) {
    const current = queue.shift()!;
    const parents = incoming.get(current.kind);
    if (!parents || parents.length === 0) {
      minDepth = Math.min(minDepth, current.depth);
      continue;
    }
    for (const parent of parents) {
      if (!visited.has(parent)) {
        visited.add(parent);
        queue.push({ kind: parent, depth: current.depth + 1 });
      }
    }
  }

  const depth = Number.isFinite(minDepth) ? minDepth : 0;
  const inUpgradeTree = depth > 0 || outgoing.has(piece.kind);

  if (inUpgradeTree) {
    if (depth === 0 && !piece.temporary_upgrade) {
      return { depth: 0, label: "기본 단계", temporary: false };
    }
    if (depth > 0) {
      return {
        depth,
        label: piece.temporary_upgrade ? `${depth}단계 · 일시 강화` : `${depth}단계 강화`,
        temporary: piece.temporary_upgrade,
      };
    }
  }

  if (piece.temporary_upgrade) {
    return { depth: 0, label: "일시 강화", temporary: true };
  }
  return null;
}

function resolveDicePiece(
  piece: Piece,
  basePiece: CompendiumPiece | null,
  compendiumByKey: Map<string, CompendiumPiece>,
): { activePiece: CompendiumPiece | null; diceLabel: string | null } {
  if (!piece.dice_roll || (piece.key !== "gambler" && piece.key !== "jockey")) {
    return { activePiece: basePiece, diceLabel: null };
  }
  const idx = piece.dice_roll - 1;
  const rolledKey = DICE_KEYS[idx];
  const rolledName = DICE_NAMES[idx];
  const rolledEntry = rolledKey ? compendiumByKey.get(rolledKey) : undefined;
  const kingEntry = compendiumByKey.get("king");

  if (!rolledEntry) {
    return { activePiece: basePiece, diceLabel: rolledName ? `🎲 ${piece.dice_roll} · ${rolledName}` : null };
  }
  if (piece.key === "jockey" && kingEntry && basePiece) {
    const mergedMoves = Array.from(new Set([...kingEntry.moves, ...rolledEntry.moves]));
    const mergedCaptures = Array.from(new Set([...kingEntry.captures, ...rolledEntry.captures]));
    return {
      activePiece: {
        ...basePiece,
        kind: rolledEntry.kind,
        moves: mergedMoves,
        captures: mergedCaptures,
      },
      diceLabel: `🎲 ${piece.dice_roll} · 킹 + ${rolledName}`,
    };
  }
  return {
    activePiece: {
      ...rolledEntry,
      key: piece.key,
      name: piece.name,
    },
    diceLabel: `🎲 ${piece.dice_roll} · ${rolledName}`,
  };
}

function enemyEffectStatusText(effectId: string, effects: EnemyInspection["effects"]): string | undefined {
  const match = effects?.find((effect) => effect.effect_id === effectId);
  if (!match) return undefined;
  if (match.targets.length > 0) return `현재 대상 ${match.targets.length}곳`;
  if (match.area.length > 0) return `영향 범위 ${match.area.length}칸`;
  return "현재 발동 가능";
}

function matchesEnemyEffect(abilityName: string, effects: EnemyInspection["effects"]): string | undefined {
  if (!effects?.length) return undefined;
  const nameToEffectId: Record<string, string> = {
    "제1의 폭탄": "plant_explosive",
    "점화": "ignite_explosives",
    "위치 쉬프트": "position_shift",
    "불평등 교환": "unequal_exchange",
    "흡혈": "vampirism",
    "소용돌이": "whirlwind",
    "연행": "escort",
    "공간 팽창": "space_expansion",
    "시간정지": "time_stop",
    "공간 삭제": "space_erasure",
    "소멸": "annihilation",
  };
  const mappedId = nameToEffectId[abilityName];
  return mappedId ? enemyEffectStatusText(mappedId, effects) : undefined;
}

export function buildPieceInspectionData({
  piece,
  compendiumPieces,
  state,
  encounterStatuses = [],
  enemyEffects,
  initiativeRemaining,
}: {
  piece: Piece;
  compendiumPieces: CompendiumPiece[];
  state: Snapshot;
  encounterStatuses?: StatusCatalogEntry[];
  enemyEffects?: EnemyInspection["effects"];
  initiativeRemaining: number;
}): PieceInspectionData {
  const compendiumByKind = new Map(compendiumPieces.map((entry) => [entry.kind, entry]));
  const compendiumByKey = new Map(compendiumPieces.map((entry) => [entry.key, entry]));
  const compendiumByName = new Map(compendiumPieces.map((entry) => [entry.name, entry]));
  const baseCompendiumPiece = compendiumByKind.get(piece.kind) ?? compendiumByKey.get(piece.key) ?? null;
  const presentationKey = piece.hatch_turns_remaining !== undefined ? "divine_egg" : piece.key;

  const faction =
    piece.owner === 0
      ? { key: "ally" as const, label: "아군" }
      : piece.owner === 1
        ? { key: "enemy" as const, label: "적군" }
        : { key: "neutral" as const, label: "중립" };

  const baseName =
    baseCompendiumPiece && baseCompendiumPiece.name !== piece.name
      ? baseCompendiumPiece.name
      : null;

  const inSubspace = isSubspaceCell(piece.cell);
  const upgradeTier = computeUpgradeTier(piece, compendiumPieces, state);

  const boss: BossState | null = piece.key === "tribal_dictator" ? state.boss : null;
  const bossStats = boss
    ? {
        hp: boss.hp,
        ammo: boss.ammo,
        maxAmmo: boss.max_ammo,
        hookName: boss.hook_name,
      }
    : null;

  // Movement data
  const movementGodActive = piece.statuses.some((status) => status.id === "movement_god");
  const movementGodPiece = compendiumByKey.get("movement_god") ?? null;
  const { activePiece: activeCompendiumPiece, diceLabel } = resolveDicePiece(
    piece,
    presentationKey === piece.key ? baseCompendiumPiece : compendiumByKey.get(presentationKey) ?? null,
    compendiumByKey,
  );

  const summary = movementGodActive
    ? `${MOVEMENT_ARCHETYPE_BY_KEY.movement_god} (행마의 신)`
    : diceLabel ?? MOVEMENT_ARCHETYPE_BY_KEY[presentationKey] ?? baseCompendiumPiece?.name ?? piece.name;

  const auxiliaryNote = PURE_MOVEMENT_KEYS.has(presentationKey)
    ? (piece.description || null)
    : (MOVEMENT_NOTES_BY_KEY[presentationKey] ?? null);

  const absorbedNames = piece.key === "tribal_dictator" && boss?.learned.length
    ? boss.learned
    : piece.absorbed_moves;
  const absorbedPieces = absorbedNames.map((name) => ({
    name,
    piece: compendiumByName.get(name) ?? null,
  }));

  // Abilities (deduplicated strictly by structural IDs, never by text comparison)
  const abilities: InspectedAbility[] = [];
  const livePieceAbilities = state.abilities?.filter((ability) => ability.piece_id === piece.id) ?? [];
  const liveByName = new Map(livePieceAbilities.map((ability) => [ability.name, ability]));
  const representedActiveNames = new Set<string>();

  for (const active of baseCompendiumPiece?.abilities ?? []) {
    representedActiveNames.add(active.name);
    const meta = ACTIVE_ABILITY_META[active.name];
    const live = liveByName.get(active.name);
    let availability: string | undefined;
    if (piece.owner === 0 && state.phase === "combat" && state.turn === 0 && live) {
      availability = live.targets.length > 0 ? `현재 대상 ${live.targets.length}곳` : "현재 대상 없음";
    } else if (piece.owner === 1) {
      availability = matchesEnemyEffect(active.name, enemyEffects);
    }
    abilities.push({
      id: `active:${piece.key}:${active.name}`,
      kind: "active",
      icon: meta?.icon ?? "✦",
      name: active.name,
      description: active.description,
      condition: meta?.condition,
      availability,
    });
  }

  for (const live of livePieceAbilities) {
    if (representedActiveNames.has(live.name)) continue;
    representedActiveNames.add(live.name);
    const meta = ACTIVE_ABILITY_META[live.name];
    abilities.push({
      id: `live-active:${live.id}`,
      kind: "active",
      icon: meta?.icon ?? "✦",
      name: live.name,
      description: live.description,
      condition: meta?.condition,
      availability:
        state.phase === "combat" && state.turn === 0
          ? live.targets.length > 0
            ? `현재 대상 ${live.targets.length}곳`
            : "현재 대상 없음"
          : undefined,
    });
  }

  for (const passive of PASSIVE_ABILITIES_BY_KEY[presentationKey] ?? []) {
    if (piece.key === "king" && piece.owner !== 0) continue;
    abilities.push({
      id: `passive:${presentationKey}:${passive.id}`,
      kind: "passive",
      icon: passive.icon,
      name: passive.name,
      description: passive.description,
      condition: passive.condition,
    });
  }

  if (piece.key === "tribal_dictator" && boss?.learned_abilities.length) {
    for (const learned of boss.learned_abilities) {
      abilities.push({
        id: `learned:${learned.name}`,
        kind: "passive",
        icon: "♛",
        name: `제왕학 · ${learned.name}`,
        description: learned.description,
        condition: "습득한 능력",
      });
    }
  }

  // Fallback for any non-pure piece whose abilities were not cataloged
  if (!PURE_MOVEMENT_KEYS.has(piece.key) && abilities.length === 0 && piece.description) {
    abilities.push({
      id: `piece-desc:${piece.key}`,
      kind: "passive",
      icon: "✦",
      name: "고유 특성",
      description: piece.description,
    });
  }

  // Statuses (only currently active combat/expedition statuses & instance modifiers)
  const encounterStatusByKind = new Map(encounterStatuses.map((entry) => [entry.kind, entry]));
  const statuses: InspectedStatus[] = [];
  const seenStatusIds = new Set<string>();

  for (const visual of statusVisuals(piece)) {
    seenStatusIds.add(visual.kind);
    const rule = STATUS_RULE_META[visual.kind];
    const encounterEntry = encounterStatusByKind.get(visual.kind);
    const description = encounterEntry?.effect ?? visual.description;
    const isHarmful =
      HARMFUL_STATUS_KINDS.has(visual.kind) || (visual.kind === "hunger" && visual.count === 3);
    const stackLabel =
      rule?.stackable && visual.count > 0
        ? visual.kind === "aimed" || visual.kind === "propellant"
          ? `+${visual.count}${rule.stackUnit ?? ""}`
          : `${visual.count}${rule.stackUnit ?? ""}`
        : undefined;
    const remaining = rule?.remaining?.(visual.count);

    statuses.push({
      id: `status:${visual.kind}`,
      icon: visual.icon,
      name: visual.kind === "hunger" ? visual.label : visual.name,
      description,
      stackLabel,
      remaining,
      permanent: Boolean(rule?.permanent),
      harmful: isHarmful,
    });
  }

  if (piece.stats?.disarmed && !seenStatusIds.has("disarmed")) {
    statuses.push({
      id: "mod:disarmed",
      icon: "⊘",
      name: "비무장",
      description: "상대 기물을 포획하는 행동을 할 수 없습니다.",
      remaining: "해당 진영 턴 종료 시 해제",
      permanent: false,
      harmful: true,
    });
  }

  if (piece.self_defense) {
    statuses.push({
      id: "mod:self_defense",
      icon: "◆",
      name: "호신용품",
      description: "적에게 직접 포획되어 사망하면 포획한 적도 함께 사망합니다.",
      permanent: true,
      harmful: false,
    });
  }

  if (piece.limiter) {
    statuses.push({
      id: "mod:limiter",
      icon: "⚡",
      name: "리미터 해제",
      description: "남은 이동 횟수가 0이 되면 즉시 사망하고 턴이 종료됩니다.",
      stackLabel: `${piece.limiter.moves_left}회`,
      remaining: `남은 이동 ${piece.limiter.moves_left}회`,
      permanent: false,
      harmful: true,
    });
  }

  if (typeof piece.hatch_turns_remaining === "number") {
    statuses.push({
      id: "mod:hatch",
      icon: "✹",
      name: "부화 대기",
      description: "부화가 완료되면 상하좌우에 피해를 주고 신성 불사조로 깨어납니다. 부화 전 파괴 시 승리합니다.",
      remaining: `적 턴 종료 ${piece.hatch_turns_remaining}회`,
      permanent: false,
      harmful: false,
    });
  }

  if (state.subspace && (state.subspace.actor_id === piece.id || inSubspace)) {
    statuses.push({
      id: "mod:subspace",
      icon: "⬚",
      name: inSubspace ? "아공간 체류" : "아공간 전개",
      description: inSubspace
        ? "보드 외곽 아공간에 머무르고 있어 플레이어의 이동·포획·사격·카드 대상이 되지 않습니다."
        : "보드 외곽 아공간 36칸이 개방되어 있습니다.",
      remaining: `남은 ${state.subspace.remaining}수`,
      permanent: false,
      harmful: false,
    });
  }

  if (state.time_stop && state.time_stop.actor_id === piece.id) {
    statuses.push({
      id: "mod:time_stop",
      icon: "◷",
      name: "시간정지 활성",
      description: "플레이어는 턴 종료만 실행할 수 있으며 카드 드로우와 턴 종료 손패 처리가 정지됩니다.",
      remaining: `남은 ${state.time_stop.remaining}수`,
      permanent: false,
      harmful: false,
    });
  }

  if (initiativeRemaining > 0) {
    statuses.push({
      id: "mod:initiative",
      icon: "🛡",
      name: "선공권 보호",
      description: "상대 진영으로부터 직접 포획당하지 않습니다.",
      remaining: `남은 상대 턴 ${initiativeRemaining}회`,
      permanent: false,
      harmful: false,
    });
  }

  if (state.boss?.hook_target === piece.cell) {
    statuses.push({
      id: "mod:boss_hook",
      icon: "⛓",
      name: "갈고리 표적",
      description: "다음 적 턴 시작 시 부족의 독재자 곁으로 끌려갑니다.",
      remaining: "다음 적 턴",
      permanent: false,
      harmful: true,
    });
  }

  // Fallback for any unexpected status ID not in statusDefinitions
  for (const raw of piece.statuses) {
    if (seenStatusIds.has(raw.id) || raw.id in statusDefinitions) continue;
    seenStatusIds.add(raw.id);
    statuses.push({
      id: `status-raw:${raw.id}`,
      icon: "◈",
      name: raw.label,
      description: `${raw.label} 효과가 적용 중입니다.`,
      stackLabel: raw.stacks > 1 ? `${raw.stacks}` : undefined,
      permanent: false,
      harmful: false,
    });
  }

  return {
    showcase: {
      name: piece.name,
      baseName,
      faction,
      royal: piece.royal,
      coordinate: piece.square.toUpperCase(),
      inSubspace,
      upgradeTier,
      stats: piece.stats,
      classLabel: piece.class ? CLASS_LABELS[piece.class] : null,
      score: piece.score,
      bossStats,
    },
    movement: {
      summary,
      auxiliaryNote,
      baseCompendiumPiece,
      activeCompendiumPiece,
      diceLabel,
      movementGodActive,
      movementGodPiece,
      absorbedPieces,
    },
    abilities,
    statuses,
  };
}
