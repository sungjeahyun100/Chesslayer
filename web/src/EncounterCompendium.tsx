import { useMemo, useState } from "react";
import { PieceImage } from "./PieceImage";
import { ChessBoard, squareName } from "./board/ChessBoard";
import { encounterTierNames, type EncounterEntry, type FormationPiece } from "./encounters";
import { floorLabel } from "./progress";
import type { StatusCatalogEntry } from "./game/statusCatalog";

export const encounterTierOrder = { normal: 0, elite: 1, boss: 2 };

export function encounterFloorKey(encounter: EncounterEntry) {
  return encounter.final ? "final" : encounter.dungeon_id ?? String(encounter.floor);
}

export function encounterGroupLabel(key: string, encounters: EncounterEntry[]) {
  if (key === "final") return floorLabel(0, true);
  const sample = encounters.find((encounter) => encounterFloorKey(encounter) === key);
  if (sample?.dungeon_name) return sample.dungeon_name;
  return floorLabel(Number(key), false);
}

export function encounterMetaLabel(encounter: EncounterEntry) {
  return encounter.final
    ? floorLabel(encounter.floor, true)
    : encounter.dungeon_name ?? floorLabel(encounter.floor, false);
}

function victoryGoal(encounter: EncounterEntry, targetCount: number) {
  if (encounter.warehouse_objective) return `적 창고 ${targetCount}개 모두 파괴`;
  if (encounter.random_royal) return "전투마다 주력 기물 중 무작위로 지정되는 로얄 1기 격파";
  return targetCount === 1 ? "로얄 1기 격파" : `로얄 ${targetCount}기 모두 격파`;
}

export function EncounterDetail({ encounter, encounterStatuses }: { encounter: EncounterEntry; encounterStatuses: StatusCatalogEntry[] }) {
  const [royalId, setRoyalId] = useState(encounter.formations[0].royal_id);
  const formation = encounter.formations.find((item) => item.royal_id === royalId) ?? encounter.formations[0];
  const targetIds = new Set([formation.royal_id, ...formation.additional_royal_ids]);
  const targets = formation.pieces.filter((piece) => targetIds.has(piece.id));
  const piecesByCell = new Map(formation.pieces.map((piece) => [piece.cell, piece]));
  const piecesByKind = new Map<number, FormationPiece[]>();
  for (const piece of formation.pieces) {
    const group = piecesByKind.get(piece.kind);
    if (group) group.push(piece);
    else piecesByKind.set(piece.kind, [piece]);
  }
  const statusEntries = (encounter.battle_statuses ?? []).map((kind) =>
    encounterStatuses.find((entry) => entry.kind === kind) ?? { kind, name: kind, icon: "", effect: "" });

  return <article className="compendium-monster-detail">
    <header>
      <p className="compendium-monster-meta">{encounterMetaLabel(encounter)} · {encounterTierNames[encounter.tier]} · {encounter.id}</p>
      <h3>{encounter.name}</h3>
      <p>{encounter.tier === "normal" && !encounter.authored_formation && <strong>주력 기물 · </strong>}{encounter.description}</p>
    </header>
    <dl className="compendium-monster-objective">
      <dt>승리 목표</dt>
      <dd>{victoryGoal(encounter, targets.length)}
        {encounter.random_royal ? <div className="compendium-monster-royal">
          <label htmlFor="compendium-monster-royal">미리 볼 로얄 칸</label>
          <select id="compendium-monster-royal" value={formation.royal_id} onChange={(event) => setRoyalId(Number(event.target.value))}>
            {encounter.formations.map((variant) => {
              const royal = variant.pieces.find((piece) => piece.id === variant.royal_id);
              return royal && <option key={royal.id} value={royal.id}>{squareName(royal.cell)} {royal.name}</option>;
            })}
          </select>
        </div> : <small>{targets.map((piece) => `${piece.name} ${squareName(piece.cell)}`).join(" · ")}</small>}
      </dd>
      {statusEntries.length > 0 && <>
        <dt>양측 공통 상태</dt>
        <dd>{statusEntries.map((entry) => `${entry.icon ? `${entry.icon} ` : ""}${entry.name}`).join(" · ")}</dd>
      </>}
    </dl>
    <div className="compendium-monster-formation">
      <div className="compendium-board-wrap">
        <h4>전투 시작 진형</h4>
        <ChessBoard className="compendium-board compendium-monster-board" role="img" aria-label={`${encounter.name} 전투 시작 진형`}
          renderSquare={(cell) => {
            const piece = piecesByCell.get(cell);
            const target = piece && targetIds.has(piece.id);
            const square = squareName(cell);
            return <div className={`square ${(cell + Math.floor(cell / 8)) % 2 ? "dark" : "light"}`} data-square={square}
              title={piece ? `${square} · ${piece.name}${target ? " · 승리 목표" : ""}` : square}>
              {piece && <PieceImage pieceKey={piece.key} owner={1} />}
              {target && <span className="royal-mark" aria-hidden="true">★</span>}
            </div>;
          }} />
        {targets.length > 0 && <p className="muted">★ 승리 목표</p>}
        <p className="muted">{encounter.authored_formation
          ? "지정된 진형으로 시작합니다."
          : "원정의 기본 진형을 기준으로 표시합니다."}</p>
      </div>
      <div>
        <h4>구성 기물 · {formation.pieces.length}기</h4>
        <ul className="compendium-monster-roster">
          {Array.from(piecesByKind.values(), (group) => {
            const first = group[0];
            const squares = group.map((piece) => piece.cell).sort((a, b) => a - b).map(squareName);
            return <li key={first.kind}>
              <PieceImage pieceKey={first.key} owner={1} />
              <div><strong>{first.name} ×{group.length}</strong><small>{squares.join(" · ")}</small></div>
            </li>;
          })}
        </ul>
      </div>
    </div>
  </article>;
}

