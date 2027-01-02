import type { CompendiumPiece } from "../Compendium";
import { encounterTierNames, type EncounterEntry } from "../encounters";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type { ProfileSnapshot } from "../types";
import { floorLabel } from "../progress";
import { buildCodexUpgradeTree } from "./codexUpgradeGraph";
import type {
  AbilityDisplayMeta,
  CodexDetailExtras,
  CodexSynergyItem,
  UnitDetailViewModel,
} from "./unitDetailTypes";

export interface CodexPieceRecord {
  piece: CompendiumPiece;
  codexNo: string;
  faction: "ally" | "enemy" | "neutral";
  tier: "base" | "upgraded" | "special";
  unlocked: boolean;
  collected: boolean;
  pairedKind: number | null;
  availableTiers?: ("base" | "upgraded")[];
  incomingEdges: CompendiumPiece["upgrades"];
}

export interface CodexAbilityCatalogEntry {
  id: string;
  name: string;
  kind: "active" | "passive";
  icon: string;
  description: string;
  condition?: string;
  manaCost?: number;
  cooldown?: number;
  keywords: string[];
  statusBadges: { type: "inflict" | "immune"; label: string }[];
  owners: {
    kind: number;
    codexNo: string;
    name: string;
    pieceKey: string;
    faction: "ally" | "enemy" | "neutral";
    unlocked: boolean;
  }[];
}

const CORE_KEYWORD_INFO: Record<string, { title: string; summary: string }> = {
  포획: { title: "포획", summary: "상대 기물이 있는 칸으로 이동하거나 경로를 통과하며 기물을 제거합니다." },
  도약: { title: "도약", summary: "중간에 놓인 기물을 뛰어넘어 목표 칸으로 이동합니다." },
  반사: { title: "반사", summary: "보드 가장자리나 반사벽에 부딪히면 진행 방향을 꺾어 이어서 이동합니다." },
  사격: { title: "사격", summary: "기물을 직접 움직이지 않고 사정거리 내 대상에 명중 확률로 원거리 공격을 가합니다." },
  승격: { title: "승격", summary: "상대 진영 마지막 랭크에 도달하면 상위 기물로 형태를 전환합니다." },
  로얄: { title: "로얄", summary: "진영의 핵심 기물입니다. 로얄이 모두 처치되면 해당 전투의 승패가 결정됩니다." },
  소환: { title: "소환", summary: "전투 중 보드의 빈 칸에 새로운 기물을 배치합니다." },
  이동: { title: "이동", summary: "기물과 이동 경로에 따라 마나를 소비합니다. 무료 이동은 마나를 소비하지 않습니다." },
  시체: { title: "시체", summary: "식재료 기물이 포획된 자리에 남는 중립 오브젝트입니다. 일부 기물이 흡수하거나 포획합니다." },
};

function extractKeywordsAndBadges(
  text: string,
  allStatuses: StatusCatalogEntry[],
): {
  keywords: string[];
  statusBadges: { type: "inflict" | "immune"; label: string }[];
  keywordDescriptions: CodexDetailExtras["keywordDescriptions"];
} {
  const keywords: string[] = [];
  const statusBadges: { type: "inflict" | "immune"; label: string }[] = [];
  const keywordDescriptions: CodexDetailExtras["keywordDescriptions"] = {};
  const seenKeywords = new Set<string>();
  const seenBadges = new Set<string>();

  for (const status of allStatuses) {
    if (!text.includes(status.name)) continue;
    if (!seenKeywords.has(status.name)) {
      seenKeywords.add(status.name);
      keywords.push(status.name);
      keywordDescriptions[status.name] = {
        title: status.name,
        summary: status.effect,
        targetTab: "statuses",
        targetKey: status.kind,
      };
    }

    const idx = text.indexOf(status.name);
    const windowText = text.slice(Math.max(0, idx - 6), Math.min(text.length, idx + status.name.length + 14));
    const isImmune = /면역|받지 않|적용되지 않|쌓이지 않|무효/.test(windowText);
    const isInflict = /부여|설치|감염|적용|남깁|얻습|쌓/.test(windowText);

    if (isImmune) {
      const key = `immune:${status.name}`;
      if (!seenBadges.has(key)) {
        seenBadges.add(key);
        statusBadges.push({ type: "immune", label: status.name });
      }
    } else if (isInflict) {
      const key = `inflict:${status.name}`;
      if (!seenBadges.has(key)) {
        seenBadges.add(key);
        statusBadges.push({ type: "inflict", label: status.name });
      }
    }
  }

  for (const [kw, info] of Object.entries(CORE_KEYWORD_INFO)) {
    if (!text.includes(kw) || seenKeywords.has(kw)) continue;
    seenKeywords.add(kw);
    keywords.push(kw);
    keywordDescriptions[kw] = info;
  }

  return {
    keywords: keywords.slice(0, 5),
    statusBadges,
    keywordDescriptions,
  };
}

