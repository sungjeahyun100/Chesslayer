import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ManaIcon } from "./components/ManaIcon";
import { UnitDetailViewer } from "./components/UnitDetailViewer";
import {
  buildAbilityCatalog,
  buildCodexIndex,
  buildCodexUnitDetail,
  type CodexPieceRecord,
} from "./components/codexData";
import {
  EncounterDetail,
  encounterFloorKey,
  encounterGroupLabel,
  encounterTierOrder,
} from "./EncounterCompendium";
import { encounterTierNames, type EncounterEntry } from "./encounters";
import { mergeStatusCatalog, statusCatalog, type StatusCatalogEntry } from "./game/statusCatalog";
import { PieceImage } from "./PieceImage";
import type { ActiveAbilityInfo, PiecePresentation, ProfileSnapshot } from "./types";

export interface CompendiumPiece {
  kind: number;
  move_mana_cost?: number;
  key: string;
  name: string;
  description: string;
  movement: string;
  moves: number[];
  captures: number[];
  shots: { cell: number; chance: number }[];
  starting: boolean;
  monster_only: boolean;
  sandbox_available: boolean;
  starting_stats?: [number, number] | null;
  abilities?: ActiveAbilityInfo[];
  presentation?: PiecePresentation;
  initial_layer?: number;
  layer_previews?: ({ id: number; image_key: string } & Pick<CompendiumPiece, "moves" | "captures" | "shots">)[];
  upgrades: {
    from: number;
    from_key: string;
    from_name: string;
    to: number;
    to_key: string;
    to_name: string;
    effect: string;
    requirement: string;
    required_pieces: { kind: number; name: string }[];
  }[];
}

const categoryNames = { pieces: "기물", monsters: "몬스터", abilities: "특수능력", statuses: "상태이상" } as const;
type Category = keyof typeof categoryNames;
type FactionFilter = "all" | "ally" | "enemy";
type TierFilter = "all" | "base" | "upgraded";

interface CompendiumProps {
  pieces: CompendiumPiece[];
  encounters: EncounterEntry[];
  encounterStatuses?: StatusCatalogEntry[];
  profileSnapshot?: ProfileSnapshot | null;
  developerMode?: boolean;
  onBack: () => void;
}

