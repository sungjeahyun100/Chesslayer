import type { EventView } from "../types";
import { EventOfferChips } from "./EventOfferChips";

export function ProbabilityView({
  event,
  busy,
  onChoose,
}: {
  event: EventView;
  busy: boolean;
  onChoose: (choiceId: string) => void;
}) {
  const primaryChoice = event.choices[0];
  if (!primaryChoice) return null;

  if (event.kind === "roulette") {
    const lossOffer = primaryChoice.offers.find((o) => o.kind === "piece_loss");
    const upgradeOffer = primaryChoice.offers.find(
      (o) => o.kind === "piece_upgrade",
    );

    return (
      <div className="event-probability-panel is-roulette">
        <div className="event-probability-preview">
          <div className="event-roulette-static-wheel" aria-hidden="true">
            <div className="event-roulette-pointer" />
            <div className="event-roulette-dial">
              <span className="is-success">50% 강화</span>
              <span className="is-failure">50% 제거</span>
            </div>
          </div>
          <div className="event-probability-outcomes">
            <div className="event-probability-branch is-good">
              <strong>성공 (50%)</strong>
              <span>
                생존 아군 {upgradeOffer?.kind === "piece_upgrade" ? upgradeOffer.pieces.length : 0}기 중 무작위 1기 영구 강화
              </span>
            </div>
            <div className="event-probability-branch is-bad">
              <strong>실패 (50%)</strong>
              <span>
                생존 비로얄 {lossOffer?.kind === "piece_loss" ? lossOffer.pieces.length : 0}기 중 무작위 1기 제거 (휴식/보스 후 부활 가능)
              </span>
            </div>
          </div>
        </div>
        <div className="event-probability-action">
          <button
            type="button"
            className="primary large"
            disabled={busy || primaryChoice.disabled}
            onClick={() => onChoose(primaryChoice.id)}
          >
            {primaryChoice.label}
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="event-probability-panel is-supplies">
      <div className="event-probability-preview">
        <div className="event-supply-crate-preview" aria-hidden="true">
          <div className="event-crate-lid" />
          <div className="event-crate-box">▣</div>
        </div>
        <div className="event-probability-outcomes">
          <p className="event-probability-subtitle">동일 확률로 등장하는 가능 보상</p>
          <EventOfferChips offers={primaryChoice.offers} showConditionalHint />
        </div>
      </div>
      <div className="event-probability-action">
        <button
          type="button"
          className="primary large"
          disabled={busy || primaryChoice.disabled}
          onClick={() => onChoose(primaryChoice.id)}
        >
          {primaryChoice.label}
        </button>
      </div>
    </div>
  );
}