export function buildCodexIndex({
  pieces,
  encounters,
  profileSnapshot,
  developerMode = false,
}: {
  pieces: CompendiumPiece[];
  encounters: EncounterEntry[];
  profileSnapshot?: ProfileSnapshot | null;
  developerMode?: boolean;
}): {
  records: CodexPieceRecord[];
  byKind: Map<number, CodexPieceRecord>;
  encounterSourcesByKind: Map<number, string[]>;
} {
  const incomingByKind = new Map<number, CompendiumPiece["upgrades"]>();
  for (const entry of pieces) {
    for (const edge of entry.upgrades) {
      const list = incomingByKind.get(edge.to) ?? [];
      list.push(edge);
      incomingByKind.set(edge.to, list);
    }
  }

  const discoveredKeys = new Set(profileSnapshot?.workshop.filter((entry) => entry.count > 0).map((entry) => entry.key));
  for (const slot of profileSnapshot?.starting_position ?? []) {
    discoveredKeys.add(slot.key);
  }
  const discoveredKinds = new Set(pieces.filter((piece) => discoveredKeys.has(piece.key)).map((piece) => piece.kind));

  const startingKinds = new Set(pieces.filter((p) => p.starting).map((p) => p.kind));

  // First pass: base unlocked set
  const unlockedKinds = new Set<number>();
  for (const piece of pieces) {
    const hasIncoming = (incomingByKind.get(piece.kind)?.length ?? 0) > 0;
    if (
      developerMode ||
      piece.presentation?.public_codex ||
      piece.starting ||
      piece.key === "corpse" ||
      discoveredKinds.has(piece.kind) ||
      (!piece.monster_only && !hasIncoming)
    ) {
      unlockedKinds.add(piece.kind);
    }
  }

  // Second pass: direct 1st-step upgrades of starting/discovered pieces without extra piece requirements
  // are unlocked so base↔upgraded toggling is immediately verifiable on core starting pieces.
  for (const piece of pieces) {
    if (!startingKinds.has(piece.kind) && !discoveredKinds.has(piece.kind)) continue;
    for (const edge of piece.upgrades) {
      if (edge.required_pieces.length === 0) {
        unlockedKinds.add(edge.to);
      }
    }
  }

  const encounterSourcesByKind = new Map<number, string[]>();
  for (const enc of encounters) {
    const floorTag = floorLabel(enc.floor, enc.final);
    const tierTag = encounterTierNames[enc.tier];
    const sourceText = `'${enc.name}' (${floorTag} · ${tierTag})`;
    for (const formation of enc.formations) {
      for (const fp of formation.pieces) {
        const list = encounterSourcesByKind.get(fp.kind) ?? [];
        if (!list.includes(sourceText)) {
          list.push(sourceText);
        }
        encounterSourcesByKind.set(fp.kind, list);
      }
    }
  }

  const records: CodexPieceRecord[] = pieces.map((piece, index) => {
    const incomingEdges = incomingByKind.get(piece.kind) ?? [];
    const faction: CodexPieceRecord["faction"] =
      piece.key === "corpse" || piece.key === "barrier" ? "neutral" : piece.monster_only ? "enemy" : "ally";
    const tier: CodexPieceRecord["tier"] =
      incomingEdges.length > 0
        ? "upgraded"
        : piece.monster_only || piece.key === "corpse"
          ? "special"
          : "base";

    let pairedKind: number | null = null;
    if (tier === "base" && piece.upgrades.length > 0) {
      const unlockedChild = piece.upgrades.find((edge) => unlockedKinds.has(edge.to));
      pairedKind = unlockedChild?.to ?? null;
    } else if (tier === "upgraded" && incomingEdges.length > 0) {
      const unlockedParent = incomingEdges.find((edge) => unlockedKinds.has(edge.from));
      pairedKind = unlockedParent?.from ?? null;
    }

    const availableTiers: ("base" | "upgraded")[] | undefined =
      pairedKind !== null && unlockedKinds.has(piece.kind)
        ? ["base", "upgraded"]
        : undefined;

    return {
      piece,
      codexNo: `No.${String(index + 1).padStart(2, "0")}`,
      faction,
      tier,
      unlocked: unlockedKinds.has(piece.kind),
      collected: discoveredKinds.has(piece.kind),
      pairedKind,
      availableTiers,
      incomingEdges,
    };
  });

  const byKind = new Map(records.map((rec) => [rec.piece.kind, rec]));
  return { records, byKind, encounterSourcesByKind };
}

