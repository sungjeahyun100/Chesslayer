import type { CSSProperties } from "react";
import { FLOOR_TRANSITION_TIMING, type FloorTransition } from "../game/useGamePresentation";
import { expeditionLabel } from "../progress";

export function FloorOverlay({ floorTransition, skipFloorTransition }: { floorTransition: FloorTransition | null; skipFloorTransition: () => void }) {
  if (!floorTransition) return null;
  const { next, stage } = floorTransition;
  const title = expeditionLabel(next);
  const style = {
    "--floor-fade-in-ms": `${FLOOR_TRANSITION_TIMING.fadeInMs}ms`,
    "--floor-fade-out-ms": `${FLOOR_TRANSITION_TIMING.fadeOutMs}ms`,
  } as CSSProperties;
  return (
    <div className={`floor-transition stage-${stage} act-${next.floor}`} style={style} role="status" aria-label={`${title} 진입`}>
      <div className="floor-transition-title">
        <small>CHESSLAYER · EXPEDITION</small>
        <strong>{title}</strong>
        {next.expedition && <span>전체 {next.expedition.total_floors}층</span>}
      </div>
      <button onClick={skipFloorTransition} aria-label="층 전환 연출 건너뛰기">건너뛰기 ↗</button>
    </div>
  );
}
