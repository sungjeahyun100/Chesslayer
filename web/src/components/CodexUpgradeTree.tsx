import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { upgradePathKinds, type UpgradeGraph } from "./codexUpgradeGraph";

export function CodexUpgradeTree({
  graph,
  onSelect,
}: {
  graph: UpgradeGraph;
  onSelect?: (id: string) => void;
}) {
  const viewportRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLDivElement>(null);
  const [paths, setPaths] = useState<string[]>([]);
  const [hoveredKind, setHoveredKind] = useState<number | null>(null);
  const [focusedKind, setFocusedKind] = useState<number | null>(null);
  const highlighted = useMemo(
    () => upgradePathKinds(graph.edges, hoveredKind ?? focusedKind),
    [graph.edges, hoveredKind, focusedKind],
  );

  useLayoutEffect(() => {
    const canvas = canvasRef.current;
    const viewport = viewportRef.current;
    if (!canvas || !viewport) return;

    const nodes = Array.from(canvas.querySelectorAll<HTMLElement>("[data-upgrade-kind]"));
    const current = nodes.find((node) => node.getAttribute("aria-current") === "true");
    if (current) {
      viewport.scrollLeft = current.offsetLeft - (viewport.clientWidth - current.offsetWidth) / 2;
    }

    function measure() {
      if (!canvas) return;
      const bounds = canvas.getBoundingClientRect();
      const boxes = new Map(nodes.map((node) => [Number(node.dataset.upgradeKind), node.getBoundingClientRect()]));
      setPaths(graph.edges.map(({ from, to }) => {
        const source = boxes.get(from)!;
        const target = boxes.get(to)!;
        const x1 = source.right - bounds.left;
        const x2 = target.left - bounds.left;
        const y1 = source.top + source.height / 2 - bounds.top;
        const y2 = target.top + target.height / 2 - bounds.top;
        const bend = (x1 + x2) / 2;
        return `M ${x1} ${y1} C ${bend} ${y1}, ${bend} ${y2}, ${x2} ${y2} M ${x2 - 5} ${y2 - 3} L ${x2} ${y2} L ${x2 - 5} ${y2 + 3}`;
      }));
    }

    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(canvas);
    nodes.forEach((node) => observer.observe(node));
    return () => observer.disconnect();
  }, [graph]);

  return (
    <div
      className="codex-upgrade-tree"
      role="region"
      aria-label="승급 · 진화 경로"
      tabIndex={0}
      ref={viewportRef}
    >
      <div className="codex-upgrade-canvas" ref={canvasRef}>
        <svg className="codex-upgrade-edges" aria-hidden="true">
          {graph.edges.map(({ from, to }, index) => {
            const active = highlighted && (
              (highlighted.ancestors.has(from) && highlighted.ancestors.has(to))
              || (highlighted.descendants.has(from) && highlighted.descendants.has(to))
            );
            return <path key={`${from}:${to}`} d={paths[index]} data-highlighted={Boolean(active)} />;
          })}
        </svg>
        {graph.columns.map((nodes) => (
          <div className="codex-upgrade-column" key={nodes[0].kind}>
            {nodes.map((node) => {
              const current = node.kind === graph.currentKind;
              const content = (
                <>
                  <span className="codex-upgrade-meta">
                    <span className="codex-upgrade-tag">{node.tag}</span>
                    {!node.unlocked && <span>미발견</span>}
                  </span>
                  <strong><span>{node.codexNo}</span> {node.name}</strong>
                  {node.requirements.map((requirement) => (
                    <span className="codex-upgrade-requirement" key={requirement}>{requirement}</span>
                  ))}
                </>
              );
              const cardProps = {
                className: "codex-upgrade-node",
                "data-upgrade-kind": node.kind,
                "data-locked": !node.unlocked,
                onPointerEnter: (event: React.PointerEvent) => {
                  if (event.pointerType !== "touch") setHoveredKind(node.kind);
                },
                onPointerLeave: () => setHoveredKind(null),
              };
              return node.unlocked && !current && onSelect ? (
                <button
                  {...cardProps}
                  type="button"
                  key={node.kind}
                  onFocus={() => setFocusedKind(node.kind)}
                  onBlur={() => setFocusedKind(null)}
                  onClick={() => {
                    setHoveredKind(null);
                    viewportRef.current?.focus({ preventScroll: true });
                    onSelect(String(node.kind));
                  }}
                >
                  {content}
                </button>
              ) : (
                <div {...cardProps} key={node.kind} aria-current={current ? "true" : undefined}>
                  {content}
                </div>
              );
            })}
          </div>
        ))}
      </div>
    </div>
  );
}
