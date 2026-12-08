import { useState } from "react";
import { CardFace } from "./CardFace";
import type { CompendiumSquad } from "./Compendium";
import type { Card, PileCard } from "./types";

export function SandboxCardCatalog({ squad, deck, relics, addToHand, addToDeck, removeFromDeck, clearDeck, setRelic }: {
  squad: CompendiumSquad;
  deck: PileCard[];
  relics: string[];
  addToHand: (kind: string) => void;
  addToDeck: (kind: string) => void;
  removeFromDeck: (id: number) => void;
  clearDeck: () => void;
  setRelic: (id: string, enabled: boolean) => void;
}) {
  const hasCards = squad.cards.length > 0;
  const hasRelics = squad.relics.length > 0;
  const [tab, setTab] = useState<"cards" | "relics">(hasCards ? "cards" : "relics");
  const [query, setQuery] = useState("");
  const cards = squad.cards.filter(({ definition }) => definition.name.includes(query.trim()));
  return <aside className="sandbox-v2-cards">
    <div className="sandbox-mini-tabs" role="group" aria-label="시험 항목">
      {hasCards && <button type="button" className={tab === "cards" ? "selected" : ""} aria-pressed={tab === "cards"} onClick={() => setTab("cards")}>카드 시험</button>}
      {hasRelics && <button type="button" className={tab === "relics" ? "selected" : ""} aria-pressed={tab === "relics"} onClick={() => setTab("relics")}>유물 시험</button>}
    </div>
    {tab === "cards" ? <>
      <label className="sandbox-v2-card-search">카드 검색 <input type="search" value={query} onChange={(event) => setQuery(event.target.value)} /></label>
      <div className="sandbox-v2-card-catalog" aria-label="카드 목록">
        {cards.map(({ definition }) => <article className="sandbox-v2-catalog-card" key={definition.kind}>
          <div><strong>{definition.name}</strong><small>마나 {definition.cost_per_target ? "대상당 1" : definition.cost}</small>
            <span>{definition.description}</span>
            {definition.expedition_only && <span className="sandbox-v2-unavailable">{definition.expedition_only}</span>}
          </div>
          <div className="sandbox-v2-card-buttons">
            <button type="button" disabled={!!definition.expedition_only} aria-label={`${definition.name} 손패 추가`} onClick={() => addToHand(definition.kind)}>손패 추가</button>
            <button type="button" disabled={!!definition.expedition_only} aria-label={`${definition.name} 덱 추가`} onClick={() => addToDeck(definition.kind)}>덱 추가</button>
          </div>
        </article>)}
        {!cards.length && <p className="sandbox-v2-empty">검색 결과가 없습니다.</p>}
      </div>
      <div className="sandbox-v2-deck-head"><h3>시험 덱 {deck.length}장</h3><button type="button" disabled={!deck.length} onClick={clearDeck}>덱 비우기</button></div>
      <div className="sandbox-v2-deck-list">
        {deck.map(({ id, definition }) => <div key={id}>{definition.name}<button type="button" aria-label={`${definition.name} 덱에서 제거`} onClick={() => removeFromDeck(id)}>제거</button></div>)}
      </div>
    </> : <div className="sandbox-v2-deck-list sandbox-v2-relic-list">
      {squad.relics.map((relic) => <label key={relic.id}><input type="checkbox" checked={relics.includes(relic.id)} onChange={(event) => setRelic(relic.id, event.target.checked)} />{relic.name}<small>{relic.description}</small></label>)}
    </div>}
  </aside>;
}

export function SandboxCardHand({ hand, selected, mana, drawCount, discardCount, exhaustedCount, drawCard, setMana, chooseCard }: {
  hand: Card[];
  selected: number | null;
  mana: number;
  drawCount: number;
  discardCount: number;
  exhaustedCount: number;
  drawCard: () => void;
  setMana: (amount: number) => void;
  chooseCard: (card: Card) => void;
}) {
  return <section className="sandbox-v2-hand" aria-label="손패">
    <div className="sandbox-v2-section-title"><h2>손패</h2><span>덱 {drawCount} · 묘지 {discardCount} · 소멸 {exhaustedCount}</span></div>
    <div className="sandbox-v2-hand-tools">
      <button type="button" disabled={!drawCount && !discardCount} onClick={drawCard}>카드 뽑기</button>
      <label>마나 <input type="number" min={0} max={0xffff_ffff} key={mana} defaultValue={mana} onBlur={(event) => {
        const input = event.currentTarget;
        if (input.value && input.validity.valid) setMana(input.valueAsNumber);
        else input.value = String(mana);
      }} /></label>
    </div>
    <div className="sandbox-v2-hand-list">
      {hand.map((card) => <button type="button" key={card.id} data-rarity={card.definition.rarity ?? "common"}
        className={`sandbox-v2-hand-card ${selected === card.id ? "selected" : ""}`} aria-pressed={selected === card.id}
        disabled={!!card.disabled_reason} aria-label={`${card.definition.name} 사용`} onClick={() => chooseCard(card)}>
        <CardFace card={card.definition} />
        {card.disabled_reason && <span className="sandbox-v2-unavailable">{card.disabled_reason}</span>}
      </button>)}
      {!hand.length && <p className="sandbox-v2-empty">손패 없음</p>}
    </div>
  </section>;
}
