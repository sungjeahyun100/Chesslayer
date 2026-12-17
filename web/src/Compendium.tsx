import { useMemo, useState } from "react";
import { EncounterCompendium } from "./EncounterCompendium";
import { ManaIcon } from "./components/ManaIcon";
import { MovementMiniBoard } from "./components/MovementVisualizer";
import { PieceImage } from "./PieceImage";
import { UpgradeTree } from "./UpgradeTree";
import type { EncounterEntry } from "./encounters";
import { mergeStatusCatalog, statusCatalog, type StatusCatalogEntry } from "./game/statusCatalog";
import type { ActiveAbilityInfo, PiecePresentation, RestOption, UpgradePath } from "./types";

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
  upgrades: { from: number; from_key: string; from_name: string; to: number; to_key: string; to_name: string; effect: string; requirement: string; required_pieces: { kind: number; name: string }[] }[];
}

function pieceRoleLabel(piece: CompendiumPiece): string {
  if (piece.key === "corpse") return "중립 기물";
  if (piece.monster_only) return "몬스터 전용";
  if (piece.starting) return "시작 기물";
  return "기물 정의";
}

const categoryNames = { pieces: "기물", monsters: "몬스터", statuses: "상태이상" } as const;
type Category = keyof typeof categoryNames;

function MovementBoard({ piece }: { piece: CompendiumPiece }) {
  return <MovementMiniBoard piece={piece} mode="movement" variant="compendium" />;
}

function ShootingBoard({ piece }: { piece: CompendiumPiece }) {
  return <MovementMiniBoard piece={piece} mode="shots" variant="compendium" />;
}

