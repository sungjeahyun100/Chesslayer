import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import type { CompendiumPiece } from "../Compendium";
import { ItemIcon } from "../ContentArt";
import { PieceImage } from "../PieceImage";
import { cellSquareName } from "../board/boardCoords";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import { movementInfo } from "../components/pieceInfo";
import {
  computeDrawTickSchedule,
  type ActiveEventPresentation,
  type EventPresentationStep,
} from "../events/eventPresentation";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type { Command, EventEffect, EventPiece, Piece, RestOption, Snapshot } from "../types";
import { HeroConsumableBar } from "./HeroConsumableBar";
import { HeroEventBoard, type HeroEventHoverInfo } from "./HeroEventBoard";
import { HeroRecruitDock } from "./HeroRecruitDock";
import { HeroUpgradeScreen } from "./HeroUpgradeScreen";
import {
  buildSyntheticInspectPiece,
  HERO_ITEM_FALLBACK_NAMES,
  HERO_ITEM_IDS,
  heroEventCommand,
  type HeroEvent,
  type HeroRestStarterOffer,
} from "./heroView";
import { useRecruitDrag } from "./useRecruitDrag";

interface InspectTarget {
  piece: Piece;
  sourceRect: DOMRect | null;
  lookupSelector: string;
}

const CATEGORY_THEME: Record<
  HeroEvent["hero"]["category"],
  { label: string; eyebrow: string; accent: string; glow: string; surface: string }
> = {
  positive: {
    label: "긍정적 이벤트",
    eyebrow: "HERO SANCTUARY · BLESSING",
    accent: "#6ecf98",
    glow: "rgba(92, 198, 138, 0.28)",
    surface: "rgba(21, 38, 30, 0.95)",
  },
  neutral: {
    label: "중립적 이벤트",
    eyebrow: "HERO ENCOUNTER · CROSSROADS",
    accent: "#e3b862",
    glow: "rgba(227, 184, 98, 0.24)",
    surface: "rgba(34, 30, 22, 0.95)",
  },
  negative: {
    label: "위험 이벤트",
    eyebrow: "HERO HAZARD · DANGER",
    accent: "#e5736a",
    glow: "rgba(214, 88, 76, 0.3)",
    surface: "rgba(40, 21, 21, 0.96)",
  },
};

const STAGE_LABELS: Record<HeroEvent["stage"], string> = {
  choosing: "선택",
  resolved: "결과 확인",
  completed: "완료",
};

function useRouletteCell(
  candidates: EventPiece[] | null,
  winner: EventPiece | null,
  durationMs: number,
  active: boolean,
): { currentCell: number | null; locked: boolean } {
  const winnerIndex = useMemo(() => {
    if (!candidates || !winner) return 0;
    const idx = candidates.findIndex((c) => c.id === winner.id);
    return idx >= 0 ? idx : 0;
  }, [candidates, winner]);

  const schedule = useMemo(
    () =>
      candidates && active
        ? computeDrawTickSchedule(candidates.length, winnerIndex, durationMs)
        : null,
    [candidates, active, winnerIndex, durationMs],
  );

  const [tickIndex, setTickIndex] = useState(0);
  const [locked, setLocked] = useState(false);

  useEffect(() => {
    if (!schedule || !candidates || !active) {
      setTickIndex(0);
      setLocked(false);
      return;
    }
    setTickIndex(schedule.ticks[0]?.index ?? 0);
    setLocked(false);
    const timers: number[] = [];
    schedule.ticks.forEach((tick, idx) => {
      timers.push(
        window.setTimeout(() => {
          setTickIndex(tick.index);
          if (idx === schedule.ticks.length - 1) {
            setLocked(true);
          }
        }, tick.timeMs),
      );
    });
    timers.push(
      window.setTimeout(() => {
        setTickIndex(winnerIndex);
        setLocked(true);
      }, schedule.closeupAtMs),
    );
    return () => timers.forEach(window.clearTimeout);
  }, [schedule, candidates, active, winnerIndex]);

  if (!candidates || !active) return { currentCell: null, locked: false };
  const activePiece = locked ? winner : (candidates[tickIndex] ?? winner);
  return { currentCell: activePiece?.cell ?? null, locked };
}

function renderHoverSummary(
  hoveredInfo: HeroEventHoverInfo | null,
  state: Snapshot,
  compendiumPieces: CompendiumPiece[],
  idleTitle: string,
  idleBody: string,
) {
  const hoveredLiving = hoveredInfo?.piece;
  const hoveredDead = hoveredInfo?.deadOption;
  const hoveredMove = hoveredLiving ? movementInfo(hoveredLiving) : null;
  const hoveredDeadSpec = hoveredDead
    ? compendiumPieces.find((p) => p.kind === hoveredDead.kind)
    : undefined;

  if (hoveredLiving) {
    const opt = state.rest_options.find((p) => p.id === hoveredLiving.id);
    return (
      <>
        <div className="hero-rest-hover-head">
          <strong>{hoveredLiving.name}</strong>
          <span>{hoveredInfo?.square.toUpperCase()}</span>
        </div>
        <div className="hero-rest-hover-badges">
          {hoveredLiving.royal && <span className="hero-mini-tag is-royal">★ 로얄</span>}
          {opt && opt.upgrades.length > 0 && (
            <span className="hero-mini-tag">{opt.upgrades.length}강</span>
          )}
          {hoveredLiving.stats && (
            <span className="hero-mini-tag">
              ♥{hoveredLiving.stats.health} ⚔{hoveredLiving.stats.attack}
            </span>
          )}
        </div>
        {hoveredMove && <p className="hero-rest-hover-move">{hoveredMove.movement}</p>}
        <small className="hero-rest-hover-hint">우클릭: 상세 정보</small>
      </>
    );
  }

  if (hoveredDead) {
    return (
      <>
        <div className="hero-rest-hover-head">
          <strong>{hoveredDead.name} (전사)</strong>
          <span>{hoveredInfo?.square.toUpperCase()}</span>
        </div>
        <div className="hero-rest-hover-badges">
          {hoveredDead.upgrades.length > 0 && (
            <span className="hero-mini-tag">{hoveredDead.upgrades.length}강 유지</span>
          )}
          {hoveredDeadSpec?.starting_stats && (
            <span className="hero-mini-tag">
              ♥{hoveredDeadSpec.starting_stats[0]} ⚔{hoveredDeadSpec.starting_stats[1]}
            </span>
          )}
        </div>
        <p className="hero-rest-hover-move">전사한 기물입니다. 부활 가능한 기물은 영혼으로 빛납니다.</p>
        <small className="hero-rest-hover-hint">우클릭: 상세 정보</small>
      </>
    );
  }

  return (
    <div className="hero-rest-hover-idle">
      <strong>{idleTitle}</strong>
      <p>{idleBody}</p>
      <small>보드 위 기물을 우클릭하면 상세 정보를 확인할 수 있습니다.</small>
    </div>
  );
}