export function Compendium({
  pieces,
  encounters,
  encounterStatuses = [],
  profileSnapshot = null,
  developerMode = false,
  onBack,
}: CompendiumProps) {
  const [category, setCategory] = useState<Category>("pieces");
  const [searchQuery, setSearchQuery] = useState("");
  const [factionFilter, setFactionFilter] = useState<FactionFilter>("all");
  const [tierFilter, setTierFilter] = useState<TierFilter>("all");

  const [selectedPieceKind, setSelectedPieceKind] = useState<number | null>(null);
  const [tierOverrideKind, setTierOverrideKind] = useState<number | null>(null);
  const [monsterFloor, setMonsterFloor] = useState("all");
  const [monsterTier, setMonsterTier] = useState("all");
  const [selectedEncounterIndex, setSelectedEncounterIndex] = useState<number | null>(null);
  const [selectedAbilityId, setSelectedAbilityId] = useState<string | null>(null);
  const [selectedStatusKind, setSelectedStatusKind] = useState<string>(statusCatalog[0].kind);

  const railRef = useRef<HTMLElement | null>(null);

  const allStatuses = useMemo(() => mergeStatusCatalog(encounterStatuses), [encounterStatuses]);
  const codexIndex = useMemo(
    () => buildCodexIndex({ pieces, encounters, profileSnapshot, developerMode }),
    [pieces, encounters, profileSnapshot, developerMode],
  );
  const abilityCatalog = useMemo(
    () => buildAbilityCatalog(codexIndex.records, allStatuses),
    [codexIndex.records, allStatuses],
  );

  const unlockedCount = useMemo(
    () => codexIndex.records.filter((rec) => rec.unlocked).length,
    [codexIndex.records],
  );

  const trimmedQuery = searchQuery.trim().toLowerCase();

  // Filtered pieces for left rail
  const visiblePieceRecords = useMemo(() => {
    return codexIndex.records.filter((rec) => {
      if (factionFilter !== "all" && rec.faction !== factionFilter) return false;
      if (tierFilter === "base" && rec.tier !== "base") return false;
      if (tierFilter === "upgraded" && rec.tier !== "upgraded") return false;
      if (trimmedQuery) {
        if (!rec.unlocked) {
          return rec.codexNo.toLowerCase().includes(trimmedQuery) || "미발견".includes(trimmedQuery);
        }
        const matchesName = rec.piece.name.toLowerCase().includes(trimmedQuery);
        const matchesNo = rec.codexNo.toLowerCase().includes(trimmedQuery);
        if (!matchesName && !matchesNo) return false;
      }
      return true;
    });
  }, [codexIndex.records, factionFilter, tierFilter, trimmedQuery]);

  const groupedPieces = useMemo(() => {
    const groups: { key: string; label: string; items: CodexPieceRecord[] }[] = [];
    if (factionFilter === "all") {
      const order: { key: CodexPieceRecord["faction"]; label: string }[] = [
        { key: "ally", label: "아군 기물" },
        { key: "enemy", label: "적군 기물" },
        { key: "neutral", label: "중립 개체" },
      ];
      for (const bucket of order) {
        const items = visiblePieceRecords.filter((rec) => rec.faction === bucket.key);
        if (items.length > 0) groups.push({ key: bucket.key, label: bucket.label, items });
      }
    } else {
      const order: { key: CodexPieceRecord["tier"]; label: string }[] = [
        { key: "base", label: "기본 단계" },
        { key: "upgraded", label: "강화 단계" },
        { key: "special", label: "특수 개체" },
      ];
      for (const bucket of order) {
        const items = visiblePieceRecords.filter((rec) => rec.tier === bucket.key);
        if (items.length > 0) groups.push({ key: bucket.key, label: bucket.label, items });
      }
    }
    return groups;
  }, [visiblePieceRecords, factionFilter]);

  const selectedRailRecord = useMemo(
    () =>
      visiblePieceRecords.find((rec) => rec.piece.kind === selectedPieceKind) ??
      visiblePieceRecords[0] ??
      null,
    [visiblePieceRecords, selectedPieceKind],
  );

  // Effective displayed record (may be toggled via 기본 ↔ 강화)
  const displayedRecord = useMemo(() => {
    if (!selectedRailRecord) return null;
    if (tierOverrideKind !== null) {
      const overrideRec = codexIndex.byKind.get(tierOverrideKind);
      if (overrideRec && overrideRec.unlocked) {
        return overrideRec;
      }
    }
    return selectedRailRecord;
  }, [selectedRailRecord, tierOverrideKind, codexIndex.byKind]);

  const detailData = useMemo(() => {
    if (!displayedRecord) return null;
    return buildCodexUnitDetail({
      record: displayedRecord,
      byKind: codexIndex.byKind,
      encounters,
      encounterSourcesByKind: codexIndex.encounterSourcesByKind,
      allStatuses,
    });
  }, [displayedRecord, codexIndex.byKind, codexIndex.encounterSourcesByKind, encounters, allStatuses]);

  // Filtered encounters for 몬스터 tab
  const orderedEncounters = useMemo(
    () =>
      encounters
        .slice()
        .sort(
          (a, b) =>
            Number(a.final) - Number(b.final) ||
            a.floor - b.floor ||
            encounterTierOrder[a.tier] - encounterTierOrder[b.tier] ||
            a.id.localeCompare(b.id),
        ),
    [encounters],
  );

  const monsterFloors = useMemo(
    () => [...new Set(orderedEncounters.map(encounterFloorKey))],
    [orderedEncounters],
  );

  const visibleEncounters = useMemo(
    () =>
      orderedEncounters.filter(
        (encounter) =>
          (monsterFloor === "all" || monsterFloor === encounterFloorKey(encounter)) &&
          (monsterTier === "all" || monsterTier === encounter.tier) &&
          (!trimmedQuery ||
            encounter.name.toLowerCase().includes(trimmedQuery) ||
            encounter.id.toLowerCase().includes(trimmedQuery)),
      ),
    [orderedEncounters, monsterFloor, monsterTier, trimmedQuery],
  );

  const groupedEncounters = useMemo(
    () =>
      monsterFloors
        .map((key) => ({
          key,
          label: encounterGroupLabel(key, orderedEncounters),
          items: visibleEncounters.filter((encounter) => encounterFloorKey(encounter) === key),
        }))
        .filter((group) => group.items.length > 0),
    [monsterFloors, orderedEncounters, visibleEncounters],
  );

  const selectedEncounter = useMemo(
    () =>
      visibleEncounters.find((encounter) => encounter.index === selectedEncounterIndex) ??
      visibleEncounters[0] ??
      null,
    [visibleEncounters, selectedEncounterIndex],
  );

  // Filtered abilities for 특수능력 tab
  const visibleAbilities = useMemo(() => {
    if (!trimmedQuery) return abilityCatalog;
    return abilityCatalog.filter(
      (entry) =>
        entry.name.toLowerCase().includes(trimmedQuery) ||
        entry.description.toLowerCase().includes(trimmedQuery),
    );
  }, [abilityCatalog, trimmedQuery]);

  const groupedAbilities = useMemo(() => {
    const active = visibleAbilities.filter((a) => a.kind === "active");
    const passive = visibleAbilities.filter((a) => a.kind === "passive");
    const groups: { key: string; label: string; items: typeof visibleAbilities }[] = [];
    if (active.length > 0) groups.push({ key: "active", label: "능동 능력", items: active });
    if (passive.length > 0) groups.push({ key: "passive", label: "패시브 능력", items: passive });
    return groups;
  }, [visibleAbilities]);

  const selectedAbility = useMemo(
    () =>
      visibleAbilities.find((entry) => entry.id === selectedAbilityId) ??
      visibleAbilities[0] ??
      null,
    [visibleAbilities, selectedAbilityId],
  );

  // Filtered statuses for 상태이상 tab
  const visibleStatuses = useMemo(() => {
    if (!trimmedQuery) return allStatuses;
    return allStatuses.filter(
      (status) =>
        status.name.toLowerCase().includes(trimmedQuery) ||
        status.effect.toLowerCase().includes(trimmedQuery),
    );
  }, [allStatuses, trimmedQuery]);

  const selectedStatus = useMemo(
    () =>
      visibleStatuses.find((status) => status.kind === selectedStatusKind) ??
      visibleStatuses[0] ??
      null,
    [visibleStatuses, selectedStatusKind],
  );

  const selectPieceFromRail = useCallback((kind: number) => {
    setSelectedPieceKind(kind);
    setTierOverrideKind(null);
  }, []);

  const handleToggleTier = useCallback(() => {
    if (!displayedRecord || !displayedRecord.unlocked) return;
    const targetKind = displayedRecord.pairedKind;
    if (targetKind === null) return;
    const targetRec = codexIndex.byKind.get(targetKind);
    if (!targetRec || !targetRec.unlocked) return;
    if (selectedRailRecord && targetKind === selectedRailRecord.piece.kind) {
      setTierOverrideKind(null);
    } else {
      setTierOverrideKind(targetKind);
    }
  }, [displayedRecord, codexIndex.byKind, selectedRailRecord]);

  const handleSelectSynergy = useCallback(
    (id: string) => {
      const kind = Number(id);
      if (!Number.isFinite(kind)) return;
      setCategory("pieces");
      setFactionFilter("all");
      setTierFilter("all");
      setSearchQuery("");
      setSelectedPieceKind(kind);
      setTierOverrideKind(null);
    },
    [],
  );

  const handleSelectKeyword = useCallback(
    (keyword: string) => {
      const matchedStatus = allStatuses.find((s) => s.name === keyword);
      if (matchedStatus) {
        setSearchQuery("");
        setSelectedStatusKind(matchedStatus.kind);
        setCategory("statuses");
      }
    },
    [allStatuses],
  );

  // Scroll active rail item into view on keyboard navigation
  const scrollRailItemIntoView = useCallback((selector: string) => {
    window.requestAnimationFrame(() => {
      const el = railRef.current?.querySelector(selector);
      if (el instanceof HTMLElement) {
        el.scrollIntoView({ block: "nearest" });
      }
    });
  }, []);

  // Keyboard navigation: ↑/↓ list move, Tab tier toggle, ESC close
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (document.querySelector('[data-codex-tree-modal="true"]')) return;

      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        onBack();
        return;
      }

      const target = event.target instanceof HTMLElement ? event.target : null;
      if (target?.closest('.ut-canvas-shell[data-mode="codex"]')) return;

      if (
        event.key === "Tab" && !event.shiftKey && category === "pieces" &&
        (target === document.body || target?.classList.contains("tier-toggle"))
      ) {
        if (detailData?.viewModel.availableTiers?.length === 2 && displayedRecord?.unlocked) {
          handleToggleTier();
          return;
        }
      }

      if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
      if (target?.tagName === "SELECT") return;

      const delta = event.key === "ArrowDown" ? 1 : -1;

      if (category === "pieces" && visiblePieceRecords.length > 0) {
        event.preventDefault();
        const curIdx = selectedRailRecord
          ? visiblePieceRecords.findIndex((r) => r.piece.kind === selectedRailRecord.piece.kind)
          : 0;
        const nextIdx = (curIdx + delta + visiblePieceRecords.length) % visiblePieceRecords.length;
        const nextKind = visiblePieceRecords[nextIdx].piece.kind;
        selectPieceFromRail(nextKind);
        scrollRailItemIntoView(`[data-codex-kind="${nextKind}"]`);
      } else if (category === "monsters" && visibleEncounters.length > 0) {
        event.preventDefault();
        const curIdx = selectedEncounter
          ? visibleEncounters.findIndex((e) => e.index === selectedEncounter.index)
          : 0;
        const nextIdx = (curIdx + delta + visibleEncounters.length) % visibleEncounters.length;
        const nextEncounterIndex = visibleEncounters[nextIdx].index;
        setSelectedEncounterIndex(nextEncounterIndex);
        scrollRailItemIntoView(`[data-codex-encounter="${nextEncounterIndex}"]`);
      } else if (category === "abilities" && visibleAbilities.length > 0) {
        event.preventDefault();
        const curIdx = selectedAbility
          ? visibleAbilities.findIndex((a) => a.id === selectedAbility.id)
          : 0;
        const nextIdx = (curIdx + delta + visibleAbilities.length) % visibleAbilities.length;
        const nextId = visibleAbilities[nextIdx].id;
        setSelectedAbilityId(nextId);
        scrollRailItemIntoView(`[data-codex-ability="${CSS.escape(nextId)}"]`);
      } else if (category === "statuses" && visibleStatuses.length > 0) {
        event.preventDefault();
        const curIdx = selectedStatus
          ? visibleStatuses.findIndex((s) => s.kind === selectedStatus.kind)
          : 0;
        const nextIdx = (curIdx + delta + visibleStatuses.length) % visibleStatuses.length;
        const nextKind = visibleStatuses[nextIdx].kind;
        setSelectedStatusKind(nextKind);
        scrollRailItemIntoView(`[data-codex-status="${CSS.escape(nextKind)}"]`);
      }
    };

    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [
    onBack,
    category,
    detailData,
    displayedRecord,
    handleToggleTier,
    visiblePieceRecords,
    selectedRailRecord,
    selectPieceFromRail,
    visibleEncounters,
    selectedEncounter,
    visibleAbilities,
    selectedAbility,
    visibleStatuses,
    selectedStatus,
    scrollRailItemIntoView,
  ]);

  const activeFaction: "ally" | "enemy" | "neutral" =
    category === "monsters"
      ? "enemy"
      : category === "pieces" && displayedRecord
        ? displayedRecord.faction
        : "ally";

  return (
    <main
      className="codex-shell"
      data-phase="open"
      data-faction={activeFaction}
      aria-label="전술 도감"
    >
      {/* 1. Top Header Bar (~56px) */}
      <header className="codex-header">
        <div className="codex-header-left">
          <div className="codex-brand">
            <span className="codex-brand-sub">CODEX</span>
            <h1>전술 도감</h1>
          </div>

          <nav className="codex-category-tabs" aria-label="도감 종류">
            {(Object.keys(categoryNames) as Category[]).map((key) => (
              <button
                key={key}
                type="button"
                className={category === key ? "selected" : ""}
                aria-pressed={category === key}
                onClick={() => {
                  setCategory(key);
                  setSearchQuery("");
                }}
              >
                {categoryNames[key]}
              </button>
            ))}
          </nav>
        </div>

        <div className="codex-header-right">
          <div className="codex-search-wrap">
            <input
              type="search"
              className="codex-search-input"
              aria-label={
                category === "pieces"
                  ? "기물 찾기"
                  : category === "monsters"
                    ? "몬스터 찾기"
                    : category === "abilities"
                      ? "특수능력 찾기"
                      : "상태이상 찾기"
              }
              value={searchQuery}
              onChange={(event) => setSearchQuery(event.target.value)}
              placeholder={category === "monsters" ? "이름 또는 전투 ID" : "이름 검색"}
            />
          </div>

          {category === "monsters" && (
            <div className="codex-filters" role="group" aria-label="몬스터 필터">
              <select
                className="codex-select"
                aria-label="던전"
                value={monsterFloor}
                onChange={(event) => setMonsterFloor(event.target.value)}
              >
                <option value="all">모든 던전</option>
                {monsterFloors.map((key) => (
                  <option key={key} value={key}>
                    {encounterGroupLabel(key, orderedEncounters)}
                  </option>
                ))}
              </select>
              <select
                className="codex-select"
                aria-label="등급"
                value={monsterTier}
                onChange={(event) => setMonsterTier(event.target.value)}
              >
                <option value="all">모든 등급</option>
                {Object.entries(encounterTierNames).map(([key, name]) => (
                  <option key={key} value={key}>
                    {name}
                  </option>
                ))}
              </select>
            </div>
          )}

          {category === "pieces" && (
            <div className="codex-filters" role="group" aria-label="도감 필터">
              <div className="codex-filter-pills" role="group" aria-label="진영 필터">
                {(
                  [
                    { key: "all", label: "전체" },
                    { key: "ally", label: "아군" },
                    { key: "enemy", label: "적군" },
                  ] as const
                ).map((item) => (
                  <button
                    key={item.key}
                    type="button"
                    className={factionFilter === item.key ? "selected" : ""}
                    aria-pressed={factionFilter === item.key}
                    onClick={() => setFactionFilter(item.key)}
                  >
                    {item.label}
                  </button>
                ))}
              </div>

              <div className="codex-filter-pills" role="group" aria-label="단계 필터">
                {(
                  [
                    { key: "all", label: "전체" },
                    { key: "base", label: "기본" },
                    { key: "upgraded", label: "강화" },
                  ] as const
                ).map((item) => (
                  <button
                    key={item.key}
                    type="button"
                    className={tierFilter === item.key ? "selected" : ""}
                    aria-pressed={tierFilter === item.key}
                    onClick={() => setTierFilter(item.key)}
                  >
                    {item.label}
                  </button>
                ))}
              </div>
            </div>
          )}

          <span className="codex-collection-pill" data-testid="codex-collection-rate">
            발견 {unlockedCount}/{codexIndex.records.length}
          </span>

          <button
            type="button"
            className="inspection-close codex-close"
            aria-label="닫기"
            onClick={onBack}
          >
            <span>닫기</span>
            <span aria-hidden="true">×</span>
          </button>
        </div>
      </header>

      {/* 2 + 3. Body: Left Rail (22%) + Main Showcase/Detail Stage (78%) */}
      <div className="codex-body">
        <aside className="codex-rail" ref={railRef}>
          {category === "pieces" && (
            <nav className="codex-rail-list" aria-label="기물 선택">
              {groupedPieces.map((group) => (
                <div key={group.key} className="codex-rail-group">
                  <div className="codex-rail-group-head">
                    <span>{group.label}</span>
                    <small>{group.items.length}</small>
                  </div>
                  {group.items.map((rec) => {
                    const isSelected = selectedRailRecord?.piece.kind === rec.piece.kind;
                    const owner: 0 | 1 = rec.faction === "enemy" ? 1 : 0;
                    const cooldownAbilities = rec.piece.abilities?.filter((ability) => (ability.cooldown ?? 0) > 0) ?? [];
                    return (
                      <button
                        key={rec.piece.kind}
                        type="button"
                        data-codex-kind={rec.piece.kind}
                        data-unlocked={rec.unlocked}
                        aria-pressed={isSelected}
                        className={`codex-rail-item${isSelected ? " selected" : ""}${!rec.unlocked ? " locked" : ""}`}
                        onClick={() => selectPieceFromRail(rec.piece.kind)}
                      >
                        <span className="codex-rail-icon">
                          <PieceImage
                            pieceKey={rec.piece.key}
                            owner={owner}
                            name={rec.unlocked ? rec.piece.name : ""}
                          />
                        </span>
                        <span className="codex-rail-text">
                          <strong>{rec.unlocked ? rec.piece.name : "???"}</strong>
                          <small>{rec.unlocked ? rec.codexNo : "미발견"}</small>
                          {rec.unlocked && cooldownAbilities.map((ability) => (
                            <small key={ability.id}>
                              {cooldownAbilities.length > 1 ? `${ability.name} · ` : ""}쿨타임 {ability.cooldown}턴
                            </small>
                          ))}
                        </span>
                        {rec.unlocked && rec.piece.move_mana_cost != null && (
                          <span className="codex-rail-mana" aria-label={`행마 마나 ${rec.piece.move_mana_cost}`}>
                            <ManaIcon />
                            {rec.piece.move_mana_cost}
                          </span>
                        )}
                      </button>
                    );
                  })}
                </div>
              ))}
              {visiblePieceRecords.length === 0 && (
                <p className="codex-rail-empty">조건에 맞는 기물이 없습니다.</p>
              )}
            </nav>
          )}

          {category === "monsters" && (
            <nav className="codex-rail-list" aria-label="몬스터 선택">
              {groupedEncounters.map((group) => (
                <div key={group.key} className="codex-rail-group">
                  <div className="codex-rail-group-head">
                    <span>{group.label}</span>
                    <small>{group.items.length}</small>
                  </div>
                  {group.items.map((encounter) => {
                    const isSelected = selectedEncounter?.index === encounter.index;
                    const formation = encounter.formations[0];
                    const lead = formation?.pieces.find((piece) => piece.id === formation.royal_id);
                    return (
                      <button
                        key={encounter.index}
                        type="button"
                        data-codex-encounter={encounter.index}
                        aria-pressed={isSelected}
                        className={`codex-rail-item${isSelected ? " selected" : ""}`}
                        onClick={() => setSelectedEncounterIndex(encounter.index)}
                      >
                        <span className="codex-rail-icon">
                          {lead && <PieceImage pieceKey={lead.key} owner={1} name={encounter.name} />}
                        </span>
                        <span className="codex-rail-text">
                          <strong>{encounter.name}</strong>
                          <small>{encounterTierNames[encounter.tier]}</small>
                        </span>
                      </button>
                    );
                  })}
                </div>
              ))}
              {visibleEncounters.length === 0 && (
                <p className="codex-rail-empty">검색 결과가 없습니다.</p>
              )}
            </nav>
          )}

          {category === "abilities" && (
            <nav className="codex-rail-list" aria-label="특수능력 선택">
              {groupedAbilities.map((group) => (
                <div key={group.key} className="codex-rail-group">
                  <div className="codex-rail-group-head">
                    <span>{group.label}</span>
                    <small>{group.items.length}</small>
                  </div>
                  {group.items.map((ability) => {
                    const isSelected = selectedAbility?.id === ability.id;
                    return (
                      <button
                        key={ability.id}
                        type="button"
                        data-codex-ability={ability.id}
                        aria-pressed={isSelected}
                        className={`codex-rail-item${isSelected ? " selected" : ""}`}
                        onClick={() => setSelectedAbilityId(ability.id)}
                      >
                        <span className="codex-rail-glyph" aria-hidden="true">
                          {ability.icon}
                        </span>
                        <span className="codex-rail-text">
                          <strong>{ability.name}</strong>
                          <small>
                            {ability.kind === "active"
                              ? `능동 · 마나 ${ability.manaCost ?? 0} · 쿨타임 ${ability.cooldown && ability.cooldown > 0 ? `${ability.cooldown}턴` : "없음"}`
                              : `패시브 · 보유 ${ability.owners.length}종`}
                          </small>
                        </span>
                      </button>
                    );
                  })}
                </div>
              ))}
              {visibleAbilities.length === 0 && (
                <p className="codex-rail-empty">검색 결과가 없습니다.</p>
              )}
            </nav>
          )}

          {category === "statuses" && (
            <nav className="codex-rail-list" aria-label="상태이상 선택">
              <div className="codex-rail-group">
                <div className="codex-rail-group-head">
                  <span>전투 상태이상</span>
                  <small>{visibleStatuses.length}</small>
                </div>
                {visibleStatuses.map((status) => {
                  const isSelected = selectedStatus?.kind === status.kind;
                  return (
                    <button
                      key={status.kind}
                      type="button"
                      data-codex-status={status.kind}
                      aria-pressed={isSelected}
                      className={`codex-rail-item${isSelected ? " selected" : ""}`}
                      onClick={() => setSelectedStatusKind(status.kind)}
                    >
                      <span
                        className={`codex-rail-glyph${status.kind === "disarmed" ? " word" : ""}`}
                        aria-hidden="true"
                      >
                        {status.icon}
                      </span>
                      <span className="codex-rail-text">
                        <strong>{status.name}</strong>
                      </span>
                    </button>
                  );
                })}
              </div>
              {visibleStatuses.length === 0 && (
                <p className="codex-rail-empty">검색 결과가 없습니다.</p>
              )}
            </nav>
          )}
        </aside>

        {/* Right 76~80% Stage */}
        <section className="codex-stage-wrap">
          <div className="inspection-backdrop-accent" aria-hidden="true" />

          {category === "pieces" && (
            detailData && displayedRecord ? (
              <UnitDetailViewer
                viewModel={detailData.viewModel}
                pieceKey={displayedRecord.piece.key}
                owner={displayedRecord.faction === "enemy" ? 1 : 0}
                activeBoardPiece={displayedRecord.piece}
                baseBoardPiece={displayedRecord.piece}
                abilityMetaById={detailData.abilityMetaById}
                codexExtras={detailData.codexExtras}
                onToggleTier={handleToggleTier}
                onSelectKeyword={handleSelectKeyword}
                onSelectSynergy={handleSelectSynergy}
              />
            ) : (
              <div className="codex-empty-stage">
                <p>표시할 기물이 없습니다.</p>
              </div>
            )
          )}

          {category === "monsters" && (
            selectedEncounter ? (
              <EncounterDetail
                key={selectedEncounter.index}
                encounter={selectedEncounter}
                encounterStatuses={encounterStatuses}
              />
            ) : (
              <div className="codex-empty-stage">
                <p>선택된 몬스터 전투가 없습니다.</p>
              </div>
            )
          )}

          {category === "abilities" && (
            selectedAbility ? (
              <article className="codex-subtab-detail" key={selectedAbility.id}>
                <header className="codex-subtab-head">
                  <span className={`codex-subtab-icon ability-${selectedAbility.kind}`} aria-hidden="true">
                    {selectedAbility.icon}
                  </span>
                  <div>
                    <div className="inspection-item-title">
                      <span className={`kind-tag ${selectedAbility.kind}`}>
                        {selectedAbility.kind === "active" ? "능동" : "패시브"}
                      </span>
                      {selectedAbility.condition && (
                        <span className="meta-tag">{selectedAbility.condition}</span>
                      )}
                      {selectedAbility.statusBadges.map((badge, idx) => (
                        <span key={idx} className={`codex-status-badge ${badge.type}`}>
                          {badge.type === "inflict" ? `부여: ${badge.label}` : `면역: ${badge.label}`}
                        </span>
                      ))}
                    </div>
                    <h2>{selectedAbility.name}</h2>
                    {selectedAbility.kind === "active" && (
                      <div className="ability-cost-row" aria-label="능력 소비 및 쿨타임">
                        <span className="ability-cost-pill mana">
                          <ManaIcon className="ability-mana-icon" />
                          <span>능력 마나</span>
                          <strong>{selectedAbility.manaCost ?? 0}</strong>
                        </span>
                        <span className="ability-cost-pill cooldown">
                          <span>쿨타임</span>
                          <strong>
                            {selectedAbility.cooldown && selectedAbility.cooldown > 0
                              ? `${selectedAbility.cooldown}턴`
                              : "없음"}
                          </strong>
                        </span>
                      </div>
                    )}
                  </div>
                </header>

                <div className="inspection-section" style={{ opacity: 1, transform: "none" }}>
                  <div className="inspection-section-head">
                    <h3>능력 효과</h3>
                  </div>
                  <p className="codex-subtab-desc">{selectedAbility.description}</p>
                </div>

                <div className="inspection-section" style={{ opacity: 1, transform: "none" }}>
                  <div className="inspection-section-head">
                    <h3>보유 기물</h3>
                    <span className="inspection-section-count">{selectedAbility.owners.length}종</span>
                  </div>
                  <div className="codex-synergy-chips">
                    {selectedAbility.owners.map((ownerInfo) => (
                      <button
                        key={ownerInfo.kind}
                        type="button"
                        className="codex-relation-chip"
                        onClick={() => handleSelectSynergy(String(ownerInfo.kind))}
                      >
                        <span className="codex-rel-dir">{ownerInfo.codexNo}</span>
                        <strong>{ownerInfo.unlocked ? ownerInfo.name : "???"}</strong>
                      </button>
                    ))}
                  </div>
                </div>
              </article>
            ) : (
              <div className="codex-empty-stage">
                <p>선택된 특수능력이 없습니다.</p>
              </div>
            )
          )}

          {category === "statuses" && (
            selectedStatus ? (
              <article className="codex-subtab-detail compendium-status-detail" key={selectedStatus.kind}>
                <header className="codex-subtab-head">
                  <span
                    className={`codex-subtab-icon${selectedStatus.kind === "disarmed" ? " word" : ""}`}
                    aria-hidden="true"
                  >
                    {selectedStatus.icon}
                  </span>
                  <div>
                    <p className="inspection-eyebrow">전투 효과 · 상태이상</p>
                    <h3>{selectedStatus.name}</h3>
                  </div>
                </header>

                <dl className="codex-status-dl">
                  <div>
                    <dt>효과</dt>
                    <dd>{selectedStatus.effect}</dd>
                  </div>
                  {selectedStatus.duration && (
                    <div>
                      <dt>지속 시간</dt>
                      <dd>{selectedStatus.duration}</dd>
                    </div>
                  )}
                  {selectedStatus.stacking && (
                    <div>
                      <dt>중첩 규칙</dt>
                      <dd>{selectedStatus.stacking}</dd>
                    </div>
                  )}
                  {selectedStatus.removal && (
                    <div>
                      <dt>해제 조건</dt>
                      <dd>{selectedStatus.removal}</dd>
                    </div>
                  )}
                </dl>
              </article>
            ) : (
              <div className="codex-empty-stage">
                <p>선택된 상태이상이 없습니다.</p>
              </div>
            )
          )}
        </section>
      </div>
    </main>
  );
}
