import type { EventOffer } from "../types";
import { PieceImage } from "../PieceImage";
import { CardArt, RelicIcon } from "../ContentArt";
import { statusDefinitions } from "../game/statusVisuals";

export function EventOfferChips({
  offers,
  showConditionalHint = false,
}: {
  offers: EventOffer[];
  showConditionalHint?: boolean;
}) {
  if (offers.length === 0) return null;
  const isConditional = offers.some((offer) => offer.conditional);

  return (
    <div className="event-offer-list">
      {showConditionalHint && isConditional && (
        <span className="event-offer-tag is-random">확률 분기</span>
      )}
      {offers.map((offer, index) => {
        switch (offer.kind) {
          case "gold": {
            const positive = offer.delta >= 0;
            return (
              <span
                key={`gold-${index}`}
                className={`event-offer-chip ${positive ? "is-gain" : "is-loss"}`}
              >
                <span aria-hidden="true">🪙</span>
                <span>
                  {positive ? `+${offer.delta}` : offer.delta} 골드
                </span>
              </span>
            );
          }
          case "card_gain": {
            const single = offer.cards.length === 1 ? offer.cards[0] : null;
            return (
              <span key={`card-gain-${index}`} className="event-offer-chip is-gain">
                {single ? (
                  <CardArt kind={single.kind} name={single.name} />
                ) : (
                  <span aria-hidden="true">🃏</span>
                )}
                <span>
                  {single ? `${single.name} 획득` : `무작위 카드 1장 획득 (${offer.cards.length}종 후보)`}
                </span>
              </span>
            );
          }
          case "card_burn": {
            const single = offer.cards.length === 1 ? offer.cards[0] : null;
            return (
              <span key={`card-burn-${index}`} className="event-offer-chip is-loss">
                <span aria-hidden="true">🔥</span>
                <span>
                  {single
                    ? `${single.definition.name} #${single.id} 소각`
                    : `덱 카드 1장 무작위 소각 (${offer.cards.length}장 중)`}
                </span>
              </span>
            );
          }
          case "relic_gain": {
            const sample = offer.relics[0];
            return (
              <span key={`relic-${index}`} className="event-offer-chip is-gain">
                {sample ? (
                  <RelicIcon id={sample.id} name={sample.name} />
                ) : (
                  <span aria-hidden="true">◈</span>
                )}
                <span>
                  {offer.relics.length === 1 && sample
                    ? `${sample.name} 획득`
                    : `미보유 유물 1개 획득 (${offer.relics.length}종 후보)`}
                </span>
              </span>
            );
          }
          case "piece_loss": {
            const preview = offer.pieces.slice(0, 3);
            return (
              <span key={`piece-loss-${index}`} className="event-offer-chip is-loss">
                <span className="event-offer-pieces">
                  {preview.map((piece) => (
                    <PieceImage
                      key={piece.id}
                      pieceKey={piece.key}
                      name={piece.name}
                    />
                  ))}
                </span>
                <span>
                  비로얄 1기 제거 ({offer.pieces.length}기 중 추첨 · 부활 가능)
                </span>
              </span>
            );
          }
          case "piece_upgrade": {
            const preview = offer.pieces.slice(0, 3);
            return (
              <span key={`piece-up-${index}`} className="event-offer-chip is-gain">
                <span className="event-offer-pieces">
                  {preview.map((entry) => (
                    <PieceImage
                      key={entry.piece.id}
                      pieceKey={entry.piece.key}
                      name={entry.piece.name}
                    />
                  ))}
                </span>
                <span>
                  아군 1기 영구 강화 ({offer.pieces.length}기 후보)
                </span>
              </span>
            );
          }
          case "piece_status": {
            const def = statusDefinitions[offer.status];
            const preview = offer.pieces.slice(0, 3);
            return (
              <span key={`status-${index}`} className="event-offer-chip is-loss">
                <span aria-hidden="true">{def.icon}</span>
                {preview.length > 0 && (
                  <span className="event-offer-pieces">
                    {preview.map((piece) => (
                      <PieceImage
                        key={piece.id}
                        pieceKey={piece.key}
                        name={piece.name}
                      />
                    ))}
                  </span>
                )}
                <span>
                  {def.name} ({offer.pieces.length}기 중 1기 · 다음 전투 즉사)
                </span>
              </span>
            );
          }
          case "next_battle_penalty":
            return (
              <span key={`penalty-${index}`} className="event-offer-chip is-loss">
                <span aria-hidden="true">⚠</span>
                <span>
                  다음 전투 초기 마나 {offer.mana_delta} · 첫 손패 {offer.hand_delta}
                </span>
              </span>
            );
          case "hunger_clear":
            return (
              <span key={`hunger-${index}`} className="event-offer-chip is-gain">
                <span aria-hidden="true">{statusDefinitions.hunger.icon}</span>
                <span>
                  {offer.pieces.length > 0
                    ? `허기·악화 아군 ${offer.pieces.length}기 전원 해제`
                    : "아군 로스터 전체 허기·악화 해제"}
                </span>
              </span>
            );
          case "battle":
            return (
              <span key={`battle-${index}`} className="event-offer-chip is-loss">
                <span aria-hidden="true">⚔</span>
                <span>즉시 전투 개시</span>
              </span>
            );
        }
      })}
    </div>
  );
}
