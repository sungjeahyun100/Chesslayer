import type { EventView, Snapshot } from "../types";
import { disabledChoiceReason } from "./eventCatalog";
import { EventOfferChips } from "./EventOfferChips";

export function NarrativeChoiceView({
  event,
  state,
  busy,
  onChoose,
}: {
  event: EventView;
  state: Snapshot;
  busy: boolean;
  onChoose: (choiceId: string) => void;
}) {
  return (
    <div className="event-narrative-choices" role="group" aria-label="이벤트 선택지">
      {event.choices.map((choice) => {
        const reason = disabledChoiceReason(event, choice, state);
        const hasConditional = choice.offers.some((offer) => offer.conditional);
        return (
          <button
            key={choice.id}
            type="button"
            className={`event-choice-card${choice.id === "leave" ? " is-secondary" : ""}`}
            disabled={busy || choice.disabled}
            onClick={() => onChoose(choice.id)}
          >
            <div className="event-choice-head">
              <strong>{choice.label}</strong>
              {hasConditional && (
                <span className="event-choice-badge is-random">무작위 결과</span>
              )}
              {choice.disabled && (
                <span className="event-choice-badge is-disabled">선택 불가</span>
              )}
            </div>
            {choice.offers.length > 0 ? (
              <EventOfferChips offers={choice.offers} />
            ) : (
              <p className="event-choice-neutral">
                아무런 변화 없이 이곳을 떠납니다.
              </p>
            )}
            {reason && (
              <p className="event-choice-disabled-reason" role="note">
                사유: {reason}
              </p>
            )}
          </button>
        );
      })}
    </div>
  );
}
