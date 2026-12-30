import { useInspectionShortcut } from "../board/useInspectionShortcut";
import { useState, type PointerEvent } from "react";
import type { CompendiumPiece } from "../Compendium";
import { PieceImage } from "../PieceImage";
import type { Command, Snapshot } from "../types";
import type { RestHubView, RestStarterOffer } from "./expeditionView";
import type { RecruitDragController } from "./useRecruitDrag";

export function RecruitDock({
  state,
  hub,
  offers,
  recruitDone,
  recruitSkipped = false,
  recruitedKind = null,
  hasFreeSlot,
  skipGold,
  title = "기물 영입",
  badgeText,
  allowSkip = true,
  idleNote = "기물을 보드의 아군 1~2랭크로 드래그하세요.",
  doneNote = "이번 휴식의 영입 기회를 사용했습니다.",
  disabled = false,
  compendiumPieces,
  drag,
  dragPrompt,
  send,
  onInspectOffer,
}: {
  state: Snapshot;
  hub?: RestHubView;
  offers?: RestStarterOffer[];
  recruitDone?: boolean;
  recruitSkipped?: boolean;
  recruitedKind?: number | null;
  hasFreeSlot?: boolean;
  skipGold?: number;
  title?: string;
  badgeText?: string;
  allowSkip?: boolean;
  idleNote?: string;
  doneNote?: string;
  disabled?: boolean;
  compendiumPieces: CompendiumPiece[];
  drag: RecruitDragController;
  dragPrompt: string | null;
  send: (command: Command) => boolean;
  onInspectOffer: (offer: RestStarterOffer, sourceRect: DOMRect | null) => void;
}) {
  const effectiveOffers = offers ?? hub?.recruit_offers ?? [];
  const effectiveDone = recruitDone ?? hub?.recruit_done ?? false;
  const effectiveSkipped = hub ? hub.recruit_skipped : recruitSkipped;
  const effectiveRecruitedKind = hub ? hub.recruited_kind : recruitedKind;
  const effectiveHasFreeSlot = hasFreeSlot ?? hub?.has_free_slot ?? true;
  const effectiveSkipGold = skipGold ?? hub?.skip_gold ?? 0;

  const [hoveredIndex, setHoveredIndex] = useState<number | null>(null);
  const hoveredOffer = hoveredIndex !== null
    ? effectiveOffers.find((offer) => offer.index === hoveredIndex) ?? null
    : null;
  const hoveredSpec = hoveredOffer
    ? compendiumPieces.find((piece) => piece.kind === hoveredOffer.kind)
    : undefined;

  useInspectionShortcut("recruit", (source) => {
    const offer = effectiveOffers.find((entry) => entry.index === Number(source.dataset.recruitOfferIndex));
    if (offer) onInspectOffer(offer, (source.querySelector(".piece-image") ?? source).getBoundingClientRect());
  });

  return (
    <aside className="expedition-recruit-dock" aria-label="기물 영입 후보">
      <div className="expedition-recruit-dock-head">
        <h3>{title}</h3>
        <span className={`expedition-recruit-badge ${effectiveDone ? "is-done" : ""}`}>
          {badgeText ?? (effectiveDone
            ? effectiveSkipped
              ? "스킵 완료"
              : "영입 완료"
            : "무료 1회")}
        </span>
      </div>

      <div className="expedition-recruit-icons" role="group" aria-label="영입 가능한 기물 후보">
        {effectiveOffers.map((offer) => {
          const isRecruited =
            effectiveDone && !effectiveSkipped && effectiveRecruitedKind === offer.kind;
          const isLocked = effectiveDone && !isRecruited;
          const isDraggingThis = drag.draggingOfferIndex === offer.index;
          const isConfirmingThis = drag.pendingConfirm?.offer.index === offer.index;

          return (
            <div key={offer.index} className="expedition-recruit-slot-wrap">
              <button
                type="button"
                className={[
                  "expedition-recruit-icon-btn",
                  isDraggingThis ? "is-dragging" : "",
                  isConfirmingThis ? "is-confirming" : "",
                  isRecruited ? "is-recruited" : "",
                  isLocked ? "is-locked" : "",
                ]
                  .filter(Boolean)
                  .join(" ")}
                data-recruit-offer-index={offer.index}
                data-piece-kind={offer.kind}
                data-recruited={isRecruited ? "true" : undefined}
                data-locked={isLocked ? "true" : undefined}
                disabled={effectiveDone || disabled}
                aria-label={`${offer.name}${isRecruited ? " · 영입 완료" : isLocked ? " · 잠금됨" : " · 보드로 드래그하여 영입"}`}
                onPointerDown={(event: PointerEvent<HTMLButtonElement>) => {
                  if (effectiveDone || disabled) return;
                  drag.startDrag(event, offer);
                }}
                onDragStart={(event) => event.preventDefault()}
                onMouseEnter={() => setHoveredIndex(offer.index)}
                onMouseLeave={() => setHoveredIndex((cur) => (cur === offer.index ? null : cur))}
                onFocus={() => setHoveredIndex(offer.index)}
                onBlur={() => setHoveredIndex((cur) => (cur === offer.index ? null : cur))}
                data-inspect="recruit"
                onContextMenu={(event) => event.preventDefault()}
              >
                <span className="expedition-recruit-pedestal">
                  <PieceImage pieceKey={offer.key} owner={0} name={offer.name} />
                </span>
                {isRecruited && (
                  <span className="expedition-recruit-state-pill is-done" aria-hidden="true">
                    ✓ 영입됨
                  </span>
                )}
                {isLocked && (
                  <span className="expedition-recruit-state-pill is-locked" aria-hidden="true">
                    🔒
                  </span>
                )}
              </button>

              {hoveredOffer?.index === offer.index && !drag.isDragging && (
                <div className="expedition-recruit-hover-card" role="tooltip">
                  <strong>{offer.name}</strong>
                  {hoveredSpec?.starting_stats && (
                    <span className="expedition-recruit-hover-stats">
                      체력 {hoveredSpec.starting_stats[0]} · 공격력 {hoveredSpec.starting_stats[1]}
                    </span>
                  )}
                  {(hoveredSpec?.presentation?.quick_movement ?? offer.description) && (
                    <p>{hoveredSpec?.presentation?.quick_movement ?? offer.description}</p>
                  )}
                  <small>
                    {effectiveDone
                      ? "I 키로 상세정보"
                      : "드래그: 배치 · I 키로 상세정보"}
                  </small>
                </div>
              )}
            </div>
          );
        })}
      </div>

      {effectiveDone ? (
        <p className="expedition-recruit-status-note is-done" role="status">
          {effectiveSkipped
            ? `영입을 건너뛰고 금화 ${effectiveSkipGold}G를 획득했습니다.`
            : doneNote}
        </p>
      ) : (
        <p className="expedition-recruit-status-note">
          {dragPrompt ?? idleNote}
        </p>
      )}

      {allowSkip && !effectiveDone && !effectiveHasFreeSlot && (
        <button
          type="button"
          className="expedition-recruit-skip-btn"
          disabled={disabled}
          onClick={() =>
            send({
               type: "rest_skip_recruit" 
            })
          }
        >
          영입 스킵 (+{effectiveSkipGold}G)
        </button>
      )}
    </aside>
  );
}
