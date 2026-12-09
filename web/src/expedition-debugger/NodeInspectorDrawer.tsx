import { useMemo, useState } from "react";
import { nodeTypes } from "../ActMap";
import { CardArt, ItemIcon, RelicIcon } from "../ContentArt";
import type { EncounterEntry } from "../encounters";
import { PieceImage } from "../PieceImage";
import { floorLabel } from "../progress";
import type { EventKind, NodeKind } from "../types";
import type {
  DebugModeCatalog,
  DebugPieceEntry,
  EditorBattleSpec,
  EditorMapNode,
  EditorNodeSpec,
  EditorRewardSpec,
  EditorRosterPiece,
  EditorShopOffer,
  EditorShopProduct,
} from "./types";

const tierForKind: Partial<Record<NodeKind, EncounterEntry["tier"]>> = {
  combat: "normal",
  elite: "elite",
  boss: "boss",
};

function defaultBattleSpec(): EditorBattleSpec {
  return { type: "battle", encounter: null, rewards: null, rules_floor: null, arbiter: null };
}

export function NodeInspectorDrawer({
  node,
  allNodes,
  modeCatalog,
  encounters,
  pieceCatalog,
  roster,
  maxFloors,
  linkingFromUid,
  hasPeerInRow,
  onChangeKind,
  onChangeSpec,
  onToggleNext,
  onStartLinkMode,
  onDeleteNode,
  onClose,
}: {
  node: EditorMapNode;
  allNodes: EditorMapNode[];
  modeCatalog: DebugModeCatalog;
  encounters: EncounterEntry[];
  pieceCatalog: DebugPieceEntry[];
  roster: EditorRosterPiece[];
  maxFloors: number;
  linkingFromUid: string | null;
  hasPeerInRow: boolean;
  onChangeKind: (kind: NodeKind) => void;
  onChangeSpec: (spec: EditorNodeSpec | null) => void;
  onToggleNext: (targetUid: string) => void;
  onStartLinkMode: () => void;
  onDeleteNode: () => void;
  onClose: () => void;
}) {
  const [rewardTypeToAdd, setRewardTypeToAdd] = useState<"card" | "relic" | "item">("card");
  const [shopTypeToAdd, setShopTypeToAdd] = useState<"card" | "relic" | "item" | "upgrade">("card");

  const pieceMap = useMemo(
    () => new Map(pieceCatalog.map((entry) => [entry.kind, entry])),
    [pieceCatalog],
  );
  const cardMap = useMemo(
    () => new Map(modeCatalog.cards.map((card) => [card.kind, card])),
    [modeCatalog.cards],
  );
  const relicMap = useMemo(
    () => new Map(modeCatalog.relics.map((relic) => [relic.kind, relic])),
    [modeCatalog.relics],
  );
  const itemMap = useMemo(
    () => new Map(modeCatalog.items.map((item) => [item.id, item])),
    [modeCatalog.items],
  );

  const upperNodes = useMemo(
    () =>
      allNodes
        .filter((candidate) => candidate.row > node.row)
        .sort((a, b) => a.row - b.row || a.lane - b.lane),
    [allNodes, node.row],
  );

  const encounterTier = tierForKind[node.kind];
  const matchingEncounters = useMemo(
    () => (encounterTier ? encounters.filter((entry) => entry.tier === encounterTier) : []),
    [encounters, encounterTier],
  );

  const battleSpec: EditorBattleSpec =
    node.spec?.type === "battle" ? node.spec : defaultBattleSpec();
  const shopOffers: EditorShopOffer[] =
    node.spec?.type === "shop" ? node.spec.offers : [];

  function addReward(reward: EditorRewardSpec) {
    const current = battleSpec.rewards ?? [];
    onChangeSpec({ ...battleSpec, rewards: [...current, reward] });
  }

  function addShopOffer(product: EditorShopProduct) {
    onChangeSpec({
      type: "shop",
      offers: [...shopOffers, { product, price: 30 }],
    });
  }

  return (
    <aside className="ed-node-drawer" aria-label="지점 세부 설정">
      <div className="ed-popover-head">
        <div className="ed-node-title">
          <span className="ed-node-badge-icon" data-kind={node.kind}>{nodeTypes[node.kind].icon}</span>
          <div>
            <strong>{node.row + 1}단계 · {nodeTypes[node.kind].label}</strong>
            <small>{node.kind === "boss" ? "중앙 보스 지점" : `${node.lane + 1}번 레인`}</small>
          </div>
        </div>
        <button type="button" className="ed-close-btn" aria-label="지점 설정 닫기" onClick={onClose}>✕</button>
      </div>

      <div className="ed-drawer-section">
        <h4>지점 종류</h4>
        <div className="ed-node-kind-grid">
          {modeCatalog.nodes.map((kind) => {
            const blockedBoss = kind === "boss" && hasPeerInRow && node.kind !== "boss";
            return (
              <button
                key={kind}
                type="button"
                className={`ed-kind-tile${node.kind === kind ? " is-active" : ""}`}
                disabled={blockedBoss}
                title={blockedBoss ? "같은 단계에 다른 지점이 있으면 보스로 바꿀 수 없어요." : nodeTypes[kind].label}
                onClick={() => onChangeKind(kind)}
              >
                <span aria-hidden="true">{nodeTypes[kind].icon}</span>
                <small>{nodeTypes[kind].label}</small>
              </button>
            );
          })}
        </div>
        {hasPeerInRow && node.kind !== "boss" && modeCatalog.nodes.includes("boss") && (
          <p className="ed-inline-hint">같은 단계에 다른 지점이 있으면 보스로 바꿀 수 없어요.</p>
        )}
      </div>

      <div className="ed-drawer-section">
        <div className="ed-resource-head">
          <h4>연결된 다음 지점 ({node.nextUids.length})</h4>
          <button
            type="button"
            className={`ed-btn-soft${linkingFromUid === node.uid ? " is-active" : ""}`}
            onClick={onStartLinkMode}
          >
            {linkingFromUid === node.uid ? "연결할 지점 클릭 중…" : "지도에서 길 잇기"}
          </button>
        </div>
        {upperNodes.length === 0 ? (
          <p className="ed-empty-note">위쪽 단계에 연결할 지점이 아직 없어요.</p>
        ) : (
          <div className="ed-link-chips">
            {upperNodes.map((target) => {
              const linked = node.nextUids.includes(target.uid);
              return (
                <button
                  key={target.uid}
                  type="button"
                  className={`ed-action-chip${linked ? " is-selected" : ""}`}
                  aria-pressed={linked}
                  onClick={() => onToggleNext(target.uid)}
                >
                  <span>{nodeTypes[target.kind].icon}</span>
                  <span>{target.row + 1}단계 {target.kind === "boss" ? "보스" : `${target.lane + 1}레인`}</span>
                </button>
              );
            })}
          </div>
        )}
      </div>

      {encounterTier && (
        <div className="ed-drawer-section">
          <h4>전투 상대</h4>
          <div className="ed-encounter-list">
            <button
              type="button"
              className={`ed-encounter-card${battleSpec.encounter === null ? " is-selected" : ""}`}
              onClick={() => onChangeSpec({ ...battleSpec, encounter: null })}
            >
              <strong>층에 맞는 상대 자동 배정</strong>
              <small>현재 층과 지점 등급에 따라 무작위로 만납니다.</small>
            </button>
            {matchingEncounters.map((encounter) => {
              const active = battleSpec.encounter === encounter.index;
              const previewPieces = encounter.formations[0]?.pieces.slice(0, 6) ?? [];
              return (
                <button
                  key={encounter.index}
                  type="button"
                  className={`ed-encounter-card${active ? " is-selected" : ""}`}
                  onClick={() => onChangeSpec({ ...battleSpec, encounter: encounter.index })}
                >
                  <div className="ed-encounter-head">
                    <strong>{encounter.name}</strong>
                    <span>{floorLabel(encounter.floor)}</span>
                  </div>
                  <small>{encounter.description}</small>
                  {previewPieces.length > 0 && (
                    <div className="ed-encounter-preview">
                      {previewPieces.map((piece, idx) => (
                        <PieceImage key={`${piece.id}-${idx}`} pieceKey={piece.key} owner={1} name={piece.name} />
                      ))}
                    </div>
                  )}
                </button>
              );
            })}
          </div>

          <div className="ed-subsection">
            <div className="ed-resource-head">
              <h4>전투 보상</h4>
              <button
                type="button"
                className={`ed-toggle-pill${battleSpec.rewards !== null ? " is-on" : ""}`}
                onClick={() =>
                  onChangeSpec({
                    ...battleSpec,
                    rewards: battleSpec.rewards === null ? [] : null,
                  })
                }
              >
                {battleSpec.rewards === null ? "기본 보상" : "보상 지정"}
              </button>
            </div>
            {battleSpec.rewards !== null && (
              <div className="ed-custom-offers">
                {battleSpec.rewards.map((reward, index) => (
                  <div key={index} className="ed-offer-row">
                    {reward.type === "card" && (
                      <>
                        <CardArt kind={reward.kind} name={cardMap.get(reward.kind)?.name ?? reward.kind} />
                        <span>카드 · {cardMap.get(reward.kind)?.name ?? reward.kind}</span>
                      </>
                    )}
                    {reward.type === "relic" && (
                      <>
                        <RelicIcon id={reward.relic} name={relicMap.get(reward.relic)?.name ?? reward.relic} />
                        <span>유물 · {relicMap.get(reward.relic)?.name ?? reward.relic}</span>
                      </>
                    )}
                    {reward.type === "item" && (
                      <>
                        <ItemIcon image={itemMap.get(reward.id)?.image ?? ""} />
                        <span>{itemMap.get(reward.id)?.name ?? reward.id}</span>
                        <div className="ed-stepper">
                          <button type="button" onClick={() => {
                            const next = [...battleSpec.rewards!];
                            next[index] = { ...reward, quantity: Math.max(1, reward.quantity - 1) };
                            onChangeSpec({ ...battleSpec, rewards: next });
                          }}>−</button>
                          <span>{reward.quantity}</span>
                          <button type="button" onClick={() => {
                            const next = [...battleSpec.rewards!];
                            next[index] = { ...reward, quantity: reward.quantity + 1 };
                            onChangeSpec({ ...battleSpec, rewards: next });
                          }}>+</button>
                        </div>
                      </>
                    )}
                    <button
                      type="button"
                      className="ed-btn-ghost"
                      aria-label="보상 제거"
                      onClick={() => {
                        const next = battleSpec.rewards!.filter((_, i) => i !== index);
                        onChangeSpec({ ...battleSpec, rewards: next });
                      }}
                    >
                      ×
                    </button>
                  </div>
                ))}

                <div className="ed-add-offer-bar">
                  <div className="ed-chip-tabs">
                    {modeCatalog.cards.length > 0 && <button type="button" className={rewardTypeToAdd === "card" ? "is-active" : ""} onClick={() => setRewardTypeToAdd("card")}>카드</button>}
                    {modeCatalog.relics.length > 0 && <button type="button" className={rewardTypeToAdd === "relic" ? "is-active" : ""} onClick={() => setRewardTypeToAdd("relic")}>유물</button>}
                    {modeCatalog.items.length > 0 && <button type="button" className={rewardTypeToAdd === "item" ? "is-active" : ""} onClick={() => setRewardTypeToAdd("item")}>소모품</button>}
                  </div>
                  <div className="ed-mini-picker-grid">
                    {rewardTypeToAdd === "card" && modeCatalog.cards.map((card) => (
                      <button key={card.kind} type="button" className="ed-mini-pick" onClick={() => addReward({ type: "card", kind: card.kind })}>
                        <CardArt kind={card.kind} name={card.name} />
                        <span>{card.name}</span>
                      </button>
                    ))}
                    {rewardTypeToAdd === "relic" && modeCatalog.relics.map((relic) => (
                      <button key={relic.kind} type="button" className="ed-mini-pick" onClick={() => addReward({ type: "relic", relic: relic.kind })}>
                        <RelicIcon id={relic.kind} name={relic.name} />
                        <span>{relic.name}</span>
                      </button>
                    ))}
                    {rewardTypeToAdd === "item" && modeCatalog.items.map((item) => (
                      <button key={item.id} type="button" className="ed-mini-pick" onClick={() => addReward({ type: "item", id: item.id, quantity: 1 })}>
                        <ItemIcon image={item.image} />
                        <span>{item.name}</span>
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            )}
          </div>

          <details className="ed-subsection">
            <summary>특수 전투 규칙</summary>
            <div className="ed-rule-options">
              <div>
                <span>규칙 기준 층</span>
                <div className="ed-chip-tabs">
                  <button type="button" className={battleSpec.rules_floor === null ? "is-active" : ""} onClick={() => onChangeSpec({ ...battleSpec, rules_floor: null })}>현재 층 따름</button>
                  {Array.from({ length: maxFloors }, (_, i) => i + 1).map((f) => (
                    <button key={f} type="button" className={battleSpec.rules_floor === f ? "is-active" : ""} onClick={() => onChangeSpec({ ...battleSpec, rules_floor: f })}>{f}층 규칙</button>
                  ))}
                </div>
              </div>
              <div>
                <span>아비터 규칙</span>
                <div className="ed-chip-tabs">
                  <button type="button" className={battleSpec.arbiter === null ? "is-active" : ""} onClick={() => onChangeSpec({ ...battleSpec, arbiter: null })}>기본</button>
                  <button type="button" className={battleSpec.arbiter === true ? "is-active" : ""} onClick={() => onChangeSpec({ ...battleSpec, arbiter: true })}>강제 적용</button>
                  <button type="button" className={battleSpec.arbiter === false ? "is-active" : ""} onClick={() => onChangeSpec({ ...battleSpec, arbiter: false })}>끄기</button>
                </div>
              </div>
            </div>
          </details>
        </div>
      )}

      {node.kind === "event" && (
        <div className="ed-drawer-section">
          <h4>발생 이벤트</h4>
          <div className="ed-encounter-list">
            <button
              type="button"
              className={`ed-encounter-card${node.spec === null ? " is-selected" : ""}`}
              onClick={() => onChangeSpec(null)}
            >
              <strong>무작위 이벤트</strong>
              <small>부대에 등록된 이벤트 중 하나가 무작위로 등장합니다.</small>
            </button>
            {modeCatalog.events.map((ev) => {
              const selected = node.spec?.type === "event" && node.spec.kind === ev.id;
              return (
                <button
                  key={ev.id}
                  type="button"
                  className={`ed-encounter-card${selected ? " is-selected" : ""}`}
                  onClick={() => onChangeSpec({ type: "event", kind: ev.id as EventKind })}
                >
                  <strong>{ev.name}</strong>
                  <small>{ev.description}</small>
                </button>
              );
            })}
          </div>
        </div>
      )}

      {node.kind === "shop" && (
        <div className="ed-drawer-section">
          <div className="ed-resource-head">
            <h4>상점 진열 상품</h4>
            <button
              type="button"
              className={`ed-toggle-pill${node.spec?.type === "shop" ? " is-on" : ""}`}
              onClick={() => onChangeSpec(node.spec?.type === "shop" ? null : { type: "shop", offers: [] })}
            >
              {node.spec?.type === "shop" ? "상품 직접 진열" : "기본 상점"}
            </button>
          </div>
          {node.spec?.type === "shop" && (
            <div className="ed-custom-offers">
              {shopOffers.length === 0 && <p className="ed-empty-note">아래에서 상점에 진열할 상품을 추가하세요.</p>}
              {shopOffers.map((offer, index) => (
                <div key={index} className="ed-offer-row">
                  <div className="ed-offer-label">
                    {offer.product.type === "card" && (
                      <><CardArt kind={offer.product.kind} name={cardMap.get(offer.product.kind)?.name ?? offer.product.kind} /><span>{cardMap.get(offer.product.kind)?.name ?? offer.product.kind}</span></>
                    )}
                    {offer.product.type === "relic" && (
                      <><RelicIcon id={offer.product.relic} name={relicMap.get(offer.product.relic)?.name ?? offer.product.relic} /><span>{relicMap.get(offer.product.relic)?.name ?? offer.product.relic}</span></>
                    )}
                    {offer.product.type === "item" && (
                      <><ItemIcon image={itemMap.get(offer.product.id)?.image ?? ""} /><span>{itemMap.get(offer.product.id)?.name ?? offer.product.id} ×{offer.product.quantity}</span></>
                    )}
                    {offer.product.type === "upgrade" && (
                      <><PieceImage pieceKey={pieceMap.get(offer.product.target)?.key ?? "pawn"} owner={0} /><span>강화: {pieceMap.get(offer.product.target)?.name ?? "기물"}</span></>
                    )}
                  </div>
                  <div className="ed-stepper" title="판매 가격(금화)">
                    <button type="button" onClick={() => {
                      const next = [...shopOffers];
                      next[index] = { ...offer, price: Math.max(0, offer.price - 10) };
                      onChangeSpec({ type: "shop", offers: next });
                    }}>−</button>
                    <span>🪙{offer.price}</span>
                    <button type="button" onClick={() => {
                      const next = [...shopOffers];
                      next[index] = { ...offer, price: offer.price + 10 };
                      onChangeSpec({ type: "shop", offers: next });
                    }}>+</button>
                  </div>
                  <button
                    type="button"
                    className="ed-btn-ghost"
                    aria-label="상품 제거"
                    onClick={() => onChangeSpec({ type: "shop", offers: shopOffers.filter((_, i) => i !== index) })}
                  >
                    ×
                  </button>
                </div>
              ))}

              <div className="ed-add-offer-bar">
                <div className="ed-chip-tabs">
                  {modeCatalog.cards.length > 0 && <button type="button" className={shopTypeToAdd === "card" ? "is-active" : ""} onClick={() => setShopTypeToAdd("card")}>카드</button>}
                  {modeCatalog.relics.length > 0 && <button type="button" className={shopTypeToAdd === "relic" ? "is-active" : ""} onClick={() => setShopTypeToAdd("relic")}>유물</button>}
                  {modeCatalog.items.length > 0 && <button type="button" className={shopTypeToAdd === "item" ? "is-active" : ""} onClick={() => setShopTypeToAdd("item")}>소모품</button>}
                  {roster.length > 0 && <button type="button" className={shopTypeToAdd === "upgrade" ? "is-active" : ""} onClick={() => setShopTypeToAdd("upgrade")}>기물 강화</button>}
                </div>
                <div className="ed-mini-picker-grid">
                  {shopTypeToAdd === "card" && modeCatalog.cards.map((card) => (
                    <button key={card.kind} type="button" className="ed-mini-pick" onClick={() => addShopOffer({ type: "card", kind: card.kind })}>
                      <CardArt kind={card.kind} name={card.name} /><span>{card.name}</span>
                    </button>
                  ))}
                  {shopTypeToAdd === "relic" && modeCatalog.relics.map((relic) => (
                    <button key={relic.kind} type="button" className="ed-mini-pick" onClick={() => addShopOffer({ type: "relic", relic: relic.kind })}>
                      <RelicIcon id={relic.kind} name={relic.name} /><span>{relic.name}</span>
                    </button>
                  ))}
                  {shopTypeToAdd === "item" && modeCatalog.items.map((item) => (
                    <button key={item.id} type="button" className="ed-mini-pick" onClick={() => addShopOffer({ type: "item", id: item.id, quantity: 1 })}>
                      <ItemIcon image={item.image} /><span>{item.name}</span>
                    </button>
                  ))}
                  {shopTypeToAdd === "upgrade" && roster.slice(0, 1).flatMap((unit) =>
                    pieceCatalog.filter((entry) => !entry.monster_only).map((target) => (
                      <button
                        key={`${unit.id}-${target.kind}`}
                        type="button"
                        className="ed-mini-pick"
                        onClick={() => addShopOffer({ type: "upgrade", id: unit.id, target: target.kind })}
                      >
                        <PieceImage pieceKey={target.key} owner={0} name={target.name} />
                        <span>{pieceMap.get(unit.kind)?.name ?? "기물"}→{target.name}</span>
                      </button>
                    )),
                  )}
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {node.kind === "treasure" && (
        <div className="ed-drawer-section">
          <h4>보물 유물</h4>
          {modeCatalog.relics.length === 0 ? (
            <p className="ed-empty-note">이 부대에는 유물 보상이 없어 빈 상자가 열립니다.</p>
          ) : (
            <div className="ed-encounter-list">
              <button
                type="button"
                className={`ed-encounter-card${node.spec === null ? " is-selected" : ""}`}
                onClick={() => onChangeSpec(null)}
              >
                <strong>무작위 유물</strong>
                <small>아직 얻지 않은 유물 중 하나가 등장합니다.</small>
              </button>
              {modeCatalog.relics.map((relic) => {
                const selected = node.spec?.type === "treasure" && node.spec.relic === relic.kind;
                return (
                  <button
                    key={relic.kind}
                    type="button"
                    className={`ed-encounter-card ed-treasure-option${selected ? " is-selected" : ""}`}
                    onClick={() => onChangeSpec({ type: "treasure", relic: relic.kind })}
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

      {node.kind === "rest" && (
        <div className="ed-drawer-section">
          <p className="ed-empty-note">휴식 지점에서는 기물 강화, 전사 기물 부활, 고해 등의 휴식 행동을 진행합니다.</p>
        </div>
      )}

      <div className="ed-drawer-footer">
        <button type="button" className="ed-action-chip is-danger" onClick={onDeleteNode}>
          이 지점 삭제
        </button>
      </div>
    </aside>
  );
}
