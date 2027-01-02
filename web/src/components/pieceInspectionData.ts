import type { CompendiumPiece } from "../Compendium";
import { isSubspaceCell } from "../board/boardCoords";
import { statusByKind, type StatusCatalogEntry } from "../game/statusCatalog";
import { statusDefinitions, statusVisuals, type StatusKind } from "../game/statusVisuals";
import type { BossState, EnemyInspection, Piece, RandomAbilityView, Snapshot } from "../types";
import type {
  AbilityDisplayMeta,
  BattleDetailExtras,
  UnitDetailViewModel,
} from "./unitDetailTypes";

export type FactionKey = "ally" | "enemy" | "neutral";

export interface UpgradeTierInfo {
  depth: number;
  label: string;
}

export interface InspectedAbility {
  id: string;
  kind: "active" | "passive";
  icon: string;
  name: string;
  description: string;
  condition?: string;
  manaCost?: number;
  cooldownTurns?: number;
  remainingCooldown?: number;
  availability?: string;
}

export function abilityVariantKey({ id, copied_kind }: { id: string; copied_kind?: number | null }): string {
  return copied_kind == null ? id : `${copied_kind}:${id}`;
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

export interface MoveManaCostInfo {
  cost: number;
  forRecruit: boolean;
}

export function resolvePieceMoveManaCost(
  piece: Pick<Piece, "kind" | "owner" | "move_mana_cost">,
  compendiumPieces: CompendiumPiece[],
  usesManaMovement: boolean,
): MoveManaCostInfo | null {
  if (!usesManaMovement || (piece.owner !== 0 && piece.owner !== 1)) {
    return null;
  }
  const cost =
    piece.move_mana_cost ??
    compendiumPieces.find((entry) => entry.kind === piece.kind)?.move_mana_cost;
  return cost == null ? null : { cost, forRecruit: piece.owner === 1 };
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
    moveManaCost: MoveManaCostInfo | null;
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
    absorbedPieces: { name: string; piece: CompendiumPiece | null }[];
  };
  abilities: InspectedAbility[];
  randomAbilities: RandomAbilityView[];
  statuses: InspectedStatus[];
}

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
  desperation: { permanent: true },
  frenzy: { permanent: false },
  leap_discount: { permanent: false, remaining: () => "이번 턴 종료 시 소멸" },
  free_move: { stackable: true, stackUnit: "회" },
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
  state?: Snapshot,
): UpgradeTierInfo | null {
  const incoming = new Map<number, number[]>();
  const outgoing = new Set<number>();

  for (const edge of state?.upgrade_paths ?? []) {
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

  if (!inUpgradeTree) return null;
  return { depth, label: depth === 0 ? "기본 단계" : `${depth}단계 강화` };
}

function resolveDicePiece(
  piece: Piece,
  basePiece: CompendiumPiece | null,
  compendiumByKind: Map<number, CompendiumPiece>,
): { activePiece: CompendiumPiece | null; diceLabel: string | null } {
  const rolled = piece.rolled_movement;
  if (!rolled || !piece.dice_roll) return { activePiece: basePiece, diceLabel: null };

  const diceLabel = `🎲 ${piece.dice_roll} · ${rolled.additional_name ? `${rolled.additional_name} + ` : ""}${rolled.name}`;
  const rolledEntry = compendiumByKind.get(rolled.kind);
  const additionalEntry = rolled.additional === null ? undefined : compendiumByKind.get(rolled.additional);
  if (!rolledEntry) return { activePiece: basePiece, diceLabel };
  return {
    activePiece: {
      ...rolledEntry,
      key: piece.key,
      name: piece.name,
      moves: [...new Set([...(additionalEntry?.moves ?? []), ...rolledEntry.moves])],
      captures: [...new Set([...(additionalEntry?.captures ?? []), ...rolledEntry.captures])],
    },
    diceLabel,
  };
}

function enemyEffectStatusText(id: string, effectId: string, effects: EnemyInspection["effects"]): string | undefined {
  const match = effects?.find((effect) =>
    effect.ability_id === id || (effect.ability_id === undefined && effect.effect_id === effectId));
  if (!match) return undefined;
  if (match.targets.length > 0) return `현재 대상 ${match.targets.length}곳`;
  if (match.area.length > 0) return `영향 범위 ${match.area.length}칸`;
  return "현재 발동 가능";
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
  state?: Snapshot;
  encounterStatuses?: StatusCatalogEntry[];
  enemyEffects?: EnemyInspection["effects"];
  initiativeRemaining: number;
}): PieceInspectionData {
  const compendiumByKind = new Map(compendiumPieces.map((entry) => [entry.kind, entry]));
  const definition = compendiumByKind.get(piece.kind) ?? null;
  const layer = definition?.layer_previews?.find((form) => form.id === piece.layer);
  const baseCompendiumPiece = definition && layer ? {
    ...definition, key: layer.image_key, moves: layer.moves, captures: layer.captures, shots: layer.shots,
  } : definition;
  const presentation = piece.presentation ?? definition?.presentation;

  const faction =
    piece.owner === 0
      ? { key: "ally" as const, label: "아군" }
      : piece.owner === 1
        ? { key: "enemy" as const, label: "적군" }
        : { key: "neutral" as const, label: "중립" };

  const baseName =
    definition && definition.name !== piece.name
      ? definition.name
      : null;

  const inSubspace = isSubspaceCell(piece.cell);
  const upgradeTier = computeUpgradeTier(piece, compendiumPieces, state);
  const moveManaCost = resolvePieceMoveManaCost(
    piece,
    compendiumPieces,
    state ? Boolean(state.resources.mana?.pays_for_movement) : true,
  );

  const boss: BossState | null = piece.boss ?? (state?.boss?.actor_id === piece.id ? state.boss : null);
  const bossStats = boss
    ? {
        hp: boss.hp,
        ammo: boss.ammo,
        maxAmmo: boss.max_ammo,
        hookName: boss.hook_name,
      }
    : null;

  const { activePiece: activeCompendiumPiece, diceLabel } = resolveDicePiece(piece, baseCompendiumPiece, compendiumByKind);
  const summary = diceLabel ?? presentation?.movement_archetype ?? definition?.name ?? piece.name;
  const auxiliaryNote = presentation?.movement_only ? (piece.description || null) : presentation?.movement_note ?? null;
  const absorbedPieces = piece.absorbed_moves.map((name, index) => ({
    name, piece: compendiumByKind.get(piece.absorbed_move_kinds?.[index] ?? -1) ?? null,
  }));

  const abilities: InspectedAbility[] = [];
  const livePieceAbilities = state?.abilities?.filter((ability) => ability.piece_id === piece.id) ?? [];
  const liveByKey = new Map(livePieceAbilities.map((ability) => [abilityVariantKey(ability), ability]));
  const isPlayerTurn = state?.phase === "combat" && state?.turn === 0;
  const liveStatus = (targetCount: number) => targetCount ? `현재 대상 ${targetCount}곳` : "현재 대상 없음";
  const seenActive = new Set<string>();
  const cooldownByKey = new Map((piece.ability_cooldowns ?? []).map((entry) => [abilityVariantKey(entry), entry]));
  for (const active of piece.active_ability_info ?? definition?.abilities ?? []) {
    const key = abilityVariantKey(active);
    if (seenActive.has(key)) continue;
    seenActive.add(key);
    const live = liveByKey.get(key);
    const cd = cooldownByKey.get(key);
    const baseCooldown = live?.cooldown ?? active.cooldown ?? cd?.cooldown ?? 0;
    const remainingCooldown = cd?.remaining ?? 0;
    const manaCost = live?.mana_cost ?? active.mana_cost ?? 0;
    const availability = remainingCooldown > 0
      ? "재사용 대기"
      : piece.owner === 1
        ? enemyEffectStatusText(active.id, active.effect_id, enemyEffects) ?? (baseCooldown > 0 ? "사용 가능" : undefined)
        : piece.owner === 0 && isPlayerTurn && live
          ? liveStatus(live.targets.length)
          : baseCooldown > 0
            ? "사용 가능"
            : undefined;
    abilities.push({
      id: `active:${key}`,
      kind: "active",
      icon: active.icon,
      name: active.name,
      description: active.description,
      condition: active.condition,
      manaCost,
      cooldownTurns: baseCooldown,
      remainingCooldown,
      availability,
    });
  }
  for (const live of livePieceAbilities) {
    const key = abilityVariantKey(live);
    if (seenActive.has(key)) continue;
    seenActive.add(key);
    const cd = cooldownByKey.get(key);
    const remainingCooldown = cd?.remaining ?? 0;
    abilities.push({
      id: `live-active:${key}`,
      kind: "active",
      icon: live.icon ?? "✦",
      name: live.name,
      description: live.description,
      condition: live.condition,
      manaCost: live.mana_cost ?? 0,
      cooldownTurns: live.cooldown ?? cd?.cooldown ?? 0,
      remainingCooldown,
      availability: remainingCooldown > 0 ? "재사용 대기" : isPlayerTurn ? liveStatus(live.targets.length) : undefined,
    });
  }

  for (const passive of presentation?.passive_abilities ?? []) {
    if (passive.allied_only && piece.owner !== 0) continue;
    abilities.push({
      id: `passive:${passive.id}`,
      kind: "passive",
      icon: passive.icon,
      name: passive.name,
      description: passive.description,
      condition: passive.condition,
    });
  }

  for (const [index, learned] of (boss?.learned_abilities ?? []).entries()) {
    abilities.push({
      id: `learned:${index}`,
      kind: "passive",
      icon: "♛",
      name: `제왕학 · ${learned.name}`,
      description: learned.description,
      condition: "습득한 능력",
    });
  }

  if (!presentation?.movement_only && abilities.length === 0 && piece.description) {
    abilities.push({
      id: "piece-description",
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
    const reference = statusByKind.get(visual.kind);
    const description = [encounterEntry?.effect ?? visual.description,
      reference?.stacking, reference?.removal].filter(Boolean).join(" ");
    const isHarmful =
      HARMFUL_STATUS_KINDS.has(visual.kind) || (visual.kind === "hunger" && visual.count === 3);
    const stackLabel =
      rule?.stackable && visual.count > 0
        ? visual.kind === "aimed" || visual.kind === "propellant"
          ? `+${visual.count}${rule.stackUnit ?? ""}`
          : `${visual.count}${rule.stackUnit ?? ""}`
        : undefined;
    const remaining = rule?.remaining?.(visual.count) ?? reference?.duration;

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

  if (typeof piece.hatch_turns_remaining === "number") {
    statuses.push({
      id: "mod:hatch",
      icon: "✹",
      name: "부화 대기",
      description: "부화가 완료되면 상하좌우에 피해를 주고 신성 불사조로 깨어납니다. 알이 파괴되면 부화가 취소됩니다.",
      remaining: `자신의 진영 턴 종료 ${piece.hatch_turns_remaining}회`,
      permanent: false,
      harmful: false,
    });
  }

  if (state?.subspace && (state.subspace.actor_id === piece.id || inSubspace)) {
    statuses.push({
      id: "mod:subspace",
      icon: "⬚",
      name: inSubspace ? "아공간 체류" : "아공간 전개",
      description: inSubspace
        ? "보드 외곽 아공간에 머무르고 있어 상대의 이동·포획·사격 대상이 되지 않습니다."
        : "보드 외곽 아공간 36칸이 개방되어 있습니다.",
      remaining: `남은 ${state.subspace.remaining}수`,
      permanent: false,
      harmful: false,
    });
  }

  if (state?.time_stop && state.time_stop.actor_id === piece.id) {
    statuses.push({
      id: "mod:time_stop",
      icon: "◷",
      name: "시간정지 활성",
      description: "상대는 턴 종료만 할 수 있습니다.",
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

  if (state?.boss?.hook_target === piece.cell
      || state?.pieces.some((actor) => actor.boss?.hook_target === piece.cell)) {
    statuses.push({
      id: "mod:boss_hook",
      icon: "⛓",
      name: "갈고리 표적",
      description: "갈고리를 건 독재자의 다음 턴 시작에 그 기물 곁으로 끌려갑니다.",
      remaining: "독재자의 다음 턴",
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
      moveManaCost,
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
      absorbedPieces,
    },
    abilities,
    randomAbilities: piece.random_abilities ?? [],
    statuses,
  };
}

export function buildBattleUnitDetail({
  piece,
  compendiumPieces,
  state,
  encounterStatuses = [],
  enemyEffects,
  initiativeRemaining,
}: {
  piece: Piece;
  compendiumPieces: CompendiumPiece[];
  state?: Snapshot;
  encounterStatuses?: StatusCatalogEntry[];
  enemyEffects?: EnemyInspection["effects"];
  initiativeRemaining: number;
}): {
  viewModel: UnitDetailViewModel;
  battleExtras: BattleDetailExtras;
  abilityMetaById: Record<string, AbilityDisplayMeta>;
  activeBoardPiece: CompendiumPiece | null;
  baseBoardPiece: CompendiumPiece | null;
} {
  const data = buildPieceInspectionData({
    piece,
    compendiumPieces,
    state,
    encounterStatuses,
    enemyEffects,
    initiativeRemaining,
  });

  const abilityMetaById: Record<string, AbilityDisplayMeta> = {};
  for (const ability of data.abilities) {
    abilityMetaById[ability.id] = {
      kind: ability.kind,
      icon: ability.icon,
      condition: ability.condition,
      manaCost: ability.manaCost,
      cooldownTurns: ability.cooldownTurns,
      remainingCooldown: ability.remainingCooldown,
      availability: ability.availability,
    };
  }

  const compendiumIndex = compendiumPieces.findIndex((entry) => entry.kind === piece.kind);
  const codexNo = compendiumIndex >= 0 ? `No.${String(compendiumIndex + 1).padStart(2, "0")}` : "No.--";
  const tier: UnitDetailViewModel["tier"] =
    data.showcase.upgradeTier && data.showcase.upgradeTier.depth > 0 ? "upgraded" : "base";

  const viewModel: UnitDetailViewModel = {
    mode: "battle",
    id: String(piece.kind),
    codexNo,
    unlocked: true,
    faction: data.showcase.faction.key,
    name: data.showcase.name,
    categoryLabel: data.showcase.classLabel ? `${data.showcase.classLabel} 계열` : "전술 개체",
    manaCost: data.showcase.moveManaCost?.cost ?? 0,
    tier,
    battleContext: {
      coord: data.showcase.coordinate,
      activeStatuses: data.statuses.map((status) => ({
        id: status.id,
        name: status.name,
        turns: 0,
      })),
    },
    movement: {
      defaultOrigin: piece.owner === 1 ? "D5" : "D4",
      summary: data.movement.summary,
      footnote:
        "빈 보드 기준 고유 행마입니다. 실제 전투에서는 아군·적군 배치, 상태이상, 보드 경계에 따라 가능한 수가 달라집니다.",
      patternId: piece.key,
    },
    abilities: data.abilities.map((ability) => ({
      id: ability.id,
      name: ability.name,
      desc: ability.description,
      keywords: [],
    })),
  };

  const battleExtras: BattleDetailExtras = {
    inSubspace: data.showcase.inSubspace,
    royal: data.showcase.royal,
    upgradeTierLabel: data.showcase.upgradeTier?.label ?? null,
    baseName: data.showcase.baseName,
    score: data.showcase.score,
    stats: data.showcase.stats,
    moveManaForRecruit: Boolean(data.showcase.moveManaCost?.forRecruit),
    showMoveManaCost: data.showcase.moveManaCost !== null,
    bossStats: data.showcase.bossStats,
    auxiliaryNote: data.movement.auxiliaryNote,
    diceLabel: data.movement.diceLabel,
    absorbedPieces: data.movement.absorbedPieces,
    randomAbilities: data.randomAbilities,
    statuses: data.statuses,
    hatchLocked: piece.hatch_turns_remaining !== undefined,
  };

  return {
    viewModel,
    battleExtras,
    abilityMetaById,
    activeBoardPiece: data.movement.activeCompendiumPiece,
    baseBoardPiece: data.movement.baseCompendiumPiece,
  };
}
