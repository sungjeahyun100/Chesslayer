import { useState } from "react";
import type { CompendiumPiece } from "../Compendium";
import { cellSquareName } from "../board/boardCoords";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import type { Command, Piece, Snapshot } from "../types";
import { HeroUpgradeScreen } from "./HeroUpgradeScreen";
import { HeroConsumableBar } from "./HeroConsumableBar";
import { heroEventCommand, type HeroEvent } from "./heroView";

// Minimal controls for the expedition and debugger. Draft selections are local to one visit.
export function HeroEventControls({ state, event, send, busy, compendiumPieces }: {
  state: Snapshot;
  event: HeroEvent;
  send: (command: Command) => boolean;
  busy: boolean;
  compendiumPieces: CompendiumPiece[];
}) {
  const [offer, setOffer] = useState("");
  const [cell, setCell] = useState("");
  const [selected, setSelected] = useState<number[]>([]);
  const [upgrade, setUpgrade] = useState<number | null>(null);
  const [inspection, setInspection] = useState<{ piece: Piece; rect: DOMRect | null } | null>(null);
  const hero = event.hero;
  const choosing = event.stage === "choosing";
  const placement = hero.service === "recruit" ? hero.placements.find(p => String(p.cell) === cell) : undefined;
  const label = (id: number) => {
    const piece = state.rest_options.find(p => p.id === id);
    return piece ? `${piece.name} · ${piece.square}` : `#${id}`;
  };

  return <section className="event-scene" data-event-kind={event.kind} data-event-stage={event.stage}>
    <div className="event-scene-main">
      <header className="event-scene-header"><h2>{event.title}</h2><p>{event.description}</p></header>
      {choosing && hero.service === "recruit" && <div className="location-actions">
        <select aria-label="구조할 기물" value={offer} onChange={e => setOffer(e.target.value)}>
          <option value="">기물 선택</option>
          {hero.offers.map((piece, i) => <option key={i} value={i}>{piece.name}</option>)}
        </select>
        <select aria-label="영입 위치" value={cell} onChange={e => setCell(e.target.value)}>
          <option value="">위치 선택</option>
          {hero.placements.map(p => <option key={p.cell} value={p.cell}>
            {p.replace_id === null ? cellSquareName(p.cell) : `${label(p.replace_id)} 교체`}
          </option>)}
        </select>
        <button disabled={busy || !placement || offer === ""} onClick={() => placement &&
          send(heroEventCommand(event, { type: "recruit", offer_index: Number(offer), ...placement }))}>영입 확정</button>
        <button onClick={() => { setCell(""); setOffer(""); }}>선택 취소</button>
      </div>}
      {choosing && hero.service === "revive" && <div className="location-actions">
        {hero.targets.map(id => <button key={id} disabled={busy || state.gold < hero.cost}
          onClick={() => send(heroEventCommand(event, { type: "revive", piece_id: id }))}>
          {label(id)} 부활 · {hero.cost}G
        </button>)}
      </div>}
      {choosing && hero.service === "sacrifice" && <>
        <p>기물당 완전한 진화석 {hero.stones_per_piece}개</p>
        <div className="location-actions">
          {hero.targets.map(id => <label key={id}><input type="checkbox" checked={selected.includes(id)}
            onChange={e => setSelected(e.target.checked ? [...selected, id] : selected.filter(item => item !== id))} />
            {label(id)}</label>)}
          <button disabled={busy || !selected.length}
            onClick={() => send(heroEventCommand(event, { type: "sacrifice", piece_ids: selected }))}>제물 확정</button>
          <button onClick={() => setSelected([])}>선택 취소</button>
        </div>
      </>}
      {choosing && hero.service === "enhance" && <>
        {hero.stones_gained > 0 && <p>완전한 진화석 {hero.stones_gained}개 획득</p>}
        <HeroConsumableBar state={state} send={send} busy={busy || upgrade !== null} />
        <div className="location-actions">
          {hero.targets.map(id => <button key={id} disabled={busy}
            onClick={() => setUpgrade(id)}>{label(id)} 강화</button>)}
        </div>
        {upgrade !== null && <HeroUpgradeScreen state={state} pieceId={upgrade} entryRect={null}
          compendiumPieces={compendiumPieces} send={send} blocked={busy || !!inspection}
          onInspectPiece={(piece, rect) => setInspection({ piece, rect })} onBack={() => setUpgrade(null)} />}
        {inspection && <PieceInspectionScreen piece={inspection.piece} sourceRect={inspection.rect}
          getSourceRect={() => inspection.rect} compendiumPieces={compendiumPieces} state={state}
          onClosed={() => setInspection(null)} />}
      </>}
      {hero.service === "minefield" && <p>{label(hero.target.id)}</p>}
      {hero.service === "duel" && <p>{label(hero.participant.id)}</p>}
      {event.result && <p className="event-result" role="status">{event.result.message}</p>}
      <div className="location-actions">
        {event.choices.map(choice => <button key={choice.id} className="primary" disabled={busy || choice.disabled}
          onClick={() => send({ type: "event_choice", instance_id: event.instance_id, choice: choice.id })}>
          {choice.label}
        </button>)}
      </div>
    </div>
  </section>;
}