function resolveUnlockCondition(
  record: CodexPieceRecord,
  byKind: ReadonlyMap<number, CodexPieceRecord>,
  encounterSourcesByKind: Map<number, string[]>,
): string {
  const { piece, incomingEdges } = record;
  if (piece.key === "barrier") return "가드맨의 방벽 설치로 전장에 생성됩니다.";
  if (piece.key === "corpse") {
    return "식재료 기물이 포획되면 전장에 생성됩니다.";
  }
  if (piece.starting) {
    return "원정 시작 기본 보유 기물";
  }
  if (incomingEdges.length > 0) {
    const routes = incomingEdges.map((edge) => {
      const source = byKind.get(edge.from);
      if (!source?.unlocked || edge.required_pieces.some(({ kind }) => !byKind.get(kind)?.unlocked)) {
        return "관련 기물 발견 후 공개";
      }
      return edge.requirement
        ? `${source.piece.name}에서 영구 강화 (${edge.requirement})`
        : `${source.piece.name}에서 영구 강화`;
    });
    return [...new Set(routes)].join(" · ");
  }
  const encounterSources = encounterSourcesByKind.get(piece.kind) ?? [];
  if (encounterSources.length > 0) {
    const preview = encounterSources.slice(0, 2).join(", ");
    const extra = encounterSources.length > 2 ? ` 외 ${encounterSources.length - 2}곳` : "";
    if (piece.presentation?.public_codex) return `${preview}${extra}`;
    return `${preview}${extra} 조우 시 도감에 등록됩니다.`;
  }
  if (!piece.monster_only) {
    return "원정 전투 보상 영입 또는 기본 병종으로 사용 가능";
  }
  return "원정 전투에서 조우 시 도감에 등록됩니다.";
}

