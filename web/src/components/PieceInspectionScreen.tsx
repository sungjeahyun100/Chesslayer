import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { createPortal } from "react-dom";
import type { CompendiumPiece } from "../Compendium";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import { PieceImage } from "../PieceImage";
import type { EnemyInspection, Piece, Snapshot } from "../types";
import { ManaIcon } from "./ManaIcon";
import { MovementMiniBoard } from "./MovementVisualizer";
import { buildPieceInspectionData } from "./pieceInspectionData";

interface PieceInspectionScreenProps {
  piece: Piece;
  sourceRect: DOMRect | null;
  getSourceRect: (pieceId: number) => DOMRect | null;
  compendiumPieces: CompendiumPiece[];
  encounterStatuses?: StatusCatalogEntry[];
  state?: Snapshot;
  enemyEffects?: EnemyInspection["effects"];
  onClosed: () => void;
}

type TransitionPhase = "entering" | "open" | "closing";
type BoardViewMode = "active" | "base" | "shots" | `absorbed:${number}`;

const CLOSE_DURATION_MS = 230;

function computeFlipTransform(fromRect: DOMRect, toRect: DOMRect): string | null {
  if (fromRect.width <= 0 || fromRect.height <= 0 || toRect.width <= 0 || toRect.height <= 0) {
    return null;
  }
  const fromCx = fromRect.left + fromRect.width / 2;
  const fromCy = fromRect.top + fromRect.height / 2;
  const toCx = toRect.left + toRect.width / 2;
  const toCy = toRect.top + toRect.height / 2;
  const dx = fromCx - toCx;
  const dy = fromCy - toCy;
  const scale = Math.min(fromRect.width / toRect.width, fromRect.height / toRect.height);
  return `translate3d(${dx.toFixed(2)}px, ${dy.toFixed(2)}px, 0) scale(${scale.toFixed(4)})`;
}

