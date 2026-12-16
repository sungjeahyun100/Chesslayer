import { useMemo, useState } from "react";
import { CardFace } from "./CardFace";
import { RelicIcon } from "./ContentArt";
import { EncounterCompendium } from "./EncounterCompendium";
import { ManaIcon } from "./components/ManaIcon";
import { MovementMiniBoard } from "./components/MovementVisualizer";
import { PieceImage } from "./PieceImage";
import { UpgradeTree } from "./UpgradeTree";
import type { EncounterEntry } from "./encounters";
import { mergeStatusCatalog, statusCatalog, type StatusCatalogEntry } from "./game/statusCatalog";
import { rarityNames } from "./rarity";
import type { ActiveAbilityInfo, CardDefinition, Character, PiecePresentation, Rarity, RestOption, UpgradePath } from "./types";

export interface CompendiumSquad {
  id: string;
  cards: { definition: CardDefinition; starting: boolean; available: boolean }[];
  relics: { id: string; name: string; description: string; rarity?: Rarity; starting: boolean }[];
  pieces: CompendiumPiece[];
}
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

const categoryNames = { cards: "카드", relics: "유물", pieces: "기물", monsters: "몬스터", statuses: "상태이상" } as const;
const rarityOrder: Record<Rarity, number> = { common: 0, rare: 1, epic: 2, legendary: 3 };
type Category = keyof typeof categoryNames;

function MovementBoard({ piece }: { piece: CompendiumPiece }) {
  return <MovementMiniBoard piece={piece} mode="movement" variant="compendium" />;
}

function ShootingBoard({ piece }: { piece: CompendiumPiece }) {
  return <MovementMiniBoard piece={piece} mode="shots" variant="compendium" />;
}

