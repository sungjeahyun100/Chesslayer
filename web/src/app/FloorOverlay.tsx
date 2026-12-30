import type { FloorTransition } from "../game/useGamePresentation";
import { expeditionLabel } from "../progress";

export function FloorOverlay({ floorTransition, skipFloorTransition }: { floorTransition: FloorTransition | null; skipFloorTransition: () => void }) {
  if (!floorTransition) return null;
  const { next, stage } = floorTransition;
  const title = expeditionLabel(next);
  return (
    <div className={`floor-transition stage-${stage} act-${next.floor}`} role="status" aria-label={`${title} 진입`}>
      <div className="floor-transition-title">
        <small>CHESSLAYER · EXPEDITION</small>
        <strong>{title}</strong>
        {next.expedition && <span>전체 {next.expedition.total_floors}층</span>}
      </div>
      <button onClick={skipFloorTransition} aria-label="층 전환 연출 건너뛰기">건너뛰기 ↗</button>
    </div>
  );
}
