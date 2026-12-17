import { useEffect, useRef, useState } from "react";

const MAX_VISIBLE_ORBS = 6;

export function CombatResources({
  mana: manaResource,
  baseMana = 3,
  round,
  turn,
  encounter,
  manaRule,
}: {
  mana: number | null;
  baseMana?: number;
  round: number;
  turn: number;
  encounter: string;
  manaRule?: string;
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
  const overflowMana = Math.max(0, mana - MAX_VISIBLE_ORBS);
  const compactOrbs = maxMana > 4;

  const ariaLabel = manaResource !== null ? `마나 ${mana} / ${maxMana}` : "";

  return (
    <div
      className="combat-resources"
      aria-label={ariaLabel}
      data-compact={compactOrbs ? "true" : undefined}
    >
      {manaResource !== null && <div className="mana-orb-stack" title={manaRule || `마나 ${mana} / ${maxMana}`}>
        {overflowMana > 0 && (
          <span className="mana-overflow-badge" aria-hidden="true">+{overflowMana}</span>
        )}
        <div className="mana-orb-column" aria-hidden="true">
          {Array.from({ length: visibleSlots }, (_, index) => {
            const available = index < visibleAvailable;
            return (
              <span
                key={index}
                className={`mana-gem ${available ? "available" : "spent"}`}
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
