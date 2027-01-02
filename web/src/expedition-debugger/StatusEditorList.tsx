import { useMemo, useState } from "react";
import { getStatusMeta, hungerStageName, legacyStatuses } from "./statusMetadata";
import type { DebugStatusEntry, DebugStatusScope } from "./types";

type ScopeFilter = "all" | "active" | DebugStatusScope;

export function StatusEditorList({
  catalog,
  getStacks,
  onChange,
  compact = false,
}: {
  catalog: DebugStatusEntry[];
  getStacks: (statusId: string) => number;
  onChange: (statusId: string, nextStacks: number, ignoreCap: boolean) => void;
  compact?: boolean;
}) {
  const [filter, setFilter] = useState<ScopeFilter>("all");
  const [search, setSearch] = useState("");

  const [showLegacy, setShowLegacy] = useState(false);
  const visible = useMemo(
    () => catalog.filter((entry) => showLegacy || !legacyStatuses.has(entry.id)),
    [catalog, showLegacy],
  );
  const activeCount = visible.filter((entry) => getStacks(entry.id) > 0).length;

  const items = useMemo(() => {
    const query = search.trim().toLowerCase();
    return visible
      .map((entry) => ({
        entry,
        meta: getStatusMeta(entry),
        stacks: getStacks(entry.id),
      }))
      .filter(({ entry, meta, stacks }) => {
        if (filter === "active" && stacks <= 0) return false;
        if (filter !== "all" && filter !== "active" && entry.scope !== filter) return false;
        if (query && !meta.name.toLowerCase().includes(query) && !meta.description.toLowerCase().includes(query)) {
          return false;
        }
        return true;
      });
  }, [visible, filter, getStacks, search]);

  return (
    <div className={`ed-status-editor${compact ? " is-compact" : ""}`}>
      <div className="ed-status-controls">
        <div className="ed-chip-tabs" role="tablist" aria-label="상태이상 분류">
          <button type="button" role="tab" aria-selected={filter === "all"} className={filter === "all" ? "is-active" : ""} onClick={() => setFilter("all")}>전체</button>
          <button type="button" role="tab" aria-selected={filter === "active"} className={filter === "active" ? "is-active" : ""} onClick={() => setFilter("active")}>
            부여됨 {activeCount > 0 ? `(${activeCount})` : ""}
          </button>
          <button type="button" role="tab" aria-selected={filter === "battle_only"} className={filter === "battle_only" ? "is-active" : ""} onClick={() => setFilter("battle_only")}>전투</button>
          <button type="button" role="tab" aria-selected={filter === "floor"} className={filter === "floor" ? "is-active" : ""} onClick={() => setFilter("floor")}>층 유지</button>
          <button type="button" role="tab" aria-selected={filter === "expedition"} className={filter === "expedition" ? "is-active" : ""} onClick={() => setFilter("expedition")}>원정 유지</button>
        </div>
        <label className="ed-inline-control">
          <input type="checkbox" checked={showLegacy} onChange={(event) => setShowLegacy(event.target.checked)} />
          레거시 상태 표시
        </label>
        <input
          type="search"
          className="ed-search-input"
          placeholder="상태이상 검색"
          aria-label="상태이상 검색"
          value={search}
          onChange={(event) => setSearch(event.target.value)}
        />
      </div>

      <div className="ed-status-list">
        {items.length === 0 && <p className="ed-empty-note">조건에 맞는 상태이상이 없습니다.</p>}
        {items.map(({ entry, meta, stacks }) => {
          const isUnique = entry.stacking.type === "unique";
          const hasCap = !isUnique && entry.stacking.cap < 255;
          const overCap = hasCap && stacks > entry.stacking.cap;
          const hungerStage = entry.id === "hunger" ? hungerStageName(stacks) : "";

          return (
            <div key={entry.id} className={`ed-status-row${stacks > 0 ? " is-assigned" : ""}`} title={meta.description}>
              <span className="ed-status-badge" style={{ background: meta.color }} aria-hidden="true">
                {meta.icon}
              </span>
              <div className="ed-status-info">
                <div className="ed-status-title">
                  <strong>{meta.name}</strong>
                  <span className="ed-scope-chip" data-scope={entry.scope}>{meta.scopeLabel}</span>
                  {overCap && <span className="ed-cap-chip">상한 초과</span>}
                </div>
                {!compact && <small>{meta.description}</small>}
              </div>

              {isUnique ? (
                <button
                  type="button"
                  className={`ed-toggle-pill${stacks > 0 ? " is-on" : ""}`}
                  aria-pressed={stacks > 0}
                  aria-label={`${meta.name} ${stacks > 0 ? "해제" : "부여"}`}
                  onClick={() => onChange(entry.id, stacks > 0 ? 0 : 1, false)}
                >
                  {stacks > 0 ? "적용 중" : "미적용"}
                </button>
              ) : (
                <div className="ed-stepper" role="group" aria-label={`${meta.name} 스택 조절`}>
                  <button
                    type="button"
                    aria-label={`${meta.name} 감소`}
                    disabled={stacks <= 0}
                    onClick={() => {
                      const next = Math.max(0, stacks - 1);
                      onChange(entry.id, next, hasCap && next > entry.stacking.cap);
                    }}
                  >
                    −
                  </button>
                  <span className="ed-stepper-value">
                    {stacks}
                    {hungerStage && <small>{hungerStage}</small>}
                  </span>
                  <button
                    type="button"
                    aria-label={`${meta.name} 증가`}
                    disabled={stacks >= 99}
                    onClick={() => {
                      const next = Math.min(99, stacks + 1);
                      onChange(entry.id, next, hasCap && next > entry.stacking.cap);
                    }}
                  >
                    +
                  </button>
                </div>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
