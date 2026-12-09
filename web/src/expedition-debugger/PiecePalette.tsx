import { useMemo, useState } from "react";
import { PieceImage } from "../PieceImage";
import type { DebugPieceEntry } from "./types";

type PieceFilter = "all" | "ally" | "monster" | "royal" | "mono";

export function PiecePalette({
  pieces,
  selectedKind,
  onSelectKind,
}: {
  pieces: DebugPieceEntry[];
  selectedKind: number | null;
  onSelectKind: (kind: number | null) => void;
}) {
  const [filter, setFilter] = useState<PieceFilter>("all");
  const [search, setSearch] = useState("");

  const filtered = useMemo(() => {
    const query = search.trim().toLowerCase();
    return pieces.filter((piece) => {
      if (filter === "ally" && piece.monster_only) return false;
      if (filter === "monster" && !piece.monster_only) return false;
      if (filter === "royal" && !piece.royal) return false;
      if (filter === "mono" && !piece.monopiece) return false;
      if (query && !piece.name.toLowerCase().includes(query) && !piece.description.toLowerCase().includes(query)) {
        return false;
      }
      return true;
    });
  }, [pieces, filter, search]);

  return (
    <section className="ed-panel ed-palette" aria-label="전역 기물 팔레트">
      <div className="ed-panel-head">
        <div>
          <h3>기물 도감 팔레트</h3>
          <p>기물을 클릭하거나 체스판으로 드래그해 배치하세요.</p>
        </div>
        {selectedKind !== null && (
          <button type="button" className="ed-btn-ghost" onClick={() => onSelectKind(null)}>
            배치 해제
          </button>
        )}
      </div>

      <input
        type="search"
        className="ed-search-input"
        placeholder="기물 이름·효과 검색"
        aria-label="기물 검색"
        value={search}
        onChange={(event) => setSearch(event.target.value)}
      />

      <div className="ed-chip-tabs" role="tablist" aria-label="기물 분류">
        <button type="button" role="tab" aria-selected={filter === "all"} className={filter === "all" ? "is-active" : ""} onClick={() => setFilter("all")}>전체 ({pieces.length})</button>
        <button type="button" role="tab" aria-selected={filter === "ally"} className={filter === "ally" ? "is-active" : ""} onClick={() => setFilter("ally")}>일반</button>
        <button type="button" role="tab" aria-selected={filter === "monster"} className={filter === "monster" ? "is-active" : ""} onClick={() => setFilter("monster")}>몬스터</button>
        <button type="button" role="tab" aria-selected={filter === "royal"} className={filter === "royal" ? "is-active" : ""} onClick={() => setFilter("royal")}>로얄</button>
        <button type="button" role="tab" aria-selected={filter === "mono"} className={filter === "mono" ? "is-active" : ""} onClick={() => setFilter("mono")}>단일</button>
      </div>

      <div className="ed-palette-grid">
        {filtered.length === 0 && <p className="ed-empty-note">검색된 기물이 없습니다.</p>}
        {filtered.map((piece) => {
          const active = selectedKind === piece.kind;
          return (
            <button
              key={piece.kind}
              type="button"
              draggable
              className={`ed-palette-item${active ? " is-selected" : ""}`}
              aria-pressed={active}
              title={piece.description}
              onClick={() => onSelectKind(active ? null : piece.kind)}
              onDragStart={(event) => {
                event.dataTransfer.setData("application/x-chesslayer-piece-kind", String(piece.kind));
                event.dataTransfer.effectAllowed = "copy";
              }}
            >
              <PieceImage pieceKey={piece.key} owner={0} name={piece.name} />
              <span className="ed-palette-name">{piece.name}</span>
              <span className="ed-palette-badges">
                {piece.royal && <i className="ed-badge-royal" title="로얄 후보">★</i>}
                {piece.monster_only && <i className="ed-badge-monster">몬스터</i>}
                {piece.monopiece && <i className="ed-badge-mono">단일</i>}
              </span>
            </button>
          );
        })}
      </div>
    </section>
  );
}
