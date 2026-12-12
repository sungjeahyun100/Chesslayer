import { useState } from "react";
import { CardFace } from "./CardFace";
import { ItemIcon, RelicIcon } from "./ContentArt";
import { PieceImage } from "./PieceImage";
import { cellSquareName } from "./board/boardCoords";
import type { Command, ShopOffer, Snapshot } from "./types";

type ShopProps = { state: Snapshot; send: (command: Command) => void };

export function LocationPanel({ state, send }: ShopProps) {
  if (state.phase !== "shop") return null;
  return state.shop_roster
    ? <RosterShopPanel state={state} send={send} roster={state.shop_roster} />
    : <CardShopPanel state={state} send={send} />;
}

function RosterShopPanel({ state, send, roster }: ShopProps & { roster: NonNullable<Snapshot["shop_roster"]> }) {
  const [burnOpen, setBurnOpen] = useState(false);
  const [selectedId, setSelectedId] = useState<number>();
  const selected = roster.incineration.find((piece) => piece.id === selectedId);
  const offers = state.shop_products ?? [];
  const pieces = offers.filter((offer) => offer.product.type === "piece");
  const supplies = offers.filter((offer) => offer.product.type !== "piece");
  const rerollCost = state.shop_reroll_cost;
  const eventShop = state.event?.kind === "hero_shop" ? state.event : null;

  return <div className={eventShop ? "roster-shop-panel is-event-shop" : "roster-shop-panel"}>
    {eventShop ? (
      <header className="event-shop-banner">
        <span className="event-shop-pill">이벤트 상점</span>
        <h2>{eventShop.title}</h2>
        <p>{eventShop.description}</p>
      </header>
    ) : (
      <h2>원정 상점</h2>
    )}
    <p className="shop-balance">보유 금화 <strong>{state.gold}G</strong></p>
    <div className="shop-tabs" role="group" aria-label="상점 기능">
      <button className={!burnOpen ? "active" : ""} aria-pressed={!burnOpen}
        onClick={() => setBurnOpen(false)}>상품 진열대</button>
      <button className={burnOpen ? "active" : ""} aria-pressed={burnOpen}
        onClick={() => setBurnOpen(true)}>기물 소각</button>
    </div>
    {burnOpen ? <div className="shop-burn">
      <p className="muted">선택한 기물을 영구적으로 제거하고 금화를 환급받습니다.</p>
      <div className="shop-burn-layout">
        <div className="shop-burn-list" role="group" aria-label="소각할 기물 선택">
          {roster.incineration.map((piece) => <button key={piece.id} type="button"
            className={selectedId === piece.id ? "selected" : ""} aria-pressed={selectedId === piece.id}
            onClick={() => setSelectedId(piece.id)}>
            <span>{piece.name} · {cellSquareName(piece.origin)}{piece.alive ? "" : " · 전사"}</span>
            <small>+{piece.refund}G</small>
          </button>)}
          {roster.incineration.length === 0 && <p className="muted">소각할 기물이 없습니다.</p>}
        </div>
        <div className="shop-burn-detail">
          {selected ? <>
            <PieceImage pieceKey={selected.image} className="shop-art" />
            <strong>{selected.name}</strong>
            <p>소각 환급 <strong>+{selected.refund}G</strong></p>
            <button className="primary" onClick={() => send({ type: "shop_incinerate", id: selected.id })}>
              이 기물 소각하기
            </button>
          </> : <p className="muted">소각할 기물을 선택하세요.</p>}
        </div>
      </div>
    </div> : <div className="shop-shelves">
      {pieces.length > 0 && <section aria-label="기물 진열대">
        <h3>기물 진열대</h3>
        <p className="muted">{roster.has_free_slot
          ? "구매한 기물은 아군 진형의 첫 빈 칸에 배치됩니다."
          : "아군 진형에 빈 칸이 없습니다."}</p>
        <div className="shop-stock-grid">{pieces.map((offer) =>
          <StockOffer key={offer.index} offer={offer} gold={state.gold} hasSpace={roster.has_free_slot} send={send} />)}</div>
      </section>}
      {supplies.length > 0 && <section aria-label="강화석 및 소모품">
        <h3>강화석 및 소모품</h3>
        <div className="shop-stock-grid">{supplies.map((offer) =>
          <StockOffer key={offer.index} offer={offer} gold={state.gold} hasSpace={true} send={send} />)}</div>
      </section>}
      {offers.length === 0 && <p className="muted">진열된 상품이 없습니다.</p>}
      {rerollCost !== undefined && <button type="button" className="shop-reroll" disabled={state.gold < rerollCost}
        onClick={() => send({ type: "shop_reroll" })}>진열대 새로고침 · {rerollCost}G</button>}
    </div>}
    <button className="primary large" onClick={() => send({ type: "shop_leave" })}>맵으로 돌아가기 →</button>
  </div>;
}

