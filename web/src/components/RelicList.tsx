import type { Relic } from "../types";
import { RelicIcon } from "../ContentArt";
import { rarityNames } from "../rarity";

export function RelicList({ relics }: { relics: Relic[] }) {
  const previewRelics = relics.slice(0, 5);
  const extraCount = Math.max(0, relics.length - previewRelics.length);
  return (
    <details className="relic-panel">
      <summary className="section-label">
        <span className="relic-summary-title">보유 유물 <span>{relics.length}</span></span>
        {previewRelics.length > 0 && (
          <span className="relic-summary-icons" aria-hidden="true">
            {previewRelics.map((r) => (
              <RelicIcon key={r.id} id={r.id} name={r.name} />
            ))}
            {extraCount > 0 && <small>+{extraCount}</small>}
          </span>
        )}
      </summary>
      <div className="relic-list-body">
        {relics.map((r) => (
          <div className="relic" data-rarity={r.rarity ?? "common"} key={r.id}>
            <RelicIcon id={r.id} name={r.name} />
            <div>
              <strong>{r.name}</strong> <small className="relic-rarity">{rarityNames[r.rarity ?? "common"]}</small>
              <p>{r.description}</p>
              {r.status && <small className="relic-status" role="status">{r.status}</small>}
            </div>
          </div>
        ))}
      </div>
    </details>
  );
}
