import type { FloorTransition } from "../game/useGamePresentation";
import { floorLabel, floorName } from "../progress";

export function FloorOverlay({ floorTransition, skipFloorTransition }: { floorTransition: FloorTransition | null; skipFloorTransition: () => void }) {
  const next = floorTransition?.next;
  return <>
    {floorTransition && <div className={`floor-transition stage-${floorTransition.stage} act-${floorTransition.next.floor}`} role="status" aria-label={`${floorLabel(floorTransition.next.floor)} 진입`}>
      {next && <div className="floor-transition-title"><small>CHESSLAYER · EXPEDITION</small><strong>{next.floor}층</strong><span>{floorName(next.floor)}</span></div>}
      <button onClick={skipFloorTransition} aria-label="층 전환 연출 건너뛰기">건너뛰기 ↗</button>
    </div>}
  </>;
}
