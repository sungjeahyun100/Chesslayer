import { useMemo, useRef, useState } from "react";
import { nodeTypes } from "../ActMap";
import type { EncounterEntry } from "../encounters";
import type { NodeKind } from "../types";
import {
  BOSS_LANE,
  MAP_LANES,
  createDefaultMapNodes,
  createNodeUid,
  validateEditorMap,
} from "./configBuilder";
import { NodeInspectorDrawer } from "./NodeInspectorDrawer";
import type {
  BossPolicy,
  DebugCatalog,
  DebugPieceEntry,
  EditorMapNode,
  EditorNodeSpec,
  EditorRosterPiece,
} from "./types";

const CHART_WIDTH = 500;
const LANE_LEFT_X = 58;
const LANE_GAP = 64;
const ROW_GAP = 104.5;

const laneX = (lane: number, kind: NodeKind) =>
  kind === "boss" ? CHART_WIDTH / 2 : LANE_LEFT_X + lane * LANE_GAP;

const rowY = (row: number, totalRows: number) =>
  58 + (totalRows - 1 - row) * ROW_GAP;

export function MapBuilder({
  useCustomMap,
  mapRows,
  bossPolicy,
  nodes,
  debugCatalog,
  encounters,
  pieceCatalog,
  roster,
  bossPreview,
  maxFloors,
  onToggleCustomMap,
  onChangeMapRows,
  onChangeBossPolicy,
  onChangeNodes,
}: {
  useCustomMap: boolean;
  mapRows: number;
  bossPolicy: BossPolicy;
  nodes: EditorMapNode[];
  debugCatalog: DebugCatalog;
  encounters: EncounterEntry[];
  pieceCatalog: DebugPieceEntry[];
  roster: EditorRosterPiece[];
  bossPreview: string;
  maxFloors: number;
  onToggleCustomMap: (custom: boolean) => void;
  onChangeMapRows: (rows: number) => void;
  onChangeBossPolicy: (policy: BossPolicy) => void;
  onChangeNodes: (nodes: EditorMapNode[]) => void;
}) {
  const [selectedUid, setSelectedUid] = useState<string | null>(nodes[0]?.uid ?? null);
  const [linkingFromUid, setLinkingFromUid] = useState<string | null>(null);
  const [linkModeEnabled, setLinkModeEnabled] = useState(false);
  const [dragLink, setDragLink] = useState<{ fromUid: string; x: number; y: number; hoverUid: string | null } | null>(null);
  const chartRef = useRef<HTMLElement>(null);

  const validation = useMemo(() => validateEditorMap(nodes), [nodes]);
  const effectiveRows = useMemo(
    () => Math.max(mapRows, ...nodes.map((node) => node.row + 1), 1),
    [mapRows, nodes],
  );
  const chartHeight = 58 + (effectiveRows - 1) * ROW_GAP + 92;

  const nodeMap = useMemo(() => new Map(nodes.map((node) => [node.uid, node])), [nodes]);
  const selectedNode = selectedUid ? nodeMap.get(selectedUid) ?? null : null;

  const bossRows = useMemo(() => {
    const set = new Set<number>();
    for (const node of nodes) {
      if (node.kind === "boss") set.add(node.row);
    }
    return set;
  }, [nodes]);

  const edges = useMemo(() => {
    const list: [EditorMapNode, EditorMapNode][] = [];
    for (const from of nodes) {
      for (const nextUid of from.nextUids) {
        const to = nodeMap.get(nextUid);
        if (to && to.row > from.row) {
          list.push([from, to]);
        }
      }
    }
    return list;
  }, [nodes, nodeMap]);

  function toggleEdge(fromUid: string, toUid: string) {
    const from = nodeMap.get(fromUid);
    const to = nodeMap.get(toUid);
    if (!from || !to || to.row <= from.row) return;
    const exists = from.nextUids.includes(toUid);
    onChangeNodes(
      nodes.map((node) =>
        node.uid === fromUid
          ? {
              ...node,
              nextUids: exists
                ? node.nextUids.filter((uid) => uid !== toUid)
                : [...node.nextUids, toUid],
            }
          : node,
      ),
    );
  }

  function addNodeAt(row: number, lane: number) {
    if (bossRows.has(row)) return;
    if (nodes.some((node) => node.row === row && node.lane === lane)) return;
    const isTopRow = row === effectiveRows - 1;
    const rowHasAny = nodes.some((node) => node.row === row);
    const defaultKind: NodeKind =
      isTopRow && !rowHasAny && debugCatalog.nodes.includes("boss")
        ? "boss"
        : debugCatalog.nodes.includes("combat")
          ? "combat"
          : debugCatalog.nodes[0] ?? "combat";
    const created: EditorMapNode = {
      uid: createNodeUid(),
      row,
      lane: defaultKind === "boss" ? BOSS_LANE : lane,
      kind: defaultKind,
      nextUids: [],
      spec: null,
    };
    onChangeNodes([...nodes, created]);
    setSelectedUid(created.uid);
  }

  function updateNodeKind(uid: string, kind: NodeKind) {
    const target = nodeMap.get(uid);
    if (!target) return;
    const hasPeers = nodes.some((peer) => peer.row === target.row && peer.uid !== uid);
    if (kind === "boss" && hasPeers) return;
    onChangeNodes(
      nodes.map((node) =>
        node.uid === uid
          ? {
              ...node,
              kind,
              lane: kind === "boss" ? BOSS_LANE : node.lane,
              spec: null,
            }
          : node,
      ),
    );
  }

  function updateNodeSpec(uid: string, spec: EditorNodeSpec | null) {
    onChangeNodes(nodes.map((node) => (node.uid === uid ? { ...node, spec } : node)));
  }

  function deleteNode(uid: string) {
    onChangeNodes(
      nodes
        .filter((node) => node.uid !== uid)
        .map((node) => ({
          ...node,
          nextUids: node.nextUids.filter((next) => next !== uid),
        })),
    );
    if (selectedUid === uid) setSelectedUid(null);
    if (linkingFromUid === uid) setLinkingFromUid(null);
  }

  function handleNodeClick(node: EditorMapNode) {
    if (linkingFromUid) {
      if (linkingFromUid === node.uid) {
        setLinkingFromUid(null);
        return;
      }
      const from = nodeMap.get(linkingFromUid);
      if (from && node.row > from.row) {
        toggleEdge(from.uid, node.uid);
        if (!linkModeEnabled) setLinkingFromUid(null);
      } else {
        setLinkingFromUid(node.uid);
      }
      return;
    }
    if (linkModeEnabled) {
      setLinkingFromUid(node.uid);
      setSelectedUid(node.uid);
      return;
    }
    setSelectedUid(node.uid);
  }

  function chartCoords(clientX: number, clientY: number): { x: number; y: number } {
    const rect = chartRef.current?.getBoundingClientRect();
    if (!rect || rect.width === 0 || rect.height === 0) return { x: 0, y: 0 };
    return {
      x: ((clientX - rect.left) / rect.width) * CHART_WIDTH,
      y: ((clientY - rect.top) / rect.height) * chartHeight,
    };
  }

  function findHoveredNodeUid(x: number, y: number, fromRow: number): string | null {
    for (const candidate of nodes) {
      if (candidate.row <= fromRow) continue;
      const cx = laneX(candidate.lane, candidate.kind);
      const cy = rowY(candidate.row, effectiveRows);
      if (Math.hypot(x - cx, y - cy) <= 28) return candidate.uid;
    }
    return null;
  }

  return (
    <div className="ed-map-builder">
      <div className="ed-map-toolbar">
        <div className="ed-chip-tabs" role="group" aria-label="지도 방식">
          <button type="button" className={useCustomMap ? "is-active" : ""} onClick={() => onToggleCustomMap(true)}>커스텀 경로</button>
          <button type="button" className={!useCustomMap ? "is-active" : ""} onClick={() => onToggleCustomMap(false)}>자동 생성 지도</button>
        </div>

        {useCustomMap && (
          <>
            <div className="ed-inline-control">
              <span>단계 수</span>
              <div className="ed-stepper">
                <button
                  type="button"
                  disabled={effectiveRows <= 1}
                  onClick={() => {
                    const nextRows = Math.max(1, effectiveRows - 1);
                    onChangeMapRows(nextRows);
                    onChangeNodes(
                      nodes
                        .filter((node) => node.row < nextRows)
                        .map((node) => ({
                          ...node,
                          nextUids: node.nextUids.filter((uid) => {
                            const target = nodeMap.get(uid);
                            return target ? target.row < nextRows : false;
                          }),
                        })),
                    );
                  }}
                >
                  −
                </button>
                <span>{effectiveRows}</span>
                <button
                  type="button"
                  disabled={effectiveRows >= 15}
                  onClick={() => onChangeMapRows(Math.min(15, effectiveRows + 1))}
                >
                  +
                </button>
              </div>
            </div>

            <div className="ed-inline-control">
              <span>보스 이후</span>
              <div className="ed-chip-tabs">
                <button type="button" className={bossPolicy === "victory" ? "is-active" : ""} onClick={() => onChangeBossPolicy("victory")}>원정 승리</button>
                <button type="button" className={bossPolicy === "follow_edges" ? "is-active" : ""} onClick={() => onChangeBossPolicy("follow_edges")}>다음 경로 계속</button>
              </div>
            </div>

            <button
              type="button"
              className={`ed-action-chip${linkModeEnabled || linkingFromUid ? " is-selected" : ""}`}
              aria-pressed={linkModeEnabled}
              onClick={() => {
                setLinkModeEnabled((on) => !on);
                setLinkingFromUid(null);
              }}
            >
              {linkModeEnabled ? "길 잇기 켜짐" : "길 잇기 모드"}
            </button>

            <div className="ed-map-templates">
              <button
                type="button"
                className="ed-btn-soft"
                onClick={() => {
                  const next = createDefaultMapNodes(debugCatalog.nodes);
                  onChangeMapRows(4);
                  onChangeNodes(next);
                  setSelectedUid(next[0]?.uid ?? null);
                }}
              >
                기본 경로
              </button>
              <button
                type="button"
                className="ed-btn-soft"
                onClick={() => {
                  const single: EditorMapNode = {
                    uid: createNodeUid(),
                    row: 0,
                    lane: 3,
                    kind: "combat",
                    nextUids: [],
                    spec: null,
                  };
                  onChangeMapRows(1);
                  onChangeNodes([single]);
                  setSelectedUid(single.uid);
                }}
              >
                단일 전투
              </button>
              <button
                type="button"
                className="ed-btn-ghost"
                onClick={() => {
                  onChangeNodes([]);
                  setSelectedUid(null);
                  setLinkingFromUid(null);
                }}
              >
                비우기
              </button>
            </div>
          </>
        )}
      </div>

      {!useCustomMap ? (
        <div className="ed-auto-map-card">
          <h3>자동 생성 지도 사용 중</h3>
          <p>원정을 시작하면 선택한 층과 시드에 맞춰 표준 원정 경로가 자동으로 생성됩니다.</p>
          <button type="button" className="primary" onClick={() => onToggleCustomMap(true)}>
            커스텀 경로로 전환
          </button>
        </div>
      ) : (
        <>
          {validation.messages.length > 0 && (
            <div className="ed-map-warnings" role="status">
              {validation.messages.map((message) => (
                <span key={message}>⚠ {message}</span>
              ))}
            </div>
          )}

          {linkingFromUid && (
            <div className="ed-brush-banner" role="status">
              <span>위쪽 단계의 지점을 클릭하면 길이 이어지거나 끊어집니다.</span>
              <button type="button" className="ed-btn-ghost" onClick={() => { setLinkingFromUid(null); setLinkModeEnabled(false); }}>
                완료
              </button>
            </div>
          )}

          <div className="ed-map-workspace">
            <div className="ed-map-canvas-panel">
              <section
                ref={chartRef}
                className="map-chart ed-map-chart"
                aria-label="커스텀 원정 경로 에디터"
                style={{ height: chartHeight }}
              >
                <div className="map-direction">보스를 향해 ↑ · 빈 칸 클릭으로 지점 추가 · 노드 드래그로 길 잇기</div>

                <svg
                  className="map-connections ed-map-svg"
                  viewBox={`0 0 ${CHART_WIDTH} ${chartHeight}`}
                  preserveAspectRatio="none"
                >
                  {edges.map(([from, to]) => {
                    const x1 = laneX(from.lane, from.kind);
                    const y1 = rowY(from.row, effectiveRows);
                    const x2 = laneX(to.lane, to.kind);
                    const y2 = rowY(to.row, effectiveRows);
                    const distance = Math.hypot(x2 - x1, y2 - y1);
                    const count = Math.max(1, Math.round(distance * 0.12));
                    const angle = (Math.atan2(y2 - y1, x2 - x1) * 180) / Math.PI;
                    const highlighted = selectedUid === from.uid || selectedUid === to.uid;
                    return (
                      <g
                        key={`${from.uid}-${to.uid}`}
                        className={`ed-edge-group${highlighted ? " is-highlighted" : ""}`}
                        onClick={(event) => {
                          event.stopPropagation();
                          toggleEdge(from.uid, to.uid);
                        }}
                      >
                        <line x1={x1} y1={y1} x2={x2} y2={y2} stroke="transparent" strokeWidth="18" />
                        {Array.from({ length: count }, (_, point) => {
                          const t = (point + 1) / (count + 1);
                          const px = x1 + (x2 - x1) * t;
                          const py = y1 + (y2 - y1) * t;
                          return (
                            <rect
                              key={point}
                              className="road-point"
                              x={px - 2.5}
                              y={py - 1}
                              width="5"
                              height="2"
                              transform={`rotate(${angle} ${px} ${py})`}
                            />
                          );
                        })}
                      </g>
                    );
                  })}

                  {dragLink && nodeMap.get(dragLink.fromUid) && (() => {
                    const from = nodeMap.get(dragLink.fromUid)!;
                    const x1 = laneX(from.lane, from.kind);
                    const y1 = rowY(from.row, effectiveRows);
                    return (
                      <line
                        className="ed-drag-link-line"
                        x1={x1}
                        y1={y1}
                        x2={dragLink.x}
                        y2={dragLink.y}
                      />
                    );
                  })()}
                </svg>

                {Array.from({ length: effectiveRows }, (_, row) => {
                  const rowHasBoss = bossRows.has(row);
                  const rowMissingStart = row === 0 && validation.missingStartRow;
                  const yPct = (rowY(row, effectiveRows) / chartHeight) * 100;
                  return (
                    <div key={row} className={`ed-map-row-guide${rowMissingStart ? " is-missing-start" : ""}`} style={{ top: `${yPct}%` }}>
                      <span className="ed-row-label">{row === 0 ? "출발 1" : `${row + 1}단계`}</span>
                      {!rowHasBoss &&
                        Array.from({ length: MAP_LANES }, (_, lane) => {
                          const occupied = nodes.some((node) => node.row === row && node.lane === lane);
                          if (occupied) return null;
                          const xPct = (laneX(lane, "combat") / CHART_WIDTH) * 100;
                          return (
                            <button
                              key={lane}
                              type="button"
                              className="ed-empty-node-slot"
                              style={{ left: `${xPct}%` }}
                              aria-label={`${row + 1}단계 ${lane + 1}레인에 지점 추가`}
                              onClick={() => addNodeAt(row, lane)}
                            >
                              +
                            </button>
                          );
                        })}
                    </div>
                  );
                })}

                {nodes.map((node) => {
                  const xPct = (laneX(node.lane, node.kind) / CHART_WIDTH) * 100;
                  const yPct = (rowY(node.row, effectiveRows) / chartHeight) * 100;
                  const isSelected = selectedUid === node.uid;
                  const isLinkOrigin = linkingFromUid === node.uid || dragLink?.fromUid === node.uid;
                  const isLinkHover = dragLink?.hoverUid === node.uid;
                  const unreachable = validation.unreachableUids.has(node.uid);
                  const bossConflict = validation.bossConflictRows.has(node.row);
                  const hasCustomSpec = node.spec !== null;

                  return (
                    <div
                      key={node.uid}
                      className={`map-node-slot kind-${node.kind} ed-node-slot${isSelected ? " is-selected" : ""}${isLinkOrigin ? " is-link-origin" : ""}${isLinkHover ? " is-link-hover" : ""}${unreachable || bossConflict ? " is-warning" : ""}`}
                      style={{ left: `${xPct}%`, top: `${yPct}%` }}
                    >
                      <button
                        type="button"
                        className="map-node"
                        data-editor-node-id={node.uid}
                        data-kind={node.kind}
                        data-row={node.row}
                        aria-label={`${node.row + 1}단계 ${nodeTypes[node.kind].label}`}
                        onClick={() => handleNodeClick(node)}
                        onPointerDown={(event) => {
                          if (event.button !== 0 || linkModeEnabled) return;
                          const startX = event.clientX;
                          const startY = event.clientY;
                          let dragging = false;
                          const move = (moveEvent: PointerEvent) => {
                            if (!dragging && Math.hypot(moveEvent.clientX - startX, moveEvent.clientY - startY) < 9) {
                              return;
                            }
                            dragging = true;
                            const coords = chartCoords(moveEvent.clientX, moveEvent.clientY);
                            const hoverUid = findHoveredNodeUid(coords.x, coords.y, node.row);
                            setDragLink({ fromUid: node.uid, x: coords.x, y: coords.y, hoverUid });
                          };
                          const up = (upEvent: PointerEvent) => {
                            window.removeEventListener("pointermove", move);
                            window.removeEventListener("pointerup", up);
                            window.removeEventListener("pointercancel", up);
                            if (dragging) {
                              const coords = chartCoords(upEvent.clientX, upEvent.clientY);
                              const targetUid = findHoveredNodeUid(coords.x, coords.y, node.row);
                              if (targetUid) toggleEdge(node.uid, targetUid);
                              setDragLink(null);
                            }
                          };
                          window.addEventListener("pointermove", move);
                          window.addEventListener("pointerup", up);
                          window.addEventListener("pointercancel", up);
                        }}
                      >
                        <span aria-hidden="true">{nodeTypes[node.kind].icon}</span>
                      </button>
                      {hasCustomSpec && <span className="ed-node-spec-dot" title="세부 설정 적용됨">★</span>}
                      {(unreachable || bossConflict) && <span className="ed-node-warn-dot" title="연결 또는 배치 확인 필요">!</span>}
                    </div>
                  );
                })}
              </section>
            </div>

            <div className="ed-map-inspector-panel">
              {selectedNode ? (
                <NodeInspectorDrawer
                  node={selectedNode}
                  allNodes={nodes}
                  debugCatalog={debugCatalog}
                  encounters={encounters}
                  pieceCatalog={pieceCatalog}
                  roster={roster}
                  bossPreview={bossPreview}
                  maxFloors={maxFloors}
                  linkingFromUid={linkingFromUid}
                  hasPeerInRow={nodes.some((peer) => peer.row === selectedNode.row && peer.uid !== selectedNode.uid)}
                  onChangeKind={(kind) => updateNodeKind(selectedNode.uid, kind)}
                  onChangeSpec={(spec) => updateNodeSpec(selectedNode.uid, spec)}
                  onToggleNext={(targetUid) => toggleEdge(selectedNode.uid, targetUid)}
                  onStartLinkMode={() => setLinkingFromUid((cur) => (cur === selectedNode.uid ? null : selectedNode.uid))}
                  onDeleteNode={() => deleteNode(selectedNode.uid)}
                  onClose={() => setSelectedUid(null)}
                />
              ) : (
                <div className="ed-empty-inspector">
                  <h3>지점을 선택하세요</h3>
                  <p>지도 위의 노드를 클릭하면 종류, 전투 상대, 이벤트, 상점 상품, 보물 유물을 설정할 수 있습니다.</p>
                </div>
              )}
            </div>
          </div>
        </>
      )}
    </div>
  );
}
