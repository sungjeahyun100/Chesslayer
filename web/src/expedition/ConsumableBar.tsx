import { useEffect, useRef, useState } from "react";
import { ItemIcon } from "../ContentArt";
import { PieceImage } from "../PieceImage";
import type { Command, Snapshot } from "../types";
import {
  getGrowthView,
  growthCommand,
  ALL_STONE_IDS,
  ITEM_FALLBACK_NAMES,
  ITEM_IDS,
} from "./expeditionView";

const {
  imperfectEvolution,
  perfectEvolution,
  philosophers,
  imperfectExtraction,
  extraction,
} = ITEM_IDS;

type ToolKind = typeof philosophers | typeof imperfectExtraction | typeof extraction;

function isToolItem(id: string): id is ToolKind {
  return id === philosophers || id === imperfectExtraction || id === extraction;
}

export function ConsumableBar({
  state,
  send,
  activePieceId,
  busy = false,
  variant = "hub",
}: {
  state: Snapshot;
  send: (command: Command) => boolean;
  activePieceId?: number;
  busy?: boolean;
  variant?: "hub" | "upgrade";
}) {
  const growth = getGrowthView(state);
  const [openTool, setOpenTool] = useState<ToolKind | null>(null);
  const [extractPieceId, setExtractPieceId] = useState<number | undefined>(activePieceId);
  const [toast, setToast] = useState<{ text: string; key: number } | null>(null);
  const [poppedIds, setPoppedIds] = useState<ReadonlySet<string>>(new Set());
  const barRef = useRef<HTMLDivElement>(null);

  const quantity = (id: string) => state.inventory.find((item) => item.id === id)?.quantity ?? 0;
  const held = (id: string) => state.inventory.find((item) => item.id === id);
  const itemName = (id: string) => held(id)?.name ?? ITEM_FALLBACK_NAMES[id] ?? id;

  const stoneCountsKey = ALL_STONE_IDS.map((id) => `${id}:${quantity(id)}`).join("|");
  const prevCountsRef = useRef<Record<string, number>>(
    Object.fromEntries(ALL_STONE_IDS.map((id) => [id, quantity(id)])),
  );

  useEffect(() => {
    const changed = new Set<string>();
    const next: Record<string, number> = {};
    for (const id of ALL_STONE_IDS) {
      const q = quantity(id);
      next[id] = q;
      if (prevCountsRef.current[id] !== q) changed.add(id);
    }
    prevCountsRef.current = next;
    if (changed.size === 0) return;
    setPoppedIds(changed);
    const timer = window.setTimeout(() => setPoppedIds(new Set()), 260);
    return () => window.clearTimeout(timer);
    // stoneCountsKey captures all 5 quantities deterministically.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [stoneCountsKey]);

  useEffect(() => {
    if (activePieceId !== undefined) {
      setExtractPieceId(activePieceId);
    }
  }, [activePieceId]);

  useEffect(() => {
    if (!toast) return;
    const timer = window.setTimeout(() => setToast(null), 2600);
    return () => window.clearTimeout(timer);
  }, [toast]);

  useEffect(() => {
    if (!openTool) return;
    const onPointerDown = (event: PointerEvent) => {
      if (barRef.current && !barRef.current.contains(event.target as Node)) {
        setOpenTool(null);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        setOpenTool(null);
      }
    };
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKeyDown, true);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown, true);
    };
  }, [openTool]);

  if (!growth) return null;

  const canUseStones = (state.phase === "rest" || state.event?.service === "enhance") && !busy;
  const alive = state.rest_options.filter((p) => !p.dead);
  const extractions = growth.extractions;
  const selectedExtraction =
    extractions.find((entry) => entry.piece_id === extractPieceId)
    ?? (activePieceId !== undefined
      ? extractions.find((entry) => entry.piece_id === activePieceId)
      : undefined)
    ?? extractions[0];
  const selectedExtractPiece = selectedExtraction
    ? alive.find((piece) => piece.id === selectedExtraction.piece_id)
    : undefined;

  const canConvert = canUseStones && Boolean(held(philosophers)?.usable);
  const canExtract = (toolId: typeof imperfectExtraction | typeof extraction) => Boolean(
    canUseStones
    && selectedExtraction
    && held(toolId)?.targets.some((t) => t.type === "piece" && t.id === selectedExtraction.piece_id),
  );

  function handleConvert() {
    if (!canConvert) return;
    if (send(growthCommand(state, { type: "use_item", id: philosophers, target: { type: "none" } }))) {
      setToast({
        text: `${itemName(perfectEvolution)} ${growth!.conversion_output}개 변환 완료`,
        key: Date.now(),
      });
      setOpenTool(null);
    }
  }

  function handleExtract(toolId: typeof imperfectExtraction | typeof extraction) {
    if (!selectedExtraction || !canExtract(toolId)) return;
    if (
      send(growthCommand(state, {
        type: "use_item",
        id: toolId,
        target: { type: "piece", id: selectedExtraction.piece_id },
      }))
    ) {
      const refundCount =
        toolId === imperfectExtraction
          ? selectedExtraction.imperfect
          : selectedExtraction.perfect;
      const refundName =
        toolId === imperfectExtraction
          ? itemName(imperfectEvolution)
          : itemName(perfectEvolution);
      setToast({
        text: `경험 추출 완료 · ${refundName} ${refundCount}개 획득`,
        key: Date.now(),
      });
      setOpenTool(null);
    }
  }

  return (
    <div
      ref={barRef}
      className={`expedition-consumable-bar is-${variant}`}
      role="region"
      aria-label="보유 강화석 및 소모품"
    >
      <div className="expedition-consumable-chips">
        {ALL_STONE_IDS.map((id) => {
          const count = quantity(id);
          const tool = isToolItem(id);
          const isOpen = openTool === id;
          const desc = held(id)?.description ?? itemName(id);
          const chipBody = (
            <>
              <ItemIcon image={id} />
              <span className="expedition-consumable-name">{itemName(id)}</span>
              <strong className="expedition-consumable-qty">{count}</strong>
              {tool && <span className="expedition-consumable-caret" aria-hidden="true">{isOpen ? "▴" : "▾"}</span>}
            </>
          );

          if (tool) {
            return (
              <div key={id} className="expedition-consumable-slot">
                <button
                  type="button"
                  className={[
                    "expedition-consumable-chip",
                    "is-interactive",
                    count === 0 ? "is-empty" : "",
                    poppedIds.has(id) ? "is-popping" : "",
                    isOpen ? "is-open" : "",
                  ]
                    .filter(Boolean)
                    .join(" ")}
                  data-item-id={id}
                  aria-expanded={isOpen}
                  aria-haspopup="dialog"
                  title={`${desc} (클릭하여 사용)`}
                  disabled={busy}
                  onClick={() => setOpenTool((cur) => (cur === id ? null : id))}
                >
                  {chipBody}
                </button>

                {isOpen && id === philosophers && (
                  <div
                    className="expedition-consumable-popover"
                    role="dialog"
                    aria-label={`${itemName(philosophers)} 변환`}
                  >
                    <div className="expedition-consumable-pop-head">
                      <ItemIcon image={philosophers} />
                      <div>
                        <strong>{itemName(philosophers)}</strong>
                        <p>
                          {itemName(imperfectEvolution)} {growth.conversion_cost}개 + {itemName(philosophers)} 1개
                          {" → "}
                          {itemName(perfectEvolution)} {growth.conversion_output}개
                        </p>
                      </div>
                    </div>
                    <div className="expedition-consumable-pop-meta">
                      <span>
                        보유: {itemName(imperfectEvolution)} {quantity(imperfectEvolution)}개 ·{" "}
                        {itemName(philosophers)} {quantity(philosophers)}개
                      </span>
                    </div>
                    <div className="expedition-consumable-pop-actions">
                      <button
                        type="button"
                        className="primary"
                        disabled={!canConvert}
                        onClick={handleConvert}
                      >
                        {canConvert
                          ? `${itemName(perfectEvolution)} ${growth.conversion_output}개로 변환`
                          : "재료 부족"}
                      </button>
                      <button type="button" className="text-button" onClick={() => setOpenTool(null)}>
                        닫기
                      </button>
                    </div>
                  </div>
                )}

                {isOpen && (id === imperfectExtraction || id === extraction) && (
                  <div
                    className="expedition-consumable-popover is-extraction"
                    role="dialog"
                    aria-label={`${itemName(id)} 사용`}
                  >
                    <div className="expedition-consumable-pop-head">
                      <ItemIcon image={id} />
                      <div>
                        <strong>{itemName(id)}</strong>
                        <p>{desc}</p>
                      </div>
                    </div>

                    {extractions.length > 0 && selectedExtraction && selectedExtractPiece ? (
                      <>
                        <div className="expedition-extract-list" role="group" aria-label="추출 대상 기물">
                          {extractions.map((entry) => {
                            const piece = alive.find((p) => p.id === entry.piece_id);
                            if (!piece) return null;
                            const active = entry.piece_id === selectedExtraction.piece_id;
                            const refund = id === imperfectExtraction ? entry.imperfect : entry.perfect;
                            return (
                              <button
                                key={entry.piece_id}
                                type="button"
                                className={`expedition-extract-option ${active ? "is-selected" : ""}`}
                                aria-pressed={active}
                                onClick={() => setExtractPieceId(entry.piece_id)}
                              >
                                <PieceImage pieceKey={piece.key} owner={0} name={piece.name} />
                                <div>
                                  <strong>{piece.name} ({piece.square})</strong>
                                  <small>
                                    → {entry.root_name} ·{" "}
                                    {id === imperfectExtraction
                                      ? `${itemName(imperfectEvolution)} ${refund}개`
                                      : `${itemName(perfectEvolution)} ${refund}개`}
                                  </small>
                                </div>
                              </button>
                            );
                          })}
                        </div>
                        <div className="expedition-consumable-pop-actions">
                          <button
                            type="button"
                            className="primary"
                            disabled={!canExtract(id)}
                            onClick={() => handleExtract(id)}
                          >
                            {canExtract(id)
                              ? `${selectedExtractPiece.name} 경험 추출`
                              : quantity(id) === 0
                                ? `${itemName(id)} 부족`
                                : "추출 불가"}
                          </button>
                          <button type="button" className="text-button" onClick={() => setOpenTool(null)}>
                            닫기
                          </button>
                        </div>
                      </>
                    ) : (
                      <div className="expedition-consumable-pop-empty">
                        <p>강화를 진행한 생존 기물이 없어 추출할 수 없습니다.</p>
                        <button type="button" className="text-button" onClick={() => setOpenTool(null)}>
                          닫기
                        </button>
                      </div>
                    )}
                  </div>
                )}
              </div>
            );
          }

          return (
            <div
              key={id}
              className={[
                "expedition-consumable-chip",
                count === 0 ? "is-empty" : "",
                poppedIds.has(id) ? "is-popping" : "",
              ]
                .filter(Boolean)
                .join(" ")}
              data-item-id={id}
              title={desc}
            >
              {chipBody}
            </div>
          );
        })}
      </div>

      {toast && (
        <div key={toast.key} className="expedition-consumable-toast" role="status">
          {toast.text}
        </div>
      )}
    </div>
  );
}
