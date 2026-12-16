import { useEffect, useRef, type KeyboardEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { CompendiumPiece } from "./Compendium";
import { ItemIcon, RelicIcon } from "./ContentArt";
import { RecruitPanel, isRecruitOffer } from "./expedition/RecruitPanel";
import { PieceImage } from "./PieceImage";
import { rarityNames } from "./rarity";
import type { Command, Snapshot } from "./types";

const continuationCopy = {
  map: { help: "마지막 클리어 지점에서 남겨둔 보상을 다시 확인할 수 있습니다.", action: "다음으로 진행 →" },
  next_floor: { help: "보상을 마치면 다음 층으로 이동합니다.", action: "다음 층으로 →" },
  victory: { help: "보상을 마치면 원정을 완수합니다.", action: "원정 마치기 →" },
};

export function BattleRewards({ state, send, revisit, inventory, embedded = false, goldEarned = null, compendiumPieces = [] }: {
  state: Snapshot;
  send: (command: Command) => void;
  revisit: boolean;
  inventory?: ReactNode;
  embedded?: boolean;
  goldEarned?: number | null;
  compendiumPieces?: CompendiumPiece[];
}) {
  const nextChronicleDungeon = state.expedition?.kind === "chronicle"
    ? state.expedition.dungeons[state.expedition.floor] ?? null
    : null;
  const baseContinuation = continuationCopy[state.reward_continuation ?? "map"];
  const continuation = state.reward_continuation === "next_floor" && nextChronicleDungeon
    ? {
        help: `보상을 마치면 다음 층(${nextChronicleDungeon.name})으로 이동합니다.`,
        action: `다음 층(${nextChronicleDungeon.name})으로 →`,
      }
    : baseContinuation;
  const recruitOffers = state.reward_offers.filter(isRecruitOffer);
  const rewardOffers = state.reward_offers.filter(({ reward }) => reward.type !== "recruit");
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (embedded) return;
    const root = document.getElementById("root")!;
    const previousFocus = document.activeElement as HTMLElement | null;
    const previousOverflow = document.body.style.overflow;
    root.inert = true;
    document.body.style.overflow = "hidden";
    panel.current?.focus();
    return () => {
      root.inert = false;
      document.body.style.overflow = previousOverflow;
      if (previousFocus?.isConnected) previousFocus.focus();
    };
  }, [embedded]);
  function keepFocus(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key !== "Tab") return;
    const buttons = Array.from(panel.current?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? []);
    const first = buttons[0];
    const last = buttons.at(-1);
    if (!first || !last) return;
    if (event.shiftKey && (document.activeElement === first || document.activeElement === panel.current)) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }
  const view = <>
    <div className="battle-rewards" ref={panel} role="dialog" aria-modal="true" aria-labelledby="battle-rewards-title" tabIndex={-1} onKeyDown={keepFocus}>
      <p className="eyebrow">ROYAL DEFEATED</p>
      <h2 id="battle-rewards-title">전투 승리</h2>
      <div className="reward-gold-banner" aria-label={goldEarned ? `전투 보상 금화 ${goldEarned} 획득, 보유 금화 ${state.gold}` : `보유 금화 ${state.gold}`}>
        <span aria-hidden="true">🪙</span>
        {goldEarned != null && goldEarned > 0
          ? <><strong>+{goldEarned} 금화</strong><small>보유 {state.gold} 금화</small></>
          : <><strong>보유 금화 {state.gold}</strong></>}
      </div>
      <h3>전투 보상</h3>
      <p className="reward-intro">{state.reward_offers.some((offer) => offer.can_claim) && "받을 보상을 선택하세요. "}{continuation.help}</p>
      {rewardOffers.length > 0 && <div className="reward-cards">
        {rewardOffers.map(({ id, reward, claimed, can_claim }) => {
          const data = reward.type === "relic" ? reward.definition : reward;
          const rarity = reward.type === "relic" ? reward.definition.rarity ?? "common" : undefined;
          const quantity = reward.type === "item" ? reward.quantity : null;
          return (
            <button
              className={`reward-tile ${reward.type === "relic" ? "relic-reward" : ""} ${claimed ? "is-claimed" : ""}`}
              data-rarity={rarity}
              key={id}
              data-reward-type={reward.type}
              disabled={claimed || !can_claim}
              onClick={() => send({ type: "claim_reward_offer", id })}
              title={data.description}
              aria-label={`${reward.type === "relic" ? "유물 보상" : "강화석 보상"} ${data.name}${quantity ? ` ${quantity}개` : ""} · ${data.description}${claimed ? " · 획득 완료" : ""}`}
            >
              {reward.type === "relic" && <>
                <div className="reward-tile-top"><span className="relic-type">유물</span><span>{rarityNames[reward.definition.rarity ?? "common"]}</span></div>
                <div className="reward-tile-art"><RelicIcon id={reward.definition.id} name={reward.definition.name} /></div>
              </>}
              {reward.type === "item" && <>
                <div className="reward-tile-top"><span className="relic-type">강화석</span><span className="expedition-item-quantity">{reward.quantity}개</span></div>
                <div className="reward-tile-art expedition-item-reward"><ItemIcon image={reward.image} /></div>
              </>}
              <h3>{data.name}</h3>
              <p>{data.description}</p>
              <span className="reward-select">{claimed ? "획득 완료 ✓" : can_claim ? "획득 +" : "현재 획득 불가"}</span>
            </button>
          );
        })}
      </div>}
      {recruitOffers.length > 0 && <RecruitPanel state={state} send={send} offers={recruitOffers} compendiumPieces={compendiumPieces} />}
      {!!state.reinforcement_options?.length && <section className="postbattle-choice"><h3>충원</h3><p>전사한 기물 1기를 초기 상태로 되살립니다.</p>
        <div className="postbattle-options">{state.reinforcement_options.map((piece) => <button key={piece.id} onClick={() => send({ type: "reinforce", id: piece.id })}>
          <PieceImage pieceKey={piece.key} name={piece.name} /><span>{piece.name}</span>
        </button>)}</div>
      </section>}
      {!!state.hunger_protection_options?.length && <section className="postbattle-choice"><h3>마지막 한 접시</h3><p>이번 전투 후 허기 악화를 막을 기물 1기를 선택하세요.</p>
        <div className="postbattle-options">{state.hunger_protection_options.map((piece) => <button key={piece.id} onClick={() => send({ type: "protect_hunger", id: piece.id })}>
          <PieceImage pieceKey={piece.key} name={piece.name} /><span>{piece.name}</span><small>{piece.statuses.find((status) => status.id === "hunger")?.label}</small>
        </button>)}</div>
      </section>}
      {inventory}
      <button className="primary large reward-continue" disabled={!state.can_continue_reward} onClick={() => send({ type: "continue_reward" })}>
        {revisit ? "맵으로 돌아가기 →" : continuation.action}
      </button>
    </div>
  </>;
  return embedded ? <div className="ed-reward">{view}</div> : createPortal(<div className="reward-overlay">{view}</div>, document.body);
}
