import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { Relic, RelicVisualState } from "../types";
import { RelicIcon } from "../ContentArt";
import { rarityNames } from "../rarity";

const visualStateLabels: Record<RelicVisualState, string> = {
  active: "활성",
  inactive: "비활성",
  passive: "패시브",
};

const POPOVER_MARGIN = 12;
const POPOVER_GAP = 12;

export function RelicList({
  relics,
  onActivate,
  armedRelicId = null,
}: {
  relics: Relic[];
  onActivate?: (relicId: string) => void;
  armedRelicId?: string | null;
}) {
  const [openId, setOpenId] = useState<string | null>(null);
  const [position, setPosition] = useState<{ left: number; top: number } | null>(null);
  const gridRef = useRef<HTMLDivElement | null>(null);
  const buttonRefs = useRef<Map<string, HTMLButtonElement>>(new Map());
  const popoverRef = useRef<HTMLDivElement | null>(null);

  const openRelic = openId ? relics.find((r) => r.id === openId) ?? null : null;

  useEffect(() => {
    if (openId && !openRelic) {
      setOpenId(null);
      setPosition(null);
    }
  }, [openId, openRelic]);

  useLayoutEffect(() => {
    if (!openRelic || !openId) {
      setPosition(null);
      return;
    }

    const updatePosition = () => {
      const grid = gridRef.current;
      const trigger = buttonRefs.current.get(openId);
      const popover = popoverRef.current;
      if (!grid || !trigger || !popover) return;
      const gridRect = grid.getBoundingClientRect();
      const triggerRect = trigger.getBoundingClientRect();
      const popRect = popover.getBoundingClientRect();
      const vw = window.innerWidth;
      const vh = window.innerHeight;

      let left: number;
      let top: number;

      if (gridRect.right + POPOVER_GAP + popRect.width <= vw - POPOVER_MARGIN) {
        // Place to the right of the entire relic grid so sibling buttons stay clickable.
        left = gridRect.right + POPOVER_GAP;
        top = Math.max(POPOVER_MARGIN, Math.min(triggerRect.top, vh - popRect.height - POPOVER_MARGIN));
      } else {
        // Narrow viewport: place below or above the entire relic grid.
        left = Math.max(POPOVER_MARGIN, Math.min(triggerRect.left, vw - popRect.width - POPOVER_MARGIN));
        const belowTop = gridRect.bottom + 10;
        if (belowTop + popRect.height <= vh - POPOVER_MARGIN) {
          top = belowTop;
        } else {
          top = Math.max(POPOVER_MARGIN, gridRect.top - popRect.height - 10);
        }
      }

      setPosition({ left, top });
    };

    updatePosition();
    window.addEventListener("resize", updatePosition);
    window.addEventListener("scroll", updatePosition, true);
    return () => {
      window.removeEventListener("resize", updatePosition);
      window.removeEventListener("scroll", updatePosition, true);
    };
  }, [openId, openRelic]);

  useEffect(() => {
    if (!openId) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpenId(null);
        setPosition(null);
      }
    };

    const handlePointerDown = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (!target) return;
      if (popoverRef.current?.contains(target)) return;
      const trigger = (target as HTMLElement).closest?.(".battle-relic-btn");
      if (trigger && event.button === 2) return;
      setOpenId(null);
      setPosition(null);
    };

    window.addEventListener("keydown", handleKeyDown);
    document.addEventListener("pointerdown", handlePointerDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      document.removeEventListener("pointerdown", handlePointerDown);
    };
  }, [openId]);

  if (relics.length === 0) return null;

  const openState: RelicVisualState = openRelic?.visual_state ?? "passive";

  return (
    <>
      <div ref={gridRef} className="battle-relic-grid" role="group" aria-label="보유 유물">
        {relics.map((r) => {
          const visualState: RelicVisualState = r.visual_state ?? "passive";
          const stateLabel = visualStateLabels[visualState];
          const isOpen = openId === r.id;
          return (
            <button
              key={r.id}
              ref={(el) => {
                if (el) buttonRefs.current.set(r.id, el);
                else buttonRefs.current.delete(r.id);
              }}
              type="button"
              className="battle-relic-btn"
              data-relic-id={r.id}
              data-visual-state={visualState}
              data-rarity={r.rarity ?? "common"}
              data-open={isOpen || undefined}
              data-armed={armedRelicId === r.id || undefined}
              aria-label={`${r.name} (${stateLabel})`}
              aria-expanded={isOpen}
              onClick={() => {
                setOpenId(null);
                setPosition(null);
                onActivate?.(r.id);
              }}
              onContextMenu={(event) => {
                event.preventDefault();
                event.stopPropagation();
                if (openId === r.id) {
                  setOpenId(null);
                  setPosition(null);
                } else {
                  setOpenId(r.id);
                }
              }}
            >
              <RelicIcon id={r.id} name={r.name} className="battle-relic-icon" />
            </button>
          );
        })}
      </div>
      {openRelic && createPortal(
        <div
          ref={popoverRef}
          className="battle-relic-popover"
          role="dialog"
          aria-label={`${openRelic.name} 상세 정보`}
          data-relic-id={openRelic.id}
          data-visual-state={openState}
          data-rarity={openRelic.rarity ?? "common"}
          style={
            position
              ? { left: `${position.left}px`, top: `${position.top}px`, visibility: "visible" }
              : { left: "0px", top: "0px", visibility: "hidden" }
          }
        >
          <div className="battle-relic-popover-head">
            <strong className="battle-relic-popover-title">{openRelic.name}</strong>
            <span className="battle-relic-popover-rarity">
              {rarityNames[openRelic.rarity ?? "common"]}
            </span>
            <span className="battle-relic-popover-state" data-visual-state={openState}>
              {visualStateLabels[openState]}
            </span>
          </div>
          {openRelic.status && (
            <small className="battle-relic-popover-status" role="status">
              {openRelic.status}
            </small>
          )}
          <p className="battle-relic-popover-desc">{openRelic.description}</p>
        </div>,
        document.body,
      )}
    </>
  );
}