function StockOffer({ offer, gold, hasSpace, send }: {
  offer: ShopOffer; gold: number; hasSpace: boolean; send: ShopProps["send"];
}) {
  const { product } = offer;
  const unavailable = offer.purchased ? "구매 완료" : !hasSpace ? "배치할 빈 칸 없음" : gold < offer.price ? "금화 부족" : null;
  return <article className="shop-stock">
    {offer.image && (product.type === "item"
      ? <ItemIcon image={offer.image} />
      : <PieceImage pieceKey={offer.image} className="shop-art" />)}
    {product.type === "relic" && <RelicIcon id={product.relic} name={offer.name} className="shop-art" />}
    <div><strong>{offer.name}</strong>
      {offer.upgrade_level !== null && <small> · {offer.upgrade_level}강</small>}
      {product.type === "item" && product.quantity > 1 && <small> · {product.quantity}개</small>}
      <p>{offer.description}</p>
    </div>
    <button type="button" disabled={unavailable !== null}
      aria-label={`${offer.name} ${unavailable ?? "구매"} · ${offer.price}G`}
      onClick={() => send({ type: "shop_buy", index: offer.index })}>
      {offer.price}G · {unavailable ?? "구매"}
    </button>
  </article>;
}

function CardShopPanel({ state, send }: ShopProps) {
  const [burnOpen, setBurnOpen] = useState(false);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const selected = state.deck.find((card) => card.id === selectedId);
  return <>
    <p className="eyebrow">SUPPLIES FOR THE ROAD</p><h2>원정 상점</h2>
    <div className="shop-tabs" role="group" aria-label="상점 기능">
      <button className={!burnOpen ? "active" : ""} onClick={() => setBurnOpen(false)} aria-pressed={!burnOpen}>전술 카드 · 20금화</button>
      <button className={burnOpen ? "active" : ""} onClick={() => setBurnOpen(true)} aria-pressed={burnOpen}>카드 소각 · {state.burn_cost}금화</button>
    </div>
    {burnOpen ? <div className="shop-burn">
      <p className="muted">현재 덱에서 카드 한 장을 영구적으로 제거합니다. 다음 소각 비용은 100금화 증가합니다.</p>
      <div className="shop-burn-layout">
        <div className="shop-burn-list" role="group" aria-label="소각할 카드 선택">
          {state.deck.map((card) => <button key={card.id} className={selectedId === card.id ? "selected" : ""}
            onClick={() => setSelectedId(card.id)} aria-pressed={selectedId === card.id}>
            <span>{card.definition.name}</span><small>#{card.id}</small>
          </button>)}
          {state.deck.length === 0 && <p className="muted">소각할 카드가 없습니다.</p>}
        </div>
        <div className="shop-burn-detail">
          {selected ? <>
            <article className="playing-card" data-card-kind={selected.definition.kind} data-rarity={selected.definition.rarity ?? "common"}><CardFace card={selected.definition} /></article>
            <p>소각 비용 <strong>{state.burn_cost}금화</strong></p>
            <button className="primary" disabled={state.gold < state.burn_cost}
              onClick={() => send({ type: "shop_burn", id: selected.id })}>
              {state.gold < state.burn_cost ? "금화가 부족합니다" : "이 카드 소각하기"}
            </button>
          </> : <p className="muted">소각할 카드를 선택하세요.</p>}
        </div>
      </div>
    </div> : <div className="shop-cards">{state.shop_offers.map((card, index) => {
      const bought = state.shop_bought.includes(index);
      return <button className="playing-card" data-rarity={card.rarity ?? "common"} key={index} disabled={bought || state.gold < 20}
        onClick={() => send({ type: "shop_buy", index })} title={bought ? "이미 구매했습니다." : state.gold < 20 ? "금화가 부족합니다." : `${card.name} 구매 · 20금화`}>
        <CardFace card={card} /><span className="reward-select">{bought ? "구매 완료 ✓" : "20금화 · 구매"}</span>
      </button>;
    })}</div>}
    <button className="primary large" onClick={() => send({ type: "shop_leave" })}>맵으로 돌아가기 →</button>
  </>;
}
