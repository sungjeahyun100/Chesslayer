import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { PieceImage } from "../PieceImage";
import type { RestOption, UpgradePath } from "../types";
import {
  buildUpgradeTree,
  classifyUpgradeTree,
  upgradeEdgeKey,
  type SkillNode,
  type UpgradeEdgeStatus,
  type UpgradeNodeStatus,
} from "../upgradeTree";
import type { CodexTreeNode } from "./codexUpgradeGraph";

export interface UpgradeTreeRolloutContext {
  node: SkillNode;
  status: UpgradeNodeStatus;
  lockReason: string | null;
  directEdge?: UpgradePath;
  onClose: () => void;
}

interface CameraState {
  tx: number;
  ty: number;
  zoom: number;
  animate: boolean;
}

interface Bounds {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

const MIN_ZOOM = 0.35;
const MAX_ZOOM = 2.1;
const NODE_HALF_W = 88;
const NODE_TOP_PAD = 42;
const NODE_BOTTOM_PAD = 96;

function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value));
}

function computeTreeBounds(nodes: SkillNode[]): Bounds {
  if (nodes.length === 0) {
    return { left: 0, top: 0, right: 300, bottom: 240 };
  }
  return {
    left: Math.min(...nodes.map((n) => n.x - NODE_HALF_W)),
    top: Math.min(...nodes.map((n) => n.y - NODE_TOP_PAD)),
    right: Math.max(...nodes.map((n) => n.x + NODE_HALF_W)),
    bottom: Math.max(...nodes.map((n) => n.y + NODE_BOTTOM_PAD)),
  };
}

function statusBadgeText(status: UpgradeNodeStatus): string {
  switch (status) {
    case "current":
      return "현재 기물";
    case "passed":
      return "진화 완료";
    case "available":
      return "강화 가능";
    case "insufficient_material":
      return "재료 부족";
    case "locked":
      return "잠김";
    case "inactive_branch":
      return "미선택 분기";
  }
}

function statusMarkGlyph(status: UpgradeNodeStatus, hasIncoming: boolean): string {
  switch (status) {
    case "current":
      return "★";
    case "passed":
      return "◆";
    case "available":
      return "+";
    case "insufficient_material":
      return "!";
    case "locked":
      return hasIncoming ? "🔒" : "·";
    case "inactive_branch":
      return "×";
  }
}

interface TreeInteraction {
  selectedKind?: number | null;
  focusedKind?: number | null;
  pulsingEdgeKey?: string | null;
  focusChargeLevel?: number;
  focusAnimState?: "idle" | "channeling" | "success" | "failure";
  overrideFocusedKey?: string | null;
  busy?: boolean;
  onSelectNode: (kind: number | null) => void;
  onInspectNode?: (kind: number, rect: DOMRect | null) => void;
  onFocusOrbRectChange?: (rect: DOMRect | null) => void;
}

interface UpgradeTreeCanvasProps extends TreeInteraction {
  piece: RestOption;
  paths: UpgradePath[];
  selectedKind: number | null;
  focusedKind: number | null;
  acquired?: number[];
  upgradeLockReason?: string;
  canAffordUpgrade?: (targetKind: number) => boolean;
  insufficientMaterialReason?: string;
  renderRollout: (ctx: UpgradeTreeRolloutContext) => ReactNode;
}

export function UpgradeTreeCanvas({
  piece,
  paths,
  acquired = [],
  upgradeLockReason,
  canAffordUpgrade,
  insufficientMaterialReason,
  renderRollout,
  ...interaction
}: UpgradeTreeCanvasProps) {
  const tree = useMemo(() => buildUpgradeTree(paths, piece), [paths, piece]);
  const classification = useMemo(
    () =>
      classifyUpgradeTree(tree, piece, paths, {
        acquired,
        upgradeLockReason,
        canAffordUpgrade,
        insufficientReason: insufficientMaterialReason,
      }),
    [tree, piece, paths, acquired, upgradeLockReason, canAffordUpgrade, insufficientMaterialReason],
  );
  return (
    <UpgradeTreeMap
      tree={tree}
      piece={piece}
      view={{ mode: "upgrade", classification, renderRollout }}
      {...interaction}
    />
  );
}

const codexBadges = {
  undiscovered: { label: "미발견", glyph: "🔒", style: "locked" },
  discovered: { label: "발견", glyph: "○", style: "available" },
  collected: { label: "수집 완료", glyph: "◆", style: "passed" },
} as const;

