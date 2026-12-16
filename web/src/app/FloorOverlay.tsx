import type { FloorTransition } from "../game/useGamePresentation";
import { expeditionLabel, floorName } from "../progress";

export function FloorOverlay({ floorTransition, skipFloorTransition }: { floorTransition: FloorTransition | null; skipFloorTransition: () => void }) {
  const next = floorTransition?.next;
  const isChronicle = next?.expedition?.kind === "chronicle";
  const title = next
    ? isChronicle
      ? `${next.expedition.floor} / ${next.expedition.total_floors}층`
      : next.expedition?.dungeon_name ?? `${next.floor}층`
    : "";
  const subtitle = next
    ? isChronicle
      ? next.expedition.dungeon_name
      : next.expedition?.dungeon_description ?? floorName(next.floor)
    : "";
  return <>
    {floorTransition && <div className={`floor-transition stage-${floorTransition.stage} act-${floorTransition.next.floor}`} role="status" aria-label={`${next ? expeditionLabel(next) : ""} 진입`}>
      {next && <div className="floor-transition-title">
        <small>{isChronicle ? "CHESSLAYER · CHRONICLE" : "CHESSLAYER · DUNGEON"}</small>
        <strong>{title}</strong>
        <span>{subtitle}</span>
        {isChronicle && next.expedition.dungeons.length > 0 && (
          <div className="floor-transition-route" aria-hidden="true">
            {next.expedition.dungeons.map((dungeon, idx) => (
              <span
                key={`${dungeon.id}-${idx}`}
                className={
                  idx + 1 === next.expedition.floor
                    ? "is-current"
                    : idx + 1 < next.expedition.floor
                      ? "is-done"
                      : ""
                }
              >
                {idx + 1}. {dungeon.name}
              </span>
            ))}
          </div>
        )}
      </div>}
      <button onClick={skipFloorTransition} aria-label="층 전환 연출 건너뛰기">건너뛰기 ↗</button>
    </div>}
  </>;
}