export function buildCodexUnitDetail({
  record,
  byKind,
  encounters,
  encounterSourcesByKind,
  allStatuses,
}: {
  record: CodexPieceRecord;
  byKind: Map<number, CodexPieceRecord>;
  encounters: EncounterEntry[];
  encounterSourcesByKind: Map<number, string[]>;
  allStatuses: StatusCatalogEntry[];
}): {
  viewModel: UnitDetailViewModel;
  codexExtras: CodexDetailExtras;
  abilityMetaById: Record<string, AbilityDisplayMeta>;
} {
  const { piece } = record;
  const keywordDescriptions: CodexDetailExtras["keywordDescriptions"] = {};
  const abilityMetaById: Record<string, AbilityDisplayMeta> = {};
  const abilities: UnitDetailViewModel["abilities"] = [];
  const seenAbilities = new Set<string>();

  for (const active of piece.abilities ?? []) {
    const id = `active:${active.id}`;
    if (seenAbilities.has(id)) continue;
    seenAbilities.add(id);
    const extracted = extractKeywordsAndBadges(`${active.name} ${active.description}`, allStatuses);
    Object.assign(keywordDescriptions, extracted.keywordDescriptions);
    abilityMetaById[id] = {
      kind: "active",
      icon: active.icon,
      condition: active.condition,
      manaCost: active.mana_cost ?? 0,
      cooldownTurns: active.cooldown ?? 0,
    };
    abilities.push({
      id,
      name: active.name,
      desc: active.description,
      keywords: extracted.keywords,
      statusBadges: extracted.statusBadges,
    });
  }

  for (const passive of piece.presentation?.passive_abilities ?? []) {
    if (!passive.show_in_compendium) continue;
    const id = `passive:${passive.id}`;
    if (seenAbilities.has(id)) continue;
    seenAbilities.add(id);
    const extracted = extractKeywordsAndBadges(`${passive.name} ${passive.description}`, allStatuses);
    Object.assign(keywordDescriptions, extracted.keywordDescriptions);
    abilityMetaById[id] = {
      kind: "passive",
      icon: passive.icon,
      condition: passive.condition,
    };
    abilities.push({
      id,
      name: passive.name,
      desc: passive.description,
      keywords: extracted.keywords,
      statusBadges: extracted.statusBadges,
    });
  }

  // Fallback for pieces whose special trait lives only in piece.description (and not movement-only)
  if (!piece.presentation?.movement_only && abilities.length === 0 && piece.description) {
    const hasCustomTrait =
      !piece.presentation?.quick_special || piece.presentation.quick_special !== "없음";
    if (hasCustomTrait && piece.presentation?.quick_special_from_description !== false) {
      const extracted = extractKeywordsAndBadges(piece.description, allStatuses);
      if (extracted.keywords.length > 0 || extracted.statusBadges.length > 0 || piece.abilities?.length) {
        Object.assign(keywordDescriptions, extracted.keywordDescriptions);
        abilityMetaById["trait:base"] = { kind: "passive", icon: "✦" };
        abilities.push({
          id: "trait:base",
          name: "고유 특성",
          desc: piece.description,
          keywords: extracted.keywords,
          statusBadges: extracted.statusBadges,
        });
      }
    }
  }

  const upgradeTree = record.unlocked ? buildCodexUpgradeTree(record, byKind) : null;
  const synergyItems: CodexSynergyItem[] = [];
  const seenSynergyKinds = new Set([
    piece.kind,
    ...record.incomingEdges.map(({ from }) => from),
    ...piece.upgrades.map(({ to }) => to),
  ]);

  for (const edge of piece.upgrades) {
    for (const req of edge.required_pieces) {
      if (seenSynergyKinds.has(req.kind)) continue;
      const reqRec = byKind.get(req.kind);
      if (!reqRec) continue;
      seenSynergyKinds.add(req.kind);
      synergyItems.push({
        id: String(req.kind),
        kind: req.kind,
        codexNo: reqRec.codexNo,
        name: reqRec.piece.name,
        pieceKey: reqRec.piece.key,
        unlocked: reqRec.unlocked,
        relationLabel: "동시 보유 필요",
      });
    }
  }

  if (synergyItems.length < 4) {
    for (const enc of encounters) {
      if (synergyItems.length >= 4) break;
      const containsSelf = enc.formations.some((f) => f.pieces.some((p) => p.kind === piece.kind));
      if (!containsSelf) continue;
      for (const formation of enc.formations) {
        if (synergyItems.length >= 4) break;
        for (const fp of formation.pieces) {
          if (synergyItems.length >= 4) break;
          if (seenSynergyKinds.has(fp.kind)) continue;
          const allyRec = byKind.get(fp.kind);
          if (!allyRec) continue;
          seenSynergyKinds.add(fp.kind);
          synergyItems.push({
            id: String(fp.kind),
            kind: fp.kind,
            codexNo: allyRec.codexNo,
            name: allyRec.piece.name,
            pieceKey: allyRec.piece.key,
            unlocked: allyRec.unlocked,
            relationLabel: `동행 · ${enc.name}`,
          });
        }
      }
    }
  }

  const unlockCondition = resolveUnlockCondition(record, byKind, encounterSourcesByKind);
  const categoryLabel =
    record.faction === "neutral"
      ? "중립 개체"
      : record.faction === "enemy"
        ? "몬스터 전용"
        : piece.starting
          ? "시작 기물"
          : record.tier === "upgraded"
            ? "강화 병종"
            : "아군 기물";

  const summary = piece.presentation?.movement_archetype ?? piece.name;
  const lore =
    piece.description && !abilities.some((a) => a.desc === piece.description)
      ? piece.description
      : undefined;

  const viewModel: UnitDetailViewModel = {
    mode: "codex",
    id: String(piece.kind),
    codexNo: record.codexNo,
    unlocked: record.unlocked,
    faction: record.faction,
    name: piece.name,
    categoryLabel,
    manaCost: piece.move_mana_cost ?? 0,
    tier: record.tier,
    availableTiers: record.availableTiers,
    movement: {
      defaultOrigin: "D4",
      summary,
      footnote:
        "빈 보드 기준 고유 행마입니다. 보드의 임의 칸을 클릭하면 해당 위치를 기준점으로 행마 변화를 확인할 수 있습니다.",
      patternId: piece.key,
    },
    abilities,
    codexMeta: {
      unlockCondition,
      synergyIds: synergyItems.map((item) => item.id),
      lore,
    },
  };

  const codexExtras: CodexDetailExtras = {
    startingStats: piece.starting_stats ?? null,
    hasManaCost: piece.move_mana_cost != null,
    upgradeTree,
    synergyItems,
    keywordDescriptions,
  };

  return { viewModel, codexExtras, abilityMetaById };
}

