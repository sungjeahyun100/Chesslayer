import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type PointerEvent } from "react";
import { createPortal } from "react-dom";
import type { Card, PileCard, Snapshot } from "../types";
import { CardFace } from "../CardFace";
import { useCardMotion } from "./useCardMotion";
import type { BoardDrag } from "../game/useBoardDrag";

type Movement = { sequence: number; before: Snapshot; next: Snapshot } | null;

interface FanMetrics {
  angles: number[];
  offsetsY: number[];
  overlapPx: number;
}

function computeFanLayout(count: number, handWidth: number, cardWidth: number): FanMetrics {
  if (count <= 0) return { angles: [], offsetsY: [], overlapPx: 0 };
  if (count === 1) return { angles: [0], offsetsY: [0], overlapPx: 0 };

  const center = (count - 1) / 2;
  const stepDeg = count <= 3 ? 6 : count <= 5 ? 5.2 : Math.min(4.6, 34 / (count - 1));
  const curveDrop = count <= 3 ? 4.5 : count <= 6 ? 3 : 1.7;

  const angles: number[] = [];
  const offsetsY: number[] = [];
  for (let i = 0; i < count; i += 1) {
    const offset = i - center;
    angles.push(Number((offset * stepDeg).toFixed(2)));
    offsetsY.push(Math.round(offset * offset * curveDrop));
  }

  const desiredOverlap = count <= 3 ? -6 : -14;
  const available = Math.max(cardWidth + 32, handWidth - 16);
  const fitOverlap = Math.floor((available - count * cardWidth) / (count - 1));
  const minExposed = count >= 8 ? 42 : 52;
  const overlapPx = Math.max(-(cardWidth - minExposed), Math.min(desiredOverlap, fitOverlap));

  return { angles, offsetsY, overlapPx };
}

