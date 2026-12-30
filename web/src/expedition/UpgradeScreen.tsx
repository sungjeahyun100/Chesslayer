import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import { createPortal } from "react-dom";
import type { CompendiumPiece } from "../Compendium";
import { ItemIcon } from "../ContentArt";
import { PieceImage } from "../PieceImage";
import { UpgradeTreeCanvas, type UpgradeTreeRolloutContext } from "../components/UpgradeTreeCanvas";
import type { Command, Piece, Snapshot } from "../types";
import { upgradeEdgeKey } from "../upgradeTree";
import { ConsumableBar } from "./ConsumableBar";
import {
  buildSyntheticInspectPiece,
  getGrowthView,
  growthCommand,
  ITEM_FALLBACK_NAMES,
  ITEM_IDS,
  summarizePieceDiff,
} from "./expeditionView";

const { imperfectEvolution, perfectEvolution } = ITEM_IDS;

type AnimPhase = "idle" | "channeling" | "success" | "failure";

interface FlyingStone {
  id: number;
  itemId: string;
  startX: number;
  startY: number;
  endX: number;
  endY: number;
  delayMs: number;
}

interface PendingEvolve {
  beforeSnapshot: Snapshot;
  pieceId: number;
  beforeKind: number;
  beforeKey: string;
  targetKind: number;
  targetKey: string;
  targetName: string;
  isSure: boolean;
  startRects: { x: number; y: number }[];
}

