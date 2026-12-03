import type { StatusChange } from "../game/statusVisuals";
import { cellCenterPercent, type SubspaceCellCoord } from "./boardCoords";

export function StatusEffects({ effects, subspaceCells }: { effects: StatusChange[]; subspaceCells?: SubspaceCellCoord[] }) {
  if (!effects.length) return null;
  return <div className="status-effect-layer" aria-hidden="true">
    {effects.map((effect) => <span key={effect.id}
      className={`status-effect status-effect-${effect.kind} status-effect-${effect.event}`}
      data-status-effect={effect.kind} data-status-event={effect.event} data-cell={effect.cell}
      style={cellCenterPercent(effect.cell, subspaceCells)}>
      <i className="status-effect-ring" /><i className="status-effect-core" />
      <i className="status-effect-spark one" /><i className="status-effect-spark two" />
    </span>)}
  </div>;
}
