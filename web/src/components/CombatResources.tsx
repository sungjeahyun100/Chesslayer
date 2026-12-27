import { useEffect, useRef, useState } from "react";

const MAX_VISIBLE_ORBS = 6;

export function CombatResources({
  mana: manaResource,
  baseMana = 3,
  round,
  turn,
  encounter,
  manaRule,
  previewManaCost = 0,
}: {
  mana: number | null;
  baseMana?: number;
  round: number;
  turn: number;
  encounter: string;
  manaRule?: string;
  previewManaCost?: number;
}) {
  const mana = manaResource ?? 0;
  const turnKey = `${encounter}:${round}:${turn}`;
  const prevTurnKey = useRef(turnKey);
  const [turnPeakMana, setTurnPeakMana] = useState(() => Math.max(baseMana, mana));

  useEffect(() => {
    if (prevTurnKey.current !== turnKey) {
      prevTurnKey.current = turnKey;
      setTurnPeakMana(Math.max(baseMana, mana));
      return;
    }
    setTurnPeakMana((current) => Math.max(current, mana));
  }, [turnKey, mana, baseMana]);

  const maxMana = Math.max(baseMana, mana, prevTurnKey.current === turnKey ? turnPeakMana : 0);
  const visibleSlots = Math.min(MAX_VISIBLE_ORBS, maxMana);
  const visibleAvailable = Math.min(visibleSlots, Math.max(0, mana));
  const clampedPreview = Math.min(visibleAvailable, Math.max(0, Math.min(mana, previewManaCost)));
  const overflowMana = Math.max(0, mana - MAX_VISIBLE_ORBS);
  const compactOrbs = maxMana > 4;

  const ariaLabel = manaResource !== null
    ? clampedPreview > 0
      ? `마나 ${mana} / ${maxMana} (${clampedPreview} 소비 예정)`
      : `마나 ${mana} / ${maxMana}`
    : "";

  return (
    <div
      className="combat-resources"
      aria-label={ariaLabel}
      data-compact={compactOrbs ? "true" : undefined}
      data-preview-mana={clampedPreview > 0 ? clampedPreview : undefined}
    >
      {manaResource !== null && <div className="mana-orb-stack" title={manaRule || `마나 ${mana} / ${maxMana}`}>
        {overflowMana > 0 && (
          <span className="mana-overflow-badge" aria-hidden="true">+{overflowMana}</span>
        )}
        <div className="mana-orb-column" aria-hidden="true">
          {Array.from({ length: visibleSlots }, (_, index) => {
            const available = index < visibleAvailable;
            const previewSpend = available && clampedPreview > 0 && index >= visibleAvailable - clampedPreview;
            return (
              <span
                key={index}
                className={`mana-gem ${available ? (previewSpend ? "available preview-spend" : "available") : "spent"}`}
                data-preview-spend={previewSpend ? "true" : undefined}
              />
            );
          })}
        </div>
        <span className="mana-readout" data-testid="mana-readout">
          <strong>{mana}</strong>
          <small>/{maxMana}</small>
        </span>
      </div>}
    </div>
  );
}
