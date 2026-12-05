import { useEffect, useState } from "react";
import { CardFace } from "../CardFace";
import { RelicIcon } from "../ContentArt";
import { PieceImage } from "../PieceImage";
import { statusDefinitions } from "../game/statusVisuals";
import { rarityNames } from "../rarity";
import type { EventEffect, EventView } from "../types";
import type { EventPresentationStep } from "./eventPresentation";

function SingleEffectCeremony({
  effect,
  durationMs,
}: {
  effect: EventEffect;
  durationMs: number;
}) {
  const [triggered, setTriggered] = useState(false);

  useEffect(() => {
    setTriggered(false);
    const timer = window.setTimeout(
      () => setTriggered(true),
      Math.round(durationMs * 0.28),
    );
    return () => window.clearTimeout(timer);
  }, [effect, durationMs]);

  switch (effect.kind) {
    case "card_gain":
      return (
        <div
          className="event-ceremony-stage event-effect-card-gain"
          data-triggered={triggered ? "true" : "false"}
        >
          <p className="event-stage-kicker">전술 카드 획득</p>
          <div className="event-effect-stage-row">
            <article
              className="playing-card event-flying-card"
              data-rarity={effect.card.definition.rarity ?? "common"}
            >
              <CardFace card={effect.card.definition} />
            </article>
            <div className="event-deck-target" aria-hidden="true">
              <span>덱</span>
              <small>+{effect.card.definition.name}</small>
            </div>
          </div>
        </div>
      );

    case "card_burn":
      return (
        <div
          className="event-ceremony-stage event-effect-card-burn"
          data-triggered={triggered ? "true" : "false"}
        >
          <p className="event-stage-kicker">카드 영구 소각</p>
          <div className="event-burn-card-wrap">
            <article
              className="playing-card event-burning-card"
              data-rarity={effect.card.definition.rarity ?? "common"}
            >
              <CardFace card={effect.card.definition} />
            </article>
            <div className="event-flame-overlay" aria-hidden="true" />
          </div>
          <div className="event-stage-caption">
            <span>
              {effect.card.definition.name} #{effect.card.id} — 재로 소멸 중…
            </span>
          </div>
        </div>
      );

    case "piece_loss":
      return (
        <div
          className="event-ceremony-stage event-effect-piece-loss"
          data-triggered={triggered ? "true" : "false"}
        >
          <p className="event-stage-kicker">기물 제거</p>
          <div className="event-piece-fracture-box">
            <PieceImage pieceKey={effect.before.key} name={effect.before.name} />
            <svg
              className="event-fracture-lines"
              viewBox="0 0 120 120"
              aria-hidden="true"
            >
              <path d="M58 10 L48 48 L72 68 L44 108 M20 42 L56 54 L96 36" />
            </svg>
          </div>
          <div className="event-stage-caption">
            <strong>{effect.before.name} 제거 · 휴식/보스 격파 시 부활 가능</strong>
          </div>
        </div>
      );

    case "piece_upgrade":
      return (
        <div
          className="event-ceremony-stage event-effect-piece-upgrade"
          data-triggered={triggered ? "true" : "false"}
        >
          <p className="event-stage-kicker">기물 영구 강화</p>
          <div className="event-upgrade-morph">
            <div className="event-upgrade-node is-before">
              <PieceImage pieceKey={effect.before.key} name={effect.before.name} />
              <span>{effect.before.name}</span>
            </div>
            <span className="event-upgrade-arrow" aria-hidden="true">→</span>
            <div className="event-upgrade-node is-after">
              <PieceImage pieceKey={effect.after.key} name={effect.after.name} />
              <strong>{effect.after.name}</strong>
            </div>
          </div>
        </div>
      );

    case "relic_gain":
      return (
        <div
          className="event-ceremony-stage event-effect-relic-gain"
          data-triggered={triggered ? "true" : "false"}
        >
          <p className="event-stage-kicker">유물 획득</p>
          <div
            className="event-relic-showcase"
            data-rarity={effect.relic.rarity ?? "common"}
          >
            <div className="event-relic-halo" aria-hidden="true" />
            <RelicIcon id={effect.relic.id} name={effect.relic.name} />
          </div>
          <div className="event-stage-caption">
            <strong>
              {effect.relic.name}
              {effect.relic.rarity && (
                <small className="relic-rarity" data-rarity={effect.relic.rarity}>
                  {rarityNames[effect.relic.rarity]}
                </small>
              )}
            </strong>
            <span>{effect.relic.description}</span>
          </div>
        </div>
      );

    case "gold": {
      const delta = effect.after - effect.before;
      const gain = delta >= 0;
      return (
        <div
          className={`event-ceremony-stage event-effect-gold ${gain ? "is-gain" : "is-loss"}`}
          data-triggered={triggered ? "true" : "false"}
        >
          <p className="event-stage-kicker">{gain ? "골드 획득" : "골드 손실"}</p>
          <div className="event-gold-burst">
            <span className="event-gold-coin" aria-hidden="true">🪙</span>
            <strong className="event-gold-delta">
              {gain ? `+${delta}` : delta}G
            </strong>
          </div>
          <div className="event-stage-caption">
            <span>
              {effect.before}G → {effect.after}G
            </span>
          </div>
        </div>
      );
    }

    case "piece_status": {
      const def = statusDefinitions[effect.status];
      return (
        <div
          className="event-ceremony-stage event-effect-status"
          data-triggered={triggered ? "true" : "false"}
        >
          <p className="event-stage-kicker">상태이상 부여</p>
          <div className="event-status-target">
            <PieceImage pieceKey={effect.piece.key} name={effect.piece.name} />
            <span className="event-status-stamp">
              {def.icon} {def.name}
            </span>
          </div>
          <div className="event-stage-caption">
            <span>
              {effect.piece.name} — {def.description}
            </span>
          </div>
        </div>
      );
    }

    case "next_battle_penalty":
      return (
        <div
          className="event-ceremony-stage event-effect-penalty"
          data-triggered={triggered ? "true" : "false"}
        >
          <p className="event-stage-kicker">다음 전투 자원 페널티</p>
          <div className="event-penalty-crest">
            <span>초기 마나 {effect.mana_delta}</span>
            <span>첫 손패 {effect.hand_delta}</span>
          </div>
        </div>
      );

    default:
      return null;
  }
}

