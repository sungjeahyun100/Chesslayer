import { useCallback, useMemo, useState, type RefObject } from "react";
import type { CompendiumPiece } from "../Compendium";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type {
  ClearRewardCandidateView,
  Command,
  ExpeditionSettlementResult,
  ExpeditionSummary,
  ProfileSnapshot,
  Snapshot,
} from "../types";
import { LocationPanel } from "../LocationPanel";
import { PieceImage } from "../PieceImage";
import { RelicIcon } from "../ContentArt";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import { randomAbilityCategoryLabels } from "../components/pieceInfo";
import { buildSyntheticInspectPiece } from "../expedition/expeditionView";
import { expeditionLabel } from "../progress";
import { rarityNames } from "../rarity";

export function OutcomeScreen({
  state,
  send,
  summary = null,
  settlement = null,
  profileSnapshot = null,
  profileError = "",
  compendiumPieces = [],
  encounterStatuses = [],
  onClaimClearReward,
  onClearProfileError,
  returnLabel = "메인 허브로 돌아가기 →",
  onRestart,
  outcomeRef,
}: {
  state: Snapshot;
  send: (command: Command) => void;
  summary?: ExpeditionSummary | null;
  settlement?: ExpeditionSettlementResult | null;
  profileSnapshot?: ProfileSnapshot | null;
  profileError?: string;
  compendiumPieces?: CompendiumPiece[];
  encounterStatuses?: StatusCatalogEntry[];
  onClaimClearReward?: (expeditionId: string, sourcePieceId: number) => Promise<boolean>;
  onClearProfileError?: () => void;
  returnLabel?: string;
  onRestart: () => void;
  outcomeRef: RefObject<HTMLElement | null>;
}) {
  const [claimingPieceId, setClaimingPieceId] = useState<number | null>(null);
  const [inspecting, setInspecting] = useState<{
    candidate: ClearRewardCandidateView;
    sourceRect: DOMRect | null;
  } | null>(null);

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

  const compendiumByKind = useMemo(() => {
    const map = new Map<number, CompendiumPiece>();
    for (const entry of compendiumPieces) {
      map.set(entry.kind, entry);
    }
    return map;
  }, [compendiumPieces]);

  const pendingClearReward =
    isVictory &&
    summary?.is_product_run &&
    profileSnapshot?.pending_clear_reward?.expedition_id === summary.expedition_id
      ? profileSnapshot.pending_clear_reward
      : null;

  const profileClaimedPieces = useMemo(() => {
    if (!summary) return [];
    return (profileSnapshot?.inventory ?? [])
      .filter(
        (piece) =>
          piece.source?.type === "dungeon_clear" &&
          piece.source.expedition_id === summary.expedition_id,
      )
      .map((piece) => ({ id: piece.id, key: piece.key, name: piece.name }));
  }, [profileSnapshot?.inventory, summary]);

  const permanentPieces =
    (settlement?.permanentPieces.length ?? 0) > 0
      ? settlement!.permanentPieces
      : profileClaimedPieces;
  const joinContractsAdded = settlement?.joinContractsAdded ?? 0;
  const positionSwapsAdded = settlement?.positionSwapsAdded ?? 0;
  const hasCurrencies = joinContractsAdded > 0 || positionSwapsAdded > 0;
  const recruitedCount = summary?.recruited_pieces.length ?? 0;

  const inspectedPiece = useMemo(() => {
    if (!inspecting) return null;
    const spec = compendiumByKind.get(inspecting.candidate.kind);
    return buildSyntheticInspectPiece({
      id: inspecting.candidate.source_piece_id,
      kind: inspecting.candidate.kind,
      key: inspecting.candidate.key,
      name: inspecting.candidate.name,
      description: spec?.description ?? "",
      square: "보상 후보",
      spec,
      randomAbilities: inspecting.candidate.random_abilities,
      combatPreview: inspecting.candidate.combat_preview,
    });
  }, [compendiumByKind, inspecting]);

  const closeInspection = useCallback(() => setInspecting(null), []);
  const getSourceRect = useCallback(() => inspecting?.sourceRect ?? null, [inspecting]);

  async function handleClaimCandidate(candidate: ClearRewardCandidateView) {
    if (!pendingClearReward || pendingClearReward.claimed || claimingPieceId !== null || !onClaimClearReward) {
      return;
    }
    setClaimingPieceId(candidate.source_piece_id);
    try {
      await onClaimClearReward(pendingClearReward.expedition_id, candidate.source_piece_id);
    } finally {
      setClaimingPieceId(null);
    }
  }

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
          {state.node_reward?.status && (
            <p className="relic-status" role="status">{state.node_reward.status}</p>
          )}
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
            {isVictory && pendingClearReward?.ascension_unlocked != null && (
              <span className="outcome-badge is-victory" role="status">
                승천 {pendingClearReward.ascension_unlocked}단계 해금!
              </span>
            )}
            <span className="eyebrow">
              {`EXPEDITION ${isVictory ? "COMPLETE" : "ENDED"}`}
            </span>
          </div>
          <h2>
            {isVictory
              ? isChronicle
                ? "크로니클 완수"
                : `${dungeonTitle} 정복 완료`
              : state.ascension > 0 && !state.can_retry_battle
                ? (state.log.at(-1) ?? "원정이 종료되었습니다.")
                : state.relics.some((r) => r.id === "omnipotence")
                ? "적 로얄이 결승선에 도착했습니다."
                : "왕이 쓰러졌습니다."}
          </h2>
          <p className="outcome-lead">
            {isVictory
              ? isChronicle
                ? `모든 던전(${state.expedition.dungeons.map((d) => d.name).join(" → ")})을 돌파하고 크로니클을 완수했습니다.`
                : `${state.encounter} 보스를 쓰러뜨리고 ${dungeonTitle} 원정을 완수했습니다.`
              : state.can_retry_battle
                ? "이 전투의 첫 턴부터 다시 시작할 수 있습니다."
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

          {isVictory && summary?.is_product_run && (
            <section className="clear-reward-section" aria-label="던전 클리어 보상">
              <div className="clear-reward-header">
                <div>
                  <h3>던전 클리어 보상 · 영구 기물 획득</h3>
                  <p className="clear-reward-lead">
                    {pendingClearReward?.claimed
                      ? "이 원정의 던전 클리어 보상을 이미 수령했습니다. 동일한 원정에서는 다시 받을 수 없습니다."
                      : "생존한 기물 중 최대 3기가 후보로 선정됩니다. 1기를 선택해 영구 인벤토리로 데려갈 수 있습니다."}
                  </p>
                </div>
                {pendingClearReward?.claimed && (
                  <span className="clear-reward-status">수령 완료</span>
                )}
              </div>

              {profileError && (
                <div className="error" role="alert">
                  {profileError}
                  {onClearProfileError && (
                    <button type="button" className="text-button" onClick={onClearProfileError}>
                      닫기
                    </button>
                  )}
                </div>
              )}

              {!pendingClearReward ? (
                <p className="outcome-reward-empty">생존 기물 보상 후보를 준비하는 중입니다...</p>
              ) : pendingClearReward.candidates.length === 0 ? (
                <p className="outcome-reward-empty">
                  보상 후보로 선정할 수 있는 생존 기물이 없습니다.
                </p>
              ) : (
                <div className="clear-reward-grid">
                  {pendingClearReward.candidates.map((candidate) => {
                    const spec = compendiumByKind.get(candidate.kind);
                    const movementText =
                      spec?.presentation?.quick_movement ?? spec?.movement ?? "행마 정보를 확인하세요.";
                    const activeAbilities = (spec?.abilities ?? []).map((ab) =>
                      (ab.cooldown ?? 0) > 0 ? `${ab.name} (쿨타임 ${ab.cooldown}턴)` : ab.name,
                    );
                    const passiveAbilities = (spec?.presentation?.passive_abilities ?? []).map(
                      (ab) => ab.name,
                    );
                    const uniqueAbilities = [...activeAbilities, ...passiveAbilities];
                    const isClaimingThis = claimingPieceId === candidate.source_piece_id;

                    return (
                      <article
                        key={candidate.source_piece_id}
                        className={`clear-reward-card${pendingClearReward.claimed ? " is-claimed" : ""}`}
                      >
                        <div className="clear-reward-card-head">
                          <div className="clear-reward-piece-art">
                            <PieceImage pieceKey={candidate.key} owner={0} name={candidate.name} />
                          </div>
                          <div>
                            <h4>{candidate.name}</h4>
                            <span className="clear-reward-score">기물 점수 {candidate.score}점</span>
                          </div>
                        </div>

                        <dl className="clear-reward-details">
                          <div>
                            <dt>행마법</dt>
                            <dd>{movementText}</dd>
                          </div>
                          <div>
                            <dt>고유 특수능력</dt>
                            <dd>
                              {uniqueAbilities.length > 0 ? uniqueAbilities.join(" · ") : "없음"}
                            </dd>
                          </div>
                          <div>
                            <dt>개체별 랜덤 특수능력</dt>
                            <dd>
                              {candidate.random_abilities.length > 0 ? (
                                <ul className="clear-reward-random-list">
                                  {candidate.random_abilities.map((ab) => (
                                    <li key={ab.id}>
                                      <strong>
                                        {ab.icon} {ab.name}
                                      </strong>
                                      <span>{randomAbilityCategoryLabels[ab.category]} · {ab.description}</span>
                                    </li>
                                  ))}
                                </ul>
                              ) : (
                                "없음"
                              )}
                            </dd>
                          </div>
                        </dl>

                        <div className="clear-reward-actions">
                          <button
                            type="button"
                            className="secondary"
                            onClick={(event) => {
                              const card = event.currentTarget.closest(".clear-reward-card");
                              const rect =
                                card?.querySelector<HTMLElement>(".piece-image")?.getBoundingClientRect() ??
                                null;
                              setInspecting({ candidate, sourceRect: rect });
                            }}
                          >
                            상세 정보
                          </button>
                          <button
                            type="button"
                            className="primary"
                            disabled={pendingClearReward.claimed || claimingPieceId !== null}
                            onClick={() => handleClaimCandidate(candidate)}
                          >
                            {pendingClearReward.claimed
                              ? "선택 완료"
                              : isClaimingThis
                                ? "등록 중..."
                                : "이 기물 획득"}
                          </button>
                        </div>
                      </article>
                    );
                  })}
                </div>
              )}
            </section>
          )}

          <div className="outcome-actions">
            {state.phase === "defeat" && state.can_retry_battle && (
              <button type="button" className="primary large" onClick={() => send({ type: "retry_battle" })}>
                이 전투 다시하기
              </button>
            )}
            <button type="button" className={state.can_retry_battle ? "text-button" : "primary large"} onClick={onRestart}>
              {returnLabel}
            </button>
          </div>
        </div>
      )}
      {inspectedPiece && (
        <PieceInspectionScreen
          key={`clear-reward-${inspectedPiece.id}`}
          piece={inspectedPiece}
          sourceRect={inspecting?.sourceRect ?? null}
          getSourceRect={getSourceRect}
          compendiumPieces={compendiumPieces}
          encounterStatuses={encounterStatuses}
          onClosed={closeInspection}
        />
      )}
    </section>
  );
}