export function EncounterCompendium({ encounters, encounterStatuses = [] }: { encounters: EncounterEntry[]; encounterStatuses?: StatusCatalogEntry[] }) {
  const [query, setQuery] = useState("");
  const [floor, setFloor] = useState("all");
  const [tier, setTier] = useState("all");
  const [selectedIndex, setSelectedIndex] = useState<number | null>(null);
  const ordered = useMemo(() => encounters.slice().sort((a, b) =>
    Number(a.final) - Number(b.final) || a.floor - b.floor || encounterTierOrder[a.tier] - encounterTierOrder[b.tier] || a.id.localeCompare(b.id)), [encounters]);
  const floors = [...new Set(ordered.map(encounterFloorKey))];
  const search = query.trim().toLowerCase();
  const visible = ordered.filter((encounter) =>
    (floor === "all" || floor === encounterFloorKey(encounter)) &&
    (tier === "all" || tier === encounter.tier) &&
    (encounter.name.toLowerCase().includes(search) || encounter.id.toLowerCase().includes(search)));
  const selected = visible.find((encounter) => encounter.index === selectedIndex) ?? visible[0];

  return <div className="compendium-monsters">
    <div className="compendium-monster-index">
      <label htmlFor="compendium-monster-search">몬스터 찾기</label>
      <input id="compendium-monster-search" type="search" placeholder="이름 또는 전투 ID" value={query}
        onChange={(event) => setQuery(event.target.value)} />
      <div className="compendium-monster-filters">
        <div><label htmlFor="compendium-monster-floor">던전</label>
          <select id="compendium-monster-floor" value={floor} onChange={(event) => setFloor(event.target.value)}>
            <option value="all">모든 던전</option>
            {floors.map((key) => <option key={key} value={key}>{encounterGroupLabel(key, ordered)}</option>)}
          </select>
        </div>
        <div><label htmlFor="compendium-monster-tier">등급</label>
          <select id="compendium-monster-tier" value={tier} onChange={(event) => setTier(event.target.value)}>
            <option value="all">모든 등급</option>
            {Object.entries(encounterTierNames).map(([key, name]) => <option key={key} value={key}>{name}</option>)}
          </select>
        </div>
      </div>
      <nav className="compendium-monster-list" aria-label="몬스터 선택">
        {floors.map((key) => {
          const group = visible.filter((encounter) => encounterFloorKey(encounter) === key);
          if (!group.length) return null;
          return <section key={key}>
            <h3>{encounterGroupLabel(key, ordered)}</h3>
            {group.map((encounter) => {
              const active = selected?.index === encounter.index;
              const formation = encounter.formations[0];
              const lead = formation.pieces.find((piece) => piece.id === formation.royal_id);
              return <button key={encounter.index} type="button" aria-pressed={active}
                className={active ? "selected" : ""} onClick={() => setSelectedIndex(encounter.index)}>
                {lead && <PieceImage pieceKey={lead.key} owner={1} />}
                <span><strong>{encounter.name}</strong><small>{encounterTierNames[encounter.tier]}</small></span>
              </button>;
            })}
          </section>;
        })}
      </nav>
      {!visible.length && <p className="muted" role="status">검색 결과가 없습니다.</p>}
    </div>
    {selected && <EncounterDetail key={selected.index} encounter={selected} encounterStatuses={encounterStatuses} />}
  </div>;
}
