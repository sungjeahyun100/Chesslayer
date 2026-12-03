import type { PieceStatus } from "./types";
import { statusVisuals } from "./game/statusVisuals";

const harmful = new Set(["guilt", "madness", "incapacitated", "weakness", "bell", "death_threshold", "explosive"]);

export function PieceStatuses({ statuses = [], compact = false, details = false }: { statuses?: PieceStatus[]; compact?: boolean; details?: boolean }) {
  if (!statuses.length) return null;
  const descriptions = new Map<string, string>(statusVisuals({ statuses, ward: false }).map((status) => [status.kind, status.description]));
  return <div className={`piece-statuses ${compact ? "compact" : ""}`}>
    {statuses.map(({ id, label, stacks }) => {
      const description = descriptions.get(id);
      const isHarmful = harmful.has(id) || (id === "hunger" && stacks === 3);
      return <span key={id} title={description} className={isHarmful ? "harmful" : ""}>{label}{details && description && <small>{description}</small>}</span>;
    })}
  </div>;
}
