import { useEffect, useRef, useState } from "react";

const MAX_VISIBLE_ORBS = 6;

export function CombatResources({
  mana: manaResource,
  baseMana = 3,
  ammo,
  ammoCapacity,
  round,
  turn,
  encounter,
  manaRule,
}: {
  mana: number | null;
  baseMana?: number;
  ammo: number | null;
  ammoCapacity: number | null;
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

  const ariaLabel = [
    manaResource !== null && `마나 ${mana} / ${maxMana}`,
    ammo !== null && `포탄량 ${ammo} / ${ammoCapacity ?? 10}`,
  ].filter(Boolean).join(", ");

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
      {ammo !== null && (
        <div
          className="ammo-resource"
          title={`포탄량 ${ammo} / ${ammoCapacity ?? 10}`}
          aria-label={`포탄량 ${ammo} / ${ammoCapacity ?? 10}`}
        >
          <svg
            className="ammo-icon"
            viewBox="0 0 16 16"
            width="13"
            height="13"
            fill="none"
            aria-hidden="true"
          >
            <path
              d="M6.2 13.5h3.6V6.8L8 2.2 6.2 6.8v6.7Z"
              fill="currentColor"
              fillOpacity="0.9"
            />
            <path
              d="M5.4 13.5h5.2"
              stroke="currentColor"
              strokeWidth="1.4"
              strokeLinecap="round"
            />
          </svg>
          <span className="ammo-count">
            <b>{ammo}</b>/{ammoCapacity ?? 10}
          </span>
        </div>
      )}
    </div>
  );
}