export function HeroEventScreen({
  state,
  event,
  send,
  busy,
  compendiumPieces = [],
  encounterStatuses = [],
  eventPresentation = null,
  onSkipPresentation,
}: {
  state: Snapshot;
  event: HeroEvent;
  send: (command: Command) => boolean;
  busy: boolean;
  compendiumPieces?: CompendiumPiece[];
  encounterStatuses?: StatusCatalogEntry[];
  eventPresentation?: ActiveEventPresentation | null;
  onSkipPresentation: () => void;
}) {
  const boardRef = useRef<HTMLDivElement>(null);
  const submittingRef = useRef(false);

  const [selectedGhostId, setSelectedGhostId] = useState<number | null>(null);
  const [selectedSacrificeIds, setSelectedSacrificeIds] = useState<number[]>([]);
  const [confirmingSacrifice, setConfirmingSacrifice] = useState(false);
  const [upgradeTarget, setUpgradeTarget] = useState<{ pieceId: number; entryRect: DOMRect | null } | null>(null);
  const [hoveredInfo, setHoveredInfo] = useState<HeroEventHoverInfo | null>(null);
  const [dragPrompt, setDragPrompt] = useState<string | null>(null);
  const [landingCell, setLandingCell] = useState<number | null>(null);
  const [revivedCell, setRevivedCell] = useState<number | null>(null);
  const [inspection, setInspection] = useState<InspectTarget | null>(null);

  const hero = event.hero;
  const theme = CATEGORY_THEME[hero.category];
  const currentStep: EventPresentationStep | null = eventPresentation
    ? eventPresentation.plan.steps[eventPresentation.stepIndex] ?? null
    : null;
  const isPresenting = Boolean(currentStep);
  const isCompleted = event.stage === "completed";
  const choosing = event.stage === "choosing" && !isPresenting;
  const resolved = event.stage === "resolved" && !isPresenting;

  // Release duplicate-submit lock whenever snapshot, revision, or stage advances.
  useEffect(() => {
    submittingRef.current = false;
  }, [state, event.instance_id, hero.revision, event.stage]);

  // Clear local sacrifice drafts if targets shrink or stage leaves choosing.
  useEffect(() => {
    if (hero.service !== "sacrifice" || event.stage !== "choosing") {
      setSelectedSacrificeIds([]);
      setConfirmingSacrifice(false);
      return;
    }
    const validSet = new Set(hero.targets);
    setSelectedSacrificeIds((cur) => cur.filter((id) => validSet.has(id)));
  }, [hero, event.stage]);

  // Clear ghost selection if it is no longer a valid target or stage advances.
  useEffect(() => {
    if (hero.service !== "revive" || event.stage !== "choosing") {
      setSelectedGhostId(null);
      return;
    }
    const validSet = new Set(hero.targets);
    if (selectedGhostId !== null && !validSet.has(selectedGhostId)) {
      setSelectedGhostId(null);
    }
  }, [hero, event.stage, selectedGhostId]);

  // Close upgrade screen if piece disappears or stage is no longer choosing.
  useEffect(() => {
    if (upgradeTarget && (event.stage !== "choosing" || !state.rest_options.some((p) => p.id === upgradeTarget.pieceId && !p.dead))) {
      setUpgradeTarget(null);
    }
  }, [upgradeTarget, event.stage, state.rest_options]);

  useEffect(() => {
    if (landingCell === null) return;
    const id = window.setTimeout(() => setLandingCell(null), 460);
    return () => window.clearTimeout(id);
  }, [landingCell]);

  useEffect(() => {
    if (revivedCell === null) return;
    const id = window.setTimeout(() => setRevivedCell(null), 480);
    return () => window.clearTimeout(id);
  }, [revivedCell]);

  useEffect(() => {
    if (!dragPrompt) return;
    const id = window.setTimeout(() => setDragPrompt(null), 2400);
    return () => window.clearTimeout(id);
  }, [dragPrompt]);

  const dispatchGuarded = useCallback(
    (command: Command): boolean => {
      if (busy || isPresenting || isCompleted || submittingRef.current) return false;
      submittingRef.current = true;
      const accepted = send(command);
      if (!accepted) {
        submittingRef.current = false;
      }
      return accepted;
    },
    [busy, isPresenting, isCompleted, send],
  );

  // Recruit offers mapped into HeroRecruitDock / useRecruitDrag format.
  const recruitOffers: HeroRestStarterOffer[] = useMemo(() => {
    if (hero.service !== "recruit") return [];
    return hero.offers.map((offer, index) => {
      const spec = compendiumPieces.find((p) => p.kind === offer.kind);
      return {
        index,
        kind: offer.kind,
        key: offer.key,
        name: offer.name,
        description: spec?.description ?? "",
      };
    });
  }, [hero, compendiumPieces]);

  const recruitDone =
    hero.service === "recruit" && (event.stage !== "choosing" || hero.recruited_id !== null);
  const recruitedOption =
    hero.service === "recruit" && hero.recruited_id !== null
      ? state.rest_options.find((p) => p.id === hero.recruited_id)
      : undefined;

  const recruitDrag = useRecruitDrag({
    state,
    placements: hero.service === "recruit" ? hero.placements : [],
    recruitDone: hero.service !== "recruit" || recruitDone,
    buildCommand: (offer, placement) =>
      heroEventCommand(event, {
        type: "recruit",
        offer_index: offer.index,
        cell: placement.cell,
        replace_id: placement.replace_id,
      }),
    boardRef,
    send: dispatchGuarded,
    disabled:
      hero.service !== "recruit" ||
      busy ||
      isPresenting ||
      !choosing ||
      inspection !== null,
    onRecruited: (cell) => {
      setLandingCell(cell);
    },
    onSimpleClickOffer: (offer) => {
      setDragPrompt(`${offer.name}을(를) 보드의 배치 가능한 칸으로 드래그하세요.`);
    },
  });

  // Escape key cancels local confirmation modals inside the event scene.
  useEffect(() => {
    if (busy || isPresenting || upgradeTarget !== null || inspection !== null) return;
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key !== "Escape") return;
      if (recruitDrag.pendingConfirm) {
        ev.preventDefault();
        recruitDrag.cancelConfirm();
      } else if (selectedGhostId !== null) {
        ev.preventDefault();
        setSelectedGhostId(null);
      } else if (confirmingSacrifice) {
        ev.preventDefault();
        setConfirmingSacrifice(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [busy, isPresenting, upgradeTarget, inspection, recruitDrag, selectedGhostId, confirmingSacrifice]);

  const inspectLivingPiece = useCallback((piece: Piece, rect: DOMRect | null) => {
    setInspection({
      piece,
      sourceRect: rect,
      lookupSelector: `.hero-event-board-frame .piece[data-piece-id="${piece.id}"] .piece-image`,
    });
  }, []);

  const inspectDeadOption = useCallback(
    (option: RestOption, rect: DOMRect | null) => {
      const spec = compendiumPieces.find((p) => p.kind === option.kind);
      const synthetic = buildSyntheticInspectPiece({
        id: option.id,
        kind: option.kind,
        key: option.key,
        name: option.name,
        description: option.description,
        square: option.square,
        cell: option.origin ?? 35,
        spec,
        statuses: option.statuses,
      });
      setInspection({
        piece: synthetic,
        sourceRect: rect,
        lookupSelector: `.hero-event-board-frame .piece[data-piece-id="${option.id}"] .piece-image`,
      });
    },
    [compendiumPieces],
  );

  const inspectRecruitOffer = useCallback(
    (offer: HeroRestStarterOffer, rect: DOMRect | null) => {
      const spec = compendiumPieces.find((p) => p.kind === offer.kind);
      const synthetic = buildSyntheticInspectPiece({
        id: 800000 + offer.index,
        kind: offer.kind,
        key: offer.key,
        name: offer.name,
        description: offer.description,
        square: "구조 후보",
        spec,
      });
      setInspection({
        piece: synthetic,
        sourceRect: rect,
        lookupSelector: `[data-recruit-offer-index="${offer.index}"] .piece-image`,
      });
    },
    [compendiumPieces],
  );

  const inspectTreePiece = useCallback((piece: Piece, rect: DOMRect | null, lookupSelector: string) => {
    setInspection({ piece, sourceRect: rect, lookupSelector });
  }, []);

  const getInspectSourceRect = useCallback((): DOMRect | null => {
    if (!inspection) return null;
    const el = document.querySelector<HTMLElement>(inspection.lookupSelector);
    return el?.getBoundingClientRect() ?? inspection.sourceRect;
  }, [inspection]);

  // Roulette state for ambush / minefield presentation steps.
  const ambushRoulette =
    currentStep?.kind === "hero_ambush_roulette" ? currentStep : null;
  const minefieldRoulette =
    currentStep?.kind === "hero_minefield_roulette" ? currentStep : null;
  const activeRoulette = useRouletteCell(
    ambushRoulette?.candidates ?? minefieldRoulette?.candidates ?? null,
    ambushRoulette?.winner ?? minefieldRoulette?.target ?? null,
    ambushRoulette?.durationMs ?? minefieldRoulette?.durationMs ?? 1200,
    Boolean(ambushRoulette || minefieldRoulette),
  );

  const deadGhosts = useMemo(
    () => state.rest_options.filter((p) => p.dead && p.origin !== null),
    [state.rest_options],
  );
  const aliveCount = state.next_battle_pieces.length;
  const deadCount = state.rest_options.filter((p) => p.dead).length;

  // Derived board mode and overlays.
  let boardMode: "recruit" | "enhance" | "revive" | "sacrifice" | "readonly" = "readonly";
  if (choosing) {
    if (hero.service === "recruit") boardMode = "recruit";
    else if (hero.service === "enhance") boardMode = "enhance";
    else if (hero.service === "revive") boardMode = "revive";
    else if (hero.service === "sacrifice") boardMode = "sacrifice";
  }

  const targetIds = useMemo(() => {
    if (hero.service === "enhance" || hero.service === "revive" || hero.service === "sacrifice") {
      return new Set(hero.targets);
    }
    return undefined;
  }, [hero]);

  const selectedSacrificeSet = useMemo(
    () => new Set(selectedSacrificeIds),
    [selectedSacrificeIds],
  );

  const markedSacrificeCells = useMemo(() => {
    if (currentStep?.kind !== "hero_sacrifice_mark") return undefined;
    return new Set(
      currentStep.sacrificed.map((p) => p.cell).filter((c): c is number => c !== null),
    );
  }, [currentStep]);

  const incineratingCells = useMemo(() => {
    if (currentStep?.kind !== "hero_sacrifice_incinerate") return undefined;
    return new Set(
      currentStep.sacrificed.map((p) => p.cell).filter((c): c is number => c !== null),
    );
  }, [currentStep]);

  const hiddenPieceIds = useMemo(() => {
    if (currentStep?.kind === "hero_sacrifice_reward" && hero.service === "sacrifice") {
      return new Set(hero.sacrificed.map((p) => p.id));
    }
    return undefined;
  }, [currentStep, hero]);

  const rouletteCell =
    (ambushRoulette || minefieldRoulette) && !activeRoulette.locked
      ? activeRoulette.currentCell
      : null;

  const lockedCell =
    (ambushRoulette || minefieldRoulette) && activeRoulette.locked
      ? activeRoulette.currentCell
      : currentStep?.kind === "hero_ambush_matchup"
        ? currentStep.participant.cell
        : null;

  const explodingCell =
    currentStep?.kind === "hero_minefield_explode" ? currentStep.target.cell : null;
  const dyingCell =
    currentStep?.kind === "hero_minefield_explode" || currentStep?.kind === "hero_ambush_defeat"
      ? currentStep.target.cell
      : null;

  let highlightCell: number | null = null;
  let highlightTone: "good" | "bad" | "neutral" = "neutral";
  if (resolved) {
    if (hero.service === "recruit" && recruitedOption?.origin != null) {
      highlightCell = recruitedOption.origin;
      highlightTone = "good";
    } else if (hero.service === "revive" && hero.revived.length > 0) {
      const lastRevived = state.rest_options.find((p) => p.id === hero.revived[hero.revived.length - 1]);
      if (lastRevived?.origin != null) {
        highlightCell = lastRevived.origin;
        highlightTone = "good";
      }
    } else if (hero.service === "duel") {
      highlightCell = hero.participant.cell;
      highlightTone = hero.won ? "good" : "bad";
    } else if (hero.service === "minefield") {
      highlightCell = hero.target.cell;
      highlightTone = "bad";
    }
  }

  // Revive confirmation popover payload (strictly gated by hero.targets).
  const selectedReviveGhost =
    choosing && hero.service === "revive" && selectedGhostId !== null && targetIds?.has(selectedGhostId)
      ? deadGhosts.find((p) => p.id === selectedGhostId) ?? null
      : null;

  const reviveConfirm =
    selectedReviveGhost && hero.service === "revive"
      ? {
          ghost: selectedReviveGhost,
          cost: hero.cost,
          remaining: hero.remaining,
          canAfford: state.gold >= hero.cost,
          busy: busy || isPresenting,
          onConfirm: () => {
            const originCell = selectedReviveGhost.origin;
            if (
              dispatchGuarded(
                heroEventCommand(event, { type: "revive", piece_id: selectedReviveGhost.id }),
              )
            ) {
              if (originCell !== null) setRevivedCell(originCell);
              setSelectedGhostId(null);
            }
          },
          onCancel: () => setSelectedGhostId(null),
        }
      : null;

  // Loss effect lookup for minefield / ambush defeat (pre-removal info).
  const lossEffect = event.result?.effects.find(
    (effect): effect is Extract<EventEffect, { kind: "piece_loss" }> =>
      effect.kind === "piece_loss",
  );

  // Idle hover instructions by service.
  const idleCopy = (() => {
    if (isPresenting) {
      return {
        title: "이벤트 진행 중",
        body: "연출이 끝나면 확정된 결과와 다음 행동을 확인할 수 있습니다.",
      };
    }
    switch (hero.service) {
      case "recruit":
        return {
          title: "구조 후보 영입",
          body: "오른쪽 기물 아이콘을 드래그해 아군 진형(강조된 칸)에 배치하세요. 기존 기물 위에 올리면 교체됩니다.",
        };
      case "enhance":
        return {
          title: "기물 강화",
          body: "강조된 아군 기물을 좌클릭하면 전체 화면 강화 트리가 열립니다. 상단 바에서 진화석 변환·추출도 가능합니다.",
        };
      case "revive":
        return hero.targets.length > 0
          ? {
              title: "영혼 부활",
              body: "영혼으로 빛나는 사망 기물을 선택해 원래 위치에 부활시키세요.",
            }
          : {
              title: "부활 대상 없음",
              body:
                deadCount === 0
                  ? "전사한 아군 기물이 없어 부활할 영혼이 없습니다. 원정 경로로 돌아가세요."
                  : "사망 기물의 원래 칸이 다른 기물로 점유되어 부활할 수 없습니다. 원정 경로로 돌아가세요.",
            };
      case "sacrifice":
        return {
          title: "제물 선택",
          body: "체스판에서 제물로 바칠 비로얄 아군 기물을 클릭해 선택하거나 해제하세요.",
        };
      case "duel":
        return {
          title: "매복 교전 결과",
          body: "전투가 종료되어 원래 부대 진형으로 복귀했습니다.",
        };
      case "minefield":
        return {
          title: "지뢰밭 폭발 결과",
          body: "폭발 지점에 남아 있는 사망 영혼은 향후 부활할 수 있습니다.",
        };
      default:
        return { title: "부대 현황", body: "현재 부대 배치입니다." };
    }
  })();

  const renderLeftPanel = () => (
    <aside className="hero-event-side-col" aria-label="이벤트 상태 및 정보">
      <div className="hero-event-squad-card">
        <span className="hero-event-side-eyebrow">부대 현황</span>
        <div className="hero-rest-summary-pills">
          <span className="hero-rest-pill is-alive">생존 {aliveCount}기</span>
          {deadCount > 0 && <span className="hero-rest-pill is-dead">전사 {deadCount}기</span>}
        </div>
      </div>

      {/* Enhance context card */}
      {hero.service === "enhance" && (
        <div className="hero-event-service-card is-positive-tone">
          <div className="hero-event-service-head">
            <strong>강화 안내</strong>
            <span className="hero-event-count-pill">강화 가능 {hero.targets.length}기</span>
          </div>
          {hero.stones_gained > 0 && (
            <div className="hero-event-stone-badge">
              <ItemIcon image={HERO_ITEM_IDS.perfectEvolution} />
              <span>진입 획득: 완전한 진화석 +{hero.stones_gained}</span>
            </div>
          )}
          <p className="hero-event-service-note">
            {hero.targets.length > 0
              ? "보드에서 강조된 기물을 클릭해 강화 트리를 확인하세요. 강화 없이 떠날 수도 있습니다."
              : "현재 강화 조건을 충족한 아군 기물이 없습니다."}
          </p>
        </div>
      )}

      {/* Revive context & selectable list */}
      {hero.service === "revive" && (
        <div className="hero-event-service-card is-positive-tone">
          <div className="hero-event-service-head">
            <strong>기도의 제단</strong>
            <span className="hero-event-count-pill">
              남은 횟수 {hero.remaining}회 · {hero.cost === 0 ? "무료 (0G)" : `${hero.cost}G`}
            </span>
          </div>
          {choosing && hero.targets.length > 0 ? (
            <div className="hero-prayer-list" role="group" aria-label="부활 가능한 기물">
              {hero.targets.map((id) => {
                const opt = state.rest_options.find((p) => p.id === id);
                if (!opt) return null;
                const active = selectedGhostId === id;
                return (
                  <button
                    key={id}
                    type="button"
                    className={`hero-prayer-option ${active ? "is-selected" : ""}`}
                    aria-pressed={active}
                    onClick={() => setSelectedGhostId((cur) => (cur === id ? null : id))}
                  >
                    <PieceImage pieceKey={opt.key} owner={0} name={opt.name} />
                    <div>
                      <strong>{opt.name}</strong>
                      <small>
                        {opt.square.toUpperCase()}
                        {opt.upgrades.length > 0 ? ` · ${opt.upgrades.length}강` : ""}
                      </small>
                    </div>
                  </button>
                );
              })}
            </div>
          ) : resolved && hero.revived.length > 0 ? (
            <div className="hero-event-outcome-list">
              {hero.revived.map((id) => {
                const opt = state.rest_options.find((p) => p.id === id);
                return (
                  <div key={id} className="hero-event-outcome-chip is-good">
                    {opt && <PieceImage pieceKey={opt.key} owner={0} name={opt.name} />}
                    <span>{opt ? `${opt.name} (${opt.square.toUpperCase()})` : `#${id}`} 부활 완료</span>
                  </div>
                );
              })}
            </div>
          ) : (
            <div className="hero-prayer-empty-notice" role="status">
              <strong>부활 가능한 기물이 없습니다.</strong>
              <p>
                {deadCount === 0
                  ? "현재 부대에 전사한 기물이 없어 무료 부활을 사용할 수 없습니다. 원정 경로로 돌아가세요."
                  : "전사한 기물의 원래 위치가 다른 기물로 채워져 있어 지금 부활시킬 수 없습니다. 원정 경로로 돌아가세요."}
              </p>
            </div>
          )}
        </div>
      )}

      {/* Sacrifice altar controls */}
      {hero.service === "sacrifice" && (
        <div className="hero-event-service-card is-sacrifice-tone">
          <div className="hero-event-service-head">
            <strong>제물의 제단</strong>
            <span className="hero-event-count-pill">
              기물당 진화석 {hero.stones_per_piece}개
            </span>
          </div>

          {choosing && (
            <>
              <div className="hero-sacrifice-stats">
                <div>
                  <span>선택한 제물</span>
                  <strong>{selectedSacrificeIds.length}기</strong>
                </div>
                <div>
                  <span>예상 획득</span>
                  <strong className="hero-sacrifice-reward-preview">
                    <ItemIcon image={HERO_ITEM_IDS.perfectEvolution} />
                    {selectedSacrificeIds.length * hero.stones_per_piece}개
                  </strong>
                </div>
              </div>

              {selectedSacrificeIds.length > 0 && (
                <div className="hero-sacrifice-selected-list" aria-label="선택된 제물 목록">
                  {selectedSacrificeIds.map((id) => {
                    const opt = state.rest_options.find((p) => p.id === id);
                    if (!opt) return null;
                    return (
                      <button
                        key={id}
                        type="button"
                        className="hero-sacrifice-chip"
                        title="클릭하여 선택 해제"
                        onClick={() => {
                          setConfirmingSacrifice(false);
                          setSelectedSacrificeIds((cur) => cur.filter((item) => item !== id));
                        }}
                      >
                        <PieceImage pieceKey={opt.key} owner={0} name={opt.name} />
                        <span>{opt.name}</span>
                        <small>{opt.square.toUpperCase()} ×</small>
                      </button>
                    );
                  })}
                </div>
              )}

              <p className="hero-sacrifice-warning" role="note">
                ⚠ 제물로 바친 기물은 부대에서 <strong>영구 제거</strong>되며, 사망 목록에 남지 않아 <strong>부활할 수 없습니다</strong>.
              </p>

              {confirmingSacrifice ? (
                <div className="hero-sacrifice-confirm-box" role="alertdialog" aria-label="제물 최종 확인">
                  <p>
                    선택한 <strong>{selectedSacrificeIds.length}기</strong>를 영구 제거하고{" "}
                    <strong>완전한 진화석 {selectedSacrificeIds.length * hero.stones_per_piece}개</strong>를 획득하시겠습니까?
                  </p>
                  <div className="hero-sacrifice-actions">
                    <button
                      type="button"
                      className="primary hero-sacrifice-commit-btn"
                      disabled={busy}
                      onClick={() =>
                        dispatchGuarded(
                          heroEventCommand(event, {
                            type: "sacrifice",
                            piece_ids: selectedSacrificeIds,
                          }),
                        )
                      }
                    >
                      제물 확정
                    </button>
                    <button
                      type="button"
                      className="hero-board-pop-cancel"
                      disabled={busy}
                      onClick={() => setConfirmingSacrifice(false)}
                    >
                      취소
                    </button>
                  </div>
                </div>
              ) : (
                <div className="hero-sacrifice-actions">
                  <button
                    type="button"
                    className="primary hero-sacrifice-commit-btn"
                    disabled={busy || selectedSacrificeIds.length === 0}
                    onClick={() => setConfirmingSacrifice(true)}
                  >
                    제물 바치기 ({selectedSacrificeIds.length}기)
                  </button>
                  <button
                    type="button"
                    className="hero-board-pop-cancel"
                    disabled={busy || selectedSacrificeIds.length === 0}
                    onClick={() => setSelectedSacrificeIds([])}
                  >
                    선택 취소
                  </button>
                </div>
              )}

              {hero.targets.length === 0 && (
                <p className="hero-event-service-note">
                  제물로 바칠 수 있는 생존 비로얄 기물이 없습니다.
                </p>
              )}
            </>
          )}

          {resolved && (
            <div className="hero-sacrifice-resolved-summary">
              <div className="hero-sacrifice-reward-banner">
                <ItemIcon image={HERO_ITEM_IDS.perfectEvolution} />
                <div>
                  <strong>완전한 진화석 {hero.stones_gained}개 획득</strong>
                  <small>제물 {hero.count}기 영구 제거 완료</small>
                </div>
              </div>
              {hero.sacrificed.length > 0 && (
                <div className="hero-event-outcome-list">
                  {hero.sacrificed.map((piece) => (
                    <div key={piece.id} className="hero-event-outcome-chip is-permanent">
                      <PieceImage pieceKey={piece.key} owner={0} name={piece.name} />
                      <div>
                        <strong>
                          {piece.name}
                          {piece.cell !== null ? ` (${cellSquareName(piece.cell).toUpperCase()})` : ""}
                        </strong>
                        <small>영구 제거 · 부활 불가</small>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>
      )}

      {/* Ambush resolved summary */}
      {hero.service === "duel" && resolved && (
        <div className={`hero-event-service-card ${hero.won ? "is-positive-tone" : "is-danger-tone"}`}>
          <div className="hero-event-service-head">
            <strong>{hero.won ? "기습 격퇴" : "교전 패배"}</strong>
            <span className={`hero-death-type-pill ${hero.won ? "is-survived" : "is-revivable"}`}>
              {hero.won ? "생존 복귀" : "일반 사망 · 부활 가능"}
            </span>
          </div>
          <div className="hero-ambush-summary-pair">
            <div className="hero-ambush-unit">
              <PieceImage
                pieceKey={lossEffect?.before.key ?? hero.participant.key}
                owner={0}
                name={lossEffect?.before.name ?? hero.participant.name}
              />
              <strong>{lossEffect?.before.name ?? hero.participant.name}</strong>
              <small>
                {(lossEffect?.before.cell ?? hero.participant.cell) !== null
                  ? `원래 위치 ${cellSquareName((lossEffect?.before.cell ?? hero.participant.cell)!).toUpperCase()}`
                  : ""}
              </small>
            </div>
            <span aria-hidden="true">VS</span>
            <div className="hero-ambush-unit is-enemy">
              <PieceImage pieceKey={hero.enemy.key} owner={1} name={hero.enemy.name} />
              <strong>{hero.enemy.name}</strong>
              <small>적 매복 기물</small>
            </div>
          </div>
          {!hero.won && (
            <p className="hero-event-service-note">
              일반 사망으로 처리되어 휴식 공간, 기도의 방 또는 보스 격파 시 부활할 수 있습니다.
            </p>
          )}
        </div>
      )}

      {/* Minefield resolved summary */}
      {hero.service === "minefield" && resolved && (() => {
        const victim = lossEffect?.before ?? hero.target;
        return (
          <div className="hero-event-service-card is-danger-tone">
            <div className="hero-event-service-head">
              <strong>피해 기물 확인</strong>
              <span className="hero-death-type-pill is-revivable">일반 사망 · 부활 가능</span>
            </div>
            <div className="hero-event-outcome-chip is-bad">
              <PieceImage pieceKey={victim.key} owner={0} name={victim.name} />
              <div>
                <strong>
                  {victim.name}
                  {victim.cell !== null ? ` (${cellSquareName(victim.cell).toUpperCase()})` : ""}
                </strong>
                <small>지뢰 폭발로 사망 · 휴식/기도의 방에서 부활 가능</small>
              </div>
            </div>
          </div>
        );
      })()}

      {/* Hover inspector card */}
      <div className="hero-rest-hover-card hero-event-hover-card" aria-live="polite">
        {renderHoverSummary(hoveredInfo, state, compendiumPieces, idleCopy.title, idleCopy.body)}
      </div>
    </aside>
  );

  const renderPresentationSpotlight = () => {
    if (!currentStep) return null;

    if (currentStep.kind === "hero_stone_gain") {
      return (
        <div className="hero-event-ceremony-card is-stone-gain" role="status">
          <span className="hero-ceremony-kicker">유물 및 재료 획득</span>
          <div className="hero-stone-gain-orb">
            <div className="hero-stone-gain-halo" aria-hidden="true" />
            <ItemIcon image={currentStep.itemId} />
            <span className="hero-stone-gain-plus">+{currentStep.count}</span>
          </div>
          <strong>완전한 진화석 {currentStep.count}개 획득!</strong>
          <p>강화 트리에서 100% 확률로 확정 진화에 사용할 수 있습니다.</p>
        </div>
      );
    }

    if (
      currentStep.kind === "hero_sacrifice_mark" ||
      currentStep.kind === "hero_sacrifice_incinerate"
    ) {
      return (
        <div className="hero-event-ceremony-card is-sacrifice-burn" role="status">
          <span className="hero-ceremony-kicker">
            {currentStep.kind === "hero_sacrifice_mark" ? "제단 의식 개시" : "제물 소멸 중"}
          </span>
          <div className="hero-ceremony-piece-row">
            {currentStep.sacrificed.map((piece) => (
              <div key={piece.id} className="hero-ceremony-piece-chip is-burning">
                <PieceImage pieceKey={piece.key} owner={0} name={piece.name} />
                <span>{piece.name}</span>
              </div>
            ))}
          </div>
          <strong>
            {currentStep.kind === "hero_sacrifice_mark"
              ? `제물 ${currentStep.sacrificed.length}기를 제단에 올렸습니다…`
              : "선택한 기물들이 영구히 소각되고 있습니다…"}
          </strong>
          <p>영구 제거된 기물은 다시 부활시킬 수 없습니다.</p>
        </div>
      );
    }

    if (currentStep.kind === "hero_sacrifice_reward") {
      return (
        <div className="hero-event-ceremony-card is-stone-gain" role="status">
          <span className="hero-ceremony-kicker">제물 정화 완료</span>
          <div className="hero-stone-gain-orb">
            <div className="hero-stone-gain-halo" aria-hidden="true" />
            <ItemIcon image={HERO_ITEM_IDS.perfectEvolution} />
            <span className="hero-stone-gain-plus">+{currentStep.stonesGained}</span>
          </div>
          <strong>완전한 진화석 {currentStep.stonesGained}개 획득!</strong>
          <p>제물 {currentStep.count}기의 힘이 진화석으로 응축되었습니다.</p>
        </div>
      );
    }

    if (currentStep.kind === "hero_ambush_roulette") {
      return (
        <div className="hero-event-ceremony-card is-danger-ceremony" role="status">
          <span className="hero-ceremony-kicker">적 기습 · 단독 교전 추첨</span>
          <div className="hero-roulette-strip">
            {currentStep.candidates.map((piece) => {
              const isCurrent =
                activeRoulette.currentCell !== null && piece.cell === activeRoulette.currentCell;
              const isWinner = activeRoulette.locked && piece.id === currentStep.winner.id;
              return (
                <div
                  key={piece.id}
                  className={`hero-roulette-chip ${isCurrent ? "is-active" : ""} ${isWinner ? "is-winner" : ""} ${activeRoulette.locked && !isWinner ? "is-dimmed" : ""}`}
                >
                  <PieceImage pieceKey={piece.key} owner={0} name={piece.name} />
                  <span>{piece.name}</span>
                </div>
              );
            })}
          </div>
          <strong>
            {activeRoulette.locked
              ? `${currentStep.winner.name} 선정!`
              : "전선에 고립될 아군 기물 추첨 중…"}
          </strong>
        </div>
      );
    }

    if (currentStep.kind === "hero_ambush_matchup") {
      return (
        <div className="hero-event-ceremony-card is-ambush-matchup" role="status">
          <span className="hero-ceremony-kicker">1:1 매복 교전 개시</span>
          <div className="hero-ambush-versus">
            <div className="hero-ambush-fighter is-ally">
              <PieceImage
                pieceKey={currentStep.participant.key}
                owner={0}
                name={currentStep.participant.name}
              />
              <strong>{currentStep.participant.name}</strong>
              <small>배치 위치 {cellSquareName(currentStep.startCell).toUpperCase()}</small>
            </div>
            <span className="hero-ambush-vs-badge">VS</span>
            <div className="hero-ambush-fighter is-enemy">
              <PieceImage pieceKey={currentStep.enemy.key} owner={1} name={currentStep.enemy.name} />
              <strong>{currentStep.enemy.name}</strong>
              <small>
                {currentStep.enemy.cell !== null
                  ? `적 위치 ${cellSquareName(currentStep.enemy.cell).toUpperCase()}`
                  : "적 기물"}
              </small>
            </div>
          </div>
          <strong>전투 화면으로 전환합니다…</strong>
        </div>
      );
    }

    if (currentStep.kind === "hero_ambush_defeat") {
      return (
        <div className="hero-event-ceremony-card is-danger-ceremony" role="status">
          <span className="hero-ceremony-kicker">교전 패배</span>
          <div className="hero-ceremony-piece-row">
            <div className="hero-ceremony-piece-chip is-shattered">
              <PieceImage
                pieceKey={currentStep.target.key}
                owner={0}
                name={currentStep.target.name}
              />
              <span>{currentStep.target.name}</span>
            </div>
          </div>
          <strong>{currentStep.target.name}이(가) 기습에서 쓰러졌습니다.</strong>
          <p>부대로 복귀하며, 사망한 기물은 추후 부활시킬 수 있습니다.</p>
        </div>
      );
    }

    if (currentStep.kind === "hero_minefield_roulette") {
      return (
        <div className="hero-event-ceremony-card is-danger-ceremony" role="status">
          <span className="hero-ceremony-kicker">매설 지뢰 감지</span>
          <div className="hero-roulette-strip">
            {currentStep.candidates.map((piece) => {
              const isCurrent =
                activeRoulette.currentCell !== null && piece.cell === activeRoulette.currentCell;
              const isWinner = activeRoulette.locked && piece.id === currentStep.target.id;
              return (
                <div
                  key={piece.id}
                  className={`hero-roulette-chip ${isCurrent ? "is-active" : ""} ${isWinner ? "is-winner" : ""} ${activeRoulette.locked && !isWinner ? "is-dimmed" : ""}`}
                >
                  <PieceImage pieceKey={piece.key} owner={0} name={piece.name} />
                  <span>{piece.name}</span>
                </div>
              );
            })}
          </div>
          <strong>
            {activeRoulette.locked
              ? `${currentStep.target.name} 발밑에서 기폭 신호 감지!`
              : "위험 구역 탐색 중…"}
          </strong>
        </div>
      );
    }

    if (currentStep.kind === "hero_minefield_explode") {
      return (
        <div className="hero-event-ceremony-card is-mine-explosion" role="status">
          <span className="hero-ceremony-kicker">지뢰 기폭!</span>
          <div className="hero-ceremony-piece-row">
            <div className="hero-ceremony-piece-chip is-shattered">
              <PieceImage
                pieceKey={currentStep.target.key}
                owner={0}
                name={currentStep.target.name}
              />
              <span>{currentStep.target.name}</span>
            </div>
          </div>
          <strong>
            {currentStep.target.name}이(가){" "}
            {currentStep.target.cell !== null
              ? `${cellSquareName(currentStep.target.cell).toUpperCase()} 칸에서 `
              : ""}
            폭발에 휘말렸습니다!
          </strong>
          <p>일반 사망으로 처리되며, 추후 부활시킬 수 있습니다.</p>
        </div>
      );
    }

    return null;
  };

  return (
    <section
      className="event-scene hero-event-scene"
      data-event-kind={event.kind}
      data-event-category={hero.category}
      data-event-service={hero.service}
      data-event-stage={isPresenting ? "animating" : event.stage}
      style={
        {
          "--event-accent": theme.accent,
          "--event-glow": theme.glow,
          "--event-surface": theme.surface,
        } as CSSProperties
      }
      aria-live="polite"
    >
      <div className="event-scene-backdrop" aria-hidden="true" />

      <div className="hero-event-shell">
        <header className="hero-event-header">
          <div className="hero-event-header-top">
            <p className="eyebrow">{theme.eyebrow}</p>
            <div className="hero-event-pills">
              <span className="hero-event-category-pill" data-category={hero.category}>
                {theme.label}
              </span>
              <span className="hero-event-stage-pill" data-stage={event.stage}>
                {isPresenting ? "연출 진행" : STAGE_LABELS[event.stage]}
              </span>
            </div>
          </div>
          <h2>{event.title}</h2>
          <p className="event-narrative-copy">{event.description}</p>
        </header>

        {hero.service === "enhance" && (
          <div className="hero-event-topbar">
            <HeroConsumableBar
              state={state}
              send={dispatchGuarded}
              busy={busy || isPresenting || upgradeTarget !== null || !choosing}
              variant="upgrade"
            />
          </div>
        )}

        {hero.service === "sacrifice" && (
          <div className="hero-event-topbar">
            <div
              className="hero-consumable-bar is-upgrade"
              role="region"
              aria-label="보유 진화석 현황"
            >
              <div className="hero-consumable-chips">
                {[HERO_ITEM_IDS.imperfectEvolution, HERO_ITEM_IDS.perfectEvolution].map((id) => {
                  const held = state.inventory.find((item) => item.id === id);
                  const count = held?.quantity ?? 0;
                  const name = held?.name ?? HERO_ITEM_FALLBACK_NAMES[id] ?? id;
                  return (
                    <div
                      key={id}
                      className={`hero-consumable-chip ${count === 0 ? "is-empty" : ""}`}
                      data-item-id={id}
                      title={held?.description ?? name}
                    >
                      <ItemIcon image={id} />
                      <span className="hero-consumable-name">{name}</span>
                      <strong className="hero-consumable-qty">{count}</strong>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        )}

        {isPresenting && eventPresentation && (
          <div className="event-ceremony-toolbar hero-event-ceremony-bar">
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
        )}

        {isPresenting && renderPresentationSpotlight()}

        <div
          className={`hero-event-stage-grid ${
            hero.service === "recruit" ? "has-right-dock" : "no-right-dock"
          }`}
        >
          {renderLeftPanel()}

          <div className="hero-event-board-col">
            <HeroEventBoard
              pieces={state.next_battle_pieces}
              deadGhosts={deadGhosts}
              mode={boardMode}
              boardRef={boardRef}
              targetIds={targetIds}
              selectedIds={selectedSacrificeSet}
              selectedGhostId={selectedGhostId}
              drag={hero.service === "recruit" ? recruitDrag : undefined}
              placements={hero.service === "recruit" ? hero.placements : []}
              reviveConfirm={reviveConfirm}
              landingCell={landingCell}
              revivedCell={revivedCell}
              rouletteCell={rouletteCell}
              lockedCell={lockedCell}
              explodingCell={explodingCell}
              dyingCell={dyingCell}
              markedCells={markedSacrificeCells}
              incineratingCells={incineratingCells}
              hiddenPieceIds={hiddenPieceIds}
              highlightCell={highlightCell}
              highlightTone={highlightTone}
              inspectingPieceId={inspection?.piece.id ?? null}
              onClickLiving={(piece, rect) => {
                if (!choosing) return;
                if (hero.service === "enhance") {
                  setUpgradeTarget({ pieceId: piece.id, entryRect: rect });
                } else if (hero.service === "sacrifice") {
                  setConfirmingSacrifice(false);
                  setSelectedSacrificeIds((cur) =>
                    cur.includes(piece.id)
                      ? cur.filter((id) => id !== piece.id)
                      : [...cur, piece.id],
                  );
                }
              }}
              onClickGhost={(ghost) => {
                if (!choosing || hero.service !== "revive") return;
                setSelectedGhostId((cur) => (cur === ghost.id ? null : ghost.id));
              }}
              onInspectLiving={inspectLivingPiece}
              onInspectDead={inspectDeadOption}
              onHoverInfo={setHoveredInfo}
            />
          </div>

          {hero.service === "recruit" && (
            <HeroRecruitDock
              state={state}
              offers={recruitOffers}
              recruitDone={recruitDone}
              recruitedKind={recruitedOption?.kind ?? null}
              hasFreeSlot={hero.placements.some((p) => p.replace_id === null)}
              title="구조 후보"
              badgeText={recruitDone ? "영입 완료" : "무료 1회"}
              allowSkip={false}
              idleNote="구조할 기물을 보드의 배치 가능 칸으로 드래그하세요."
              doneNote="구조한 기물을 영입했습니다. 다른 후보는 선택할 수 없습니다."
              disabled={busy || isPresenting || !choosing}
              compendiumPieces={compendiumPieces}
              drag={recruitDrag}
              dragPrompt={dragPrompt}
              send={dispatchGuarded}
              onInspectOffer={inspectRecruitOffer}
            />
          )}
        </div>

        {!isPresenting && event.result && (
          <div className="hero-event-resolved-panel">
            <p className="event-result" role="status">
              {event.result.message}
            </p>
          </div>
        )}

        {!isPresenting && !isCompleted && event.choices.length > 0 && (
          <div className="hero-event-footer">
            {event.choices.map((choice) => (
              <button
                key={choice.id}
                type="button"
                className="primary large hero-event-choice-btn"
                disabled={busy || choice.disabled}
                onClick={() =>
                  dispatchGuarded({
                    type: "event_choice",
                    instance_id: event.instance_id,
                    choice: choice.id,
                  })
                }
              >
                <span>{choice.label}</span>
                <span aria-hidden="true">→</span>
              </button>
            ))}
          </div>
        )}
      </div>

      {hero.service === "recruit" && recruitDrag.overlay}

      {upgradeTarget && hero.service === "enhance" && choosing && (
        <HeroUpgradeScreen
          state={state}
          pieceId={upgradeTarget.pieceId}
          entryRect={upgradeTarget.entryRect}
          compendiumPieces={compendiumPieces}
          blocked={busy || inspection !== null}
          backLabel="방으로 돌아가기"
          send={dispatchGuarded}
          onInspectPiece={inspectTreePiece}
          onBack={() => setUpgradeTarget(null)}
        />
      )}

      {inspection && (
        <PieceInspectionScreen
          key={inspection.piece.id}
          piece={inspection.piece}
          sourceRect={inspection.sourceRect}
          getSourceRect={getInspectSourceRect}
          compendiumPieces={compendiumPieces}
          encounterStatuses={encounterStatuses}
          state={state}
          onClosed={() => setInspection(null)}
        />
      )}
    </section>
  );
}