export function UpgradeScreen({
  state,
  pieceId,
  entryRect,
  compendiumPieces,
  blocked = false,
  backLabel = "허브로 돌아가기",
  send,
  onInspectPiece,
  onBack,
}: {
  state: Snapshot;
  pieceId: number;
  entryRect: DOMRect | null;
  compendiumPieces: CompendiumPiece[];
  blocked?: boolean;
  backLabel?: string;
  send: (command: Command) => boolean;
  onInspectPiece: (piece: Piece, sourceRect: DOMRect | null, lookupKey: string) => void;
  onBack: () => void;
}) {
  const growth = getGrowthView(state);
  const piece = state.rest_options.find((p) => p.id === pieceId);
  const boardPiece = state.next_battle_pieces.find((p) => p.id === pieceId);

  const [selectedKind, setSelectedKind] = useState<number | null>(null);
  const [focusedTarget, setFocusedTarget] = useState<number | null>(null);
  const [imperfectSlots, setImperfectSlots] = useState(0);
  const [usePerfect, setUsePerfect] = useState(false);
  const [animPhase, setAnimPhase] = useState<AnimPhase>("idle");
  const [channelOverrideKey, setChannelOverrideKey] = useState<string | null>(null);
  const [flyingStones, setFlyingStones] = useState<FlyingStone[]>([]);
  const [flyingActive, setFlyingActive] = useState(false);
  const [pulsingEdgeKey, setPulsingEdgeKey] = useState<string | null>(null);
  const [treeNotice, setTreeNotice] = useState<{ kind: "success" | "info"; text: string } | null>(null);
  const [slotPopKey, setSlotPopKey] = useState(0);
  const [entryMorphActive, setEntryMorphActive] = useState(false);

  const entryMorphRef = useRef<HTMLDivElement>(null);
  const focusPanelRef = useRef<HTMLElement>(null);
  const focusOrbRectRef = useRef<DOMRect | null>(null);
  const executingRef = useRef(false);
  const pendingRef = useRef<PendingEvolve | null>(null);
  const timersRef = useRef<number[]>([]);

  const scheduleTimer = useCallback((fn: () => void, ms: number) => {
    const id = window.setTimeout(() => {
      timersRef.current = timersRef.current.filter((item) => item !== id);
      fn();
    }, ms);
    timersRef.current.push(id);
    return id;
  }, []);

  useEffect(() => {
    return () => {
      for (const id of timersRef.current) window.clearTimeout(id);
      timersRef.current = [];
    };
  }, []);

  // Lock page scroll while full-screen tree is mounted.
  useEffect(() => {
    const prev = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    return () => {
      document.body.style.overflow = prev;
    };
  }, []);

  // Entry zoom morph from board piece rect into full-screen upgrade sanctuary.
  useLayoutEffect(() => {
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (reducedMotion || !entryRect) return;
    setEntryMorphActive(true);
    const el = entryMorphRef.current;
    let raf1 = 0;
    let raf2 = 0;
    let doneTimer = 0;
    if (el) {
      el.style.left = `${entryRect.left}px`;
      el.style.top = `${entryRect.top}px`;
      el.style.width = `${entryRect.width}px`;
      el.style.height = `${entryRect.height}px`;
      raf1 = window.requestAnimationFrame(() => {
        raf2 = window.requestAnimationFrame(() => {
          if (!entryMorphRef.current) return;
          const targetSize = 112;
          entryMorphRef.current.style.left = `${window.innerWidth / 2 - targetSize / 2}px`;
          entryMorphRef.current.style.top = `${window.innerHeight / 2 - targetSize / 2}px`;
          entryMorphRef.current.style.width = `${targetSize}px`;
          entryMorphRef.current.style.height = `${targetSize}px`;
          entryMorphRef.current.style.opacity = "0";
        });
      });
    }
    doneTimer = window.setTimeout(() => setEntryMorphActive(false), 280);
    return () => {
      window.cancelAnimationFrame(raf1);
      window.cancelAnimationFrame(raf2);
      window.clearTimeout(doneTimer);
    };
  }, [entryRect]);

  // If the piece disappears or dies (e.g. debugger reset), return cleanly to hub.
  useEffect(() => {
    if (!piece || piece.dead || !growth) {
      onBack();
    }
  }, [piece, growth, onBack]);

  const itemName = useCallback(
    (id: string) =>
      state.inventory.find((item) => item.id === id)?.name
      ?? ITEM_FALLBACK_NAMES[id]
      ?? id,
    [state.inventory],
  );
  const quantity = useCallback(
    (id: string) => state.inventory.find((item) => item.id === id)?.quantity ?? 0,
    [state.inventory],
  );

  const ownedImperfect = quantity(imperfectEvolution);
  const ownedPerfect = quantity(perfectEvolution);
  const canAffordAny = ownedImperfect >= 1 || ownedPerfect >= 1;
  const evolveDone = state.phase === "rest"
    ? state.rest?.evolve_done === true
    : state.event?.service === "enhance" && state.event.remaining <= 0;
  const upgradeLockReason = evolveDone ? "이번 방문의 강화 기회를 모두 사용했습니다." : undefined;

  // Clamp temporary stone slots if inventory changed (e.g. conversion or extraction).
  useEffect(() => {
    if (animPhase !== "idle") return;
    if (imperfectSlots > ownedImperfect) {
      setImperfectSlots(Math.min(3, ownedImperfect));
    }
    if (usePerfect && ownedPerfect < 1) {
      setUsePerfect(false);
    }
  }, [ownedImperfect, ownedPerfect, imperfectSlots, usePerfect, animPhase]);

  const leaveFocusToTree = useCallback(() => {
    if (animPhase === "channeling" || animPhase === "success") return;
    setFocusedTarget(null);
    setImperfectSlots(0);
    setUsePerfect(false);
    setAnimPhase("idle");
    setChannelOverrideKey(null);
  }, [animPhase]);

  // Hierarchical ESC handling inside full-screen upgrade screen.
  useEffect(() => {
    if (blocked) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      if (animPhase === "channeling" || animPhase === "success") return;
      if (focusedTarget !== null) {
        leaveFocusToTree();
      } else if (selectedKind !== null) {
        setSelectedKind(null);
      } else {
        onBack();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [blocked, animPhase, focusedTarget, selectedKind, leaveFocusToTree, onBack]);

  // Resolve backend evolution outcome when a new Snapshot arrives after dispatching evolve.
  useEffect(() => {
    const pending = pendingRef.current;
    if (!pending || state === pending.beforeSnapshot) return;
    pendingRef.current = null;

    const updated = state.rest_options.find((p) => p.id === pending.pieceId);
    const succeeded = Boolean(updated && updated.kind === pending.targetKind);
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

    if (reducedMotion) {
      setFlyingStones([]);
      setFlyingActive(false);
      setChannelOverrideKey(null);
      setImperfectSlots(0);
      setUsePerfect(false);
      executingRef.current = false;
      if (succeeded) {
        const edgeKey = upgradeEdgeKey(pending.beforeKind, pending.targetKind);
        setFocusedTarget(null);
        setSelectedKind(null);
        setAnimPhase("idle");
        setPulsingEdgeKey(edgeKey);
        setTreeNotice({
          kind: "success",
          text: `${pending.targetName}(으)로 강화되었습니다.`,
        });
        scheduleTimer(() => setPulsingEdgeKey(null), 900);
      } else {
        setAnimPhase("failure");
      }
      return;
    }

    const orbRect = focusOrbRectRef.current;
    const endX = orbRect ? orbRect.left + orbRect.width / 2 : window.innerWidth * 0.27;
    const endY = orbRect ? orbRect.top + orbRect.height / 2 : window.innerHeight * 0.5;
    const stoneItemId = pending.isSure ? perfectEvolution : imperfectEvolution;

    if (pending.startRects.length > 0) {
      setFlyingStones(
        pending.startRects.map((pt, index) => ({
          id: index + 1,
          itemId: stoneItemId,
          startX: pt.x,
          startY: pt.y,
          endX,
          endY,
          delayMs: index * 65,
        })),
      );
      setFlyingActive(false);
      window.requestAnimationFrame(() => {
        window.requestAnimationFrame(() => setFlyingActive(true));
      });
    }

    const channelMs = pending.isSure ? 420 : 620;
    scheduleTimer(() => {
      setFlyingStones([]);
      setFlyingActive(false);
      setChannelOverrideKey(null);

      if (succeeded) {
        setAnimPhase("success");
        scheduleTimer(() => {
          const edgeKey = upgradeEdgeKey(pending.beforeKind, pending.targetKind);
          setFocusedTarget(null);
          setSelectedKind(null);
          setImperfectSlots(0);
          setUsePerfect(false);
          setAnimPhase("idle");
          setPulsingEdgeKey(edgeKey);
          setTreeNotice({
            kind: "success",
            text: `${pending.targetName}(으)로 강화 완료!`,
          });
          executingRef.current = false;
          scheduleTimer(() => setPulsingEdgeKey(null), 950);
        }, 560);
      } else {
        setAnimPhase("failure");
        setImperfectSlots(0);
        setUsePerfect(false);
        executingRef.current = false;
      }
    }, channelMs);
  }, [state, scheduleTimer]);

  useEffect(() => {
    if (!treeNotice) return;
    const id = window.setTimeout(() => setTreeNotice(null), 3200);
    return () => window.clearTimeout(id);
  }, [treeNotice]);

  const specByKind = useMemo(
    () => new Map(compendiumPieces.map((entry) => [entry.kind, entry])),
    [compendiumPieces],
  );

  if (!piece || piece.dead || !growth) return null;

  const isAnimating = animPhase === "channeling" || animPhase === "success";
  const currentSpec = specByKind.get(piece.kind);
  const currentExtraction = growth.extractions.find((entry) => entry.piece_id === piece.id);
  const focusLocked = isAnimating || evolveDone;

  const focusedEdge = focusedTarget !== null
    ? state.upgrade_paths.find((path) => path.from === piece.kind && path.to === focusedTarget)
    : undefined;
  const focusedSpec = focusedTarget !== null ? specByKind.get(focusedTarget) : undefined;
  const focusDiff = focusedEdge ? summarizePieceDiff(currentSpec, focusedSpec, focusedEdge) : null;

  const activeStoneChoice = usePerfect
    ? growth.evolution_costs.find((c) => c.stone === "perfect" && c.count === 1) ?? null
    : imperfectSlots > 0
      ? growth.evolution_costs.find((c) => c.stone === "imperfect" && c.count === imperfectSlots) ?? null
      : null;

  const imperfectOptions = growth.evolution_costs
    .filter((c) => c.stone === "imperfect")
    .sort((a, b) => a.count - b.count);
  const perfectOption = growth.evolution_costs.find((c) => c.stone === "perfect");

  const focusChargeLevel = usePerfect ? 4 : imperfectSlots;

  const canExecuteFocus = Boolean(
    focusedEdge?.unlocked
    && activeStoneChoice
    && !focusLocked
    && (state.phase === "rest" || state.event?.service === "enhance")
    && (activeStoneChoice.stone === "perfect"
      ? ownedPerfect >= activeStoneChoice.count
      : ownedImperfect >= activeStoneChoice.count),
  );

  function openInspectionForKind(kind: number, rect: DOMRect | null) {
    const spec = specByKind.get(kind);
    const liveMatch = kind === piece!.kind ? boardPiece : undefined;
    if (liveMatch) {
      onInspectPiece(liveMatch, rect, `.ut-node[data-ut-kind="${kind}"] .ut-node-orb`);
      return;
    }
    const edge = state.upgrade_paths.find((p) => p.to === kind || p.from === kind);
    const fallbackName = spec?.name ?? (edge?.to === kind ? edge.to_name : edge?.from_name) ?? piece!.name;
    const fallbackKey = spec?.key ?? (edge?.to === kind ? edge.to_key : edge?.from_key) ?? piece!.key;
    const synthetic = buildSyntheticInspectPiece({
      id: 900000 + kind,
      kind,
      key: fallbackKey,
      name: fallbackName,
      description: spec?.description ?? edge?.effect ?? "",
      square: piece!.square,
      cell: piece!.origin ?? 35,
      spec,
    });
    onInspectPiece(synthetic, rect, `.ut-node[data-ut-kind="${kind}"] .ut-node-orb`);
  }

  function handleEnterFocus(targetKind: number) {
    if (focusLocked) return;
    setFocusedTarget(targetKind);
    setImperfectSlots(0);
    setUsePerfect(false);
    setAnimPhase("idle");
    setChannelOverrideKey(null);
    setTreeNotice(null);
  }

  function handleSlotClick(slotIndex: number) {
    if (focusLocked) return;
    if (animPhase === "failure") setAnimPhase("idle");
    setUsePerfect(false);
    const maxUsable = Math.min(3, ownedImperfect);
    if (slotIndex < imperfectSlots) {
      setImperfectSlots((cur) => Math.max(0, cur - 1));
      setSlotPopKey((k) => k + 1);
    } else if (imperfectSlots < maxUsable) {
      setImperfectSlots((cur) => Math.min(maxUsable, cur + 1));
      setSlotPopKey((k) => k + 1);
    }
  }

  function handleTogglePerfect() {
    if (focusLocked || ownedPerfect < 1) return;
    if (animPhase === "failure") setAnimPhase("idle");
    setUsePerfect((cur) => {
      const next = !cur;
      if (next) setImperfectSlots(0);
      return next;
    });
    setSlotPopKey((k) => k + 1);
  }

  function handleExecuteEvolve() {
    if (!canExecuteFocus || !focusedEdge || !activeStoneChoice || executingRef.current) return;
    executingRef.current = true;

    const panel = focusPanelRef.current;
    const selector =
      activeStoneChoice.stone === "perfect"
        ? ".expedition-perfect-slot.is-filled"
        : ".expedition-stone-slot.is-filled";
    const startRects = panel
      ? [...panel.querySelectorAll<HTMLElement>(selector)].map((el) => {
          const r = el.getBoundingClientRect();
          return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
        })
      : [];

    pendingRef.current = {
      beforeSnapshot: state,
      pieceId: piece!.id,
      beforeKind: piece!.kind,
      beforeKey: piece!.key,
      targetKind: focusedEdge.to,
      targetKey: focusedEdge.to_key,
      targetName: focusedEdge.to_name,
      isSure: activeStoneChoice.chance === 100,
      startRects,
    };

    const accepted = send(growthCommand(state, {
      type: "evolve",
      piece_id: piece!.id,
      target: focusedEdge.to,
      stone: activeStoneChoice.stone,
      count: activeStoneChoice.count,
    }));

    if (!accepted) {
      pendingRef.current = null;
      executingRef.current = false;
      return;
    }

    setAnimPhase("channeling");
    setChannelOverrideKey(piece!.key);
  }

  function renderRollout(ctx: UpgradeTreeRolloutContext) {
    const { node, status, directEdge, onClose } = ctx;
    const lockReason = upgradeLockReason ?? ctx.lockReason;
    const nodeSpec = specByKind.get(node.kind);
    const diff = directEdge ? summarizePieceDiff(currentSpec, nodeSpec, directEdge) : null;
    const canEnhance = status === "available" && Boolean(directEdge) && !focusLocked;

    return (
      <div className="expedition-rollout-body">
        <div className="expedition-rollout-head">
          <div className="expedition-rollout-icon">
            <PieceImage pieceKey={node.key} owner={0} name={node.name} />
          </div>
          <div className="expedition-rollout-titles">
            <strong>{node.name}</strong>
            <span className={`expedition-rollout-badge is-${status}`}>
              {status === "current"
                ? "현재 기물"
                : status === "passed"
                  ? "획득 완료"
                  : status === "available"
                    ? "강화 가능"
                    : status === "insufficient_material"
                      ? "재료 부족"
                      : status === "locked"
                        ? "잠금"
                        : "진입 불가 분기"}
            </span>
          </div>
          <button
            type="button"
            className="expedition-rollout-close"
            aria-label="선택 패널 닫기"
            onClick={onClose}
          >
            ×
          </button>
        </div>

        {diff ? (
          <div className="expedition-rollout-changes">
            {diff.statDeltas.length > 0 && (
              <div className="expedition-rollout-pills">
                {diff.statDeltas.map((delta) => (
                  <span
                    key={delta.label}
                    className={`expedition-diff-pill ${delta.diff > 0 ? "is-up" : "is-down"}`}
                  >
                    {delta.label} {delta.before}→{delta.after} ({delta.diff > 0 ? `+${delta.diff}` : delta.diff})
                  </span>
                ))}
              </div>
            )}
            {diff.movementChanged && diff.movementAfter && (
              <p className="expedition-rollout-move">행마 변경: {diff.movementAfter}</p>
            )}
            {diff.addedAbilities.length > 0 && (
              <div className="expedition-rollout-pills">
                {diff.addedAbilities.map((ab) => (
                  <span key={ab} className="expedition-diff-pill is-ability">
                    + {ab}
                  </span>
                ))}
              </div>
            )}
            <p className="expedition-rollout-desc">{diff.effectText}</p>
          </div>
        ) : (
          <p className="expedition-rollout-desc">
            {nodeSpec?.presentation?.quick_movement
              ? `${nodeSpec.presentation.quick_movement} · `
              : ""}
            {node.description}
          </p>
        )}

        {lockReason && (
          <p className={`expedition-rollout-reason is-${status}`} role="note">
            {lockReason}
          </p>
        )}

        <div className="expedition-rollout-actions">
          {evolveDone || directEdge || status === "available" || status === "insufficient_material" || status === "locked" ? (
            <button
              type="button"
              className="primary expedition-rollout-enhance-btn"
              disabled={!canEnhance}
              onClick={() => handleEnterFocus(node.kind)}
            >
              강화하기
            </button>
          ) : null}
          <button
            type="button"
            className="expedition-rollout-inspect-btn"
            onClick={(event) => {
              const rect = event.currentTarget.closest(".ut-rollout")?.getBoundingClientRect() ?? null;
              openInspectionForKind(node.kind, rect);
            }}
          >
            상세 정보
          </button>
        </div>
      </div>
    );
  }

  return createPortal(
    <section
      className="expedition-upgrade-screen"
      aria-label={`${piece.name} 강화 트리`}
      data-focus-open={focusedTarget !== null ? "true" : undefined}
      data-anim-phase={animPhase}
    >
      <header className="expedition-upgrade-header">
        <div className="expedition-upgrade-nav">
          <button
            type="button"
            className="expedition-upgrade-back-btn"
            disabled={isAnimating}
            onClick={() => {
              if (focusedTarget !== null) leaveFocusToTree();
              else onBack();
            }}
          >
            <span aria-hidden="true">←</span>
            <span>{focusedTarget !== null ? "강화 트리로" : backLabel}</span>
          </button>

          <div className="expedition-upgrade-piece-pill">
            <PieceImage pieceKey={piece.key} owner={0} name={piece.name} />
            <div>
              <strong>{piece.name}</strong>
              <small>
                {piece.square.toUpperCase()}
                {piece.upgrades.length > 0 ? ` · ${piece.upgrades.length}강` : " · 기본"}
              </small>
            </div>
          </div>

          <span
            className={`expedition-rest-pill ${evolveDone ? "is-full" : "is-alive"}`}
            role="status"
          >
            {evolveDone ? "강화 완료 (0/1)" : "강화 기회 1/1"}
          </span>
        </div>

        <ConsumableBar
          state={state}
          send={send}
          activePieceId={piece.id}
          busy={isAnimating}
          variant="upgrade"
        />
      </header>

      {treeNotice && focusedTarget === null && (
        <div className={`expedition-upgrade-toast is-${treeNotice.kind}`} role="status">
          {treeNotice.text}
        </div>
      )}

      <div className="expedition-upgrade-body">
        {state.upgrade_paths.some((p) => p.from === piece.kind || p.to === piece.kind) ? (
          <UpgradeTreeCanvas
            piece={piece}
            paths={state.upgrade_paths}
            acquired={currentExtraction?.acquired ?? []}
            upgradeLockReason={upgradeLockReason}
            canAffordUpgrade={() => canAffordAny}
            insufficientMaterialReason="보유한 진화석이 부족합니다."
            selectedKind={selectedKind}
            focusedKind={focusedTarget}
            pulsingEdgeKey={pulsingEdgeKey}
            focusChargeLevel={focusChargeLevel}
            focusAnimState={animPhase}
            overrideFocusedKey={channelOverrideKey}
            busy={isAnimating}
            onSelectNode={setSelectedKind}
            onInspectNode={openInspectionForKind}
            onFocusOrbRectChange={(rect) => {
              focusOrbRectRef.current = rect;
            }}
            renderRollout={renderRollout}
          />
        ) : (
          <div className="expedition-upgrade-empty">
            <p>이 기물에는 연결된 강화 경로가 없습니다.</p>
            <button type="button" className="primary" onClick={onBack}>
              {backLabel}
            </button>
          </div>
        )}

        {focusedTarget !== null && focusedEdge && focusDiff && (
          <aside
            ref={focusPanelRef}
            className={`expedition-focus-panel is-anim-${animPhase}`}
            aria-label={`${focusedEdge.to_name} 강화 집중 화면`}
          >
            <div className="expedition-focus-compare">
              <div className="expedition-focus-unit is-before">
                <span className="expedition-focus-unit-orb">
                  <PieceImage pieceKey={piece.key} owner={0} name={piece.name} />
                </span>
                <strong>{piece.name}</strong>
                <small>{piece.upgrades.length}강</small>
              </div>
              <span className="expedition-focus-arrow" aria-hidden="true">→</span>
              <div className="expedition-focus-unit is-after">
                <span className="expedition-focus-unit-orb">
                  <PieceImage pieceKey={focusedEdge.to_key} owner={0} name={focusedEdge.to_name} />
                </span>
                <strong>{focusedEdge.to_name}</strong>
                <small>{piece.upgrades.length + 1}강</small>
              </div>
            </div>

            <div className="expedition-focus-diff">
              {focusDiff.statsBefore && focusDiff.statsAfter && (
                <div className="expedition-focus-diff-row">
                  <span className="expedition-focus-label">능력치</span>
                  <div className="expedition-focus-values">
                    <span>
                      체력 {focusDiff.statsBefore[0]} → {focusDiff.statsAfter[0]}
                    </span>
                    <span>
                      공격력 {focusDiff.statsBefore[1]} → {focusDiff.statsAfter[1]}
                    </span>
                    {focusDiff.statDeltas.map((delta) => (
                      <span
                        key={delta.label}
                        className={`expedition-diff-pill ${delta.diff > 0 ? "is-up" : "is-down"}`}
                      >
                        {delta.label} {delta.diff > 0 ? `+${delta.diff}` : delta.diff}
                      </span>
                    ))}
                  </div>
                </div>
              )}

              {focusDiff.movementAfter && (
                <div className="expedition-focus-diff-row">
                  <span className="expedition-focus-label">행마법</span>
                  <div className="expedition-focus-values">
                    <span>{focusDiff.movementAfter}</span>
                    {focusDiff.movementChanged && (
                      <span className="expedition-diff-pill is-changed">행마 변경</span>
                    )}
                  </div>
                </div>
              )}

              {(focusDiff.addedAbilities.length > 0 || focusDiff.retainedAbilities.length > 0) && (
                <div className="expedition-focus-diff-row">
                  <span className="expedition-focus-label">특수능력</span>
                  <div className="expedition-focus-values">
                    {focusDiff.addedAbilities.map((name, idx) => (
                      <span key={`add-${name}-${idx}`} className="expedition-diff-pill is-ability">
                        + {name}
                      </span>
                    ))}
                    {focusDiff.retainedAbilities.map((name, idx) => (
                      <span key={`keep-${name}-${idx}`} className="expedition-diff-pill is-kept">
                        {name}
                      </span>
                    ))}
                  </div>
                </div>
              )}

              {focusDiff.effectText && (
                <p className="expedition-focus-effect">{focusDiff.effectText}</p>
              )}
            </div>

            <div className="expedition-focus-stones">
              <div className="expedition-focus-section-head">
                <strong>강화석 투입</strong>
                <span className={`expedition-focus-chance ${usePerfect ? "is-sure" : imperfectSlots > 0 ? "is-active" : ""}`}>
                  {activeStoneChoice
                    ? activeStoneChoice.chance === 100
                      ? "성공 확률 100% (확정)"
                      : `성공 확률 ${activeStoneChoice.chance}%`
                    : "성공 확률 0%"}
                </span>
              </div>

              <div className="expedition-stone-group">
                <div className="expedition-stone-group-head">
                  <span>{itemName(imperfectEvolution)}</span>
                  <small>보유 {ownedImperfect}개 · 최대 3개</small>
                </div>

                <div className="expedition-stone-slots" role="group" aria-label="불완전한 진화석 투입 슬롯">
                  {[0, 1, 2].map((slotIdx) => {
                    const filled = !usePerfect && slotIdx < imperfectSlots;
                    const maxUsable = Math.min(3, ownedImperfect);
                    const disabled = focusLocked || (!filled && imperfectSlots >= maxUsable);

                    return (
                      <button
                        key={`${slotIdx}-${filled ? slotPopKey : "empty"}`}
                        type="button"
                        data-stone-slot={slotIdx}
                        data-filled={filled ? "true" : undefined}
                        className={`expedition-stone-slot ${filled ? "is-filled" : "is-empty"}`}
                        disabled={disabled}
                        aria-pressed={filled}
                        aria-label={
                          filled
                            ? `${itemName(imperfectEvolution)} 슬롯 ${slotIdx + 1} · 클릭하여 제거`
                            : `${itemName(imperfectEvolution)} 슬롯 ${slotIdx + 1} · 클릭하여 투입`
                        }
                        onClick={() => handleSlotClick(slotIdx)}
                      >
                        {filled ? (
                          <ItemIcon image={imperfectEvolution} />
                        ) : (
                          <span className="expedition-slot-plus" aria-hidden="true">+</span>
                        )}
                      </button>
                    );
                  })}
                </div>

                <div className="expedition-stone-tiers" aria-hidden="true">
                  {imperfectOptions.map((opt) => (
                    <span
                      key={opt.count}
                      className={!usePerfect && imperfectSlots === opt.count ? "is-active" : ""}
                    >
                      {opt.count}개 {opt.chance}%
                    </span>
                  ))}
                </div>
              </div>

              {perfectOption && (
                <div className="expedition-stone-group is-perfect">
                  <div className="expedition-stone-group-head">
                    <span>{itemName(perfectEvolution)}</span>
                    <small>보유 {ownedPerfect}개 · {perfectOption.chance}% 확정</small>
                  </div>

                  <button
                    type="button"
                    data-perfect-slot="true"
                    data-filled={usePerfect ? "true" : undefined}
                    className={`expedition-perfect-slot ${usePerfect ? "is-filled" : ""}`}
                    disabled={focusLocked || ownedPerfect < 1}
                    aria-pressed={usePerfect}
                    aria-label={
                      usePerfect
                        ? `${itemName(perfectEvolution)} 선택됨 · 클릭하여 해제`
                        : `${itemName(perfectEvolution)} 선택 · 100% 확정 강화`
                    }
                    onClick={handleTogglePerfect}
                  >
                    <ItemIcon image={perfectEvolution} />
                    <div>
                      <strong>{usePerfect ? "확정 강화 준비 완료" : "완전한 진화석 1개 사용"}</strong>
                      <small>
                        {ownedPerfect < 1
                          ? "보유한 완전한 진화석이 없습니다."
                          : usePerfect
                            ? "클릭하면 선택을 해제합니다."
                            : "선택 시 100% 확률로 즉시 진화합니다."}
                      </small>
                    </div>
                  </button>
                </div>
              )}

              <div
                className="expedition-focus-energy-bar"
                style={{ "--energy": `${activeStoneChoice ? activeStoneChoice.chance : 0}%` } as CSSProperties}
                aria-hidden="true"
              >
                <span />
              </div>
            </div>

            {animPhase === "failure" && (
              <div className="expedition-focus-result is-failure" role="status">
                <strong>강화 실패</strong>
                <span>투입한 진화석이 소멸했고 이번 방문의 강화 기회를 사용했습니다.</span>
              </div>
            )}

            {animPhase === "success" && (
              <div className="expedition-focus-result is-success" role="status">
                <strong>강화 성공!</strong>
                <span>{focusedEdge.to_name}(으)로 진화했습니다.</span>
              </div>
            )}

            <div className="expedition-focus-footer">
              <button
                type="button"
                className="primary expedition-focus-execute-btn"
                disabled={!canExecuteFocus}
                onClick={handleExecuteEvolve}
              >
                {animPhase === "channeling"
                  ? "강화 진행 중…"
                  : animPhase === "success"
                    ? "진화 완료!"
                    : evolveDone
                      ? "이번 방문 완료"
                      : activeStoneChoice
                        ? activeStoneChoice.chance === 100
                          ? `강화 실행 · 100% 확정 (${itemName(perfectEvolution)} 1개)`
                          : `강화 실행 · 성공률 ${activeStoneChoice.chance}% (${itemName(imperfectEvolution)} ${activeStoneChoice.count}개)`
                        : "진화석을 투입하세요"}
              </button>
              <button
                type="button"
                className="expedition-focus-cancel-btn"
                disabled={isAnimating}
                onClick={leaveFocusToTree}
              >
                트리에 돌아가기
              </button>
            </div>
          </aside>
        )}
      </div>

      {entryMorphActive && entryRect && createPortal(
        <div ref={entryMorphRef} className="expedition-upgrade-entry-morph" aria-hidden="true">
          <PieceImage pieceKey={piece.key} owner={0} name={piece.name} />
        </div>,
        document.body,
      )}

      {flyingStones.length > 0 && createPortal(
        <div className="expedition-flying-stones-layer" aria-hidden="true">
          {flyingStones.map((stone) => (
            <div
              key={stone.id}
              className={`expedition-flying-stone ${flyingActive ? "is-flying" : ""}`}
              style={
                {
                  left: flyingActive ? stone.endX : stone.startX,
                  top: flyingActive ? stone.endY : stone.startY,
                  transitionDelay: `${stone.delayMs}ms`,
                } as CSSProperties
              }
            >
              <ItemIcon image={stone.itemId} />
            </div>
          ))}
        </div>,
        document.body,
      )}
    </section>,
    document.body,
  );
}
