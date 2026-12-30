import { type CSSProperties, type RefObject, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CompendiumPiece } from "../Compendium";
import type { Command, ExpeditionSettlementResult, ExpeditionSummary, Snapshot } from "../types";
import { LocationPanel } from "../LocationPanel";
import { PieceImage } from "../PieceImage";
import { RelicIcon } from "../ContentArt";
import { HubIcon } from "../hub/HubIcon";
import { expeditionLabel } from "../progress";
import { rarityNames } from "../rarity";
import { type EndKind, FloorProgressTrack } from "./FloorProgressTrack";

type SettlementRow = {
  id: string;
  label: string;
  detail: string;
  amount: number;
  display: string;
  tone: "normal" | "gold" | "penalty";
};

function getInitialReducedMotion() {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function buildSettlementRows(
  reward: ExpeditionSettlementResult["reward"],
  isVictory: boolean,
  clearedStages: number,
): SettlementRow[] {
  const rows: SettlementRow[] = [
    {
      id: "floor",
      label: "층수 기본 보상",
      detail: `${reward.reached_floor}층 도달`,
      amount: reward.floor_reward,
      display: `+${reward.floor_reward.toLocaleString()} C`,
      tone: "normal",
    },
  ];

  const killBonus = reward.elite_bonus + reward.boss_bonus;
  if (reward.elites_defeated > 0 || reward.bosses_defeated > 0 || killBonus > 0) {
    const parts: string[] = [];
    if (reward.elites_defeated > 0) parts.push(`엘리트 ${reward.elites_defeated}회`);
    if (reward.bosses_defeated > 0) parts.push(`보스 ${reward.bosses_defeated}회`);
    rows.push({
      id: "kills",
      label: "전투 처치 보너스",
      detail: parts.length > 0 ? `${parts.join(" / ")} 처치` : "처치 보너스",
      amount: killBonus,
      display: `+${killBonus.toLocaleString()} C`,
      tone: "normal",
    });
  }

  rows.push({
    id: "growth",
    label: "성장 보너스",
    detail: "기물 성장도 반영",
    amount: reward.growth_bonus,
    display: `+${reward.growth_bonus.toLocaleString()} C`,
    tone: "normal",
  });

  if (isVictory || reward.completion_bonus > 0) {
    rows.push({
      id: "completion",
      label: "완주 보너스",
      detail: "10층 완주",
      amount: reward.completion_bonus,
      display: `+${reward.completion_bonus.toLocaleString()} C`,
      tone: "gold",
    });
  }

  if (reward.abandoned) {
    if (clearedStages === 0) {
      rows.push({
        id: "abandon",
        label: "포기 패널티",
        detail: "전투 승리 기록 없음",
        amount: -reward.abandon_penalty,
        display: "0 C",
        tone: "penalty",
      });
    } else {
      rows.push({
        id: "abandon",
        label: "원정 포기 패널티 (-20%)",
        detail: "중도 포기 감액",
        amount: -reward.abandon_penalty,
        display: `-${reward.abandon_penalty.toLocaleString()} C`,
        tone: "penalty",
      });
    }
  }

  return rows;
}

export function OutcomeScreen({
  state, send, summary, settlement, profileError, compendiumPieces = [],
  onRetrySettlement, returnLabel = "로비로 돌아가기", onRestart, outcomeRef,
}: {
  state: Snapshot;
  send: (command: Command) => void;
  summary?: ExpeditionSummary | null;
  settlement?: ExpeditionSettlementResult | null;
  profileError?: string;
  compendiumPieces?: CompendiumPiece[];
  onRetrySettlement?: () => Promise<void>;
  returnLabel?: string;
  onRestart: () => void;
  outcomeRef: RefObject<HTMLElement | null>;
}) {
  const isVictory = state.phase === "victory";
  const isEndPhase = isVictory || state.phase === "defeat";
  const reward = settlement?.reward;
  const isAbandoned = !isVictory && Boolean(reward?.abandoned);
  const endKind: EndKind = isVictory ? "victory" : isAbandoned ? "abandoned" : "defeat";
  const totalFloors = state.expedition?.total_floors ?? 10;
  const reachedFloor = Math.max(
    1,
    Math.min(totalFloors, reward?.reached_floor ?? state.expedition?.floor ?? state.floor ?? 1),
  );
  const royalPieceKey =
    state.next_battle_pieces.find((p) => p.owner === 0 && p.royal)?.key ??
    state.pieces.find((p) => p.owner === 0 && p.royal)?.key ??
    "king";
  const awaitingSettlement = summary?.earns_meta_rewards && !settlement;
  const names = useMemo(
    () => new Map(compendiumPieces.map((piece) => [piece.key, piece.name])),
    [compendiumPieces],
  );
  const settlementRows = useMemo(
    () => (reward ? buildSettlementRows(reward, isVictory, state.cleared_stages) : []),
    [reward, isVictory, state.cleared_stages],
  );

  const [reducedMotion, setReducedMotion] = useState<boolean>(getInitialReducedMotion);
  const [skipped, setSkipped] = useState<boolean>(false);
  const [trackFloor, setTrackFloor] = useState<number>(() =>
    getInitialReducedMotion() ? reachedFloor : 1,
  );
  const [trackArrived, setTrackArrived] = useState<boolean>(
    () => getInitialReducedMotion() || reachedFloor <= 1,
  );
  const [revealedCount, setRevealedCount] = useState<number>(() =>
    getInitialReducedMotion() ? settlementRows.length : 0,
  );
  const [displayedTotal, setDisplayedTotal] = useState<number>(() =>
    getInitialReducedMotion() ? (reward?.total ?? 0) : 0,
  );
  const totalRef = useRef<number>(displayedTotal);

  useEffect(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return;
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    const onChange = (event: MediaQueryListEvent) => setReducedMotion(event.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  const skipAnimation = useCallback(() => {
    setSkipped(true);
    setTrackFloor(reachedFloor);
    setTrackArrived(true);
    setRevealedCount(settlementRows.length);
    const finalTotal = reward?.total ?? 0;
    totalRef.current = finalTotal;
    setDisplayedTotal(finalTotal);
  }, [reachedFloor, reward?.total, settlementRows.length]);

  // Step 1: Climb track floor-by-floor (155ms per step + brief arrival beat)
  useEffect(() => {
    if (!isEndPhase) return;
    if (skipped || reducedMotion) {
      setTrackFloor(reachedFloor);
      setTrackArrived(true);
      return;
    }
    if (trackFloor < reachedFloor) {
      const timer = window.setTimeout(() => {
        setTrackFloor((prev) => Math.min(reachedFloor, prev + 1));
      }, 155);
      return () => window.clearTimeout(timer);
    }
    if (!trackArrived) {
      const timer = window.setTimeout(() => {
        setTrackArrived(true);
      }, 180);
      return () => window.clearTimeout(timer);
    }
  }, [isEndPhase, skipped, reducedMotion, trackFloor, reachedFloor, trackArrived]);

  // Step 2: Reveal settlement rows one by one (135ms stagger)
  useEffect(() => {
    if (!isEndPhase || !reward || !trackArrived) return;
    if (skipped || reducedMotion) {
      setRevealedCount(settlementRows.length);
      return;
    }
    if (revealedCount < settlementRows.length) {
      const timer = window.setTimeout(() => {
        setRevealedCount((prev) => Math.min(settlementRows.length, prev + 1));
      }, 135);
      return () => window.clearTimeout(timer);
    }
  }, [isEndPhase, reward, trackArrived, skipped, reducedMotion, revealedCount, settlementRows.length]);

  // Step 3: Smooth integer count-up for total counter
  useEffect(() => {
    if (!isEndPhase || !reward) return;
    const rawTarget =
      revealedCount >= settlementRows.length
        ? reward.total
        : settlementRows.slice(0, revealedCount).reduce((sum, row) => sum + row.amount, 0);
    const target = Math.max(0, rawTarget);

    if (skipped || reducedMotion) {
      totalRef.current = target;
      setDisplayedTotal(target);
      return;
    }

    const startValue = totalRef.current;
    if (startValue === target) return;

    const duration = 110;
    const startTime = performance.now();
    let frameId = 0;

    const tick = (now: number) => {
      const progress = Math.min(1, (now - startTime) / duration);
      const eased = 1 - Math.pow(1 - progress, 3);
      const nextValue = Math.round(startValue + (target - startValue) * eased);
      totalRef.current = nextValue;
      setDisplayedTotal(nextValue);
      if (progress < 1) {
        frameId = window.requestAnimationFrame(tick);
      }
    };

    frameId = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(frameId);
  }, [isEndPhase, reward, revealedCount, settlementRows, skipped, reducedMotion]);

  const allRowsRevealed = !reward || revealedCount >= settlementRows.length;
  const totalPopped = Boolean(reward) && trackArrived && allRowsRevealed;
  const discoveriesVisible = trackArrived && allRowsRevealed;
  const isAnimating =
    isEndPhase &&
    !skipped &&
    !reducedMotion &&
    (!trackArrived || (Boolean(reward) && !allRowsRevealed));

  // Fast-forward on Space / Enter
  useEffect(() => {
    if (!isAnimating) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== " " && event.key !== "Enter") return;
      const active = document.activeElement;
      if (active instanceof Element && active.closest("button, a, input, select, textarea")) {
        return;
      }
      event.preventDefault();
      skipAnimation();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isAnimating, skipAnimation]);

  const visibleRows = reward ? settlementRows.slice(0, revealedCount) : [];
  const totalDisplay =
    displayedTotal > 0 ? `+${displayedTotal.toLocaleString()} C` : "0 C";

  return (
    <section className="outcome" ref={outcomeRef} aria-live="polite">
      <LocationPanel state={state} send={send} />
      {state.phase === "treasure" && (
        <>
          <p className="eyebrow">A GIFT ALONG THE WAY</p>
          <h2>남겨진 보물</h2>
          {state.node_reward && (
            <div className="treasure-relic" data-rarity={state.node_reward.rarity ?? "common"}>
              <RelicIcon id={state.node_reward.id} name={state.node_reward.name} />
            </div>
          )}
          <h3>
            {state.node_reward?.name}
            {state.node_reward && (
              <small className="relic-rarity" data-rarity={state.node_reward.rarity ?? "common"}>
                {rarityNames[state.node_reward.rarity ?? "common"]}
              </small>
            )}
          </h3>
          <p>{state.node_reward?.description}</p>
          {state.node_reward?.status && (
            <p className="relic-status" role="status">{state.node_reward.status}</p>
          )}
          <div className="treasure-actions">
            <button className="primary large" onClick={() => send({ type: "claim_treasure" })}>
              보물 받고 맵으로 →
            </button>
            <button className="text-button" onClick={() => send({ type: "skip_treasure" })}>
              유물을 받지 않고 떠나기 →
            </button>
          </div>
        </>
      )}
      {isEndPhase && (
        <div
          className="outcome-result"
          data-outcome={state.phase}
          data-end-kind={endKind}
          data-animation-state={isAnimating ? "playing" : "done"}
          onClick={(event) => {
            if (!isAnimating) return;
            if (event.target instanceof Element && event.target.closest("button, a, input, select, textarea")) {
              return;
            }
            skipAnimation();
          }}
        >
          <FloorProgressTrack
            totalFloors={totalFloors}
            reachedFloor={reachedFloor}
            currentFloor={trackFloor}
            endKind={endKind}
            arrived={trackArrived}
            royalPieceKey={royalPieceKey}
            reducedMotion={reducedMotion || skipped}
          />

          <header className="outcome-header">
            <div className="outcome-status-row">
              <span className={`outcome-badge is-${endKind}`}>
                {isVictory ? "원정 성공" : isAbandoned ? "원정 포기" : "원정 실패"}
              </span>
              {settlement?.ascension_unlocked != null && (
                <span className="outcome-badge is-victory">
                  승천 {settlement.ascension_unlocked}단계 해금!
                </span>
              )}
              {isAnimating && (
                <span className="outcome-skip-hint">클릭 또는 Space / Enter로 건너뛰기</span>
              )}
            </div>
            <h2>
              {isVictory
                ? "원정 완수"
                : isAbandoned
                  ? "원정 포기"
                  : state.log.at(-1) ?? "원정 종료"}
            </h2>
            {isVictory ? (
              <p className="outcome-lead">{state.encounter} 격파에 성공했습니다.</p>
            ) : isAbandoned ? (
              <p className="outcome-lead">
                {state.cleared_stages === 0
                  ? `${reachedFloor}층에서 전투 승리 기록 없이 원정을 포기했습니다.`
                  : `${reachedFloor}층에서 원정을 중도 포기했습니다.`}
              </p>
            ) : (
              <p className="outcome-lead">{reachedFloor}층에서 원정이 종료되었습니다.</p>
            )}
          </header>

          {reward ? (
            <>
              <section
                className="outcome-reward-box outcome-settlement-box"
                aria-labelledby="meta-reward-heading"
              >
                <div className="outcome-settlement-head">
                  <div>
                    <h3 id="meta-reward-heading">원정 정산</h3>
                    <span className="outcome-settlement-sub">
                      도달 층수 {reward.reached_floor}층
                    </span>
                  </div>
                  <div
                    className={`outcome-total-counter ${totalPopped && !reducedMotion && !skipped ? "is-popped" : ""} ${totalPopped ? "is-complete" : ""}`}
                  >
                    <HubIcon name="coin" size={20} />
                    <span className="outcome-total-label">Total</span>
                    <strong data-testid="settlement-total">{totalDisplay}</strong>
                  </div>
                </div>

                <ul className="outcome-settlement-list" aria-label="정산 세부 내역">
                  {visibleRows.map((row) => (
                    <li
                      key={row.id}
                      className={`outcome-settlement-row is-${row.tone} ${reducedMotion || skipped ? "" : "is-animated"}`}
                      data-row-id={row.id}
                    >
                      <div className="outcome-settlement-meta">
                        <span className="outcome-settlement-label">{row.label}</span>
                        <span className="outcome-settlement-detail">{row.detail}</span>
                      </div>
                      <span className="outcome-settlement-value">{row.display}</span>
                    </li>
                  ))}
                </ul>
              </section>

              <section
                className="outcome-reward-box outcome-discovery-box"
                aria-labelledby="discovery-heading"
              >
                <div className="outcome-discovery-head">
                  <h3 id="discovery-heading">기물 해금 진척도</h3>
                  {settlement?.discoveries.length ? (
                    <span className="outcome-discovery-count">
                      +{settlement.discoveries.length}종 갱신
                    </span>
                  ) : null}
                </div>
                {discoveriesVisible ? (
                  settlement?.discoveries.length ? (
                    <ul className="outcome-discovery-strip">
                      {settlement.discoveries.map((entry, idx) => {
                        const pieceName = names.get(entry.key) ?? entry.key;
                        const prevCount = Math.max(0, entry.count - entry.gained);
                        const hasCap = entry.required !== null && entry.required > 0;
                        const fromPct = hasCap
                          ? Math.min(100, (prevCount / entry.required!) * 100)
                          : 100;
                        const toPct = hasCap
                          ? Math.min(100, (entry.count / entry.required!) * 100)
                          : 100;
                        const cardStyle = {
                          "--card-delay": `${idx * 70}ms`,
                          "--from-pct": `${fromPct}%`,
                          "--to-pct": `${toPct}%`,
                        } as CSSProperties;

                        return (
                          <li
                            key={entry.key}
                            className={`outcome-discovery-card ${entry.newly_unlocked ? "is-unlocked" : ""} ${reducedMotion || skipped ? "" : "is-animated"}`}
                            style={cardStyle}
                          >
                            {entry.newly_unlocked && (
                              <span className="outcome-unlock-badge">제작 해금!</span>
                            )}
                            <div className="outcome-discovery-top">
                              <span className="outcome-discovery-art">
                                <PieceImage pieceKey={entry.key} owner={0} name={pieceName} />
                              </span>
                              <div className="outcome-discovery-title">
                                <strong>{pieceName}</strong>
                                <span className="outcome-discovery-gain">+{entry.gained}</span>
                              </div>
                            </div>
                            <div className="outcome-discovery-progress">
                              <span className="outcome-discovery-numbers">
                                {hasCap
                                  ? `${prevCount} → ${entry.count} / ${entry.required}`
                                  : `${prevCount} → ${entry.count} (누적)`}
                              </span>
                              {hasCap && (
                                <div className="outcome-gauge-track" aria-hidden="true">
                                  <div className="outcome-gauge-fill" />
                                </div>
                              )}
                            </div>
                          </li>
                        );
                      })}
                    </ul>
                  ) : (
                    <p className="outcome-reward-empty">
                      이번 원정에서 오른 기물 해금 진척도가 없습니다.
                    </p>
                  )
                ) : (
                  <p className="outcome-reward-empty">정산 완료 후 표시됩니다.</p>
                )}
              </section>
            </>
          ) : (
            <p className="outcome-lead">
              도달 층수 {expeditionLabel(state)}
              {!summary?.earns_meta_rewards && " · 연습 원정"}
            </p>
          )}

          {awaitingSettlement &&
            (profileError ? (
              <div className="error" role="alert">
                {profileError}
                <button
                  type="button"
                  className="secondary"
                  onClick={() => void onRetrySettlement?.()}
                >
                  정산 다시 시도
                </button>
              </div>
            ) : (
              <p className="outcome-saving" role="status">
                원정 보상을 저장하는 중입니다.
              </p>
            ))}

          <div className="outcome-actions">
            {state.phase === "defeat" && state.can_retry_battle && (
              <button
                type="button"
                className="primary large"
                onClick={() => send({ type: "retry_battle" })}
              >
                이 전투 다시하기
              </button>
            )}
            <button
              type="button"
              className={state.can_retry_battle ? "text-button" : "primary large"}
              disabled={awaitingSettlement && !profileError}
              onClick={onRestart}
            >
              {returnLabel}
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
