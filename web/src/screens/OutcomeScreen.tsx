import type { RefObject } from "react";
import type {
  Command,
  ExpeditionSettlementResult,
  ExpeditionSummary,
  Snapshot,
} from "../types";
import { LocationPanel } from "../LocationPanel";
import { PieceImage } from "../PieceImage";
import { RelicIcon } from "../ContentArt";
import { expeditionLabel } from "../progress";
import { rarityNames } from "../rarity";

export function OutcomeScreen({
  state,
  send,
  summary = null,
  settlement = null,
  returnLabel = "메인 허브로 돌아가기 →",
  onRestart,
  outcomeRef,
}: {
  state: Snapshot;
  send: (command: Command) => void;
  summary?: ExpeditionSummary | null;
  settlement?: ExpeditionSettlementResult | null;
  returnLabel?: string;
  onRestart: () => void;
  outcomeRef: RefObject<HTMLElement | null>;
}) {
  const isVictory = state.phase === "victory";
  const isChronicle = state.expedition?.kind === "chronicle";
  const visitedNodes = state.map.nodes.filter((node) => node.visited).length;
  const dungeonTitle = isChronicle
    ? "크로니클"
    : state.expedition?.dungeon_name ?? expeditionLabel(state);
  const selectedDungeonDetail = isChronicle && state.expedition.dungeons.length > 0
    ? `크로니클 (${state.expedition.dungeons.map((d) => d.name).join(" → ")})`
    : state.expedition?.dungeon_name ?? expeditionLabel(state);
  const progressDetail = isChronicle
    ? `${state.expedition.floor} / ${state.expedition.total_floors}층 (${state.expedition.dungeon_name}) · ${visitedNodes} / ${state.map.rows}지점`
    : `${visitedNodes} / ${state.map.rows}지점 돌파`;

  const permanentPieces = settlement?.permanentPieces ?? [];
  const joinContractsAdded = settlement?.joinContractsAdded ?? 0;
  const positionSwapsAdded = settlement?.positionSwapsAdded ?? 0;
  const hasCurrencies = joinContractsAdded > 0 || positionSwapsAdded > 0;
  const recruitedCount = summary?.recruited_pieces.length ?? 0;

  return (
    <section className="outcome" ref={outcomeRef} aria-live="polite">
      <LocationPanel state={state} send={send} />
      {state.phase === "treasure" && (
        <>
          <p className="eyebrow">A GIFT ALONG THE WAY</p>
          <h2>남겨진 보물</h2>
          {state.node_reward && (
            <div className="treasure-relic" data-rarity={state.node_reward.rarity ?? "common"}>
              <RelicIcon id={state.node_reward.id} name={state.node_reward.name} />
            </div>
          )}
          <h3>
            {state.node_reward?.name}
            {state.node_reward && (
              <small className="relic-rarity" data-rarity={state.node_reward.rarity ?? "common"}>
                {rarityNames[state.node_reward.rarity ?? "common"]}
              </small>
            )}
          </h3>
          <p>{state.node_reward?.description}</p>
          <div className="treasure-actions">
            <button className="primary large" onClick={() => send({ type: "claim_treasure" })}>
              보물 받고 맵으로 →
            </button>
            <button className="text-button" onClick={() => send({ type: "skip_treasure" })}>
              유물을 받지 않고 떠나기 →
            </button>
          </div>
        </>
      )}
      {(state.phase === "victory" || state.phase === "defeat") && (
        <div className="outcome-result" data-outcome={state.phase}>
          <span className="end-symbol">
            <PieceImage pieceKey="king" owner={isVictory ? 0 : 1} />
          </span>
          <div className="outcome-status-row">
            <span className={`outcome-badge ${isVictory ? "is-victory" : "is-defeat"}`}>
              {isVictory ? "원정 성공" : "원정 실패"}
            </span>
            <span className="eyebrow">
              {`EXPEDITION ${isVictory ? "COMPLETE" : "ENDED"}`}
            </span>
          </div>
          <h2>
            {isVictory
              ? isChronicle
                ? "크로니클 완수"
                : `${dungeonTitle} 정복 완료`
              : state.relics.some((r) => r.id === "omnipotence")
                ? "적 로얄이 결승선에 도착했습니다."
                : "왕이 쓰러졌습니다."}
          </h2>
          <p className="outcome-lead">
            {isVictory
              ? isChronicle
                ? `모든 던전(${state.expedition.dungeons.map((d) => d.name).join(" → ")})을 돌파하고 크로니클을 완수했습니다.`
                : `${state.encounter} 보스를 쓰러뜨리고 ${dungeonTitle} 원정을 완수했습니다.`
              : `${dungeonTitle} 원정이 종료되었습니다. 메인 허브에서 진형을 정비해 다시 도전할 수 있습니다.`}
          </p>

          <dl className="outcome-summary-grid" aria-label="원정 진행 결과">
            <div>
              <dt>선택한 던전</dt>
              <dd>{selectedDungeonDetail}</dd>
            </div>
            <div>
              <dt>결과</dt>
              <dd>{isVictory ? "성공" : "실패"}</dd>
            </div>
            <div>
              <dt>원정 진행</dt>
              <dd>{progressDetail}</dd>
            </div>
            <div>
              <dt>처치한 보스 / 마지막 조우</dt>
              <dd>
                보스 {state.bosses_defeated ?? 0}기 · {state.encounter || "원정 시작 전"}
              </dd>
            </div>
          </dl>

          <div className="outcome-rewards-grid">
            <section className="outcome-reward-box" aria-label="영구 획득 기물">
              <h3>영구 획득 기물</h3>
              {permanentPieces.length > 0 ? (
                <ul className="outcome-piece-list">
                  {permanentPieces.map((piece, idx) => (
                    <li key={`${piece.id ?? piece.key}-${idx}`}>
                      <PieceImage pieceKey={piece.key} owner={0} name={piece.name} />
                      <span>{piece.name}</span>
                    </li>
                  ))}
                </ul>
              ) : (
                <p className="outcome-reward-empty">
                  이번 원정에서 영구 획득한 기물이 없습니다.
                  {recruitedCount > 0 && " (원정 중 영입한 기물은 이번 원정에만 편성됩니다.)"}
                </p>
              )}
            </section>

            <section className="outcome-reward-box" aria-label="지급된 영구 재화">
              <h3>지급된 영구 재화</h3>
              {hasCurrencies ? (
                <ul className="outcome-currency-list">
                  {joinContractsAdded > 0 && (
                    <li>
                      <span>합류 계약서</span>
                      <strong>+{joinContractsAdded}장</strong>
                    </li>
                  )}
                  {positionSwapsAdded > 0 && (
                    <li>
                      <span>위치 교환서</span>
                      <strong>+{positionSwapsAdded}장</strong>
                    </li>
                  )}
                </ul>
              ) : (
                <p className="outcome-reward-empty">
                  이번 원정에서 지급된 영구 재화가 없습니다.
                </p>
              )}
            </section>
          </div>

          <div className="outcome-actions">
            <button type="button" className="primary large" onClick={onRestart}>
              {returnLabel}
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
