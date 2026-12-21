import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type DragEvent,
} from "react";
import { createPortal } from "react-dom";
import type { CompendiumPiece } from "../Compendium";
import { PieceImage } from "../PieceImage";
import { BoardPiece } from "../board/BoardPiece";
import { BoardFrame, BoardSquare, ChessBoard } from "../board/ChessBoard";
import { cellSquareName } from "../board/boardCoords";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import {
  UpgradeTreeCanvas,
  type UpgradeTreeRolloutContext,
} from "../components/UpgradeTreeCanvas";
import { buildSyntheticInspectPiece, summarizePieceDiff } from "../expedition/expeditionView";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type {
  EnhancePieceResult,
  OwnedPieceView,
  Piece,
  ProfileSnapshot,
  RestOption,
} from "../types";
import { upgradeEdgeKey } from "../upgradeTree";

type AnimPhase = "idle" | "channeling" | "success" | "failure";

const BOARD_SLOTS = 64;
const MATERIAL_SLOT_COUNT = 3;

export function PermanentUpgradeScreen({
  snapshot,
  pieceId,
  entryRect,
  compendiumPieces,
  encounterStatuses,
  onEnhancePiece,
  onBack,
}: {
  snapshot: ProfileSnapshot;
  pieceId: number;
  entryRect: DOMRect | null;
  compendiumPieces: CompendiumPiece[];
  encounterStatuses: StatusCatalogEntry[];
  onEnhancePiece: (
    targetPieceId: number,
    targetKind: number,
    materialPieceIds: number[],
  ) => Promise<EnhancePieceResult | null>;
  onBack: () => void;
}) {
  const inventory = snapshot.inventory;
  const upgradePaths = snapshot.upgrade_paths ?? [];
  const targetOwned = inventory.find((p) => p.id === pieceId) ?? null;

  const [selectedKind, setSelectedKind] = useState<number | null>(null);
  const [focusedTarget, setFocusedTarget] = useState<number | null>(null);
  const [materialSlots, setMaterialSlots] = useState<(number | null)[]>([null, null, null]);
  const [pickedMaterialId, setPickedMaterialId] = useState<number | null>(null);
  const [activeSlotIndex, setActiveSlotIndex] = useState<number | null>(null);
  const [draggingMaterialId, setDraggingMaterialId] = useState<number | null>(null);
  const [dragOverSlot, setDragOverSlot] = useState<number | null>(null);
  const [boardPage, setBoardPage] = useState(0);

  const [animPhase, setAnimPhase] = useState<AnimPhase>("idle");
  const [channelOverrideKey, setChannelOverrideKey] = useState<string | null>(null);
  const [pulsingEdgeKey, setPulsingEdgeKey] = useState<string | null>(null);
  const [treeNotice, setTreeNotice] = useState<{ kind: "success" | "info"; text: string } | null>(
    null,
  );
  const [lastResult, setLastResult] = useState<EnhancePieceResult | null>(null);
  const [slotPopKey, setSlotPopKey] = useState(0);
  const [entryMorphActive, setEntryMorphActive] = useState(false);
  const [inspecting, setInspecting] = useState<{
    piece: Piece;
    sourceRect: DOMRect | null;
  } | null>(null);

  const entryMorphRef = useRef<HTMLDivElement>(null);
  const executingRef = useRef(false);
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

  useEffect(() => {
    const prev = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    return () => {
      document.body.style.overflow = prev;
    };
  }, []);

  useLayoutEffect(() => {
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (reducedMotion || !entryRect) return;
    setEntryMorphActive(true);
    const el = entryMorphRef.current;
    let raf1 = 0;
    let raf2 = 0;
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
    const doneTimer = window.setTimeout(() => setEntryMorphActive(false), 280);
    return () => {
      window.cancelAnimationFrame(raf1);
      window.cancelAnimationFrame(raf2);
      window.clearTimeout(doneTimer);
    };
  }, [entryRect]);

  useEffect(() => {
    if (!targetOwned) {
      onBack();
    }
  }, [targetOwned, onBack]);

  const ownedById = useMemo(
    () => new Map(inventory.map((entry) => [entry.id, entry])),
    [inventory],
  );

  // Prune any slotted or picked IDs that disappeared from inventory or became deployed.
  useEffect(() => {
    if (animPhase === "channeling" || animPhase === "success") return;
    setMaterialSlots((prev) =>
      prev.map((id) => {
        if (id === null) return null;
        const owned = ownedById.get(id);
        if (!owned || owned.id === pieceId || owned.deployed) return null;
        return id;
      }),
    );
    if (pickedMaterialId !== null) {
      const picked = ownedById.get(pickedMaterialId);
      if (!picked || picked.id === pieceId || picked.deployed) {
        setPickedMaterialId(null);
      }
    }
  }, [ownedById, pieceId, pickedMaterialId, animPhase]);

  const specByKind = useMemo(
    () => new Map(compendiumPieces.map((entry) => [entry.kind, entry])),
    [compendiumPieces],
  );

  const deployedCellByOwnedId = useMemo(() => {
    const map = new Map<number, number>();
    for (const slot of snapshot.starting_position) {
      if (slot.owned_piece_id !== null) {
        map.set(slot.owned_piece_id, slot.cell);
      }
    }
    return map;
  }, [snapshot.starting_position]);

  const leaveFocusToTree = useCallback(() => {
    if (animPhase === "channeling" || animPhase === "success") return;
    setFocusedTarget(null);
    setMaterialSlots([null, null, null]);
    setPickedMaterialId(null);
    setActiveSlotIndex(null);
    setDraggingMaterialId(null);
    setDragOverSlot(null);
    setLastResult(null);
    setAnimPhase("idle");
    setChannelOverrideKey(null);
  }, [animPhase]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      if (inspecting) return;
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
  }, [inspecting, animPhase, focusedTarget, selectedKind, leaveFocusToTree, onBack]);

  useEffect(() => {
    if (!treeNotice) return;
    const id = window.setTimeout(() => setTreeNotice(null), 4200);
    return () => window.clearTimeout(id);
  }, [treeNotice]);

  const totalBoardPages = Math.max(1, Math.ceil(inventory.length / BOARD_SLOTS));
  const safeBoardPage = Math.min(boardPage, totalBoardPages - 1);
  const pageItems = useMemo(
    () => inventory.slice(safeBoardPage * BOARD_SLOTS, (safeBoardPage + 1) * BOARD_SLOTS),
    [inventory, safeBoardPage],
  );

  const boardPieces = useMemo(
    () =>
      pageItems.map((owned, cell) => {
        const spec = specByKind.get(owned.kind);
        const deployedCell = deployedCellByOwnedId.get(owned.id);
        return {
          cell,
          owned,
          piece: buildSyntheticInspectPiece({
            id: 880000 + owned.id,
            kind: owned.kind,
            key: owned.key,
            name: owned.name,
            description: spec?.description ?? "",
            square:
              deployedCell !== undefined
                ? `${cellSquareName(deployedCell).toUpperCase()} 배치됨`
                : "인벤토리",
            cell,
            spec,
            randomAbilities: owned.random_abilities,
            combatPreview: owned.combat_preview,
          }),
        };
      }),
    [pageItems, specByKind, deployedCellByOwnedId],
  );

  if (!targetOwned) return null;

  const isAnimating = animPhase === "channeling" || animPhase === "success";
  const currentSpec = specByKind.get(targetOwned.kind);
  const deployedCell = deployedCellByOwnedId.get(targetOwned.id);

  const treePiece: RestOption = {
    id: targetOwned.id,
    kind: targetOwned.kind,
    key: targetOwned.key,
    name: targetOwned.name,
    description: currentSpec?.description ?? "",
    cell: deployedCell ?? null,
    origin: deployedCell ?? 35,
    square: deployedCell !== undefined ? cellSquareName(deployedCell) : "인벤토리",
    upgrades: [],
    ward: false,
    can_upgrade: upgradePaths.some((path) => path.from === targetOwned.kind && path.unlocked),
    can_revive: false,
    dead: false,
    statuses: [],
  };

  const focusedEdge =
    focusedTarget !== null
      ? upgradePaths.find((path) => path.from === targetOwned.kind && path.to === focusedTarget)
      : undefined;
  const focusedSpec = focusedTarget !== null ? specByKind.get(focusedTarget) : undefined;
  const focusDiff = focusedEdge ? summarizePieceDiff(currentSpec, focusedSpec, focusedEdge) : null;

  const slottedMaterials = materialSlots.map((id) =>
    id !== null ? ownedById.get(id) ?? null : null,
  );
  const slottedIds = slottedMaterials
    .filter((entry): entry is OwnedPieceView => entry !== null)
    .map((entry) => entry.id);
  const slottedIdSet = new Set(slottedIds);
  const rawChance = slottedMaterials.reduce(
    (sum, entry) => sum + (entry ? Math.max(0, entry.score) * 2 : 0),
    0,
  );
  const chancePercent = Math.min(100, rawChance);

  const availableMaterialCount = inventory.filter(
    (entry) => entry.id !== targetOwned.id && !entry.deployed,
  ).length;

  const canExecuteEnhance = Boolean(
    focusedEdge?.unlocked && slottedIds.length > 0 && !isAnimating,
  );

  function openInspectionForKind(kind: number, rect: DOMRect | null) {
    const spec = specByKind.get(kind);
    const isCurrent = kind === targetOwned!.kind;
    const edge = upgradePaths.find((p) => p.to === kind || p.from === kind);
    const fallbackName =
      spec?.name ?? (edge?.to === kind ? edge.to_name : edge?.from_name) ?? targetOwned!.name;
    const fallbackKey =
      spec?.key ?? (edge?.to === kind ? edge.to_key : edge?.from_key) ?? targetOwned!.key;
    const synthetic = buildSyntheticInspectPiece({
      id: 910000 + kind,
      kind,
      key: fallbackKey,
      name: fallbackName,
      description: spec?.description ?? edge?.effect ?? "",
      square: treePiece.square,
      cell: deployedCell ?? 35,
      spec,
      randomAbilities: isCurrent ? targetOwned!.random_abilities : undefined,
      combatPreview: isCurrent ? targetOwned!.combat_preview : undefined,
    });
    setInspecting({ piece: synthetic, sourceRect: rect });
  }

  function assignMaterialToSlot(materialId: number, preferredSlot?: number) {
    if (isAnimating) return;
    const owned = ownedById.get(materialId);
    if (!owned || owned.id === targetOwned!.id || owned.deployed) return;
    if (animPhase === "failure") {
      setAnimPhase("idle");
      setLastResult(null);
    }

    setMaterialSlots((prev) => {
      const next = [...prev];
      const existingIdx = next.indexOf(materialId);
      if (existingIdx !== -1) {
        if (preferredSlot === undefined || preferredSlot === existingIdx) {
          return prev;
        }
        next[existingIdx] = null;
      }
      if (preferredSlot !== undefined) {
        next[preferredSlot] = materialId;
      } else {
        const emptyIdx = next.indexOf(null);
        if (emptyIdx === -1) return prev;
        next[emptyIdx] = materialId;
      }
      return next;
    });
    setSlotPopKey((k) => k + 1);
    setPickedMaterialId(null);
    setActiveSlotIndex(null);
  }

  function removeMaterialFromSlot(slotIndex: number) {
    if (isAnimating) return;
    if (animPhase === "failure") {
      setAnimPhase("idle");
      setLastResult(null);
    }
    setMaterialSlots((prev) => {
      if (prev[slotIndex] === null) return prev;
      const next = [...prev];
      next[slotIndex] = null;
      return next;
    });
    setSlotPopKey((k) => k + 1);
  }

  function handleSlotClick(slotIndex: number) {
    if (isAnimating) return;
    if (pickedMaterialId !== null) {
      assignMaterialToSlot(pickedMaterialId, slotIndex);
      return;
    }
    if (materialSlots[slotIndex] !== null) {
      removeMaterialFromSlot(slotIndex);
      setActiveSlotIndex(null);
      return;
    }
    setActiveSlotIndex((cur) => (cur === slotIndex ? null : slotIndex));
  }

  function handleBoardPieceClick(owned: OwnedPieceView) {
    if (isAnimating) return;
    if (owned.id === targetOwned!.id || owned.deployed) return;

    if (slottedIdSet.has(owned.id)) {
      const idx = materialSlots.indexOf(owned.id);
      if (idx !== -1) removeMaterialFromSlot(idx);
      if (pickedMaterialId === owned.id) setPickedMaterialId(null);
      return;
    }

    if (activeSlotIndex !== null) {
      assignMaterialToSlot(owned.id, activeSlotIndex);
      return;
    }

    if (pickedMaterialId === owned.id) {
      setPickedMaterialId(null);
      return;
    }

    setPickedMaterialId(owned.id);
  }

  function handleSlotDragOver(event: DragEvent<HTMLButtonElement>, slotIndex: number) {
    if (isAnimating) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "move";
    if (dragOverSlot !== slotIndex) {
      setDragOverSlot(slotIndex);
    }
  }

  function handleSlotDrop(event: DragEvent<HTMLButtonElement>, slotIndex: number) {
    event.preventDefault();
    setDragOverSlot(null);
    if (isAnimating) return;
    const rawId = event.dataTransfer.getData("text/plain");
    const parsedId = rawId ? Number(rawId) : draggingMaterialId;
    setDraggingMaterialId(null);
    if (parsedId && Number.isFinite(parsedId)) {
      assignMaterialToSlot(parsedId, slotIndex);
    }
  }

  function handleEnterFocus(targetKind: number) {
    if (isAnimating) return;
    setFocusedTarget(targetKind);
    setMaterialSlots([null, null, null]);
    setPickedMaterialId(null);
    setActiveSlotIndex(null);
    setDraggingMaterialId(null);
    setDragOverSlot(null);
    setLastResult(null);
    setAnimPhase("idle");
    setChannelOverrideKey(null);
    setTreeNotice(null);
  }

  async function handleExecuteEnhance() {
    if (!canExecuteEnhance || !focusedEdge || executingRef.current) return;
    executingRef.current = true;
    const beforeKind = targetOwned!.kind;
    const beforeKey = targetOwned!.key;
    const targetKind = focusedEdge.to;
    const targetName = focusedEdge.to_name;

    setAnimPhase("channeling");
    setChannelOverrideKey(beforeKey);
    setLastResult(null);

    const result = await onEnhancePiece(targetOwned!.id, targetKind, slottedIds);
    if (!result) {
      setAnimPhase("idle");
      setChannelOverrideKey(null);
      executingRef.current = false;
      return;
    }

    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const finish = () => {
      setChannelOverrideKey(null);
      setMaterialSlots([null, null, null]);
      setPickedMaterialId(null);
      setActiveSlotIndex(null);
      setLastResult(result);

      if (result.succeeded) {
        const abilityText = result.granted_ability
          ? ` · 새 특성: ${result.granted_ability.icon} ${result.granted_ability.name}`
          : "";
        if (reducedMotion) {
          const edgeKey = upgradeEdgeKey(beforeKind, targetKind);
          setFocusedTarget(null);
          setSelectedKind(null);
          setAnimPhase("idle");
          setPulsingEdgeKey(edgeKey);
          setTreeNotice({
            kind: "success",
            text: `${targetName}(으)로 강화 완료!${abilityText}`,
          });
          executingRef.current = false;
          scheduleTimer(() => setPulsingEdgeKey(null), 900);
          return;
        }
        setAnimPhase("success");
        scheduleTimer(() => {
          const edgeKey = upgradeEdgeKey(beforeKind, targetKind);
          setFocusedTarget(null);
          setSelectedKind(null);
          setAnimPhase("idle");
          setPulsingEdgeKey(edgeKey);
          setTreeNotice({
            kind: "success",
            text: `${targetName}(으)로 강화 완료!${abilityText}`,
          });
          executingRef.current = false;
          scheduleTimer(() => setPulsingEdgeKey(null), 950);
        }, 560);
      } else {
        setAnimPhase("failure");
        executingRef.current = false;
      }
    };

    if (reducedMotion) {
      finish();
    } else {
      scheduleTimer(finish, 420);
    }
  }

  function renderRollout(ctx: UpgradeTreeRolloutContext) {
    const { node, status, lockReason, directEdge, onClose } = ctx;
    const nodeSpec = specByKind.get(node.kind);
    const diff = directEdge ? summarizePieceDiff(currentSpec, nodeSpec, directEdge) : null;
    const canEnhance = status === "available" && Boolean(directEdge) && !isAnimating;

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
                        ? "잠김"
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
                    {delta.label} {delta.before}→{delta.after} (
                    {delta.diff > 0 ? `+${delta.diff}` : delta.diff})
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

        {lockReason && status !== "current" && (
          <p className={`expedition-rollout-reason is-${status}`} role="note">
            {lockReason}
          </p>
        )}

        <div className="expedition-rollout-actions">
          {directEdge ||
          status === "available" ||
          status === "insufficient_material" ||
          status === "locked" ? (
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
      className="expedition-upgrade-screen permanent-upgrade-screen"
      aria-label={`${targetOwned.name} 영구 강화 트리`}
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
            <span>{focusedTarget !== null ? "강화 트리로" : "강화방으로"}</span>
          </button>

          <div className="expedition-upgrade-piece-pill">
            <PieceImage pieceKey={targetOwned.key} owner={0} name={targetOwned.name} />
            <div>
              <strong>{targetOwned.name}</strong>
              <small>
                개체 #{targetOwned.id} · 기물 점수 {targetOwned.score}점
                {targetOwned.random_abilities.length > 0
                  ? ` · 특성 ${targetOwned.random_abilities.map((a) => `${a.icon} ${a.name}`).join(", ")}`
                  : ""}
              </small>
            </div>
          </div>
        </div>

        <div className="permanent-upgrade-header-meta">
          <span>투입 가능 재료 기물 {availableMaterialCount}기</span>
        </div>
      </header>

      {treeNotice && focusedTarget === null && (
        <div className={`expedition-upgrade-toast is-${treeNotice.kind}`} role="status">
          {treeNotice.text}
        </div>
      )}

      <div className="expedition-upgrade-body">
        {upgradePaths.some((p) => p.from === targetOwned.kind || p.to === targetOwned.kind) ? (
          <UpgradeTreeCanvas
            piece={treePiece}
            paths={upgradePaths}
            acquired={[]}
            canAffordUpgrade={() => true}
            selectedKind={selectedKind}
            focusedKind={focusedTarget}
            pulsingEdgeKey={pulsingEdgeKey}
            focusChargeLevel={slottedIds.length}
            focusAnimState={animPhase}
            overrideFocusedKey={channelOverrideKey}
            busy={isAnimating}
            onSelectNode={setSelectedKind}
            onInspectNode={openInspectionForKind}
            renderRollout={renderRollout}
          />
        ) : (
          <div className="expedition-upgrade-empty">
            <p>이 기물에는 연결된 강화 경로가 없습니다.</p>
            <button type="button" className="primary" onClick={onBack}>
              강화방으로 돌아가기
            </button>
          </div>
        )}

        {focusedTarget !== null && focusedEdge && focusDiff && (
          <aside
            className={`expedition-focus-panel permanent-focus-panel is-anim-${animPhase}`}
            aria-label={`${focusedEdge.to_name} 영구 강화 메뉴`}
          >
            {/* 1. Top area: Before -> After, 3 material slots, probability, enhance button */}
            <div className="permanent-focus-top">
              <div className="expedition-focus-compare">
                <div className="expedition-focus-unit is-before">
                  <span className="expedition-focus-unit-orb">
                    <PieceImage pieceKey={targetOwned.key} owner={0} name={targetOwned.name} />
                  </span>
                  <strong>{targetOwned.name}</strong>
                  <small>점수 {targetOwned.score}점</small>
                </div>
                <span className="expedition-focus-arrow" aria-hidden="true">
                  →
                </span>
                <div className="expedition-focus-unit is-after">
                  <span className="expedition-focus-unit-orb">
                    <PieceImage
                      pieceKey={focusedEdge.to_key}
                      owner={0}
                      name={focusedEdge.to_name}
                    />
                  </span>
                  <strong>{focusedEdge.to_name}</strong>
                  <small>+ 랜덤 특성 1종</small>
                </div>
              </div>

              {focusDiff.effectText && (
                <p className="permanent-focus-effect">{focusDiff.effectText}</p>
              )}

              <div className="expedition-focus-stones permanent-focus-materials">
                <div className="expedition-focus-section-head">
                  <strong>재료 기물 투입 (최대 3기)</strong>
                  <span
                    data-testid="permanent-enhance-chance"
                    className={`expedition-focus-chance ${
                      chancePercent >= 100
                        ? "is-sure"
                        : slottedIds.length > 0
                          ? "is-active"
                          : ""
                    }`}
                  >
                    {chancePercent >= 100
                      ? `성공 확률 100% (확정)`
                      : `성공 확률 ${chancePercent}%`}
                  </span>
                </div>

                <div
                  className="expedition-stone-slots permanent-material-slots"
                  role="group"
                  aria-label="강화 재료 기물 투입 슬롯"
                >
                  {slottedMaterials.map((mat, slotIdx) => {
                    const filled = mat !== null;
                    const isActiveTarget = activeSlotIndex === slotIdx;
                    const isDragOver = dragOverSlot === slotIdx;
                    return (
                      <button
                        key={`${slotIdx}-${filled ? slotPopKey : "empty"}`}
                        type="button"
                        data-material-slot={slotIdx}
                        data-filled={filled ? "true" : undefined}
                        data-occupied-piece-id={mat?.id}
                        className={[
                          "expedition-stone-slot",
                          "permanent-material-slot",
                          filled ? "is-filled" : "is-empty",
                          isActiveTarget ? "is-awaiting-pick" : "",
                          isDragOver ? "is-drag-over" : "",
                        ]
                          .filter(Boolean)
                          .join(" ")}
                        disabled={isAnimating}
                        aria-pressed={filled || isActiveTarget}
                        aria-label={
                          filled
                            ? `${mat.name} (+${mat.score * 2}%) 슬롯 ${slotIdx + 1} · 클릭하여 해제`
                            : `재료 슬롯 ${slotIdx + 1} · 드래그하거나 기물 클릭 후 선택`
                        }
                        onClick={() => handleSlotClick(slotIdx)}
                        onDragOver={(event) => handleSlotDragOver(event, slotIdx)}
                        onDragLeave={() => {
                          if (dragOverSlot === slotIdx) setDragOverSlot(null);
                        }}
                        onDrop={(event) => handleSlotDrop(event, slotIdx)}
                      >
                        {filled ? (
                          <div className="permanent-slot-piece">
                            <PieceImage pieceKey={mat.key} owner={0} name={mat.name} />
                            <span className="permanent-slot-score">+{mat.score * 2}%</span>
                          </div>
                        ) : (
                          <span className="expedition-slot-plus" aria-hidden="true">
                            +
                          </span>
                        )}
                      </button>
                    );
                  })}
                </div>

                <div
                  className="expedition-focus-energy-bar"
                  style={{ "--energy": `${chancePercent}%` } as CSSProperties}
                  aria-hidden="true"
                >
                  <span />
                </div>

                <p className="permanent-material-hint">
                  {pickedMaterialId !== null
                    ? `선택된 재료 #${pickedMaterialId} — 위 슬롯을 클릭해 넣으세요.`
                    : activeSlotIndex !== null
                      ? `슬롯 ${activeSlotIndex + 1} 선택됨 — 아래 인벤토리 보드에서 재료 기물을 클릭하세요.`
                      : "아래 인벤토리 보드의 기물을 슬롯으로 드래그하거나 클릭-클릭으로 넣으세요."}
                </p>
              </div>

              {animPhase === "failure" && lastResult && !lastResult.succeeded && (
                <div className="expedition-focus-result is-failure" role="status">
                  <strong>강화 실패 ({lastResult.chance_percent}%)</strong>
                  <span>
                    투입한 재료 기물 {lastResult.consumed_piece_ids.length}기가 사라졌으며, 강화
                    대상 기물은 변하지 않았습니다.
                  </span>
                </div>
              )}

              {animPhase === "success" && (
                <div className="expedition-focus-result is-success" role="status">
                  <strong>강화 성공!</strong>
                  <span>
                    {focusedEdge.to_name}(으)로 강화되었으며 랜덤 특성이 부여되었습니다.
                  </span>
                </div>
              )}

              <div className="expedition-focus-footer permanent-focus-actions">
                <button
                  type="button"
                  data-testid="permanent-enhance-execute"
                  className="primary expedition-focus-execute-btn"
                  disabled={!canExecuteEnhance}
                  onClick={handleExecuteEnhance}
                >
                  {animPhase === "channeling"
                    ? "강화 진행 중…"
                    : animPhase === "success"
                      ? "강화 완료!"
                      : slottedIds.length > 0
                        ? `강화 실행 · ${chancePercent}% (${slottedIds.length}기 투입)`
                        : "재료 기물을 투입하세요"}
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
            </div>

            {/* 2. Bottom area: Compact inventory board for drag-and-drop & click-click */}
            <div className="permanent-focus-board-section" aria-label="강화 재료 인벤토리 보드">
              <div className="permanent-focus-board-head">
                <strong>인벤토리 보드 (보유 {inventory.length}기)</strong>
                {totalBoardPages > 1 && (
                  <div className="inventory-pagination">
                    <button
                      type="button"
                      className="text-button"
                      disabled={safeBoardPage <= 0}
                      onClick={() => setBoardPage((p) => Math.max(0, p - 1))}
                    >
                      이전
                    </button>
                    <span>
                      {safeBoardPage + 1}/{totalBoardPages}
                    </span>
                    <button
                      type="button"
                      className="text-button"
                      disabled={safeBoardPage >= totalBoardPages - 1}
                      onClick={() => setBoardPage((p) => Math.min(totalBoardPages - 1, p + 1))}
                    >
                      다음
                    </button>
                  </div>
                )}
              </div>

              <div className="permanent-focus-board-wrap">
                <BoardFrame showCoords={false} className="permanent-inventory-board-frame">
                  <ChessBoard
                    role="grid"
                    aria-label="강화 재료 선택용 인벤토리 보드"
                    renderSquare={(cell) => {
                      const owned = pageItems[cell] ?? null;
                      const isTarget = owned !== null && owned.id === targetOwned.id;
                      const isDeployed = owned !== null && owned.deployed;
                      const isSlotted = owned !== null && slottedIdSet.has(owned.id);
                      const isPicked = owned !== null && pickedMaterialId === owned.id;
                      const isEligible = owned !== null && !isTarget && !isDeployed;

                      return (
                        <BoardSquare
                          key={cell}
                          cell={cell}
                          role="gridcell"
                          disabled={!isEligible || isAnimating}
                          draggable={isEligible && !isAnimating}
                          data-material-board-slot={cell}
                          data-material-piece-id={owned?.id}
                          aria-selected={isPicked || isSlotted}
                          aria-label={
                            owned
                              ? `${owned.name} (점수 ${owned.score}점${
                                  isTarget
                                    ? ", 강화 대상"
                                    : isDeployed
                                      ? ", 배치됨"
                                      : isSlotted
                                        ? ", 투입됨"
                                        : ""
                                })`
                              : `빈 칸 ${cell + 1}`
                          }
                          className={[
                            "permanent-material-square",
                            owned ? "has-piece" : "is-empty",
                            isTarget ? "is-target-piece" : "",
                            isDeployed ? "is-deployed-piece" : "",
                            isSlotted ? "is-slotted-piece" : "",
                            isPicked ? "is-picked-piece" : "",
                            isEligible ? "is-eligible-piece" : "",
                          ]
                            .filter(Boolean)
                            .join(" ")}
                          onClick={() => {
                            if (owned) handleBoardPieceClick(owned);
                          }}
                          onDragStart={(event) => {
                            if (!owned || !isEligible || isAnimating) {
                              event.preventDefault();
                              return;
                            }
                            setDraggingMaterialId(owned.id);
                            setPickedMaterialId(owned.id);
                            event.dataTransfer.effectAllowed = "move";
                            event.dataTransfer.setData("text/plain", String(owned.id));
                          }}
                          onDragEnd={() => {
                            setDraggingMaterialId(null);
                            setDragOverSlot(null);
                          }}
                          onContextMenu={(event) => {
                            if (!owned) return;
                            event.preventDefault();
                            const entry = boardPieces.find((item) => item.owned.id === owned.id);
                            if (!entry) return;
                            const boardEl = event.currentTarget.closest(".board");
                            const pieceEl =
                              boardEl?.querySelector<HTMLElement>(
                                `.piece[data-cell="${cell}"] .piece-image`,
                              ) ?? event.currentTarget;
                            setInspecting({
                              piece: entry.piece,
                              sourceRect: pieceEl.getBoundingClientRect(),
                            });
                          }}
                        />
                      );
                    }}
                    pieces={
                      <div className="piece-layer">
                        {boardPieces.map(({ cell, owned, piece }) => {
                          const isTarget = owned.id === targetOwned.id;
                          const isBlocked = isTarget || owned.deployed;
                          const isSlotted = slottedIdSet.has(owned.id);
                          const isPicked = pickedMaterialId === owned.id;
                          return (
                            <div
                              key={owned.id}
                              className={[
                                "expedition-board-piece-wrap",
                                isBlocked ? "is-sacrifice-dimmed" : "",
                                isSlotted ? "is-slotted-dimmed" : "",
                                isPicked ? "is-hovered" : "",
                              ]
                                .filter(Boolean)
                                .join(" ")}
                            >
                              <BoardPiece
                                piece={piece}
                                usesMoveRights={false}
                                inspectHidden={inspecting?.piece.id === piece.id}
                              />
                              <span
                                className="permanent-board-piece-badge"
                                style={{
                                  left: `${(cell % 8) * 12.5}%`,
                                  top: `${Math.floor(cell / 8) * 12.5}%`,
                                }}
                                aria-hidden="true"
                              >
                                {isTarget ? (
                                  <span className="permanent-badge-tag is-target">대상</span>
                                ) : owned.deployed ? (
                                  <span className="permanent-badge-tag is-deployed">배치</span>
                                ) : isSlotted ? (
                                  <span className="permanent-badge-tag is-slotted">투입</span>
                                ) : (
                                  <span className="permanent-badge-score">+{owned.score * 2}%</span>
                                )}
                              </span>
                            </div>
                          );
                        })}
                      </div>
                    }
                  />
                </BoardFrame>
              </div>
            </div>
          </aside>
        )}
      </div>

      {entryMorphActive &&
        entryRect &&
        createPortal(
          <div ref={entryMorphRef} className="expedition-upgrade-entry-morph" aria-hidden="true">
            <PieceImage pieceKey={targetOwned.key} owner={0} name={targetOwned.name} />
          </div>,
          document.body,
        )}

      {inspecting && (
        <PieceInspectionScreen
          key={`perm-upgrade-inspect-${inspecting.piece.id}`}
          piece={inspecting.piece}
          sourceRect={inspecting.sourceRect}
          getSourceRect={() => inspecting.sourceRect}
          compendiumPieces={compendiumPieces}
          encounterStatuses={encounterStatuses}
          onClosed={() => setInspecting(null)}
        />
      )}
    </section>,
    document.body,
  );
}