function BatchEffectCeremony({
  step,
}: {
  step: Extract<EventPresentationStep, { kind: "effect_batch" }>;
}) {
  const [triggered, setTriggered] = useState(false);

  useEffect(() => {
    setTriggered(false);
    const timer = window.setTimeout(
      () => setTriggered(true),
      Math.round(step.durationMs * 0.25),
    );
    return () => window.clearTimeout(timer);
  }, [step]);

  if (step.batchKind === "card_burn") {
    const cards = step.effects.filter(
      (e): e is Extract<EventEffect, { kind: "card_burn" }> =>
        e.kind === "card_burn",
    );
    return (
      <div
        className="event-ceremony-stage event-effect-card-burn"
        data-triggered={triggered ? "true" : "false"}
      >
        <p className="event-stage-kicker">선택 카드 동시 소각</p>
        <div className="event-burn-batch">
          {cards.map((item) => (
            <div key={item.card.id} className="event-burn-card-wrap">
              <article
                className="playing-card event-burning-card"
                data-rarity={item.card.definition.rarity ?? "common"}
              >
                <CardFace card={item.card.definition} />
              </article>
              <div className="event-flame-overlay" aria-hidden="true" />
            </div>
          ))}
        </div>
      </div>
    );
  }

  const cleared = step.effects.filter(
    (e): e is Extract<EventEffect, { kind: "piece_status" }> =>
      e.kind === "piece_status",
  );
  return (
    <div
      className="event-ceremony-stage event-effect-hunger-clear"
      data-triggered={triggered ? "true" : "false"}
    >
      <p className="event-stage-kicker">허기 및 악화 해제</p>
      <div className="event-meal-guests">
        {cleared.map((item) => (
          <div key={item.piece.id} className="event-meal-guest is-clearing">
            <PieceImage pieceKey={item.piece.key} name={item.piece.name} />
            <span className="event-status-badge is-hunger is-fading">
              {statusDefinitions.hunger.icon}
            </span>
          </div>
        ))}
      </div>
      <div className="event-stage-caption">
        <span>부대원들의 허기 상태가 모두 사라졌습니다.</span>
      </div>
    </div>
  );
}

export function EffectCeremony({ step }: { step: EventPresentationStep }) {
  if (step.kind === "effect") {
    return (
      <SingleEffectCeremony effect={step.effect} durationMs={step.durationMs} />
    );
  }
  if (step.kind === "effect_batch") {
    return <BatchEffectCeremony step={step} />;
  }
  return null;
}

