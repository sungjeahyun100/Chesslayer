import { useEffect, useMemo, useState } from "react";
import { CardArt, RelicIcon } from "../ContentArt";
import { PieceImage } from "../PieceImage";
import { statusDefinitions } from "../game/statusVisuals";
import {
  computeDrawTickSchedule,
  type DrawCandidateItem,
  type EventPresentationStep,
} from "./eventPresentation";

type DrawStep = Extract<
  EventPresentationStep,
  { kind: "fate_category_draw" | "target_draw" }
>;

function RouletteSpinStage({
  outcome,
  durationMs,
}: {
  outcome: "success" | "failure";
  durationMs: number;
}) {
  const [phase, setPhase] = useState<"spinning" | "settled">("spinning");
  // Alternating 8 sectors: even index = success (0,2,4,6), odd = failure (1,3,5,7).
  // Sector k center sits at k*45 + 22.5 deg clockwise from 12 o'clock.
  const targetSector = outcome === "success" ? 2 : 3;
  const targetAngle = 3 * 360 + (360 - (targetSector * 45 + 22.5));

  useEffect(() => {
    setPhase("spinning");
    const timer = window.setTimeout(
      () => setPhase("settled"),
      Math.round(durationMs * 0.72),
    );
    return () => window.clearTimeout(timer);
  }, [outcome, durationMs]);

  return (
    <div
      className="event-ceremony-stage event-roulette-stage"
      data-phase={phase}
      data-outcome={outcome}
    >
      <p className="event-stage-kicker">운명의 룰렛 회전 중</p>
      <div className="event-roulette-rig">
        <div className="event-roulette-pointer" aria-hidden="true" />
        <svg
          className="event-roulette-wheel"
          viewBox="-120 -120 240 240"
          style={{
            transform: `rotate(${phase === "spinning" ? 0 : targetAngle}deg)`,
            transitionDuration: `${Math.round(durationMs * 0.68)}ms`,
          }}
          aria-hidden="true"
        >
          <circle r="114" fill="#161d1b" stroke="#d4af64" strokeWidth="5" />
          {[0, 1, 2, 3, 4, 5, 6, 7].map((sector) => {
            const start = ((sector * 45 - 90) * Math.PI) / 180;
            const end = (((sector + 1) * 45 - 90) * Math.PI) / 180;
            const x1 = Math.cos(start) * 106;
            const y1 = Math.sin(start) * 106;
            const x2 = Math.cos(end) * 106;
            const y2 = Math.sin(end) * 106;
            const isSuccess = sector % 2 === 0;
            return (
              <g key={sector}>
                <path
                  d={`M 0 0 L ${x1.toFixed(2)} ${y1.toFixed(2)} A 106 106 0 0 1 ${x2.toFixed(2)} ${y2.toFixed(2)} Z`}
                  fill={isSuccess ? "#244e40" : "#782b24"}
                  stroke="#d4af64"
                  strokeWidth="1.2"
                />
                <text
                  x={(Math.cos((start + end) / 2) * 72).toFixed(2)}
                  y={(Math.sin((start + end) / 2) * 72).toFixed(2)}
                  fill="#f3efe3"
                  fontSize="12"
                  fontWeight="800"
                  textAnchor="middle"
                  dominantBaseline="central"
                >
                  {isSuccess ? "강화" : "제거"}
                </text>
              </g>
            );
          })}
          <circle r="28" fill="#18201e" stroke="#d4af64" strokeWidth="3" />
          <circle r="9" fill="#f0ede2" />
        </svg>
      </div>
      <div className="event-stage-caption">
        {phase === "settled" ? (
          <strong
            className={`event-outcome-pill ${outcome === "success" ? "is-good" : "is-bad"}`}
          >
            {outcome === "success"
              ? "판정: 성공 · 아군 영구 강화"
              : "판정: 실패 · 비로얄 기물 제거"}
          </strong>
        ) : (
          <span>바늘이 멈추는 지점을 주시하세요…</span>
        )}
      </div>
    </div>
  );
}

function ContainerOpenStage({
  style,
  label,
  durationMs,
}: {
  style: "crate" | "vault";
  label: string;
  durationMs: number;
}) {
  const [opened, setOpened] = useState(false);

  useEffect(() => {
    setOpened(false);
    const timer = window.setTimeout(
      () => setOpened(true),
      Math.round(durationMs * 0.35),
    );
    return () => window.clearTimeout(timer);
  }, [style, label, durationMs]);

  return (
    <div
      className="event-ceremony-stage event-container-stage"
      data-style={style}
      data-opened={opened ? "true" : "false"}
    >
      <p className="event-stage-kicker">{label}</p>
      <div className="event-container-visual" aria-hidden="true">
        <div className="event-container-burst" />
        <div className="event-container-lid" />
        <div className="event-container-body">
          <span>{style === "vault" ? "◈" : "▣"}</span>
        </div>
      </div>
      <div className="event-stage-caption">
        <span>{opened ? "내부에서 보상이 모습을 드러냅니다…" : "자물쇠를 여는 중…"}</span>
      </div>
    </div>
  );
}