export function Compendium({ pieces, encounters, encounterStatuses = [], onBack }: {
  pieces: CompendiumPiece[]; encounters: EncounterEntry[]; encounterStatuses?: StatusCatalogEntry[]; onBack: () => void;
}) {
  const [category, setCategory] = useState<Category>("pieces");
  const [pieceKind, setPieceKind] = useState<number | null>(null);
  const [pieceTab, setPieceTab] = useState<"playable" | "monster">("playable");
  const [pieceQuery, setPieceQuery] = useState("");
  const [statusKind, setStatusKind] = useState<string>(statusCatalog[0].kind);
  const [statusQuery, setStatusQuery] = useState("");
  const visiblePieces = useMemo(() => pieces.filter((piece) =>
    piece.monster_only === (pieceTab === "monster") && piece.name.includes(pieceQuery.trim())) ?? [], [pieces, pieceTab, pieceQuery]);
  const selectedPiece = visiblePieces.find((piece) => piece.kind === pieceKind) ?? visiblePieces[0];
  const selectedAbilities = [
    ...(selectedPiece?.abilities ?? []).map((ability) => ({ ...ability, key: `active:${ability.id}` })),
    ...(selectedPiece?.presentation?.passive_abilities ?? [])
      .filter((ability) => ability.show_in_compendium)
      .map((ability) => ({ ...ability, key: `passive:${ability.id}` })),
  ];
  const allStatuses = useMemo(() => mergeStatusCatalog(encounterStatuses), [encounterStatuses]);
  const visibleStatuses = allStatuses.filter((status) => status.name.includes(statusQuery.trim()));
  const selectedStatus = visibleStatuses.find((status) => status.kind === statusKind) ?? visibleStatuses[0];
  const allPaths: UpgradePath[] = useMemo(() => pieces.flatMap((piece) => piece.upgrades.map((edge) => ({
    ...edge, key: `${edge.from}-${edge.to}`, unlocked: false,
    required_pieces: edge.required_pieces.map((required) => ({ ...required, owned: false })),
  }))) ?? [], [pieces]);
  const categoryCounts: Record<Category, number> = {
    pieces: pieces.length ?? 0,
    monsters: encounters.length,
    statuses: allStatuses.length,
  };
  const restPiece: RestOption | null = selectedPiece ? {
    id: 0, kind: selectedPiece.kind, key: selectedPiece.key, name: selectedPiece.name,
    description: selectedPiece.description, cell: 35, origin: 35, square: "d4", upgrades: [],
    ward: false, can_upgrade: false, can_revive: false, dead: false, statuses: [],
  } : null;
  return <main className="compendium-page">
    <button className="text-button" onClick={onBack}>← 메인 허브로</button>
    <p className="eyebrow">CHESSLAYER / FIELD GUIDE</p>
    <h1>도감</h1>
    <section className="compendium-head">
      {category === "pieces" && <><h2>전체 기물</h2><p>기물과 강화 경로를 열람할 수 있습니다.</p></>}
      {category === "monsters" && <><h2>몬스터</h2><p>전투가 등록된 층을 기준으로 표시합니다.</p></>}
      {category === "statuses" && <><p className="eyebrow">전투 효과</p><h2>상태이상</h2><p>기물에 적용되는 효과와 해제 시점을 확인할 수 있습니다.</p></>}
    </section>
    <nav className="compendium-categories" aria-label="도감 종류">
      {(Object.keys(categoryNames) as Category[]).map((key) => <button key={key} type="button" className={category === key ? "selected" : ""}
        aria-pressed={category === key} onClick={() => setCategory(key)}>{categoryNames[key]} <small>{categoryCounts[key]}</small></button>)}
    </nav>
    {category === "pieces" && <div className="compendium-pieces">
      <div className="compendium-piece-index"><nav className="compendium-piece-tabs" aria-label="기물 분류">
        <button type="button" aria-pressed={pieceTab === "playable"} className={pieceTab === "playable" ? "selected" : ""} onClick={() => setPieceTab("playable")}>플레이어블 기물</button>
        <button type="button" aria-pressed={pieceTab === "monster"} className={pieceTab === "monster" ? "selected" : ""} onClick={() => setPieceTab("monster")}>몬스터 전용 기물</button>
      </nav><label htmlFor="compendium-piece-search">기물 찾기</label><input id="compendium-piece-search" type="search" value={pieceQuery} onChange={(event) => setPieceQuery(event.target.value)} placeholder="이름 검색" />
      <nav className="compendium-piece-list" aria-label="기물 선택">
        {visiblePieces.map((piece) => <button key={piece.kind} type="button" className={selectedPiece?.kind === piece.kind ? "selected" : ""}
          aria-pressed={selectedPiece?.kind === piece.kind} onClick={() => setPieceKind(piece.kind)}>
          <PieceImage pieceKey={piece.key} name={piece.name} /><span><strong>{piece.name}</strong><small>{pieceRoleLabel(piece)}</small></span>
        </button>)}
      </nav>{!visiblePieces.length && <p className="muted">검색 결과가 없습니다.</p>}</div>
      {selectedPiece && restPiece && <article className="compendium-piece-detail" key={selectedPiece.kind}>
        <div className="compendium-piece-intro"><PieceImage pieceKey={selectedPiece.key} name={selectedPiece.name} /><div><p className="eyebrow">{pieceRoleLabel(selectedPiece)}</p><h3>{selectedPiece.name}</h3><p>{selectedPiece.description}</p>
          {selectedPiece.starting_stats && <p className="compendium-piece-stats">기본 능력치 · 체력 {selectedPiece.starting_stats[0]} / 공격력 {selectedPiece.starting_stats[1]}</p>}
          {selectedPiece.move_mana_cost != null && (
            <p className="compendium-piece-mana">
              <ManaIcon />
              <span>아군으로 행마 시 마나 <strong>{selectedPiece.move_mana_cost}</strong></span>
            </p>
          )}
        </div></div>
        {selectedAbilities.length > 0 && <>
          <h4>특수 능력</h4>
          <ul className="compendium-piece-abilities">
            {selectedAbilities.map((ability) => <li key={ability.key}><strong>{ability.name}{"cooldown" in ability && ability.cooldown ? ` · 쿨타임 ${ability.cooldown}턴` : ""}</strong><span>{ability.description}</span></li>)}
          </ul>
        </>}
        <h4>이동과 포획</h4><MovementBoard piece={selectedPiece} />
        {selectedPiece.shots.length > 0 && <><h4>사격 범위</h4><ShootingBoard piece={selectedPiece} /></>}
        {allPaths.some((path) => path.from === selectedPiece.kind || path.to === selectedPiece.kind) ?
          <UpgradeTree piece={restPiece} paths={allPaths} acquired={[]} onSelect={() => {}} onConfirm={() => {}} completed readOnly /> :
          <p className="muted">정의된 영구 강화 경로가 없습니다.</p>}
      </article>}
    </div>}
    {category === "monsters" && <EncounterCompendium encounters={encounters} encounterStatuses={encounterStatuses} />}
    {category === "statuses" && <div className="compendium-statuses">
      <div className="compendium-status-index">
        <label htmlFor="compendium-status-search">상태이상 찾기</label>
        <input id="compendium-status-search" type="search" value={statusQuery} onChange={(event) => setStatusQuery(event.target.value)} placeholder="이름 검색" />
        <nav className="compendium-status-list" aria-label="상태이상 선택">
          {visibleStatuses.map((status) => <button key={status.kind} type="button" className={selectedStatus?.kind === status.kind ? "selected" : ""}
            aria-pressed={selectedStatus?.kind === status.kind} onClick={() => setStatusKind(status.kind)}>
            <span className={`compendium-status-icon${status.kind === "disarmed" ? " word" : ""}`} aria-hidden="true">{status.icon}</span><strong>{status.name}</strong>
          </button>)}
        </nav>
        {!visibleStatuses.length && <p className="muted">검색 결과가 없습니다.</p>}
      </div>
      {selectedStatus && <article className="compendium-status-detail" key={selectedStatus.kind}>
        <header><span className={`compendium-status-icon${selectedStatus.kind === "disarmed" ? " word" : ""}`} aria-hidden="true">{selectedStatus.icon}</span><h3>{selectedStatus.name}</h3></header>
        <dl>
          <div><dt>효과</dt><dd>{selectedStatus.effect}</dd></div>
          {selectedStatus.duration && <div><dt>지속 시간</dt><dd>{selectedStatus.duration}</dd></div>}
          {selectedStatus.stacking && <div><dt>중첩 규칙</dt><dd>{selectedStatus.stacking}</dd></div>}
          {selectedStatus.removal && <div><dt>해제 조건</dt><dd>{selectedStatus.removal}</dd></div>}
        </dl>
      </article>}
    </div>}
  </main>;
}
