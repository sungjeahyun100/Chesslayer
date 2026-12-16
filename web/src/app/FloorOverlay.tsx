import type { FloorTransition } from "../game/useGamePresentation";
import { expeditionLabel, floorName } from "../progress";

export function FloorOverlay({ floorTransition, skipFloorTransition }: { floorTransition: FloorTransition | null; skipFloorTransition: () => void }) {
  const next = floorTransition?.next;
  const isChronicle = next?.expedition?.kind === "chronicle";
  const title = next
    ? isChronicle
      ? `${next.expedition.floor}층`
      : next.expedition?.dungeon_name ?? `${next.floor}층`
    : "";
  const subtitle = next
    ? isChronicle
      ? next.expedition.dungeon_name
      : next.expedition?.dungeon_description ?? floorName(next.floor)
    : "";
  return <>
    {floorTransition && <div className={`floor-transition stage-${floorTransition.stage} act-${floorTransition.next.floor}`} role="status" aria-label={`${next ? expeditionLabel(next) : ""} 진입`}>
      {next && <div className="floor-transition-title"><small>{isChronicle ? "CHESSLAYER · CHRONICLE" : "CHESSLAYER · DUNGEON"}</small><strong>{title}</strong><span>{subtitle}</span></div>}
      <button onClick={skipFloorTransition} aria-label="층 전환 연출 건너뛰기">건너뛰기 ↗</button>
    </div>}
  </>;
}