export function buildAbilityCatalog(
  records: CodexPieceRecord[],
  allStatuses: StatusCatalogEntry[],
): CodexAbilityCatalogEntry[] {
  const entries = new Map<string, CodexAbilityCatalogEntry>();

  const register = (
    id: string,
    name: string,
    kind: "active" | "passive",
    icon: string,
    description: string,
    record: CodexPieceRecord,
    condition?: string,
    manaCost?: number,
    cooldown?: number,
  ) => {
    // A shared command ID can carry different descriptions and costs per piece.
    const groupKey = kind === "active"
      ? JSON.stringify([id, name, icon, description, condition, manaCost, cooldown])
      : id;
    const existing = entries.get(groupKey);
    const ownerInfo = {
      kind: record.piece.kind,
      codexNo: record.codexNo,
      name: record.piece.name,
      pieceKey: record.piece.key,
      faction: record.faction,
      unlocked: record.unlocked,
    };
    if (existing) {
      if (!existing.owners.some((o) => o.kind === ownerInfo.kind)) {
        existing.owners.push(ownerInfo);
      }
      return;
    }
    const extracted = extractKeywordsAndBadges(`${name} ${description}`, allStatuses);
    entries.set(groupKey, {
      id: kind === "active" ? `${id}:${record.piece.kind}` : id,
      name,
      kind,
      icon,
      description,
      condition,
      manaCost,
      cooldown,
      keywords: extracted.keywords,
      statusBadges: extracted.statusBadges,
      owners: [ownerInfo],
    });
  };

  for (const record of records) {
    for (const active of record.piece.abilities ?? []) {
      register(
        `active:${active.id}`,
        active.name,
        "active",
        active.icon,
        active.description,
        record,
        active.condition,
        active.mana_cost ?? 0,
        active.cooldown ?? 0,
      );
    }
    for (const passive of record.piece.presentation?.passive_abilities ?? []) {
      if (!passive.show_in_compendium) continue;
      register(
        `passive:${passive.id}`,
        passive.name,
        "passive",
        passive.icon,
        passive.description,
        record,
        passive.condition,
      );
    }
  }

  return Array.from(entries.values());
}
