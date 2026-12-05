import { PieceImage } from "../PieceImage";
import { encounterTierNames, type EncounterEntry, type FormationPiece } from "../encounters";
import { floorLabel } from "../progress";
import { rarityNames } from "../rarity";
import type { EventView } from "../types";

export function AmbushView({
  event,
  encounters,
  busy,
  onChoose,
}: {
  event: EventView;
  encounters: EncounterEntry[];
  busy: boolean;
  onChoose: (choiceId: string) => void;
}) {
  const battle = event.battle;
  const encounter = battle
    ? encounters.find((item) => item.id === battle.id)
    : undefined;
  const formation = encounter?.formations[0];
  const royalIds = new Set(
    formation
      ? [formation.royal_id, ...formation.additional_royal_ids]
      : [],
  );

  const groupedPieces: { piece: FormationPiece; count: number; royal: boolean }[] = [];
  if (formation) {
    const byKind = new Map<number, FormationPiece[]>();
    for (const piece of formation.pieces) {
      const list = byKind.get(piece.kind);
      if (list) list.push(piece);
      else byKind.set(piece.kind, [piece]);
    }
    for (const group of byKind.values()) {
      groupedPieces.push({
        piece: group[0],
        count: group.length,
        royal: group.some((item) => royalIds.has(item.id)),
      });
    }
  }

  return (
    <div className="event-ambush-panel">
      {battle && (
        <div className="event-ambush-brief">
          <div className="event-ambush-header">
            <span className="event-ambush-risk">
              위험도 · {floorLabel(battle.floor)} · {encounterTierNames[battle.tier]}
            </span>
            <h3>{battle.name}</h3>
            <p>{battle.description}</p>
          </div>

          {groupedPieces.length > 0 && (
            <div className="event-ambush-roster">
              <span className="event-ambush-section-label">
                확인된 적군 전력 ({formation?.pieces.length ?? 0}기)
              </span>
              <ul className="event-ambush-piece-list">
                {groupedPieces.map(({ piece, count, royal }) => (
                  <li key={piece.kind} className={royal ? "is-royal" : ""}>
                    <PieceImage pieceKey={piece.key} owner={1} name={piece.name} />
                    <span>
                      {piece.name} ×{count}
                    </span>
                    {royal && <small title="승리 목표">★</small>}
                  </li>
                ))}
              </ul>
            </div>
          )}

          <div className="event-ambush-rewards">
            <span className="event-ambush-section-label">승리 보상</span>
            <p className="event-ambush-reward-line">
              승리 보상 · {battle.victory_gold}골드 · {rarityNames[battle.card_min_rarity]} 이상 카드
              <small> (최대 {battle.max_card_offers}종 선택)</small>
            </p>
          </div>
        </div>
      )}

      <div className="event-ambush-actions">
        {event.choices.map((choice) => {
          const isFight = choice.id === "fight";
          return (
            <button
              key={choice.id}
              type="button"
              disabled={busy || choice.disabled}
              className={isFight ? "primary large event-ambush-fight" : "event-ambush-bypass"}
              onClick={() => onChoose(choice.id)}
            >
              <span>{choice.label}</span>
              {!isFight && <small>전투·보상 없이 원정 경로 복귀</small>}
            </button>
          );
        })}
      </div>
    </div>
  );
}
