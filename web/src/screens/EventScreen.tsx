import type { EncounterEntry } from "../encounters";
import type { Command, Snapshot } from "../types";
import { EventArtwork } from "../events/EventArtwork";
import { getEventMeta, gradeLabel } from "../events/eventCatalog";
import { type ActiveEventPresentation } from "../events/eventPresentation";
import { RandomDrawStage } from "../events/RandomDrawStage";
import { EffectCeremony, EventEffectSummary } from "../events/EffectStage";
import { NarrativeChoiceView } from "../events/NarrativeChoiceView";
import { CardSelectView } from "../events/CardSelectView";
import { ProbabilityView } from "../events/ProbabilityView";
import { AmbushView } from "../events/AmbushView";

export function EventScreen({
  state,
  encounters,
  presentationBusy,
  eventPresentation,
  onSkipPresentation,
  send,
}: {
  state: Snapshot;
  encounters: EncounterEntry[];
  presentationBusy: boolean;
  eventPresentation: ActiveEventPresentation | null;
  onSkipPresentation: () => void;
  send: (command: Command) => boolean;
}) {
  const event = state.event;
  if (!event || event.hero) return null;

  const meta = getEventMeta(event.kind, event.subtype);
  const currentStep = eventPresentation
    ? eventPresentation.plan.steps[eventPresentation.stepIndex] ?? null
    : null;
  const resolving = eventPresentation?.plan.mode === "resolve";
  const dealing =
    eventPresentation?.plan.mode === "entry" &&
    currentStep?.kind === "card_deal";

  const choose = (choiceId: string) => {
    if (presentationBusy) return;
    send({
      type: "event_choice",
      instance_id: event.instance_id,
      choice: choiceId,
    });
  };

  const ruleText =
    meta.ruleSummary ??
    (event.kind === "ambush" ? null : event.description);

  const isCeremonyDraw =
    currentStep &&
    [
      "roulette_spin",
      "container_open",
      "fate_category_draw",
      "target_draw",
      "meal_scene",
    ].includes(currentStep.kind);

  return (
    <section
      className="event-scene"
      data-event-kind={event.kind}
      data-event-subtype={event.subtype ?? undefined}
      data-event-grade={event.grade}
      data-event-stage={resolving ? "animating" : event.stage}
      style={
        {
          "--event-accent": meta.theme.accent,
          "--event-glow": meta.theme.glow,
          "--event-surface": meta.theme.surface,
        } as React.CSSProperties
      }
      aria-live="polite"
    >
      <div className="event-scene-backdrop" aria-hidden="true" />

      <div className="event-scene-shell">
        <aside className="event-scene-art-col">
          <EventArtwork
            kind={event.kind}
            subtype={event.subtype}
            title={event.title}
          />
          <div className="event-scene-meta-rail">
            <span className="event-grade-pill" data-grade={event.grade}>
              {gradeLabel(event.grade)} 이벤트
            </span>
            {event.subtype && (
              <span className="event-subtype-pill">히든 조우</span>
            )}
          </div>
        </aside>

        <div className="event-scene-main">
          <header className="event-scene-header">
            <p className="eyebrow">{meta.eyebrow}</p>
            <h2>{event.title}</h2>
            <p className="event-narrative-copy">{meta.narrative}</p>
            {ruleText && event.stage === "choosing" && !resolving && (
              <p className="event-rule-copy">{ruleText}</p>
            )}
          </header>

          {resolving && currentStep && (
            <div className="event-ceremony-shell">
              <div className="event-ceremony-toolbar">
                <span className="event-ceremony-progress">
                  연출 진행 {eventPresentation.stepIndex + 1} /{" "}
                  {eventPresentation.plan.steps.length}
                </span>
                <button
                  type="button"
                  className="event-skip-button"
                  onClick={onSkipPresentation}
                >
                  연출 건너뛰기 (Esc)
                </button>
              </div>
              {isCeremonyDraw ? (
                <RandomDrawStage step={currentStep} />
              ) : (
                <EffectCeremony step={currentStep} />
              )}
            </div>
          )}

          {!resolving && event.stage === "choosing" && (
            <div className="event-interaction-body">
              {dealing && (
                <div className="event-deal-toolbar">
                  <span>카드 공개 중…</span>
                  <button
                    type="button"
                    className="event-skip-button"
                    onClick={onSkipPresentation}
                  >
                    연출 건너뛰기 (Esc)
                  </button>
                </div>
              )}
              {meta.uiMode === "narrative" && (
                <NarrativeChoiceView
                  event={event}
                  state={state}
                  busy={presentationBusy}
                  onChoose={choose}
                />
              )}
              {meta.uiMode === "card_select" && (
                <CardSelectView
                  event={event}
                  state={state}
                  busy={presentationBusy}
                  dealing={dealing}
                  onChoose={choose}
                />
              )}
              {meta.uiMode === "probability" && (
                <ProbabilityView
                  event={event}
                  busy={presentationBusy}
                  onChoose={choose}
                />
              )}
              {meta.uiMode === "ambush" && (
                <AmbushView
                  event={event}
                  encounters={encounters}
                  busy={presentationBusy}
                  onChoose={choose}
                />
              )}
            </div>
          )}

          {!resolving && event.stage === "resolved" && (
            <div className="event-resolved-body">
              <EventEffectSummary
                effects={event.result?.effects ?? []}
                event={event}
              />
              {event.result && (
                <p className="event-result" role="status">
                  {event.result.message}
                </p>
              )}
              <div className="location-actions">
                {event.choices.map((choice) => (
                  <button
                    key={choice.id}
                    type="button"
                    disabled={presentationBusy || choice.disabled}
                    className="primary large"
                    onClick={() => choose(choice.id)}
                  >
                    {choice.label}
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    </section>
  );
}