export function EventEffectSummary({
  effects,
  event,
}: {
  effects: EventEffect[];
  event: EventView;
}) {
  if (effects.length === 0) {
    return (
      <div className="event-summary-empty">
        {event.kind === "restaurant" && event.result?.choice_id === "eat"
          ? "허기 또는 허기 악화 상태인 아군이 없었으며 부대가 휴식을 마쳤습니다."
          : "별다른 상태 변화 없이 이벤트를 마쳤습니다."}
      </div>
    );
  }

  return (
    <div className="event-effect-summary">
      {effects.map((effect, idx) => {
        switch (effect.kind) {
          case "gold": {
            const delta = effect.after - effect.before;
            const gain = delta >= 0;
            return (
              <div
                key={`sum-gold-${idx}`}
                className={`event-summary-item ${gain ? "is-good" : "is-bad"}`}
              >
                <span className="event-summary-icon" aria-hidden="true">🪙</span>
                <div>
                  <strong>
                    {gain ? `+${delta}` : delta} 골드
                  </strong>
                  <small>
                    보유 골드 {effect.before}G → {effect.after}G
                  </small>
                </div>
              </div>
            );
          }
          case "card_gain":
            return (
              <div key={`sum-cgain-${idx}`} className="event-summary-item is-good is-card">
                <article
                  className="playing-card event-summary-card"
                  data-rarity={effect.card.definition.rarity ?? "common"}
                >
                  <CardFace card={effect.card.definition} />
                </article>
                <small className="event-summary-tag">덱 추가 완료 #{effect.card.id}</small>
              </div>
            );
          case "card_burn":
            return (
              <div key={`sum-cburn-${idx}`} className="event-summary-item is-bad is-card">
                <article
                  className="playing-card event-summary-card is-burned"
                  data-rarity={effect.card.definition.rarity ?? "common"}
                >
                  <CardFace card={effect.card.definition} />
                </article>
                <small className="event-summary-tag">영구 소각됨 #{effect.card.id}</small>
              </div>
            );
          case "relic_gain":
            return (
              <div
                key={`sum-relic-${idx}`}
                className="event-summary-item is-good"
                data-rarity={effect.relic.rarity ?? "common"}
              >
                <RelicIcon id={effect.relic.id} name={effect.relic.name} />
                <div>
                  <strong>
                    {effect.relic.name}
                    {effect.relic.rarity && (
                      <small
                        className="relic-rarity"
                        data-rarity={effect.relic.rarity}
                      >
                        {rarityNames[effect.relic.rarity]}
                      </small>
                    )}
                  </strong>
                  <small>{effect.relic.description}</small>
                </div>
              </div>
            );
          case "piece_loss":
            return (
              <div key={`sum-ploss-${idx}`} className="event-summary-item is-bad">
                <PieceImage pieceKey={effect.before.key} name={effect.before.name} />
                <div>
                  <strong>{effect.before.name} 제거</strong>
                  <small>휴식방 또는 보스 격파 시 부활할 수 있습니다.</small>
                </div>
              </div>
            );
          case "piece_upgrade":
            return (
              <div key={`sum-pup-${idx}`} className="event-summary-item is-good">
                <div className="event-summary-morph">
                  <PieceImage pieceKey={effect.before.key} name={effect.before.name} />
                  <span aria-hidden="true">→</span>
                  <PieceImage pieceKey={effect.after.key} name={effect.after.name} />
                </div>
                <div>
                  <strong>
                    {effect.before.name} → {effect.after.name}
                  </strong>
                  <small>영구 강화 완료</small>
                </div>
              </div>
            );
          case "piece_status": {
            const def = statusDefinitions[effect.status];
            const cleared = effect.after === 0;
            return (
              <div
                key={`sum-pstat-${idx}`}
                className={`event-summary-item ${cleared ? "is-good" : "is-bad"}`}
              >
                <PieceImage pieceKey={effect.piece.key} name={effect.piece.name} />
                <div>
                  <strong>
                    {effect.piece.name} · {def.icon} {def.name}{" "}
                    {cleared ? "해제" : "부여"}
                  </strong>
                  <small>
                    {cleared
                      ? effect.before === 0
                        ? "허기 악화 표식 제거"
                        : `허기 ${effect.before}단계 → 해제`
                      : def.description}
                  </small>
                </div>
              </div>
            );
          }
          case "next_battle_penalty":
            return (
              <div key={`sum-pen-${idx}`} className="event-summary-item is-bad">
                <span className="event-summary-icon" aria-hidden="true">⚠</span>
                <div>
                  <strong>다음 전투 자원 페널티</strong>
                  <small>
                    초기 마나 {effect.mana_delta} · 첫 손패 {effect.hand_delta}
                  </small>
                </div>
              </div>
            );
          default:
            return null;
        }
      })}
    </div>
  );
}
