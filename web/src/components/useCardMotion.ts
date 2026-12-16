import { useEffect, useLayoutEffect, useRef, type RefObject } from "react";
import type { Snapshot } from "../types";

type Movement = { sequence: number; before: Snapshot; next: Snapshot } | null;
type CardPosition = { rect: DOMRect; face: HTMLElement; angle: number; fanY: number };
type Pile = "draw" | "discard" | "exhausted";

function pileOf(state: Snapshot, id: number): Pile | null {
  if (state.draw_pile.some((card) => card.id === id)) return "draw";
  if (state.discard_pile.some((card) => card.id === id)) return "discard";
  if (state.exhausted_pile.some((card) => card.id === id)) return "exhausted";
  return null;
}

function unrotatedBox(element: HTMLElement): DOMRect {
  const box = element.getBoundingClientRect();
  const width = element.offsetWidth || box.width;
  const height = element.offsetHeight || box.height;
  const cx = box.left + box.width / 2;
  const cy = box.top + box.height / 2;
  return new DOMRect(cx - width / 2, cy - height / 2, width, height);
}

function rects(root: HTMLElement): Map<number, CardPosition> {
  return new Map([...root.querySelectorAll<HTMLElement>(".hand [data-card-id]")].map((element) => {
    const face = element.cloneNode(true) as HTMLElement;
    face.style.visibility = "visible";
    face.style.transform = "none";
    face.style.margin = "0";
    const angle = Number(element.dataset.fanAngle ?? "0") || 0;
    const fanY = Number(element.dataset.fanY ?? "0") || 0;
    return [Number(element.dataset.cardId), { rect: unrotatedBox(element), face, angle, fanY }];
  }));
}

