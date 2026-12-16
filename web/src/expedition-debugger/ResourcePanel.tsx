import { useMemo, useState } from "react";
import { ItemIcon, RelicIcon } from "../ContentArt";
import type { EventKind } from "../types";
import type { DebugCatalog, EditorFlags } from "./types";

export function ResourcePanel({
  debugCatalog,
  gold,
  ammo,
  relics,
  inventory,
  flags,
  onChangeGold,
  onChangeAmmo,
  onChangeRelics,
  onChangeInventory,
  onChangeFlags,
}: {
  debugCatalog: DebugCatalog;
  gold: number;
  ammo: number | null;
  relics: string[];
  inventory: Record<string, number>;
  flags: EditorFlags;
  onChangeGold: (next: number) => void;
  onChangeAmmo: (next: number | null) => void;
  onChangeRelics: (next: string[]) => void;
  onChangeInventory: (id: string, qty: number) => void;
  onChangeFlags: (next: Partial<EditorFlags>) => void;
}) {
  const [relicPickerOpen, setRelicPickerOpen] = useState(false);

  const relicMap = useMemo(
    () => new Map(debugCatalog.relics.map((relic) => [relic.kind, relic])),
    [debugCatalog.relics],
  );

  function toggleRelic(kind: string) {
    if (relics.includes(kind)) {
      onChangeRelics(relics.filter((id) => id !== kind));
    } else {
      onChangeRelics([...relics, kind]);
    }
  }

  return (
    <section className="ed-panel ed-resources" aria-label="원정 자원 설정">
      <div className="ed-resource-block">
        <div className="ed-resource-head">
          <h4>보유 금화</h4>
          <span className="ed-gold-pill">🪙 {gold}</span>
        </div>
        <div className="ed-quick-steppers">
          <button type="button" onClick={() => onChangeGold(Math.max(0, gold - 50))}>−50</button>
          <button type="button" onClick={() => onChangeGold(Math.max(0, gold - 10))}>−10</button>
          <button type="button" onClick={() => onChangeGold(gold + 10)}>+10</button>
          <button type="button" onClick={() => onChangeGold(gold + 50)}>+50</button>
          <button type="button" onClick={() => onChangeGold(gold + 100)}>+100</button>
        </div>
      </div>

      <div className="ed-resource-block">
        <div className="ed-resource-head">
          <h4>탄약</h4>
          <button
            type="button"
            className={`ed-toggle-pill${ammo !== null ? " is-on" : ""}`}
            onClick={() => onChangeAmmo(ammo === null ? 10 : null)}
          >
            {ammo === null ? "기본값 자동" : `${ammo}발`}
          </button>
        </div>
        {ammo !== null && (
          <div className="ed-quick-steppers">
            <button type="button" disabled={ammo <= 0} onClick={() => onChangeAmmo(Math.max(0, ammo - 5))}>−5</button>
            <button type="button" disabled={ammo <= 0} onClick={() => onChangeAmmo(Math.max(0, ammo - 1))}>−1</button>
            <button type="button" onClick={() => onChangeAmmo(ammo + 1)}>+1</button>
            <button type="button" onClick={() => onChangeAmmo(ammo + 5)}>+5</button>
            <button type="button" onClick={() => onChangeAmmo(ammo + 20)}>+20</button>
          </div>
        )}
      </div>

      {debugCatalog.items.length > 0 && (
        <div className="ed-resource-block">
          <div className="ed-resource-head">
            <h4>소모품 · 진화석</h4>
          </div>
          <div className="ed-item-grid">
            {debugCatalog.items.map((item) => {
              const qty = inventory[item.id] ?? 0;
              return (
                <div key={item.id} className={`ed-item-card${qty > 0 ? " is-owned" : ""}`} title={item.description}>
                  <ItemIcon image={item.image} />
                  <div className="ed-item-copy">
                    <strong>{item.name}</strong>
                    <small>{item.description}</small>
                  </div>
                  <div className="ed-stepper">
                    <button type="button" disabled={qty <= 0} onClick={() => onChangeInventory(item.id, Math.max(0, qty - 1))}>−</button>
                    <span>{qty}</span>
                    <button type="button" onClick={() => onChangeInventory(item.id, qty + 1)}>+</button>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {debugCatalog.relics.length > 0 && (
        <div className="ed-resource-block">
          <div className="ed-resource-head">
            <h4>보유 유물 ({relics.length})</h4>
            <button type="button" className="ed-btn-soft" onClick={() => setRelicPickerOpen((open) => !open)}>
              {relicPickerOpen ? "닫기" : "+ 유물 고르기"}
            </button>
          </div>
          {relics.length === 0 ? (
            <p className="ed-empty-note">장착된 유물이 없습니다.</p>
          ) : (
            <div className="ed-relic-chips">
              {relics.map((kind) => {
                const relic = relicMap.get(kind);
                return (
                  <button
                    key={kind}
                    type="button"
                    className="ed-relic-chip"
                    title={`${relic?.name ?? kind} · ${relic?.description ?? ""} (클릭하여 제거)`}
                    onClick={() => toggleRelic(kind)}
                  >
                    <RelicIcon id={kind} name={relic?.name ?? kind} />
                    <span>{relic?.name ?? kind}</span>
                    <i aria-hidden="true">×</i>
                  </button>
                );
              })}
            </div>
          )}

          {relicPickerOpen && (
            <div className="ed-relic-picker" role="group" aria-label="유물 선택">
              {debugCatalog.relics.map((relic) => {
                const owned = relics.includes(relic.kind);
                return (
                  <button
                    key={relic.kind}
                    type="button"
                    className={`ed-relic-option${owned ? " is-owned" : ""}`}
                    aria-pressed={owned}
                    title={relic.description}
                    onClick={() => toggleRelic(relic.kind)}
                  >
                    <RelicIcon id={relic.kind} name={relic.name} />
                    <div>
                      <strong>{relic.name}</strong>
                      <small>{relic.description}</small>
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>
      )}

      <details className="ed-flags-drawer">
        <summary>세부 원정 조건</summary>
        <div className="ed-flags-body">
          <div className="ed-flag-steppers">
            <div className="ed-flag-row">
              <span>누적 클리어</span>
              <div className="ed-stepper">
                <button type="button" disabled={flags.clearedStages <= 0} onClick={() => onChangeFlags({ clearedStages: Math.max(0, flags.clearedStages - 1) })}>−</button>
                <span>{flags.clearedStages}</span>
                <button type="button" onClick={() => onChangeFlags({ clearedStages: flags.clearedStages + 1 })}>+</button>
              </div>
            </div>
            <div className="ed-flag-row">
              <span>보스 격파</span>
              <div className="ed-stepper">
                <button type="button" disabled={flags.bossesDefeated <= 0} onClick={() => onChangeFlags({ bossesDefeated: Math.max(0, flags.bossesDefeated - 1) })}>−</button>
                <span>{flags.bossesDefeated}</span>
                <button type="button" onClick={() => onChangeFlags({ bossesDefeated: flags.bossesDefeated + 1 })}>+</button>
              </div>
            </div>
          </div>

          <div className="ed-flag-toggles">
            <button type="button" className={`ed-action-chip${flags.reinforcementUsed ? " is-selected" : ""}`} aria-pressed={flags.reinforcementUsed} onClick={() => onChangeFlags({ reinforcementUsed: !flags.reinforcementUsed })}>충원 사용됨</button>
            <button type="button" className={`ed-action-chip${flags.hungerProtectionUsed ? " is-selected" : ""}`} aria-pressed={flags.hungerProtectionUsed} onClick={() => onChangeFlags({ hungerProtectionUsed: !flags.hungerProtectionUsed })}>허기 보호 사용됨</button>
          </div>

          {debugCatalog.events.length > 0 && (
            <div className="ed-last-event-picker">
              <span>직전 이벤트 기록</span>
              <div className="ed-chip-tabs">
                <button type="button" className={flags.lastEvent === null ? "is-active" : ""} onClick={() => onChangeFlags({ lastEvent: null })}>없음</button>
                {debugCatalog.events.map((ev) => (
                  <button
                    key={ev.id}
                    type="button"
                    className={flags.lastEvent === ev.id ? "is-active" : ""}
                    onClick={() => onChangeFlags({ lastEvent: ev.id as EventKind })}
                  >
                    {ev.name}
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>
      </details>

    </section>
  );
}