function CandidateTile({
  item,
  active,
  locked,
  dimmed,
}: {
  item: DrawCandidateItem;
  active: boolean;
  locked: boolean;
  dimmed: boolean;
}) {
  return (
    <div
      className={`event-draw-tile${active ? " is-active" : ""}${locked ? " is-locked" : ""}${dimmed ? " is-dimmed" : ""}`}
      data-tone={item.tone ?? "neutral"}
      data-kind={item.kind}
    >
      <div className="event-draw-tile-art">
        {item.pieceKey ? (
          <PieceImage pieceKey={item.pieceKey} name={item.label} />
        ) : item.card ? (
          <CardArt kind={item.card.kind} name={item.card.name} />
        ) : item.relic ? (
          <RelicIcon id={item.relic.id} name={item.relic.name} />
        ) : item.kind === "gold" ? (
          <span className="event-draw-glyph" aria-hidden="true">🪙</span>
        ) : item.kind === "relic" ? (
          <span className="event-draw-glyph" aria-hidden="true">◈</span>
        ) : item.kind === "card" ? (
          <span className="event-draw-glyph" aria-hidden="true">🃏</span>
        ) : item.kind === "upgrade" ? (
          <span className="event-draw-glyph" aria-hidden="true">✦</span>
        ) : (
          <span className="event-draw-glyph" aria-hidden="true">⚠</span>
        )}
      </div>
      <div className="event-draw-tile-meta">
        <strong>{item.label}</strong>
        {item.sublabel && <small>{item.sublabel}</small>}
      </div>
    </div>
  );
}

function CandidateDrawStage({ step }: { step: DrawStep }) {
  const schedule = useMemo(
    () =>
      computeDrawTickSchedule(
        step.candidates.length,
        step.winnerIndex,
        step.durationMs,
      ),
    [step.candidates.length, step.winnerIndex, step.durationMs],
  );
  const [activeIndex, setActiveIndex] = useState<number>(0);
  const [phase, setPhase] = useState<"appear" | "spin" | "land" | "closeup">(
    "appear",
  );

  useEffect(() => {
    setPhase("appear");
    setActiveIndex(schedule.ticks[0]?.index ?? 0);
    const timers: number[] = [];

    schedule.ticks.forEach((tick, idx) => {
      timers.push(
        window.setTimeout(() => {
          setActiveIndex(tick.index);
          setPhase(idx === schedule.ticks.length - 1 ? "land" : "spin");
        }, tick.timeMs),
      );
    });
    timers.push(
      window.setTimeout(() => {
        setActiveIndex(step.winnerIndex);
        setPhase("closeup");
      }, schedule.closeupAtMs),
    );
    return () => timers.forEach(window.clearTimeout);
  }, [schedule, step.winnerIndex]);

  const winner = step.candidates[step.winnerIndex] ?? step.candidates[0];
  const locked = phase === "land" || phase === "closeup";

  return (
    <div className="event-ceremony-stage event-draw-stage" data-phase={phase}>
      <p className="event-stage-kicker">{step.heading}</p>
      <div className="event-draw-grid">
        {step.candidates.map((item, idx) => {
          const isCurrent = idx === activeIndex;
          const isWinner = locked && idx === step.winnerIndex;
          return (
            <CandidateTile
              key={item.id}
              item={item}
              active={isCurrent}
              locked={isWinner}
              dimmed={locked && idx !== step.winnerIndex}
            />
          );
        })}
      </div>
      <div className="event-stage-caption">
        {locked && winner ? (
          <strong className={`event-outcome-pill is-${winner.tone === "bad" ? "bad" : "good"}`}>
            확정: {winner.label}
            {winner.sublabel ? ` (${winner.sublabel})` : ""}
          </strong>
        ) : (
          <span>후보 {step.candidates.length}개 중 무작위 선정 중…</span>
        )}
      </div>
    </div>
  );
}

function MealSceneStage({
  step,
}: {
  step: Extract<EventPresentationStep, { kind: "meal_scene" }>;
}) {
  return (
    <div className="event-ceremony-stage event-meal-stage">
      <p className="event-stage-kicker">따뜻한 식사 준비</p>
      <div className="event-meal-table">
        <span className="event-meal-lantern" aria-hidden="true">♨</span>
        {step.hungryPieces.length > 0 ? (
          <div className="event-meal-guests">
            {step.hungryPieces.map((piece) => (
              <div key={piece.id} className="event-meal-guest">
                <PieceImage pieceKey={piece.key} name={piece.name} />
                <span className="event-status-badge is-hunger">
                  {statusDefinitions.hunger.icon}
                </span>
              </div>
            ))}
          </div>
        ) : (
          <p className="event-stage-note">부대원들이 모여 조용히 식사를 나눕니다.</p>
        )}
      </div>
      <div className="event-stage-caption">
        <span>부대의 허기와 피로를 씻어냅니다…</span>
      </div>
    </div>
  );
}

export function RandomDrawStage({ step }: { step: EventPresentationStep }) {
  switch (step.kind) {
    case "roulette_spin":
      return (
        <RouletteSpinStage outcome={step.outcome} durationMs={step.durationMs} />
      );
    case "container_open":
      return (
        <ContainerOpenStage
          style={step.style}
          label={step.label}
          durationMs={step.durationMs}
        />
      );
    case "fate_category_draw":
    case "target_draw":
      return <CandidateDrawStage step={step} />;
    case "meal_scene":
      return <MealSceneStage step={step} />;
    default:
      return null;
  }
}