export function useCardMotion(root: RefObject<HTMLElement | null>, state: Snapshot, movement: Movement) {
  const previous = useRef<Map<number, CardPosition>>(new Map());
  const seen = useRef<number | null>(null);
  const running = useRef(new Set<() => void>());
  useEffect(() => () => {
    [...running.current].forEach((cancel) => cancel());
    seen.current = null;
  }, []);

  useLayoutEffect(() => {
    const area = root.current;
    if (!area) return;
    const current = rects(area);
    const beforePositions = previous.current;
    previous.current = current;
    if (!movement || movement.sequence === seen.current || movement.next !== state) return;
    seen.current = movement.sequence;
    const { before, next } = movement;
    if (next.phase !== "combat" || (before.time_stop?.frozen_owner === 0 && next.time_stop?.frozen_owner === 0) || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const oldHand = new Set(before.hand.map((card) => card.id));
    const newHand = new Set(next.hand.map((card) => card.id));
    const entering = next.hand.filter((card) => !oldHand.has(card.id));
    const leaving = before.hand.filter((card) => !newHand.has(card.id));
    const reshuffled = before.discard_count > next.discard_count &&
      (before.draw_count === 0 || entering.length > before.draw_count);
    if (!entering.length && !leaving.length && !reshuffled) return;

    const layer = document.createElement("div");
    layer.className = "card-motion-layer";
    layer.setAttribute("aria-hidden", "true");
    document.body.append(layer);
    const animations: Animation[] = [];
    const restores: (() => void)[] = [];
    const reroutes: (() => void)[] = [];
    let stopped = false;
    let active = 0;
    let cleanup = () => {};
    const anchor = (pile: Pile) => area.querySelector<HTMLElement>(`[data-pile-anchor="${pile}"]`);
    const finish = (ghost: HTMLElement, reveal?: HTMLElement) => {
      if (!ghost.isConnected) return;
      ghost.remove();
      if (reveal) reveal.style.visibility = "";
      active--;
      if (active === 0) cleanup();
    };
    const fly = (face: HTMLElement, from: DOMRect, target: () => { rect: DOMRect; angle: number } | undefined,
      options: { delay?: number; duration?: number; draw?: boolean; appear?: boolean; reveal?: HTMLElement; vanish?: boolean; fromAngle?: number } = {}) => {
      const ghost = document.createElement("div");
      ghost.className = "card-flight";
      ghost.style.left = `${from.left}px`;
      ghost.style.top = `${from.top}px`;
      ghost.style.width = `${from.width}px`;
      ghost.style.height = `${from.height}px`;
      if (options.draw) {
        const inner = document.createElement("div");
        inner.className = "card-flight-inner";
        face.classList.add("card-flight-front");
        const back = document.createElement("div");
        back.className = "card-flight-back";
        inner.append(face, back);
        ghost.append(inner);
        const flip = inner.animate([{ transform: "rotateY(180deg)" }, { transform: "rotateY(180deg)", offset: .35 },
          { transform: "rotateY(0deg)" }], { duration: options.duration ?? 480, delay: options.delay ?? 0, easing: "ease-in-out", fill: "both" });
        animations.push(flip);
      } else ghost.append(face);
      layer.append(ghost);
      active++;
      const start = performance.now();
      let animation: Animation | null = null;
      const fromAngle = options.fromAngle ?? 0;
      const route = () => {
        if (stopped || !ghost.isConnected) return;
        const resolved = target();
        if (!resolved) { finish(ghost, options.reveal); return; }
        const { rect: destination, angle: toAngle } = resolved;
        const cRect = ghost.getBoundingClientRect();
        const curW = parseFloat(ghost.style.width) || cRect.width;
        const curH = parseFloat(ghost.style.height) || cRect.height;
        const curLeft = cRect.left + cRect.width / 2 - curW / 2;
        const curTop = cRect.top + cRect.height / 2 - curH / 2;
        animation?.cancel();
        ghost.style.left = `${curLeft}px`;
        ghost.style.top = `${curTop}px`;
        ghost.style.width = `${curW}px`;
        ghost.style.height = `${curH}px`;
        const elapsed = performance.now() - start;
        const remaining = Math.max(80, (options.duration ?? 430) - Math.max(0, elapsed - (options.delay ?? 0)));
        const dx = destination.left - curLeft;
        const dy = destination.top - curTop;
        const sx = destination.width / Math.max(1, curW);
        const sy = destination.height / Math.max(1, curH);
        const midAngle = fromAngle + (toAngle - fromAngle) * 0.35;
        animation = ghost.animate([
          { transform: options.appear
              ? `translate(0, 0) rotate(${fromAngle}deg) scale(.6)`
              : `translate(0, 0) rotate(${fromAngle}deg) scale(1)`,
            opacity: options.appear ? 0 : 1, offset: 0 },
          { transform: `translate(${dx * .26}px, ${dy * .18 - (options.draw ? 18 : 24)}px) rotate(${midAngle}deg) scale(${1 + (sx - 1) * .26}, ${1 + (sy - 1) * .26})`, opacity: 1, offset: .25 },
          { transform: `translate(${dx}px, ${dy}px) rotate(${toAngle}deg) scale(${sx}, ${sy})`, opacity: options.vanish ? 0 : 1, offset: 1 },
        ], { duration: remaining, delay: Math.max(0, (options.delay ?? 0) - elapsed), easing: "cubic-bezier(.2,.7,.24,1)", fill: "forwards" });
        animations.push(animation);
        animation.onfinish = () => finish(ghost, options.reveal);
      };
      route();
      reroutes.push(route);
      if (options.reveal) {
        options.reveal.style.visibility = "hidden";
        restores.push(() => { options.reveal!.style.visibility = ""; });
      }
    };

    // The real hand has already committed its new layout. FLIP the survivors into place.
    for (const [id, position] of current) {
      const old = beforePositions.get(id);
      const node = area.querySelector<HTMLElement>(`.hand [data-card-id="${id}"]`);
      if (!old || !node || entering.some((card) => card.id === id)) continue;
      const dx = old.rect.left - position.rect.left;
      const dy = old.rect.top - position.rect.top + position.fanY;
      if (Math.abs(old.rect.left - position.rect.left) + Math.abs(old.rect.top - position.rect.top) < 2 && Math.abs(old.angle - position.angle) < 0.5) continue;
      animations.push(node.animate([
        { transform: `translate(${dx}px, ${dy}px) rotate(${old.angle}deg)` },
        { transform: `translate(0px, ${position.fanY}px) rotate(${position.angle}deg)` },
      ], { duration: 300, easing: "cubic-bezier(.2,.7,.24,1)" }));
    }

    if (reshuffled) {
      const from = anchor("discard")?.getBoundingClientRect();
      if (from) {
        const back = document.createElement("div");
        back.className = "card-flight-back pile-transfer-back";
        fly(back, from, () => {
          const rect = anchor("draw")?.getBoundingClientRect();
          return rect ? { rect, angle: 0 } : undefined;
        }, { duration: 340 });
      }
    }

    entering.forEach((card, index) => {
      const destination = area.querySelector<HTMLElement>(`.hand [data-card-id="${card.id}"]`);
      if (!destination) return;
      const sourcePile = before.phase !== "combat" || (reshuffled && pileOf(before, card.id) === "discard")
        ? "draw" : pileOf(before, card.id);
      const source = sourcePile ? anchor(sourcePile)?.getBoundingClientRect() : unrotatedBox(destination);
      if (!source) return;
      const face = destination.cloneNode(true) as HTMLElement;
      face.style.visibility = "visible";
      face.style.transform = "none";
      face.style.margin = "0";
      fly(face, source, () => ({
        rect: unrotatedBox(destination),
        angle: Number(destination.dataset.fanAngle ?? "0") || 0,
      }), {
        delay: index * 90 + (reshuffled && pileOf(before, card.id) === "discard" ? 340 : 0),
        duration: 480, draw: !!sourcePile, appear: !sourcePile, reveal: destination,
      });
    });
    leaving.forEach((card, index) => {
      const old = beforePositions.get(card.id);
      if (!old) return;
      const destinationPile = pileOf(next, card.id);
      fly(old.face, old.rect, () => {
        const rect = destinationPile ? anchor(destinationPile)?.getBoundingClientRect() : old.rect;
        return rect ? { rect, angle: 0 } : undefined;
      }, { delay: index * 80, duration: 420, vanish: !destinationPile, fromAngle: old.angle });
    });

    const onGeometry = () => reroutes.forEach((route) => route());
    window.addEventListener("resize", onGeometry);
    window.addEventListener("scroll", onGeometry, true);
    cleanup = () => {
      if (stopped) return;
      stopped = true;
      window.removeEventListener("resize", onGeometry);
      window.removeEventListener("scroll", onGeometry, true);
      animations.forEach((animation) => animation.cancel());
      restores.forEach((restore) => restore());
      layer.remove();
      running.current.delete(cleanup);
    };
    running.current.add(cleanup);
    if (active === 0) window.setTimeout(cleanup, 320);
  });
}
