import { useEffect, useMemo, useState } from "react";
import { CardFace } from "../CardFace";
import { rarityNames } from "../rarity";
import type { EventView, Rarity, Snapshot } from "../types";
import { disabledChoiceReason } from "./eventCatalog";

const RARITY_ORDER: Rarity[] = ["common", "rare", "epic", "legendary"];

export function CardSelectView({
  event,
  state,
  busy,
  dealing,
  onChoose,
}: {
  event: EventView;
  state: Snapshot;
  busy: boolean;
  dealing: boolean;
  onChoose: (choiceId: string) => void;
}) {
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [rarityFilter, setRarityFilter] = useState<Rarity | "all">("all");

  const burnSelectedCount = event.burn?.selected.length ?? 0;
  useEffect(() => {
    setSelectedId(null);
  }, [event.instance_id, burnSelectedCount]);

  useEffect(() => {
    setRarityFilter("all");
  }, [event.instance_id]);

  const cardChoices = useMemo(
    () => event.choices.filter((choice) => choice.card !== null),
    [event.choices],
  );

  const availableRarities = useMemo(() => {
    const present = new Set<Rarity>();
    for (const choice of cardChoices) {
      if (choice.card?.rarity) present.add(choice.card.rarity);
    }
    return RARITY_ORDER.filter((rarity) => present.has(rarity));
  }, [cardChoices]);

  const filteredChoices = useMemo(() => {
    if (rarityFilter === "all") return cardChoices;
    return cardChoices.filter(
      (choice) => (choice.card?.rarity ?? "common") === rarityFilter,
    );
  }, [cardChoices, rarityFilter]);

  const selectedChoice =
    cardChoices.find((choice) => choice.id === selectedId) ?? null;

  const isDoubleBurn = event.kind === "double_burn";
  const isDisposal = event.kind === "disposal";
  const totalBurnRequired =
    (event.burn?.selected.length ?? 0) + (event.burn?.remaining ?? 0);

  let confirmLabel = "이 카드 획득하기";
  if (isDisposal) {
    confirmLabel = "이 카드 무료 소각";
  } else if (isDoubleBurn) {
    const nextStep = burnSelectedCount + 1;
    confirmLabel =
      nextStep >= totalBurnRequired
        ? `${nextStep}/${totalBurnRequired} 선택하고 함께 소각`
        : `${nextStep}/${totalBurnRequired} 소각 대상으로 선택`;
  }

  return (
    <div
      className={`event-card-select${dealing ? " is-dealing" : ""}`}
      data-event-kind={event.kind}
    >
      <div className="event-card-select-bar">
        <div className="event-card-select-stats">
          <span className="event-count-pill">
            후보 {cardChoices.length}장
          </span>
          {isDoubleBurn && event.burn && (
            <div
              className="event-burn-progress"
              aria-label={`선택 진행 ${burnSelectedCount}/${totalBurnRequired}`}
            >
              <strong className="event-burn-progress-count">
                선택 진행 {burnSelectedCount}/{totalBurnRequired}
              </strong>
              <div className="event-burn-slots">
                {Array.from({ length: totalBurnRequired }, (_, idx) => {
                  const chosen = event.burn?.selected[idx];
                  return (
                    <span
                      key={idx}
                      className={`event-burn-slot${chosen ? " is-filled" : ""}`}
                    >
                      {chosen
                        ? `${idx + 1}/${totalBurnRequired} · ${chosen.definition.name} #${chosen.id}`
                        : `${idx + 1}/${totalBurnRequired} 대기`}
                    </span>
                  );
                })}
              </div>
            </div>
          )}
        </div>
        {availableRarities.length >= 2 && (
          <div className="event-rarity-filters" role="group" aria-label="희귀도 필터">
            <button
              type="button"
              className={rarityFilter === "all" ? "is-active" : ""}
              aria-pressed={rarityFilter === "all"}
              onClick={() => setRarityFilter("all")}
            >
              전체 ({cardChoices.length})
            </button>
            {availableRarities.map((rarity) => {
              const count = cardChoices.filter(
                (choice) => (choice.card?.rarity ?? "common") === rarity,
              ).length;
              return (
                <button
                  key={rarity}
                  type="button"
                  data-rarity={rarity}
                  className={rarityFilter === rarity ? "is-active" : ""}
                  aria-pressed={rarityFilter === rarity}
                  onClick={() => setRarityFilter(rarity)}
                >
                  {rarityNames[rarity]} ({count})
                </button>
              );
            })}
          </div>
        )}
      </div>

      <div
        className={`event-card-grid${cardChoices.length >= 9 ? " is-dense" : ""}`}
      >
        {filteredChoices.map((choice, index) => {
          const card = choice.card!;
          const isSelected = choice.id === selectedId;
          const alreadyPicked =
            isDoubleBurn &&
            choice.card_id !== null &&
            event.burn?.selected.some((item) => item.id === choice.card_id);
          const disabledReason = disabledChoiceReason(event, choice, state);

          return (
            <button
              key={choice.id}
              type="button"
              disabled={busy || dealing || choice.disabled}
              aria-pressed={isSelected}
              title={disabledReason ?? `${card.name} 상세 보기 및 선택`}
              className={`playing-card${isSelected ? " active-card is-selected" : ""}${alreadyPicked ? " is-burn-locked" : ""}`}
              data-rarity={card.rarity ?? "common"}
              style={
                dealing
                  ? { animationDelay: `${Math.min(index, 14) * 45}ms` }
                  : undefined
              }
              onClick={() =>
                setSelectedId((prev) => (prev === choice.id ? null : choice.id))
              }
            >
              {choice.card_id !== null && (
                <span className="event-card-instance-id">#{choice.card_id}</span>
              )}
              {dealing && (
                <span className="event-card-back-veil" aria-hidden="true">
                  <span>✦</span>
                </span>
              )}
              <CardFace card={card} />
              <span className="reward-select">
                {alreadyPicked
                  ? "1/2 선택 완료"
                  : isSelected
                    ? "선택됨 · 아래에서 확정"
                    : choice.label}
              </span>
            </button>
          );
        })}
      </div>

      <div className="event-card-inspector" aria-live="polite">
        {selectedChoice && selectedChoice.card ? (
          <>
            <div className="event-card-inspector-info">
              <div className="event-card-inspector-title">
                <strong>{selectedChoice.card.name}</strong>
                {selectedChoice.card_id !== null && (
                  <span className="event-card-instance-id inline">
                    인스턴스 #{selectedChoice.card_id}
                  </span>
                )}
                {selectedChoice.card.rarity && (
                  <span
                    className="event-inspector-rarity"
                    data-rarity={selectedChoice.card.rarity}
                  >
                    {rarityNames[selectedChoice.card.rarity]}
                  </span>
                )}
              </div>
              <p>{selectedChoice.card.description}</p>
            </div>
            <div className="event-card-inspector-actions">
              <button
                type="button"
                className="text-button"
                disabled={busy}
                onClick={() => setSelectedId(null)}
              >
                선택 해제
              </button>
              <button
                type="button"
                className="primary"
                disabled={busy || dealing || selectedChoice.disabled}
                onClick={() => onChoose(selectedChoice.id)}
              >
                {confirmLabel}
              </button>
            </div>
          </>
        ) : (
          <p className="event-card-inspector-placeholder">
            {dealing
              ? "추첨된 카드들이 공개되고 있습니다…"
              : isDoubleBurn
                ? `소각할 카드를 선택해 세부 정보를 확인하세요. (${burnSelectedCount}/${totalBurnRequired})`
                : isDisposal
                  ? "영구 소각할 카드 한 장을 선택해 세부 정보를 확인하세요."
                  : "카드를 누르면 상세 정보와 확정 버튼이 활성화됩니다."}
          </p>
        )}
      </div>
    </div>
  );
}
