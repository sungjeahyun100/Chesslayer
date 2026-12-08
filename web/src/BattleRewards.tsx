import { useEffect, useRef, type KeyboardEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { CompendiumPiece } from "./Compendium";
import { CardFace } from "./CardFace";
import { CardArt, ItemIcon, RelicIcon } from "./ContentArt";
import { HeroRecruitPanel, isHeroRecruitOffer } from "./hero/HeroRecruitPanel";
import { PieceImage } from "./PieceImage";
import { rarityNames } from "./rarity";
import type { Command, Snapshot } from "./types";

function rewardQuantity(data: unknown): number | null {
  if (!data || typeof data !== "object") return null;
  const value = (data as { quantity?: unknown }).quantity;
  return typeof value === "number" && value > 0 ? value : null;
}

const rewardCopy = {
  card: { name: "카드 보상", action: "덱에 추가 +" },
  relic: { name: "유물 보상", action: "유물 획득 +" },
  custom: { name: "보상", action: "획득 +" },
};

const continuationCopy = {
  map: { help: "마지막 클리어 지점에서 남겨둔 보상을 다시 확인할 수 있습니다.", action: "다음으로 진행 →" },
  next_floor: { help: "보상을 마치면 다음 층으로 이동합니다.", action: "다음 층으로 →" },
  finale: { help: "보상을 마치면 최종 결전으로 향합니다.", action: "최종 결전으로 →" },
  victory: { help: "보상을 마치면 원정을 완수합니다.", action: "원정 마치기 →" },
};

export function BattleRewards({ state, send, revisit, onUpgrade, inventory, embedded = false, goldEarned = null, compendiumPieces = [] }: {
  state: Snapshot;
  send: (command: Command) => void;
  revisit: boolean;
  onUpgrade: () => void;
  inventory?: ReactNode;
  embedded?: boolean;
  goldEarned?: number | null;
  compendiumPieces?: CompendiumPiece[];
}) {
  const continuation = continuationCopy[state.reward_continuation ?? "map"];
  const upgradeClaimed = state.reward_upgrades_claimed > 0;
  const canUpgrade = state.can_claim_upgrade && state.rest_options.some((piece) => piece.can_upgrade);
  const recruitOffers = state.reward_offers.filter(isHeroRecruitOffer);
  const rewardOffers = state.reward_offers.filter((offer) => !isHeroRecruitOffer(offer));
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
          const copy = rewardCopy[reward.type];
          const rarity = reward.type === "custom" ? undefined : reward.definition.rarity ?? "common";
          const quantity = reward.type === "custom" ? rewardQuantity(reward.definition.data) : null;
          return (
            <button
              className={`playing-card ${reward.type === "relic" ? "relic-reward" : ""} ${claimed ? "is-claimed" : ""}`}
              data-rarity={rarity}
              key={id}
              data-reward-type={reward.type}
              disabled={claimed || !can_claim}
              onClick={() => send({ type: "claim_reward_offer", id })}
              title={reward.definition.description}
              aria-label={`${copy.name} ${reward.definition.name}${quantity ? ` ${quantity}개` : ""} · ${reward.definition.description}${claimed ? " · 획득 완료" : ""}`}
            >
              {reward.type === "card" ? (
                <CardFace card={reward.definition} />
              ) : (
                <>
                  {reward.type === "relic" ? (
                    <>
                      <div className="card-top"><span className="relic-type">유물</span><span>{rarityNames[reward.definition.rarity ?? "common"]}</span></div>
                      <div className="card-symbol"><RelicIcon id={reward.definition.id} name={reward.definition.name} /></div>
                    </>
                  ) : reward.definition.kind === "hero_growth_item" ? (
                    <>
                      <div className="card-top"><span className="relic-type">강화석</span>{quantity !== null && <span className="hero-item-quantity">{quantity}개</span>}</div>
                      <div className="card-symbol hero-item-reward"><ItemIcon image={reward.definition.image ?? ""} /></div>
                    </>
                  ) : reward.definition.image && (
                    <div className="card-symbol"><CardArt kind={reward.definition.image} name={reward.definition.name} /></div>
                  )}
                  <h3>{reward.definition.name}</h3>
                  <p>{reward.definition.description}</p>
                </>
              )}
              <span className="reward-select">{claimed ? "획득 완료 ✓" : can_claim ? copy.action : "현재 획득 불가"}</span>
            </button>
          );
        })}
      </div>}
      {recruitOffers.length > 0 && <HeroRecruitPanel state={state} send={send} offers={recruitOffers} compendiumPieces={compendiumPieces} />}
      {(state.can_claim_upgrade || upgradeClaimed) && <div className="elite-reward-group">
        <button className="primary large" onClick={onUpgrade} disabled={!canUpgrade}>기물 강화</button>
        {upgradeClaimed && <p role="status">강화 보상을 수령했습니다.</p>}
      </div>}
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
