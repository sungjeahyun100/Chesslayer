import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { Ability, Piece, Relic } from "../types";
import { AbilityIcon } from "./AbilityIcon";
import { ManaIcon } from "./ManaIcon";
import { abilityVariantKey } from "./pieceInspectionData";

const POPOVER_MARGIN = 12;
const POPOVER_GAP = 10;

interface SkillEntry {
  key: string;
  id: string;
  name: string;
  description: string;
  condition?: string;
  manaCost: number;
  cooldown: number;
  remainingCooldown: number;
  isRelic: boolean;
  targetless: boolean;
  usable: boolean;
  statusDetail: string;
  liveAbility: Ability | null;
}

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  const tag = target.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT";
}

export function BattleSkillBar({
  piece,
  liveAbilities,
  relics,
  activeAbility,
  canAct,
  inputBlocked,
  manaAmount,
  onActivate,
  onCancelAbility,
  onHoverCost,
}: {
  piece: Piece;
  liveAbilities: Ability[];
  relics: Relic[];
  activeAbility: Ability | null;
  canAct: boolean;
  inputBlocked: boolean;
  manaAmount: number | null;
  onActivate: (ability: Ability) => void;
  onCancelAbility: () => void;
  onHoverCost: (cost: number | null) => void;
}) {
  const [openKey, setOpenKey] = useState<string | null>(null);
  const [position, setPosition] = useState<{ left: number; top: number } | null>(null);
  const buttonRefs = useRef<Map<string, HTMLButtonElement>>(new Map());
  const popoverRef = useRef<HTMLDivElement | null>(null);

  const entries = useMemo<SkillEntry[]>(() => {
    const relicById = new Map(relics.map((relic) => [relic.id, relic]));
    const liveByKey = new Map(liveAbilities.map((ability) => [abilityVariantKey(ability), ability]));
    const cooldownByKey = new Map((piece.ability_cooldowns ?? []).map((cd) => [abilityVariantKey(cd), cd]));
    const seen = new Set<string>();
    const result: SkillEntry[] = [];

    for (const info of piece.active_ability_info ?? []) {
      const key = abilityVariantKey(info);
      if (seen.has(key)) continue;
      seen.add(key);

      const live = liveByKey.get(key) ?? null;
      const cd = cooldownByKey.get(key);
      const relic = relicById.get(info.id);
      const targetless = live ? live.min_targets === 0 && live.max_targets === 0 : false;
      const manaCost = live?.mana_cost ?? info.mana_cost ?? 0;
      const cooldown = live?.cooldown ?? info.cooldown ?? cd?.cooldown ?? 0;
      const remainingCooldown = cd?.remaining ?? 0;
      const usable = canAct && remainingCooldown === 0 && !!live && (targetless || live.targets.length >= live.min_targets);

      let statusDetail: string;
      if (usable && live) {
        const actionPart = targetless ? "즉시 발동" : `대상 ${live.targets.length}곳`;
        statusDetail = cooldown > 0 ? `${actionPart} · 쿨타임 ${cooldown}턴` : actionPart;
        if (relic?.status) {
          statusDetail = `${relic.status} · ${actionPart}`;
        }
      } else if (!canAct) {
        statusDetail = "현재 행동 불가";
      } else if (remainingCooldown > 0) {
        statusDetail = `남은 쿨타임 ${remainingCooldown}턴`;
      } else if (manaAmount !== null && manaCost > manaAmount) {
        statusDetail = `마나 부족 (${manaAmount}/${manaCost})`;
      } else {
        statusDetail = "유효 대상 없음 또는 조건 미충족";
      }

      result.push({
        key,
        id: info.id,
        name: live?.name ?? info.name,
        description: live?.description ?? info.description,
        condition: live?.condition ?? info.condition,
        manaCost,
        cooldown,
        remainingCooldown,
        isRelic: Boolean(relic),
        targetless,
        usable,
        statusDetail,
        liveAbility: live,
      });
    }

    for (const live of liveAbilities) {
      const key = abilityVariantKey(live);
      if (seen.has(key)) continue;
      seen.add(key);

      const cd = cooldownByKey.get(key);
      const relic = relicById.get(live.id);
      const targetless = live.min_targets === 0 && live.max_targets === 0;
      const manaCost = live.mana_cost ?? 0;
      const cooldown = live.cooldown ?? cd?.cooldown ?? 0;
      const remainingCooldown = cd?.remaining ?? 0;
      const usable = canAct && remainingCooldown === 0 && (targetless || live.targets.length >= live.min_targets);

      const actionPart = targetless ? "즉시 발동" : `대상 ${live.targets.length}곳`;
      let statusDetail: string;
      if (relic?.status) {
        statusDetail = usable ? `${relic.status} · ${actionPart}` : relic.status;
      } else if (usable) {
        statusDetail = cooldown > 0 ? `${actionPart} · 쿨타임 ${cooldown}턴` : actionPart;
      } else if (!canAct) {
        statusDetail = "현재 행동 불가";
      } else if (remainingCooldown > 0) {
        statusDetail = `남은 쿨타임 ${remainingCooldown}턴`;
      } else if (manaAmount !== null && manaCost > manaAmount) {
        statusDetail = `마나 부족 (${manaAmount}/${manaCost})`;
      } else {
        statusDetail = "유효 대상 없음 또는 조건 미충족";
      }

      result.push({
        key,
        id: live.id,
        name: live.name,
        description: live.description,
        condition: live.condition,
        manaCost,
        cooldown,
        remainingCooldown,
        isRelic: Boolean(relic),
        targetless,
        usable,
        statusDetail,
        liveAbility: live,
      });
    }

    return result;
  }, [piece.active_ability_info, piece.ability_cooldowns, liveAbilities, relics, canAct, manaAmount]);

  const openEntry = openKey ? entries.find((entry) => entry.key === openKey) ?? null : null;
  const activeKey = activeAbility && activeAbility.piece_id === piece.id
    ? abilityVariantKey(activeAbility)
    : null;

  useEffect(() => {
    setOpenKey(null);
    setPosition(null);
    onHoverCost(null);
    return () => {
      onHoverCost(null);
    };
  }, [piece.id, onHoverCost]);

  useEffect(() => {
    if (openKey && !openEntry) {
      setOpenKey(null);
      setPosition(null);
    }
  }, [openKey, openEntry]);

  useLayoutEffect(() => {
    if (!openEntry || !openKey) {
      setPosition(null);
      return;
    }

    const updatePosition = () => {
      const trigger = buttonRefs.current.get(openKey);
      const popover = popoverRef.current;
      if (!trigger || !popover) return;
      const triggerRect = trigger.getBoundingClientRect();
      const popRect = popover.getBoundingClientRect();
      const vw = window.innerWidth;
      const vh = window.innerHeight;

      const centeredLeft = triggerRect.left + triggerRect.width / 2 - popRect.width / 2;
      const left = Math.max(POPOVER_MARGIN, Math.min(centeredLeft, vw - popRect.width - POPOVER_MARGIN));
      const aboveTop = triggerRect.top - popRect.height - POPOVER_GAP;
      const belowTop = triggerRect.bottom + POPOVER_GAP;

      let top: number;
      if (aboveTop >= POPOVER_MARGIN) {
        top = aboveTop;
      } else if (belowTop + popRect.height <= vh - POPOVER_MARGIN) {
        top = belowTop;
      } else {
        top = Math.max(POPOVER_MARGIN, vh - popRect.height - POPOVER_MARGIN);
      }

      setPosition({ left, top });
    };

    updatePosition();
    window.addEventListener("resize", updatePosition);
    window.addEventListener("scroll", updatePosition, true);
    return () => {
      window.removeEventListener("resize", updatePosition);
      window.removeEventListener("scroll", updatePosition, true);
    };
  }, [openKey, openEntry]);

  useEffect(() => {
    if (!openKey) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        setOpenKey(null);
        setPosition(null);
      }
    };

    const handlePointerDown = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (!target) return;
      if (popoverRef.current?.contains(target)) return;
      const trigger = (target as HTMLElement).closest?.(".battle-skill-btn");
      if (trigger && event.button === 2) return;
      setOpenKey(null);
      setPosition(null);
    };

    window.addEventListener("keydown", handleKeyDown, true);
    document.addEventListener("pointerdown", handlePointerDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown, true);
      document.removeEventListener("pointerdown", handlePointerDown);
    };
  }, [openKey]);

  useEffect(() => {
    if (entries.length === 0) return;

    const handleHotkey = (event: KeyboardEvent) => {
      if (event.ctrlKey || event.metaKey || event.altKey) return;
      if (inputBlocked || isEditableTarget(event.target)) return;
      if (!/^[1-9]$/.test(event.key)) return;

      const index = Number(event.key) - 1;
      const entry = entries[index];
      if (!entry || !entry.usable || !entry.liveAbility) return;

      event.preventDefault();
      setOpenKey(null);
      setPosition(null);
      onHoverCost(null);
      onActivate(entry.liveAbility);
    };

    window.addEventListener("keydown", handleHotkey);
    return () => window.removeEventListener("keydown", handleHotkey);
  }, [entries, inputBlocked, onActivate, onHoverCost]);

  useEffect(() => {
    if (!activeKey) return;

    const handleOutsidePointerDown = (event: PointerEvent) => {
      if (event.button === 2) return;
      const target = event.target;
      if (!(target instanceof Element)) return;
      if (
        target.closest(".board-frame")
        || target.closest(".battle-skill-bar")
        || target.closest(".battle-skill-popover")
        || target.closest(".action-hint")
        || target.closest(".battle-relic-btn")
      ) {
        return;
      }
      onCancelAbility();
    };

    document.addEventListener("pointerdown", handleOutsidePointerDown);
    return () => document.removeEventListener("pointerdown", handleOutsidePointerDown);
  }, [activeKey, onCancelAbility]);

  if (entries.length === 0) return null;

  const openIsSelected = openEntry ? openEntry.key === activeKey : false;
  const openState = openIsSelected ? "selected" : openEntry?.usable ? "usable" : "unusable";

  return (
    <>
      <div className="battle-skill-bar" role="group" aria-label="기물 특수능력">
        {entries.map((entry, index) => {
          const isSelected = activeKey === entry.key;
          const isOpen = openKey === entry.key;
          const stateAttr = isSelected ? "selected" : entry.usable ? "usable" : "unusable";
          const hotkey = index + 1;
          return (
            <button
              key={entry.key}
              ref={(el) => {
                if (el) buttonRefs.current.set(entry.key, el);
                else buttonRefs.current.delete(entry.key);
              }}
              type="button"
              className="battle-skill-btn"
              data-ability-id={entry.id}
              data-ability-key={entry.key}
              data-hotkey={hotkey}
              data-state={stateAttr}
              data-mana-cost={entry.manaCost}
              data-cooldown={entry.cooldown}
              data-cooldown-remaining={entry.remainingCooldown}
              data-open={isOpen || undefined}
              aria-label={`${entry.name} (단축키 ${hotkey}, ${entry.usable ? "사용 가능" : "사용 불가"})`}
              aria-pressed={isSelected}
              aria-disabled={!entry.usable || undefined}
              aria-expanded={isOpen}
              onMouseEnter={() => onHoverCost(entry.usable ? entry.manaCost : null)}
              onMouseLeave={() => onHoverCost(null)}
              onFocus={() => onHoverCost(entry.usable ? entry.manaCost : null)}
              onBlur={() => onHoverCost(null)}
              onClick={() => {
                setOpenKey(null);
                setPosition(null);
                onHoverCost(null);
                if (!entry.usable || !entry.liveAbility) return;
                onActivate(entry.liveAbility);
              }}
              onContextMenu={(event) => {
                event.preventDefault();
                event.stopPropagation();
                if (openKey === entry.key) {
                  setOpenKey(null);
                  setPosition(null);
                } else {
                  setOpenKey(entry.key);
                }
              }}
            >
              <span className="battle-skill-hotkey" aria-hidden="true">{hotkey}</span>
              <span className="battle-skill-orb" aria-hidden="true">
                <AbilityIcon
                  id={entry.id}
                  name={entry.name}
                  isRelic={entry.isRelic}
                  className="battle-skill-icon"
                />
              </span>
            </button>
          );
        })}
      </div>
      {openEntry && createPortal(
        <div
          ref={popoverRef}
          className="battle-skill-popover"
          role="dialog"
          aria-label={`${openEntry.name} 상세 정보`}
          data-ability-id={openEntry.id}
          data-state={openState}
          style={
            position
              ? { left: `${position.left}px`, top: `${position.top}px`, visibility: "visible" }
              : { left: "0px", top: "0px", visibility: "hidden" }
          }
        >
          <div className="battle-skill-popover-head">
            <strong className="battle-skill-popover-title">{openEntry.name}</strong>
            <span className="battle-skill-popover-mana">
              <ManaIcon className="battle-skill-popover-mana-icon" />
              마나 {openEntry.manaCost}
            </span>
            <span className="battle-skill-popover-cooldown">
              쿨타임 {openEntry.cooldown > 0 ? `${openEntry.cooldown}턴` : "없음"}
            </span>
            <span className="battle-skill-popover-state" data-state={openState}>
              {openEntry.usable ? "사용 가능" : "사용 불가"}
            </span>
          </div>
          <small className="battle-skill-popover-status" role="status">
            {openEntry.statusDetail}
          </small>
          {openEntry.condition && (
            <small className="battle-skill-popover-condition">{openEntry.condition}</small>
          )}
          <p className="battle-skill-popover-desc">{openEntry.description}</p>
        </div>,
        document.body,
      )}
    </>
  );
}