export function Compendium({ choices, entries, encountersByMode, encounterStatuses = [], onBack }: {
  choices: Character[]; entries: CompendiumSquad[]; encountersByMode: Record<string, EncounterEntry[]>; encounterStatuses?: StatusCatalogEntry[]; onBack: () => void;
}) {
  const [selectedSquad, setSelectedSquad] = useState("");
  const squad = entries.find((entry) => entry.id === selectedSquad) ?? entries[0];
  const squadId = squad?.id ?? "";
  const encounters = encountersByMode[squadId] ?? [];
  const [category, setCategory] = useState<Category>("cards");
  const [pieceKind, setPieceKind] = useState<number | null>(null);
  const [pieceTab, setPieceTab] = useState<"playable" | "monster">("playable");
  const [pieceQuery, setPieceQuery] = useState("");
  const [statusKind, setStatusKind] = useState<string>(statusCatalog[0].kind);
  const [statusQuery, setStatusQuery] = useState("");
  const sortedCards = useMemo(() => squad?.cards.slice().sort((a, b) =>
    rarityOrder[a.definition.rarity ?? "common"] - rarityOrder[b.definition.rarity ?? "common"]) ?? [], [squad]);
  const sortedRelics = useMemo(() => squad?.relics.slice().sort((a, b) =>
    rarityOrder[a.rarity ?? "common"] - rarityOrder[b.rarity ?? "common"] || a.name.localeCompare(b.name, "ko")) ?? [], [squad]);
  const visiblePieces = useMemo(() => squad?.pieces.filter((piece) =>
    piece.monster_only === (pieceTab === "monster") && piece.name.includes(pieceQuery.trim())) ?? [], [squad, pieceTab, pieceQuery]);
  const character = choices.find((choice) => choice.id === squadId);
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
  const allPaths: UpgradePath[] = useMemo(() => squad?.pieces.flatMap((piece) => piece.upgrades.map((edge) => ({
    ...edge, key: `${edge.from}-${edge.to}`, unlocked: false,
    required_pieces: edge.required_pieces.map((required) => ({ ...required, owned: false })),
  }))) ?? [], [squad]);
  const cardOwners = (kind: string) => entries.filter((entry) => entry.cards.some((card) => card.definition.kind === kind)).length;
  const relicOwners = (id: string) => entries.filter((entry) => entry.relics.some((relic) => relic.id === id)).length;
  const categoryCounts: Record<Category, number> = {
    cards: squad?.cards.length ?? 0,
    relics: squad?.relics.length ?? 0,
    pieces: squad?.pieces.length ?? 0,
    monsters: encounters.length,
    statuses: allStatuses.length,
  };
  const restPiece: RestOption | null = selectedPiece ? {
    id: 0, kind: selectedPiece.kind, key: selectedPiece.key, name: selectedPiece.name,
    description: selectedPiece.description, cell: 35, origin: 35, square: "d4", upgrades: [],
    ward: false, can_upgrade: false, can_revive: false, dead: false, statuses: [],
  } : null;
  return <main className="compendium-page">
    <button className="text-button" onClick={onBack}>← 처음으로</button>
    <p className="eyebrow">CHESSLAYER / FIELD GUIDE</p>
    <h1>도감</h1>
    <p className="muted">부대별 카드와 유물, 기물, 몬스터, 상태이상을 열람할 수 있습니다.</p>
    {entries.length > 1 && <label>부대 <select value={squadId} onChange={(event) => {
      setSelectedSquad(event.target.value);
      setPieceKind(null);
    }}>
      {entries.map((entry) => <option key={entry.id} value={entry.id}>
        {choices.find((choice) => choice.id === entry.id)?.name ?? entry.id}
      </option>)}
    </select></label>}
    <section className="compendium-head">
      {category === "pieces" && <><h2>전체 기물</h2><p>{character?.name}의 기물과 강화 경로를 열람할 수 있습니다.</p></>}
      {category === "monsters" && <><h2>몬스터</h2><p>전투가 등록된 층을 기준으로 표시합니다. 무한 모드에서는 층과 관계없이 등장할 수 있습니다.</p></>}
      {category === "statuses" && <><p className="eyebrow">전투 효과</p><h2>상태이상</h2><p>기물에 적용되는 효과와 해제 시점을 확인할 수 있습니다.</p></>}
      {(category === "cards" || category === "relics") && <><p className="eyebrow">{character?.title}</p><h2>{character?.name}</h2><p>{character?.description}</p></>}
      {category === "cards" && <p>카드 효과는 기본적으로 사용한 전투에서만 유효합니다. 다음 전투로 이어지는 효과는 해당 카드나 유물의 설명에 표시됩니다.</p>}
    </section>
    <nav className="compendium-categories" aria-label="도감 종류">
      {(Object.keys(categoryNames) as Category[]).map((key) => <button key={key} type="button" className={category === key ? "selected" : ""}
        aria-pressed={category === key} onClick={() => setCategory(key)}>{categoryNames[key]} <small>{categoryCounts[key]}</small></button>)}
    </nav>
    {!squad && <p>도감 정보를 불러오는 중입니다.</p>}
    {squad && category === "cards" && <div className="compendium-grid">
      {sortedCards.map((card) => <article key={card.definition.kind} className="compendium-card" data-rarity={card.definition.rarity ?? "common"}>
        <div className="compendium-badges"><span>{cardOwners(card.definition.kind) > 1 ? "공용" : "부대 전용"}</span>{card.starting && <span>시작 덱</span>}{!card.available && <span>현재 획득 경로 없음</span>}</div>
        <CardFace card={card.definition} />
        <p className="compendium-condition">{card.definition.cost_per_target ? "대상 기물마다 코스트 1" : `코스트 ${card.definition.cost}`}
          {card.definition.targeted ? ` · ${card.definition.selection_mode === "single" ? "대상 1개 선택" : "복수 대상 선택"}` : ""}</p>
      </article>)}
      {!squad.cards.length && <p>현재 정의된 카드가 없습니다.</p>}
    </div>}
    {squad && category === "relics" && <div className="compendium-grid relics">
      {sortedRelics.map((relic) => <article key={relic.id} className="compendium-relic" data-rarity={relic.rarity ?? "common"}>
        <div className="compendium-badges"><span>{rarityNames[relic.rarity ?? "common"]}</span><span>{relicOwners(relic.id) > 1 ? "공용" : "부대 전용"}</span>{relic.starting && <span>시작 유물</span>}</div>
        <RelicIcon id={relic.id} name={relic.name} /><h3>{relic.name}</h3><p>{relic.description}</p>
      </article>)}
      {!squad.relics.length && <p>현재 정의된 유물이 없습니다.</p>}
    </div>}
    {squad && category === "pieces" && <div className="compendium-pieces">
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
            {selectedAbilities.map((ability) => <li key={ability.key}><strong>{ability.name}</strong><span>{ability.description}</span></li>)}
          </ul>
        </>}
        <h4>이동과 포획</h4><MovementBoard piece={selectedPiece} />
        {selectedPiece.shots.length > 0 && <><h4>사격 범위</h4><ShootingBoard piece={selectedPiece} /></>}
        {allPaths.some((path) => path.from === selectedPiece.kind || path.to === selectedPiece.kind) ?
          <UpgradeTree piece={restPiece} paths={allPaths} acquired={[]} onSelect={() => {}} onConfirm={() => {}} completed readOnly /> :
          <p className="muted">정의된 영구 강화 경로가 없습니다.</p>}
      </article>}
    </div>}
    {category === "monsters" && <EncounterCompendium key={squadId} encounters={encounters} encounterStatuses={encounterStatuses} />}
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
