import { useState, type PointerEvent } from "react";
import type { CompendiumPiece } from "../Compendium";
import { PieceImage } from "../PieceImage";
import type { Command, Snapshot } from "../types";
import type { HeroRestHubView, HeroRestStarterOffer } from "./heroView";
import type { RecruitDragController } from "./useRecruitDrag";

export function HeroRecruitDock({
  state,
  hub,
  compendiumPieces,
  drag,
  dragPrompt,
  send,
  onInspectOffer,
}: {
  state: Snapshot;
  hub: HeroRestHubView;
  compendiumPieces: CompendiumPiece[];
  drag: RecruitDragController;
  dragPrompt: string | null;
  send: (command: Command) => boolean;
  onInspectOffer: (offer: HeroRestStarterOffer, sourceRect: DOMRect | null) => void;
}) {
  const [hoveredIndex, setHoveredIndex] = useState<number | null>(null);
  const hoveredOffer = hoveredIndex !== null
    ? hub.recruit_offers.find((offer) => offer.index === hoveredIndex) ?? null
    : null;
  const hoveredSpec = hoveredOffer
    ? compendiumPieces.find((piece) => piece.kind === hoveredOffer.kind)
    : undefined;

  return (
    <aside className="hero-recruit-dock" aria-label="기물 영입 후보">
      <div className="hero-recruit-dock-head">
        <h3>기물 영입</h3>
        <span className={`hero-recruit-badge ${hub.recruit_done ? "is-done" : ""}`}>
          {hub.recruit_done
            ? hub.recruit_skipped
              ? "스킵 완료"
              : "영입 완료"
            : "무료 1회"}
        </span>
      </div>

      <div className="hero-recruit-icons" role="group" aria-label="영입 가능한 기물 후보">
        {hub.recruit_offers.map((offer) => {
          const isRecruited =
            hub.recruit_done && !hub.recruit_skipped && hub.recruited_kind === offer.kind;
          const isLocked = hub.recruit_done && !isRecruited;
          const isDraggingThis = drag.draggingOfferIndex === offer.index;
          const isConfirmingThis = drag.pendingConfirm?.offer.index === offer.index;

          return (
            <div key={offer.index} className="hero-recruit-slot-wrap">
              <button
                type="button"
                className={[
                  "hero-recruit-icon-btn",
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
                aria-disabled={hub.recruit_done || undefined}
                aria-label={`${offer.name}${isRecruited ? " · 영입 완료" : isLocked ? " · 잠금됨" : " · 보드로 드래그하여 영입"}`}
                onPointerDown={(event: PointerEvent<HTMLButtonElement>) => {
                  if (hub.recruit_done) return;
                  drag.startDrag(event, offer);
                }}
                onDragStart={(event) => event.preventDefault()}
                onMouseEnter={() => setHoveredIndex(offer.index)}
                onMouseLeave={() => setHoveredIndex((cur) => (cur === offer.index ? null : cur))}
                onFocus={() => setHoveredIndex(offer.index)}
                onBlur={() => setHoveredIndex((cur) => (cur === offer.index ? null : cur))}
                onContextMenu={(event) => {
                  event.preventDefault();
                  const img =
                    event.currentTarget.querySelector<HTMLElement>(".piece-image")
                    ?? event.currentTarget;
                  onInspectOffer(offer, img.getBoundingClientRect());
                }}
              >
                <span className="hero-recruit-pedestal">
                  <PieceImage pieceKey={offer.key} owner={0} name={offer.name} />
                </span>
                {isRecruited && (
                  <span className="hero-recruit-state-pill is-done" aria-hidden="true">
                    ✓ 영입됨
                  </span>
                )}
                {isLocked && (
                  <span className="hero-recruit-state-pill is-locked" aria-hidden="true">
                    🔒
                  </span>
                )}
              </button>

              {hoveredOffer?.index === offer.index && !drag.isDragging && (
                <div className="hero-recruit-hover-card" role="tooltip">
                  <strong>{offer.name}</strong>
                  {hoveredSpec?.starting_stats && (
                    <span className="hero-recruit-hover-stats">
                      체력 {hoveredSpec.starting_stats[0]} · 공격력 {hoveredSpec.starting_stats[1]}
                    </span>
                  )}
                  {(hoveredSpec?.presentation?.quick_movement ?? offer.description) && (
                    <p>{hoveredSpec?.presentation?.quick_movement ?? offer.description}</p>
                  )}
                  <small>
                    {hub.recruit_done
                      ? "우클릭: 상세 정보"
                      : "드래그: 배치 · 우클릭: 상세 정보"}
                  </small>
                </div>
              )}
            </div>
          );
        })}
      </div>

      {hub.recruit_done ? (
        <p className="hero-recruit-status-note is-done" role="status">
          {hub.recruit_skipped
            ? `영입을 건너뛰고 금화 ${hub.skip_gold}G를 획득했습니다.`
            : "이번 휴식의 영입 기회를 사용했습니다."}
        </p>
      ) : (
        <p className="hero-recruit-status-note">
          {dragPrompt ?? "기물을 보드의 아군 1~2랭크로 드래그하세요."}
        </p>
      )}

      {!hub.recruit_done && !hub.has_free_slot && (
        <button
          type="button"
          className="hero-recruit-skip-btn"
          onClick={() =>
            send({
              type: "mode",
              game_mode: state.game_mode,
              command: { type: "rest_skip_recruit" },
            })
          }
        >
          영입 스킵 (+{hub.skip_gold}G)
        </button>
      )}
    </aside>
  );
}