type TreeView =
  | {
      mode: "upgrade";
      classification: ReturnType<typeof classifyUpgradeTree>;
      renderRollout: UpgradeTreeCanvasProps["renderRollout"];
    }
  | {
      mode: "codex";
      nodes: ReadonlyMap<number, CodexTreeNode>;
      edgeStates: ReadonlyMap<string, UpgradeEdgeStatus>;
    };

export function UpgradeTreeMap({
  tree,
  piece,
  view,
  selectedKind = null,
  focusedKind = null,
  pulsingEdgeKey = null,
  focusChargeLevel = 0,
  focusAnimState = "idle",
  overrideFocusedKey = null,
  busy = false,
  onSelectNode,
  onInspectNode,
  onFocusOrbRectChange,
}: TreeInteraction & {
  tree: ReturnType<typeof buildUpgradeTree>;
  piece: Pick<RestOption, "id" | "kind" | "name">;
  view: TreeView;
}) {
  const isCodex = view.mode === "codex";
  const edgeStates = isCodex ? view.edgeStates : view.classification.edgeStates;
  const bounds = useMemo(() => computeTreeBounds(tree.nodes), [tree.nodes]);

  const viewportRef = useRef<HTMLDivElement>(null);
  const rolloutRef = useRef<HTMLDivElement>(null);
  const [viewSize, setViewSize] = useState({ width: 0, height: 0 });
  const [camera, setCamera] = useState<CameraState>({ tx: 0, ty: 0, zoom: 0.8, animate: false });
  const cameraRef = useRef(camera);
  cameraRef.current = camera;

  const preFocusCameraRef = useRef<CameraState | null>(null);
  const prevFocusRef = useRef<number | null>(null);
  const prevPieceKeyRef = useRef<{ id: number; kind: number } | null>(null);
  const panRef = useRef<{
    pointerId: number;
    startX: number;
    startY: number;
    origTx: number;
    origTy: number;
    moved: boolean;
  } | null>(null);
  const suppressClickRef = useRef(false);
  const [isPanning, setIsPanning] = useState(false);

  const computeFitCamera = useCallback(
    (vw: number, vh: number, animate: boolean): CameraState => {
      if (vw <= 0 || vh <= 0) return { tx: 0, ty: 0, zoom: 0.85, animate: false };
      const contentW = Math.max(180, bounds.right - bounds.left);
      const contentH = Math.max(160, bounds.bottom - bounds.top);
      const padX = Math.min(140, vw * (isCodex ? 0.12 : 0.14));
      const padY = Math.min(130, vh * (isCodex ? 0.15 : 0.18));
      const fitZoom = clamp(
        Math.min((vw - padX) / contentW, (vh - padY) / contentH),
        isCodex ? 0 : 0.42,
        isCodex ? 1.22 : 1.12,
      );
      const cx = (bounds.left + bounds.right) / 2;
      const cy = (bounds.top + bounds.bottom) / 2;
      return {
        tx: vw / 2 - cx * fitZoom,
        ty: vh / 2 - cy * fitZoom,
        zoom: fitZoom,
        animate,
      };
    },
    [bounds, isCodex],
  );
  const minZoom = isCodex
    ? Math.min(MIN_ZOOM, computeFitCamera(viewSize.width, viewSize.height, false).zoom)
    : MIN_ZOOM;

  const computeFocusCamera = useCallback(
    (node: SkillNode, vw: number, vh: number): CameraState => {
      const narrow = vw <= 900;
      const zoom = narrow ? 1.12 : clamp(vw * 0.00145, 1.25, 1.56);
      const xRatio = narrow ? 0.5 : 0.27;
      const yRatio = narrow ? 0.23 : 0.5;
      return {
        tx: vw * xRatio - node.x * zoom,
        ty: vh * yRatio - node.y * zoom,
        zoom,
        animate: true,
      };
    },
    [],
  );

  // Track viewport size.
  useLayoutEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const updateSize = () => {
      const w = el.clientWidth;
      const h = el.clientHeight;
      setViewSize((prev) => (prev.width === w && prev.height === h ? prev : { width: w, height: h }));
    };
    updateSize();
    const observer = new ResizeObserver(updateSize);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  // Auto-fit when entering for a piece (or changing piece.id) and handle focus zoom-in/out.
  useLayoutEffect(() => {
    if (viewSize.width === 0 || viewSize.height === 0) return;

    const prevPiece = prevPieceKeyRef.current;
    const pieceChanged = !prevPiece || prevPiece.id !== piece.id;
    const kindChanged = prevPiece !== null && prevPiece.kind !== piece.kind;
    prevPieceKeyRef.current = { id: piece.id, kind: piece.kind };

    const prevFocus = prevFocusRef.current;
    prevFocusRef.current = focusedKind;

    if (focusedKind !== null) {
      const targetNode = tree.nodes.find((n) => n.kind === focusedKind);
      if (targetNode) {
        if (prevFocus === null) {
          preFocusCameraRef.current = { ...cameraRef.current, animate: true };
        }
        setCamera(computeFocusCamera(targetNode, viewSize.width, viewSize.height));
      }
      return;
    }

    if (prevFocus !== null) {
      if (kindChanged) {
        setCamera(computeFitCamera(viewSize.width, viewSize.height, true));
      } else if (preFocusCameraRef.current) {
        setCamera({ ...preFocusCameraRef.current, animate: true });
      } else {
        setCamera(computeFitCamera(viewSize.width, viewSize.height, true));
      }
      preFocusCameraRef.current = null;
      return;
    }

    if (pieceChanged || isCodex) {
      const fit = computeFitCamera(viewSize.width, viewSize.height, false);
      const current = isCodex ? tree.nodes.find((node) => node.kind === piece.kind) : null;
      if (current && fit.zoom < 0.8) {
        const zoom = 0.8;
        setCamera({
          tx: viewSize.width * 0.32 - current.x * zoom,
          ty: viewSize.height / 2 - current.y * zoom,
          zoom,
          animate: false,
        });
      } else {
        setCamera(fit);
      }
    }
  }, [
    piece.id,
    piece.kind,
    focusedKind,
    viewSize.width,
    viewSize.height,
    tree.nodes,
    computeFitCamera,
    computeFocusCamera,
    isCodex,
  ]);

  // Report focused orb screen rect for stone absorption animation.
  const reportFocusOrbRect = useCallback(() => {
    if (!onFocusOrbRectChange) return;
    if (focusedKind === null || !viewportRef.current) {
      onFocusOrbRectChange(null);
      return;
    }
    const orb = viewportRef.current.querySelector<HTMLElement>(
      `.ut-node[data-ut-kind="${focusedKind}"] .ut-node-orb`,
    );
    onFocusOrbRectChange(orb ? orb.getBoundingClientRect() : null);
  }, [focusedKind, onFocusOrbRectChange]);

  useEffect(() => {
    if (focusedKind === null) {
      onFocusOrbRectChange?.(null);
      return;
    }
    const raf = window.requestAnimationFrame(reportFocusOrbRect);
    const timer = window.setTimeout(reportFocusOrbRect, 360);
    window.addEventListener("resize", reportFocusOrbRect);
    return () => {
      window.cancelAnimationFrame(raf);
      window.clearTimeout(timer);
      window.removeEventListener("resize", reportFocusOrbRect);
    };
  }, [focusedKind, camera, reportFocusOrbRect, onFocusOrbRectChange]);

  // Native non-passive wheel zoom around cursor.
  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const onWheel = (event: WheelEvent) => {
      if (focusedKind !== null || busy) return;
      event.preventDefault();
      const rect = el.getBoundingClientRect();
      const cursorX = event.clientX - rect.left;
      const cursorY = event.clientY - rect.top;
      const factor = event.deltaY < 0 ? 1.12 : 1 / 1.12;
      setCamera((prev) => {
        const nextZoom = clamp(prev.zoom * factor, minZoom, MAX_ZOOM);
        if (Math.abs(nextZoom - prev.zoom) < 0.001) return prev;
        const worldX = (cursorX - prev.tx) / prev.zoom;
        const worldY = (cursorY - prev.ty) / prev.zoom;
        return {
          tx: cursorX - worldX * nextZoom,
          ty: cursorY - worldY * nextZoom,
          zoom: nextZoom,
          animate: false,
        };
      });
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [focusedKind, busy, minZoom]);

  const zoomAroundCenter = (nextZoomRaw: number) => {
    if (focusedKind !== null || busy) return;
    const vw = viewSize.width;
    const vh = viewSize.height;
    setCamera((prev) => {
      const nextZoom = clamp(nextZoomRaw, minZoom, MAX_ZOOM);
      const cx = vw / 2;
      const cy = vh / 2;
      const worldX = (cx - prev.tx) / prev.zoom;
      const worldY = (cy - prev.ty) / prev.zoom;
      return {
        tx: cx - worldX * nextZoom,
        ty: cy - worldY * nextZoom,
        zoom: nextZoom,
        animate: true,
      };
    });
  };

  const centerOnCurrentPiece = () => {
    if (focusedKind !== null || busy) return;
    const currentNode = tree.nodes.find((n) => n.kind === piece.kind);
    if (!currentNode || viewSize.width <= 0 || viewSize.height <= 0) return;
    const targetZoom = clamp(Math.max(camera.zoom, 0.86), MIN_ZOOM, 1.25);
    setCamera({
      tx: viewSize.width / 2 - currentNode.x * targetZoom,
      ty: viewSize.height / 2 - currentNode.y * targetZoom,
      zoom: targetZoom,
      animate: true,
    });
  };

  const selectedNode = useMemo(
    () => (selectedKind !== null ? tree.nodes.find((n) => n.kind === selectedKind) ?? null : null),
    [selectedKind, tree.nodes],
  );

  // Position rollout panel right beside the selected node's orb.
  useLayoutEffect(() => {
    const panel = rolloutRef.current;
    const vp = viewportRef.current;
    if (!panel || !vp || !selectedNode || focusedKind !== null) return;

    const place = () => {
      const vpW = vp.clientWidth;
      const vpH = vp.clientHeight;
      const orbScreenX = camera.tx + selectedNode.x * camera.zoom;
      const orbScreenY = camera.ty + selectedNode.y * camera.zoom;
      const orbHalfScreen = 36 * camera.zoom;
      const gap = 18;
      const margin = 14;
      const panelW = panel.offsetWidth || 300;
      const panelH = panel.offsetHeight || 220;

      const rightX = orbScreenX + orbHalfScreen + gap;
      const leftX = orbScreenX - orbHalfScreen - gap - panelW;
      const side: "right" | "left" =
        rightX + panelW + margin <= vpW || leftX < margin ? "right" : "left";
      const x = clamp(side === "right" ? rightX : leftX, margin, Math.max(margin, vpW - panelW - margin));
      const y = clamp(orbScreenY - panelH / 2, margin, Math.max(margin, vpH - panelH - margin));

      panel.style.left = `${x}px`;
      panel.style.top = `${y}px`;
      panel.dataset.side = side;

      const stemTop = clamp(orbScreenY - y, 22, Math.max(22, panelH - 22));
      panel.style.setProperty("--stem-top", `${stemTop}px`);
    };

    place();
    const observer = new ResizeObserver(place);
    observer.observe(panel);
    return () => observer.disconnect();
  }, [selectedNode, focusedKind, camera, viewSize]);

  const focusEdgeKey = focusedKind !== null ? upgradeEdgeKey(piece.kind, focusedKind) : null;

  const hud = focusedKind === null && (
    <div className="ut-hud" onPointerDown={(event) => event.stopPropagation()}>
      {isCodex ? (
        <div className="ut-legend" aria-label="도감 노드 상태 범례">
          {Object.values(codexBadges).map(({ label, glyph, style }) => (
            <span className={`ut-legend-item is-${style}`} key={style}>{glyph} {label}</span>
          ))}
        </div>
      ) : (
        <div className="ut-legend" aria-label="강화 노드 상태 범례">
          <span className="ut-legend-item is-current">★ 현재</span>
          <span className="ut-legend-item is-passed">◆ 완료</span>
          {[...edgeStates.values()].includes("available") && (
            <span className="ut-legend-item is-available">+ 강화 가능</span>
          )}
          <span className="ut-legend-item is-insufficient">! 재료 부족</span>
          <span className="ut-legend-item is-locked">🔒 잠김</span>
          <span className="ut-legend-item is-inactive">× 미선택 분기</span>
        </div>
      )}
      <div className="ut-zoom-controls" role="group" aria-label={isCodex ? "도감 트리 카메라 조작" : "강화 트리 카메라 조작"}>
        <button
          type="button"
          aria-label="트리 축소"
          disabled={camera.zoom <= minZoom + 0.01}
          onClick={() => zoomAroundCenter(camera.zoom / 1.2)}
        >
          −
        </button>
        <output aria-live="polite">{Math.round(camera.zoom * 100)}%</output>
        <button
          type="button"
          aria-label="트리 확대"
          disabled={camera.zoom >= MAX_ZOOM - 0.01}
          onClick={() => zoomAroundCenter(camera.zoom * 1.2)}
        >
          +
        </button>
        <button
          type="button"
          onClick={() => setCamera(computeFitCamera(viewSize.width, viewSize.height, true))}
        >
          전체 보기
        </button>
        <button type="button" onClick={centerOnCurrentPiece}>
          현재 기물
        </button>
      </div>
    </div>
  );

  return (
    <div
      className="ut-canvas-shell"
      data-mode={isCodex ? "codex" : undefined}
      data-focus-mode={focusedKind !== null ? "true" : undefined}
      data-busy={busy ? "true" : undefined}
    >
      <div
        ref={viewportRef}
        className={`ut-viewport ${isPanning ? "is-panning" : ""}`}
        role="region"
        aria-label={isCodex ? "승급 · 진화 경로" : `${piece.name} 강화 트리 지도`}
        onFocus={isCodex ? (event) => {
          if (!(event.target instanceof HTMLButtonElement) || !event.target.matches(":focus-visible")) return;
          const viewport = event.currentTarget.getBoundingClientRect();
          const node = event.target.getBoundingClientRect();
          if (node.left >= viewport.left && node.right <= viewport.right &&
              node.top >= viewport.top && node.bottom <= viewport.bottom) return;
          setCamera((previous) => ({
            ...previous,
            tx: previous.tx + (viewport.left + viewport.right - node.left - node.right) / 2,
            ty: previous.ty + (viewport.top + viewport.bottom - node.top - node.bottom) / 2,
            animate: false,
          }));
        } : undefined}
        onPointerDown={(event) => {
          if (event.button !== 0 || focusedKind !== null || busy) return;
          if ((event.target as Element).closest(".ut-node, .ut-rollout, .ut-hud")) return;
          const el = event.currentTarget;
          panRef.current = {
            pointerId: event.pointerId,
            startX: event.clientX,
            startY: event.clientY,
            origTx: cameraRef.current.tx,
            origTy: cameraRef.current.ty,
            moved: false,
          };
          el.setPointerCapture(event.pointerId);
          setIsPanning(true);
        }}
        onPointerMove={(event) => {
          const pan = panRef.current;
          if (!pan || pan.pointerId !== event.pointerId) return;
          const dx = event.clientX - pan.startX;
          const dy = event.clientY - pan.startY;
          if (!pan.moved && Math.hypot(dx, dy) >= 5) {
            pan.moved = true;
          }
          if (pan.moved) {
            setCamera((prev) => ({
              ...prev,
              tx: pan.origTx + dx,
              ty: pan.origTy + dy,
              animate: false,
            }));
          }
        }}
        onPointerUp={(event) => {
          const pan = panRef.current;
          if (!pan || pan.pointerId !== event.pointerId) return;
          if (pan.moved) {
            suppressClickRef.current = true;
            window.setTimeout(() => {
              suppressClickRef.current = false;
            }, 0);
          }
          panRef.current = null;
          setIsPanning(false);
          if (event.currentTarget.hasPointerCapture(event.pointerId)) {
            event.currentTarget.releasePointerCapture(event.pointerId);
          }
        }}
        onLostPointerCapture={() => {
          panRef.current = null;
          setIsPanning(false);
        }}
        onClick={(event) => {
          if (suppressClickRef.current) return;
          if (focusedKind !== null || busy) return;
          if (!(event.target as Element).closest(".ut-node, .ut-rollout, .ut-hud")) {
            onSelectNode(null);
          }
        }}
      >
        <div
          className={`ut-stage ${camera.animate ? "is-animated" : ""}`}
          style={{
            width: tree.width,
            height: tree.height,
            transform: `translate3d(${camera.tx}px, ${camera.ty}px, 0) scale(${camera.zoom})`,
          }}
          onTransitionEnd={() => {
            if (focusedKind !== null) reportFocusOrbRect();
          }}
        >
          <svg
            className="ut-connections"
            width={tree.width}
            height={tree.height}
            aria-hidden="true"
          >
            {tree.edges.map((edge) => {
              const key = upgradeEdgeKey(edge.from, edge.to);
              const edgeStatus = edgeStates.get(key) ?? "locked";
              const isFocusEdge = focusEdgeKey === key;
              const isPulsing = pulsingEdgeKey === key;
              return (
                <g
                  key={key}
                  className={[
                    "ut-connection",
                    `is-${edgeStatus}`,
                    isFocusEdge ? "is-focus-edge" : "",
                    isPulsing ? "is-pulsing" : "",
                  ]
                    .filter(Boolean)
                    .join(" ")}
                  data-from={edge.from}
                  data-to={edge.to}
                  data-edge-status={edgeStatus}
                >
                  <path className="ut-line-bed" d={edge.d} />
                  <path className="ut-line" d={edge.d} />
                  {isPulsing && <path className="ut-line-pulse" d={edge.d} pathLength={100} />}
                </g>
              );
            })}
          </svg>

          {tree.nodes.map((node) => {
            const upgradeStatus = isCodex ? "locked" : view.classification.nodeStates.get(node.kind) ?? "locked";
            const codexNode = isCodex ? view.nodes.get(node.kind) : undefined;
            const badge = codexNode ? codexBadges[codexNode.status] : {
              label: statusBadgeText(upgradeStatus),
              glyph: statusMarkGlyph(upgradeStatus, node.incoming.length > 0),
              style: upgradeStatus,
            };
            const name = codexNode ? `${codexNode.codexNo} ${node.name}` : node.name;
            const isCurrent = isCodex && node.kind === piece.kind;
            const isSelected = focusedKind === null && selectedKind === node.kind;
            const isFocusTarget = focusedKind === node.kind;
            const isFocusOrigin = focusedKind !== null && node.kind === piece.kind;
            const displayKey = isFocusTarget && overrideFocusedKey ? overrideFocusedKey : node.key;

            return (
              <button
                key={node.kind}
                type="button"
                data-ut-kind={node.kind}
                data-ut-status={codexNode?.status ?? upgradeStatus}
                className={[
                  "ut-node",
                  `is-${badge.style}`,
                  !node.incoming.length ? "is-root" : "",
                  isSelected || isCurrent ? "is-selected" : "",
                  isFocusTarget ? `is-focus-target is-anim-${focusAnimState}` : "",
                  isFocusOrigin ? "is-focus-origin" : "",
                ]
                  .filter(Boolean)
                  .join(" ")}
                style={{
                  left: node.x,
                  top: node.y,
                  ...(isFocusTarget ? { "--charge-level": String(focusChargeLevel) } : {}),
                } as React.CSSProperties}
                disabled={busy || (focusedKind !== null && !isFocusTarget)}
                aria-current={isCurrent || undefined}
                aria-pressed={isCodex ? undefined : isSelected || isFocusTarget}
                aria-label={`${name} · ${badge.label}`}
                onClick={(event) => {
                  event.stopPropagation();
                  if (busy || focusedKind !== null) return;
                  onSelectNode(selectedKind === node.kind ? null : node.kind);
                }}
                onContextMenu={isCodex ? undefined : (event) => {
                  event.preventDefault();
                  event.stopPropagation();
                  const orb = event.currentTarget.querySelector<HTMLElement>(".ut-node-orb");
                  onInspectNode?.(node.kind, (orb ?? event.currentTarget).getBoundingClientRect());
                }}
              >
                <span className="ut-node-orb">
                  {isFocusTarget && focusChargeLevel > 0 && (
                    <span className="ut-charge-aura" aria-hidden="true" />
                  )}
                  {codexNode?.status === "undiscovered" ? (
                    <span className="ut-node-unknown" aria-hidden="true">?</span>
                  ) : (
                    <PieceImage pieceKey={displayKey} owner={codexNode?.owner ?? 0} name={node.name} />
                  )}
                  <span className="ut-node-mark" aria-hidden="true">
                    {badge.glyph}
                  </span>
                </span>
                <strong className="ut-node-name">{name}</strong>
                <small className="ut-node-status">{badge.label}</small>
              </button>
            );
          })}
        </div>

        {!isCodex && selectedNode && focusedKind === null && (
          <div
            key={selectedNode.kind}
            ref={rolloutRef}
            className="ut-rollout"
            role="dialog"
            aria-label={`${selectedNode.name} 강화 정보`}
            onClick={(event) => event.stopPropagation()}
            onPointerDown={(event) => event.stopPropagation()}
          >
            <span className="ut-rollout-stem" aria-hidden="true" />
            {view.renderRollout({
              node: selectedNode,
              status: view.classification.nodeStates.get(selectedNode.kind) ?? "locked",
              lockReason: view.classification.lockReasons.get(selectedNode.kind) ?? null,
              directEdge: view.classification.directEdgesByTo.get(selectedNode.kind),
              onClose: () => onSelectNode(null),
            })}
          </div>
        )}

        {!isCodex && hud}
      </div>
      {isCodex && hud}
    </div>
  );
}