export function CardHand({ state, movement, selectedCardId, selectedCount, disabled, onChoose, onDragStart, draggingCard }: {
  state: Snapshot; movement: Movement;
  selectedCardId?: number; selectedCount: number; disabled: boolean; onChoose: (card: Card) => void;
  onDragStart: (event: PointerEvent<HTMLElement>, card: Card) => void; draggingCard: BoardDrag["drag"];
}) {
  const root = useRef<HTMLElement>(null);
  const handRef = useRef<HTMLDivElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const [openPile, setOpenPile] = useState<"draw" | "discard" | null>(null);
  const [handWidth, setHandWidth] = useState(720);
  const [cardWidth, setCardWidth] = useState(144);
  const [visibleCounts, setVisibleCounts] = useState(() => ({ draw: state.draw_count,
    discard: state.discard_count, exhausted: state.exhausted_count }));

  useCardMotion(root, state, movement);

  useLayoutEffect(() => {
    const handEl = handRef.current;
    if (!handEl) return;
    const measure = () => {
      const nextHandW = handEl.clientWidth || 720;
      const sampleCard = handEl.querySelector<HTMLElement>(".playing-card");
      const nextCardW = sampleCard?.offsetWidth || (nextHandW <= 440 ? 108 : nextHandW <= 640 ? 124 : 144);
      setHandWidth((prev) => (Math.abs(prev - nextHandW) >= 2 ? nextHandW : prev));
      setCardWidth((prev) => (Math.abs(prev - nextCardW) >= 2 ? nextCardW : prev));
    };
    measure();
    if (typeof ResizeObserver === "undefined") {
      window.addEventListener("resize", measure);
      return () => window.removeEventListener("resize", measure);
    }
    const observer = new ResizeObserver(measure);
    observer.observe(handEl);
    return () => observer.disconnect();
  }, [state.hand.length]);

  useLayoutEffect(() => {
    const final = { draw: state.draw_count, discard: state.discard_count, exhausted: state.exhausted_count };
    if (!movement || movement.next !== state || (movement.before.time_stop?.frozen_owner === 0 && movement.next.time_stop?.frozen_owner === 0) || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setVisibleCounts(final);
      return;
    }
    const { before, next } = movement;
    const oldHand = new Set(before.hand.map((card) => card.id));
    const newHand = new Set(next.hand.map((card) => card.id));
    const entering = next.hand.filter((card) => !oldHand.has(card.id)).length;
    const leaving = before.hand.filter((card) => !newHand.has(card.id)).length;
    const reshuffled = before.discard_count > next.discard_count &&
      (before.draw_count === 0 || entering > before.draw_count);
    if (!entering && !leaving && before.draw_count === next.draw_count && before.discard_count === next.discard_count) {
      setVisibleCounts(final);
      return;
    }
    setVisibleCounts({ draw: before.phase === "combat" ? before.draw_count : next.draw_count + entering,
      discard: before.discard_count, exhausted: before.exhausted_count });
    const duration = Math.max(entering ? 480 + (entering - 1) * 90 + (reshuffled ? 340 : 0) : 0,
      leaving ? 420 + (leaving - 1) * 80 : 0,
      reshuffled ? 340 : 0);
    const timer = window.setTimeout(() => setVisibleCounts(final), duration);
    return () => window.clearTimeout(timer);
  }, [state, movement]);

  useEffect(() => {
    if (!openPile) return;
    const priorFocus = document.activeElement as HTMLElement | null;
    const priorOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    closeButton.current?.focus();
    const onKey = (event: KeyboardEvent) => { if (event.key === "Escape") setOpenPile(null); };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      document.body.style.overflow = priorOverflow;
      priorFocus?.focus();
    };
  }, [openPile]);

  const cards: PileCard[] = openPile === "draw" ? state.draw_pile : state.discard_pile;
  const cardDrag = draggingCard?.kind === "card" ? draggingCard : null;
  const fan = computeFanLayout(state.hand.length, handWidth, cardWidth);

  function cardStyle(card: Card, index: number): CSSProperties {
    const angle = fan.angles[index] ?? 0;
    const fanY = fan.offsetsY[index] ?? 0;
    const style: CSSProperties & Record<string, string | number> = {
      "--fan-rot": `${angle}deg`,
      "--fan-y": `${fanY}px`,
      "--fan-z": index + 1,
    };
    if (cardDrag && cardDrag.card.id === card.id && !cardDrag.returning && !card.definition.targeted) {
      const dx = cardDrag.x - cardDrag.originX;
      const dy = cardDrag.y - cardDrag.originY;
      const distance = Math.max(1, Math.hypot(dx, dy));
      const shift = Math.min(20, distance * 0.12);
      style.transform = `translate(${dx / distance * shift}px, ${dy / distance * shift - 12}px) rotate(${dx / distance * 2}deg) scale(1.03)`;
    }
    return style;
  }

  return <section className="hand-area" ref={root} data-time-stop={state.time_stop?.frozen_owner === 0 ? "active" : undefined}>
    <div className="card-management">
      <button
        className="card-pile draw-pile"
        data-pile="draw"
        data-empty={visibleCounts.draw === 0 || undefined}
        onClick={() => setOpenPile("draw")}
        aria-label={`덱 ${visibleCounts.draw}장, 목록 보기`}
      >
        <span className="pile-stack">
          <span className="pile-card-back" data-pile-anchor="draw" />
          <b className="pile-count-badge" data-testid="draw-count">{visibleCounts.draw}</b>
        </span>
        <span className="pile-caption">덱</span>
      </button>
      <div className="hand-dock">
        {state.time_stop?.frozen_owner === 0 && (
          <span className="time-stop-hand-note" data-testid="time-stop-hand-note">
            시간정지 · 드로우 정지 ({state.time_stop.remaining}수)
          </span>
        )}
        <div
          className="hand"
          ref={handRef}
          aria-label={`손패 ${state.hand.length}장`}
          style={{ "--fan-overlap": `${fan.overlapPx}px` } as CSSProperties}
        >
          {state.hand.length === 0 && <p className="empty-hand">손패 없음</p>}
          {state.hand.map((card, index) => (
            <button
              data-card-id={card.id}
              data-fan-angle={fan.angles[index] ?? 0}
              data-fan-y={fan.offsetsY[index] ?? 0}
              className={`playing-card ${selectedCardId === card.id ? "active-card" : ""} ${cardDrag?.card.id === card.id ? cardDrag.returning ? "drag-returning" : card.definition.targeted ? "drag-targeted" : "drag-untargeted" : ""}`}
              data-rarity={card.definition.rarity ?? "common"}
              data-unavailable={!!card.disabled_reason || undefined}
              style={cardStyle(card, index)}
              key={card.id}
              onClick={() => onChoose(card)}
              onPointerDown={(event) => onDragStart(event, card)}
              onDragStart={(event) => event.preventDefault()}
              draggable={false}
              disabled={disabled}
              aria-disabled={!!card.disabled_reason || disabled}
              title={card.disabled_reason || card.definition.description}
            >
              <CardFace card={card.definition} selectedCount={selectedCardId === card.id ? selectedCount : 0} />
              {card.disabled_reason && <span className="card-unavailable">{card.disabled_reason}</span>}
            </button>
          ))}
        </div>
      </div>
      <div className="discard-dock">
        <span className="exhaust-count" data-pile-anchor="exhausted" title={`소멸된 카드 ${visibleCounts.exhausted}장`}>
          소멸 <b>{visibleCounts.exhausted}</b>
        </span>
        <button
          className="card-pile discard-pile"
          data-pile="discard"
          data-empty={visibleCounts.discard === 0 || undefined}
          onClick={() => setOpenPile("discard")}
          aria-label={`묘지 ${visibleCounts.discard}장, 목록 보기`}
        >
          <span className="pile-stack">
            <span className="pile-card-back" data-pile-anchor="discard" />
            <b className="pile-count-badge">{visibleCounts.discard}</b>
          </span>
          <span className="pile-caption">묘지</span>
        </button>
      </div>
    </div>
    {openPile && createPortal(<div className="card-list-overlay" onMouseDown={(event) => {
      if (event.target === event.currentTarget) setOpenPile(null);
    }}><div className="card-list-dialog" role="dialog" aria-modal="true" aria-label={openPile === "draw" ? "덱 카드 목록" : "묘지 카드 목록"}>
      <header><h2>{openPile === "draw" ? "덱" : "묘지"} <span>{cards.length}</span></h2>
        <button ref={closeButton} onClick={() => setOpenPile(null)} aria-label="카드 목록 닫기">닫기 ×</button></header>
      <div className="card-list-grid">{cards.map((card) => <article className="playing-card" data-rarity={card.definition.rarity ?? "common"} key={card.id}>
        <CardFace card={card.definition} /></article>)}
        {cards.length === 0 && <p className="empty-hand">카드 없음</p>}</div>
    </div></div>, document.body)}
  </section>;
}
