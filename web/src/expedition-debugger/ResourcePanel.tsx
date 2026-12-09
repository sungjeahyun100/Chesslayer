import { useMemo, useState } from "react";
import { CardFace } from "../CardFace";
import { CardArt, ItemIcon, RelicIcon } from "../ContentArt";
import { rarityNames } from "../rarity";
import type { EventKind, Rarity } from "../types";
import type { DebugModeCatalog, EditorFlags } from "./types";

export function ResourcePanel({
  modeCatalog,
  gold,
  ammo,
  deck,
  relics,
  inventory,
  flags,
  onChangeGold,
  onChangeAmmo,
  onChangeDeck,
  onChangeRelics,
  onChangeInventory,
  onChangeFlags,
}: {
  modeCatalog: DebugModeCatalog;
  gold: number;
  ammo: number | null;
  deck: string[];
  relics: string[];
  inventory: Record<string, number>;
  flags: EditorFlags;
  onChangeGold: (next: number) => void;
  onChangeAmmo: (next: number | null) => void;
  onChangeDeck: (next: string[]) => void;
  onChangeRelics: (next: string[]) => void;
  onChangeInventory: (id: string, qty: number) => void;
  onChangeFlags: (next: Partial<EditorFlags>) => void;
}) {
  const [cardPickerOpen, setCardPickerOpen] = useState(false);
  const [relicPickerOpen, setRelicPickerOpen] = useState(false);
  const [cardSearch, setCardSearch] = useState("");
  const [rarityFilter, setRarityFilter] = useState<"all" | Rarity>("all");

  const cardMap = useMemo(
    () => new Map(modeCatalog.cards.map((card) => [card.kind, card])),
    [modeCatalog.cards],
  );
  const relicMap = useMemo(
    () => new Map(modeCatalog.relics.map((relic) => [relic.kind, relic])),
    [modeCatalog.relics],
  );

  const deckCounts = useMemo(() => {
    const counts = new Map<string, number>();
    for (const kind of deck) {
      counts.set(kind, (counts.get(kind) ?? 0) + 1);
    }
    return Array.from(counts.entries());
  }, [deck]);

  const filteredCards = useMemo(() => {
    const query = cardSearch.trim().toLowerCase();
    return modeCatalog.cards.filter((card) => {
      if (rarityFilter !== "all" && (card.rarity ?? "common") !== rarityFilter) return false;
      if (query && !card.name.toLowerCase().includes(query) && !card.description.toLowerCase().includes(query)) {
        return false;
      }
      return true;
    });
  }, [modeCatalog.cards, cardSearch, rarityFilter]);

  function adjustCard(kind: string, delta: number) {
    if (delta > 0) {
      onChangeDeck([...deck, kind]);
      return;
    }
    const index = deck.lastIndexOf(kind);
    if (index >= 0) {
      onChangeDeck(deck.filter((_, i) => i !== index));
    }
  }

  function toggleRelic(kind: string) {
    if (relics.includes(kind)) {
      onChangeRelics(relics.filter((id) => id !== kind));
    } else {
      onChangeRelics([...relics, kind]);
    }
  }

  return (
    <section className="ed-panel ed-resources" aria-label="부대 자원 및 덱 설정">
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

      {modeCatalog.items.length > 0 && (
        <div className="ed-resource-block">
          <div className="ed-resource-head">
            <h4>소모품 · 진화석</h4>
          </div>
          <div className="ed-item-grid">
            {modeCatalog.items.map((item) => {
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

      {modeCatalog.relics.length > 0 && (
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
              {modeCatalog.relics.map((relic) => {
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

      {modeCatalog.cards.length > 0 && (
        <div className="ed-resource-block">
          <div className="ed-resource-head">
            <h4>전술 덱 ({deck.length}장)</h4>
            <button type="button" className="ed-btn-soft" onClick={() => setCardPickerOpen(true)}>
              + 카드 추가
            </button>
          </div>
          {deckCounts.length === 0 ? (
            <p className="ed-empty-note">덱이 비어 있습니다. 카드를 추가해 주세요.</p>
          ) : (
            <div className="ed-deck-rows">
              {deckCounts.map(([kind, count]) => {
                const card = cardMap.get(kind);
                return (
                  <div key={kind} className="ed-deck-row" title={card?.description}>
                    <div className="ed-deck-thumb">
                      <CardArt kind={kind} name={card?.name ?? kind} />
                    </div>
                    <div className="ed-deck-info">
                      <strong>{card?.name ?? kind}</strong>
                      <small>비용 {card?.cost_per_target ? "N" : card?.cost ?? 0}{card?.rarity ? ` · ${rarityNames[card.rarity]}` : ""}</small>
                    </div>
                    <div className="ed-stepper">
                      <button type="button" aria-label={`${card?.name ?? kind} 1장 빼기`} onClick={() => adjustCard(kind, -1)}>−</button>
                      <span>{count}</span>
                      <button type="button" aria-label={`${card?.name ?? kind} 1장 추가`} onClick={() => adjustCard(kind, 1)}>+</button>
                    </div>
                  </div>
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
            {modeCatalog.cards.length > 0 && (
              <div className="ed-flag-row">
                <span>카드 소각</span>
                <div className="ed-stepper">
                  <button type="button" disabled={flags.cardsBurned <= 0} onClick={() => onChangeFlags({ cardsBurned: Math.max(0, flags.cardsBurned - 1) })}>−</button>
                  <span>{flags.cardsBurned}</span>
                  <button type="button" onClick={() => onChangeFlags({ cardsBurned: flags.cardsBurned + 1 })}>+</button>
                </div>
              </div>
            )}
          </div>

          <div className="ed-flag-toggles">
            <button type="button" className={`ed-action-chip${flags.reinforcementUsed ? " is-selected" : ""}`} aria-pressed={flags.reinforcementUsed} onClick={() => onChangeFlags({ reinforcementUsed: !flags.reinforcementUsed })}>충원 사용됨</button>
            <button type="button" className={`ed-action-chip${flags.hungerProtectionUsed ? " is-selected" : ""}`} aria-pressed={flags.hungerProtectionUsed} onClick={() => onChangeFlags({ hungerProtectionUsed: !flags.hungerProtectionUsed })}>허기 보호 사용됨</button>
            <button type="button" className={`ed-action-chip${flags.nextBattlePenalty ? " is-selected" : ""}`} aria-pressed={flags.nextBattlePenalty} onClick={() => onChangeFlags({ nextBattlePenalty: !flags.nextBattlePenalty })}>다음 전투 페널티</button>
            <button type="button" className={`ed-action-chip${flags.ambushed ? " is-selected" : ""}`} aria-pressed={flags.ambushed} onClick={() => onChangeFlags({ ambushed: !flags.ambushed })}>기습 발생 상태</button>
          </div>

          {modeCatalog.events.length > 0 && (
            <div className="ed-last-event-picker">
              <span>직전 이벤트 기록</span>
              <div className="ed-chip-tabs">
                <button type="button" className={flags.lastEvent === null ? "is-active" : ""} onClick={() => onChangeFlags({ lastEvent: null })}>없음</button>
                {modeCatalog.events.map((ev) => (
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

      {cardPickerOpen && (
        <div className="ed-modal-backdrop" onClick={() => setCardPickerOpen(false)}>
          <div className="ed-modal-dialog" role="dialog" aria-modal="true" aria-label="덱에 카드 추가" onClick={(event) => event.stopPropagation()}>
            <div className="ed-modal-head">
              <div>
                <h3>카드 추가 · 현재 {deck.length}장</h3>
                <p>카드를 클릭하면 덱에 바로 추가됩니다.</p>
              </div>
              <button type="button" className="ed-close-btn" aria-label="카드 선택기 닫기" onClick={() => setCardPickerOpen(false)}>✕</button>
            </div>
            <div className="ed-modal-filters">
              <input
                type="search"
                className="ed-search-input"
                placeholder="카드 이름·효과 검색"
                value={cardSearch}
                onChange={(event) => setCardSearch(event.target.value)}
              />
              <div className="ed-chip-tabs">
                {(["all", "common", "rare", "epic", "legendary"] as const).map((rarity) => (
                  <button
                    key={rarity}
                    type="button"
                    className={rarityFilter === rarity ? "is-active" : ""}
                    onClick={() => setRarityFilter(rarity)}
                  >
                    {rarity === "all" ? "전체" : rarityNames[rarity]}
                  </button>
                ))}
              </div>
            </div>
            <div className="ed-card-picker-grid">
              {filteredCards.map((card) => {
                const count = deck.filter((kind) => kind === card.kind).length;
                return (
                  <button
                    key={card.kind}
                    type="button"
                    className="playing-card ed-picker-card"
                    data-rarity={card.rarity ?? "common"}
                    onClick={() => adjustCard(card.kind, 1)}
                  >
                    <CardFace card={card} />
                    {count > 0 && <span className="ed-card-count-badge">보유 {count}장</span>}
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