export function PieceInspectionScreen({
  piece,
  sourceRect,
  getSourceRect,
  compendiumPieces,
  encounterStatuses = [],
  state,
  enemyEffects,
  onClosed,
}: PieceInspectionScreenProps) {
  const [phase, setPhase] = useState<TransitionPhase>("entering");
  const [boardView, setBoardView] = useState<BoardViewMode>("active");
  const heroWrapRef = useRef<HTMLDivElement | null>(null);
  const closingRef = useRef(false);
  const closeTimerRef = useRef<number | null>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);

  const initiativeRemaining = state
    ? piece.owner === 1
      ? state.enemy_initiative_turns_left ?? 0
      : state.initiative_turns_left ?? 0
    : 0;

  const data = useMemo(
    () =>
      buildPieceInspectionData({
        piece,
        compendiumPieces,
        state,
        encounterStatuses,
        enemyEffects,
        initiativeRemaining,
      }),
    [piece, compendiumPieces, state, encounterStatuses, enemyEffects, initiativeRemaining],
  );

  // Reset board sub-view when switching inspected piece.
  useEffect(() => {
    setBoardView("active");
  }, [piece.id]);

  // Enter FLIP shared-element transition.
  useLayoutEffect(() => {
    previousFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const heroEl = heroWrapRef.current;

    if (reducedMotion || !heroEl || !sourceRect) {
      setPhase("open");
      return;
    }

    const targetRect = heroEl.getBoundingClientRect();
    const initialTransform = computeFlipTransform(sourceRect, targetRect);
    if (!initialTransform) {
      setPhase("open");
      return;
    }

    heroEl.style.transition = "none";
    heroEl.style.transform = initialTransform;
    heroEl.style.opacity = "0.96";
    // Force layout flush before transitioning back to identity.
    void heroEl.getBoundingClientRect();

    let raf2 = 0;
    const raf1 = window.requestAnimationFrame(() => {
      raf2 = window.requestAnimationFrame(() => {
        if (!heroWrapRef.current || closingRef.current) return;
        heroWrapRef.current.style.transition = "";
        heroWrapRef.current.style.transform = "";
        heroWrapRef.current.style.opacity = "";
        setPhase("open");
      });
    });

    return () => {
      window.cancelAnimationFrame(raf1);
      window.cancelAnimationFrame(raf2);
    };
    // Only run on initial mount for this inspection instance.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    return () => {
      if (closeTimerRef.current !== null) {
        window.clearTimeout(closeTimerRef.current);
      }
      if (previousFocusRef.current?.isConnected) {
        previousFocusRef.current.focus({ preventScroll: true });
      }
    };
  }, []);

  const requestClose = useCallback(() => {
    if (closingRef.current) return;
    closingRef.current = true;
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (reducedMotion) {
      onClosed();
      return;
    }

    const heroEl = heroWrapRef.current;
    const liveRect = getSourceRect(piece.id) ?? sourceRect;
    if (heroEl && liveRect) {
      const currentRect = heroEl.getBoundingClientRect();
      const reverseTransform = computeFlipTransform(liveRect, currentRect);
      if (reverseTransform) {
        heroEl.style.transform = reverseTransform;
      }
    } else if (heroEl) {
      heroEl.style.transform = "scale(0.84)";
      heroEl.style.opacity = "0";
    }

    setPhase("closing");
    closeTimerRef.current = window.setTimeout(() => {
      onClosed();
    }, CLOSE_DURATION_MS);
  }, [getSourceRect, onClosed, piece.id, sourceRect]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      requestClose();
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [requestClose]);

  // Determine which compendium piece and mode to render on the mini board.
  const activeBoardPiece: CompendiumPiece | null = useMemo(() => {
    if (boardView === "shots") {
      return data.movement.baseCompendiumPiece;
    }
    if (boardView === "base") {
      return data.movement.baseCompendiumPiece;
    }
    if (boardView.startsWith("absorbed:")) {
      const idx = Number(boardView.slice("absorbed:".length));
      return data.movement.absorbedPieces[idx]?.piece ?? null;
    }
    return data.movement.activeCompendiumPiece;
  }, [boardView, data.movement]);

  const hasShots = (data.movement.baseCompendiumPiece?.shots.length ?? 0) > 0;
  const hasOverride = Boolean(data.movement.diceLabel);
  const showBoardTabs =
    hasShots || hasOverride || data.movement.absorbedPieces.some((item) => item.piece !== null);

  return createPortal(
    <div
      className="piece-inspection-overlay"
      role="dialog"
      aria-modal="true"
      aria-label={`${data.showcase.name} 상세정보`}
      data-phase={phase}
      data-faction={data.showcase.faction.key}
      onClick={requestClose}
      onContextMenu={(event) => {
        event.preventDefault();
        requestClose();
      }}
    >
      <div className="inspection-backdrop-accent" aria-hidden="true" />

      <button
        type="button"
        className="inspection-close"
        autoFocus
        aria-label="닫기"
        onClick={(event) => {
          event.stopPropagation();
          requestClose();
        }}
      >
        <span>닫기</span>
        <span aria-hidden="true">×</span>
      </button>

      <div className="inspection-stage">
        {/* Left 40% — Piece Showcase */}
        <section className="inspection-showcase" aria-label="기물 정보 요약">
          <div className="inspection-telemetry" onClick={(event) => event.stopPropagation()}>
            <span className={`inspection-pill faction-${data.showcase.faction.key}`}>
              {data.showcase.faction.label}
            </span>
            <span className="inspection-pill coord">
              {data.showcase.inSubspace ? `아공간 · ${data.showcase.coordinate}` : data.showcase.coordinate}
            </span>
            {data.showcase.royal && <span className="inspection-pill royal">★ 로얄</span>}
            {data.showcase.upgradeTier && (
              <span className="inspection-pill tier">
                {data.showcase.upgradeTier.label}
              </span>
            )}
          </div>

          <div className="inspection-pedestal" aria-hidden="true">
            <div className="inspection-spotlight" />
            <div className="inspection-reticle" />
            <div className="inspection-floor-shadow" />
            <div className="inspection-hero-piece" ref={heroWrapRef}>
              <PieceImage pieceKey={piece.image_key ?? piece.key} owner={piece.owner} name={data.showcase.name} />
            </div>
          </div>

          <div className="inspection-identity" onClick={(event) => event.stopPropagation()}>
            <p className="inspection-eyebrow">
              {data.showcase.classLabel ? `${data.showcase.classLabel} 계열` : "전술 개체"}
              {typeof data.showcase.score === "number" ? ` · 기물점수 ${data.showcase.score}` : ""}
              {data.showcase.baseName ? ` · 원형 ${data.showcase.baseName}` : ""}
            </p>
            <h2>{data.showcase.name}</h2>

            {(data.showcase.stats || data.showcase.bossStats || data.showcase.moveManaCost) && (
              <div className="inspection-stat-row">
                {data.showcase.stats && (
                  <>
                    <div className="inspection-stat">
                      <span>체력</span>
                      <strong>
                        {data.showcase.stats.health}
                        <small>/{data.showcase.stats.max_health}</small>
                      </strong>
                    </div>
                    <div className="inspection-stat">
                      <span>공격력</span>
                      <strong>{data.showcase.stats.attack}</strong>
                    </div>
                  </>
                )}
                {data.showcase.moveManaCost && (
                  <div
                    className={`inspection-stat mana${data.showcase.moveManaCost.forRecruit ? " recruit" : ""}`}
                    data-testid="inspection-move-mana"
                  >
                    <span>{data.showcase.moveManaCost.forRecruit ? "영입 시 행마 마나" : "행마 마나"}</span>
                    <strong aria-label={`행마당 마나 ${data.showcase.moveManaCost.cost}`}>
                      <ManaIcon className="inspection-mana-icon" />
                      {data.showcase.moveManaCost.cost}
                    </strong>
                  </div>
                )}
                {data.showcase.bossStats && (
                  <>
                    <div className="inspection-stat boss">
                      <span>보스 HP</span>
                      <strong>{data.showcase.bossStats.hp}</strong>
                    </div>
                    <div className="inspection-stat boss">
                      <span>샷건</span>
                      <strong>
                        {data.showcase.bossStats.ammo}
                        <small>/{data.showcase.bossStats.maxAmmo}</small>
                      </strong>
                    </div>
                  </>
                )}
              </div>
            )}
            {data.showcase.moveManaCost?.forRecruit && (
              <p className="inspection-mana-note">
                영입하여 아군으로 사용할 때 행마당 마나 {data.showcase.moveManaCost.cost} 소비
              </p>
            )}
            {data.showcase.bossStats?.hookName && (
              <p className="inspection-boss-hook">
                갈고리 지정: {data.showcase.bossStats.hookName} (자신의 다음 턴에 끌어옴)
              </p>
            )}
            <p className="inspection-dismiss-hint">ESC · 우클릭 · 배경 클릭으로 복귀</p>
          </div>
        </section>

        {/* Right 60% — Tactical Intel */}
        <section
          className="inspection-intel"
          aria-label="전술 상세 분석"
          onClick={(event) => event.stopPropagation()}
        >
          {/* 1. 행마법 */}
          <div className="inspection-section" style={{ "--stagger": "50ms" } as CSSProperties}>
            <div className="inspection-section-head">
              <h3>행마법</h3>
              <span className="inspection-section-sub">{data.movement.summary}</span>
            </div>

            {showBoardTabs && (
              <div className="inspection-mode-tabs" role="tablist" aria-label="행마 시각화 전환">
                <button
                  type="button"
                  role="tab"
                  aria-selected={boardView === "active"}
                  className={boardView === "active" ? "selected" : ""}
                  onClick={() => setBoardView("active")}
                >
                  {hasOverride ? "현재 행마" : "기본 행마"}
                </button>
                {hasOverride && (
                  <button
                    type="button"
                    role="tab"
                    aria-selected={boardView === "base"}
                    className={boardView === "base" ? "selected" : ""}
                    onClick={() => setBoardView("base")}
                  >
                    고유 행마
                  </button>
                )}
                {hasShots && (
                  <button
                    type="button"
                    role="tab"
                    aria-selected={boardView === "shots"}
                    className={boardView === "shots" ? "selected" : ""}
                    onClick={() => setBoardView("shots")}
                  >
                    사격 범위
                  </button>
                )}
                {data.movement.absorbedPieces.map((absorbed, idx) =>
                  absorbed.piece ? (
                    <button
                      key={`absorbed-${absorbed.name}-${idx}`}
                      type="button"
                      role="tab"
                      aria-selected={boardView === `absorbed:${idx}`}
                      className={boardView === `absorbed:${idx}` ? "selected" : ""}
                      onClick={() => setBoardView(`absorbed:${idx}`)}
                    >
                      흡수 · {absorbed.name}
                    </button>
                  ) : null,
                )}
              </div>
            )}

            <div className="inspection-movement-grid">
              {activeBoardPiece ? (
                <MovementMiniBoard
                  piece={activeBoardPiece}
                  mode={boardView === "shots" ? "shots" : "movement"}
                  owner={piece.owner}
                  variant="tactical"
                />
              ) : (
                <p className="inspection-empty">{piece.hatch_turns_remaining !== undefined ? "이동 불가" : "행마 격자 데이터를 불러올 수 없습니다."}</p>
              )}

              <div className="inspection-movement-notes">
                {data.movement.auxiliaryNote && (
                  <p className="inspection-aux-note">{data.movement.auxiliaryNote}</p>
                )}
                {data.movement.absorbedPieces.length > 0 && (
                  <p className="inspection-absorbed-note">
                    흡수한 행마: {data.movement.absorbedPieces.map((item) => item.name).join(", ")}
                  </p>
                )}
                <p className="inspection-rule-disclaimer">
                  빈 보드 기준 고유 행마입니다. 실제 전투에서는 아군·적군 배치, 상태이상, 보드 경계에 따라 가능한 수가 달라집니다.
                </p>
              </div>
            </div>
          </div>

          {/* 2. 특수능력 */}
          <div className="inspection-section" style={{ "--stagger": "110ms" } as CSSProperties}>
            <div className="inspection-section-head">
              <h3>특수능력</h3>
              <span className="inspection-section-count">
                {data.abilities.length > 0 ? `${data.abilities.length}개` : "없음"}
              </span>
            </div>

            {data.abilities.length > 0 ? (
              <ul className="inspection-list">
                {data.abilities.map((ability) => (
                  <li key={ability.id} className={`inspection-item ability-${ability.kind}`}>
                    <span className="inspection-item-icon" aria-hidden="true">
                      {ability.icon}
                    </span>
                    <div className="inspection-item-body">
                      <div className="inspection-item-title">
                        <strong>{ability.name}</strong>
                        <span className={`kind-tag ${ability.kind}`}>
                          {ability.kind === "active" ? "능동" : "패시브"}
                        </span>
                        {ability.condition && (
                          <span className="meta-tag">{ability.condition}</span>
                        )}
                        {ability.cooldown && (
                          <span className="meta-tag stack">{ability.cooldown}</span>
                        )}
                        {ability.availability && (
                          <span className="meta-tag live">{ability.availability}</span>
                        )}
                      </div>
                      <p>{ability.description}</p>
                    </div>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="inspection-empty">고유 특수능력 없음</p>
            )}
          </div>

          {data.randomAbilities.length > 0 && (
            <div className="inspection-section" style={{ "--stagger": "140ms" } as CSSProperties}>
              <div className="inspection-section-head">
                <h3>개체별 랜덤 특수능력</h3>
                <span className="inspection-section-count">{data.randomAbilities.length}개</span>
              </div>
              <ul className="inspection-list">
                {data.randomAbilities.map((ability) => (
                  <li key={`random:${ability.id}`} className="inspection-item ability-passive" data-random-ability={ability.key}>
                    <span className="inspection-item-icon" aria-hidden="true">
                      {ability.icon}
                    </span>
                    <div className="inspection-item-body">
                      <div className="inspection-item-title">
                        <strong>{ability.name}</strong>
                        <span className="meta-tag permanent">개체 고유</span>
                      </div>
                      <p>{ability.description}</p>
                    </div>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {/* 3. 상태이상 */}
          <div className="inspection-section" style={{ "--stagger": "165ms" } as CSSProperties}>
            <div className="inspection-section-head">
              <h3>상태이상</h3>
              <span className="inspection-section-count">
                {data.statuses.length > 0 ? `${data.statuses.length}개 적용` : "없음"}
              </span>
            </div>

            {data.statuses.length > 0 ? (
              <ul className="inspection-list">
                {data.statuses.map((status) => (
                  <li
                    key={status.id}
                    className={`inspection-item status-item${status.harmful ? " harmful" : ""}`}
                  >
                    <span className="inspection-item-icon status-badge" aria-hidden="true">
                      {status.icon}
                    </span>
                    <div className="inspection-item-body">
                      <div className="inspection-item-title">
                        <strong>{status.name}</strong>
                        {status.stackLabel && (
                          <span className="meta-tag stack">{status.stackLabel}</span>
                        )}
                        {status.remaining && (
                          <span className="meta-tag">{status.remaining}</span>
                        )}
                        {status.permanent && (
                          <span className="meta-tag permanent">전투 중 영구</span>
                        )}
                      </div>
                      <p>{status.description}</p>
                    </div>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="inspection-empty">적용된 상태이상 없음</p>
            )}
          </div>
        </section>
      </div>
    </div>,
    document.body,
  );
}
