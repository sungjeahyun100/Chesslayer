import { useEffect, useState } from "react";
import type { CompendiumPiece } from "../Compendium";
import { PieceImage } from "../PieceImage";
import { cellSquareName } from "../board/boardCoords";
import type { Command, Snapshot } from "../types";
import { HeroGrowthPanel } from "./HeroGrowthPanel";
import type { HeroRecruitPlacement, HeroRestHubView } from "./heroView";

const HOME_CELLS = Array.from({ length: 16 }, (_, index) => 48 + index);

export function HeroRestScreen({ state, hub, send, compendiumPieces = [] }: {
  state: Snapshot;
  hub: HeroRestHubView;
  send: (command: Command) => boolean;
  compendiumPieces?: CompendiumPiece[];
}) {
  const [view, setView] = useState<"hub" | "enhance">("hub");
  const [selectedOfferIndex, setSelectedOfferIndex] = useState<number | null>(null);
  const [selectedRecruitCell, setSelectedRecruitCell] = useState<number | null>(null);
  const [selectedGhostId, setSelectedGhostId] = useState<number | null>(null);

  useEffect(() => {
    if (hub.recruit_done) {
      setSelectedOfferIndex(null);
      setSelectedRecruitCell(null);
    }
  }, [hub.recruit_done]);

  useEffect(() => {
    if (selectedGhostId !== null && !state.rest_options.some((piece) => piece.id === selectedGhostId && piece.dead)) {
      setSelectedGhostId(null);
    }
  }, [selectedGhostId, state.rest_options]);

  if (view === "enhance") {
    return (
      <HeroGrowthPanel
        state={state}
        send={send}
        compendiumPieces={compendiumPieces}
        onBackToHub={() => setView("hub")}
      />
    );
  }

  const placementByCell = new Map<number, HeroRecruitPlacement>(
    hub.recruit_placements.map((placement) => [placement.cell, placement]),
  );
  const reviveCostById = new Map(
    hub.revive_costs.map((entry) => [entry.piece_id, entry]),
  );
  const selectedOffer = !hub.recruit_done && selectedOfferIndex !== null
    ? hub.recruit_offers.find((offer) => offer.index === selectedOfferIndex)
    : undefined;
  const selectedPlacement = selectedRecruitCell !== null
    ? placementByCell.get(selectedRecruitCell)
    : undefined;
  const replacedPiece = selectedPlacement?.replace_id != null
    ? state.rest_options.find((piece) => piece.id === selectedPlacement.replace_id)
    : undefined;
  const selectedGhost = selectedGhostId !== null
    ? state.rest_options.find((piece) => piece.id === selectedGhostId && piece.dead)
    : undefined;
  const selectedGhostCost = selectedGhost ? reviveCostById.get(selectedGhost.id) : undefined;
  const stonesTotal = hub.enhancement_stones_total;

  function chooseStarterOffer(index: number) {
    if (hub.recruit_done) return;
    setSelectedGhostId(null);
    if (selectedOfferIndex === index) {
      setSelectedOfferIndex(null);
      setSelectedRecruitCell(null);
      return;
    }
    setSelectedOfferIndex(index);
    const firstEmpty = hub.recruit_placements.find((placement) => placement.replace_id === null);
    setSelectedRecruitCell(firstEmpty?.cell ?? null);
  }

  function confirmRecruit() {
    if (!selectedOffer || !selectedPlacement) return;
    if (send({
      type: "mode",
      game_mode: state.game_mode,
      command: {
        type: "rest_recruit",
        offer_index: selectedOffer.index,
        cell: selectedPlacement.cell,
        replace_id: selectedPlacement.replace_id,
      },
    })) {
      setSelectedOfferIndex(null);
      setSelectedRecruitCell(null);
    }
  }

  return (
    <section className="hero-rest-hub" aria-label="영웅 부대 휴식 공간">
      <div className="hero-rest-header">
        <div>
          <span className="section-label">작은 쉼터 · 영웅 부대</span>
          <h2>휴식 공간 · 정비소</h2>
          <p className="hero-rest-subtitle">
            시작 기물 영입, 사망 기물 부활, 기물 강화를 자유로운 순서로 진행한 뒤 다음 노드로 이동하세요.
          </p>
        </div>
        <div className="hero-rest-header-actions">
          <span className="hero-rest-gold" aria-label={`보유 금화 ${state.gold}G`}>
            🪙 {state.gold}G
          </span>
          <button
            type="button"
            className="hero-rest-enhance-btn"
            disabled={stonesTotal === 0}
            onClick={() => {
              setSelectedOfferIndex(null);
              setSelectedRecruitCell(null);
              setSelectedGhostId(null);
              setView("enhance");
            }}
          >
            기물 강화 (보유 {stonesTotal})
          </button>
          <button
            type="button"
            className="primary"
            onClick={() => send({ type: "rest_skip" })}
          >
            휴식 종료 / 다음 노드로
          </button>
        </div>
      </div>

      <section className="hero-rest-card" aria-labelledby="hero-rest-roster-title">
        <div className="hero-rest-section-head">
          <div>
            <h3 id="hero-rest-roster-title">부대 배치 · 사망 기물 부활</h3>
            <p className="hero-rest-help">
              {selectedOffer
                ? `${selectedOffer.name}을(를) 배치할 빈 칸이나 교체할 비로얄 기물 슬롯을 선택하세요.`
                : "흐릿하게 표시된 사망 기물 슬롯을 클릭하면 부활하거나 자리를 비울 수 있습니다."}
            </p>
          </div>
          {!hub.has_free_slot && <span className="rest-budget">부대 슬롯 가득 참</span>}
        </div>

        <div className="hero-rest-board" role="group" aria-label="아군 부대 배치 슬롯">
          {HOME_CELLS.map((squareCell) => {
            const square = cellSquareName(squareCell);
            const placement = placementByCell.get(squareCell);
            const nextPiece = state.next_battle_pieces.find((piece) => piece.cell === squareCell);
            const resident = (placement?.replace_id != null
              ? state.rest_options.find((piece) => piece.id === placement.replace_id)
              : undefined)
              ?? state.rest_options.find((piece) => piece.origin === squareCell);
            const isRoyal = Boolean(nextPiece?.royal)
              || Boolean(resident && !resident.dead && !placement);
            const isDead = Boolean(resident?.dead);
            const isEmpty = !resident && !nextPiece;
            const isLight = (squareCell + Math.floor(squareCell / 8)) % 2 === 0;
            const pieceKey = nextPiece?.image_key ?? nextPiece?.key ?? resident?.key;
            const pieceName = nextPiece?.name ?? resident?.name;
            const reviveInfo = resident && isDead ? reviveCostById.get(resident.id) : undefined;

            const inRecruitMode = Boolean(selectedOffer);
            const canSelectForRecruit = inRecruitMode && Boolean(placement);
            const canSelectForGhost = !inRecruitMode && isDead && Boolean(resident);
            const isSelected = inRecruitMode
              ? selectedRecruitCell === squareCell
              : Boolean(resident && selectedGhostId === resident.id);

            const slotClass = [
              "hero-rest-slot",
              isLight ? "light" : "dark",
              isDead ? "is-dead" : isEmpty ? "is-empty" : isRoyal ? "is-royal" : "is-alive",
              isSelected ? "is-selected" : "",
              inRecruitMode && !placement ? "is-blocked" : "",
            ].filter(Boolean).join(" ");

            const label = isDead && resident
              ? `${square} ${resident.name} · 전사${reviveInfo ? ` (부활 ${reviveInfo.revive_cost}G)` : ""}`
              : resident
                ? `${square} ${pieceName ?? resident.name}${isRoyal ? " · 로얄" : ""}`
                : `${square} 빈 자리`;

            return (
              <button
                key={squareCell}
                type="button"
                className={slotClass}
                data-cell={squareCell}
                data-square={square}
                data-piece-id={resident?.id}
                data-dead={isDead ? "true" : undefined}
                disabled={inRecruitMode ? !canSelectForRecruit : !canSelectForGhost}
                aria-pressed={isSelected}
                aria-label={label}
                onClick={() => {
                  if (inRecruitMode) {
                    if (placement) setSelectedRecruitCell(squareCell);
                  } else if (canSelectForGhost && resident) {
                    setSelectedGhostId((current) => (current === resident.id ? null : resident.id));
                  }
                }}
              >
                <span className="hero-recruit-coord">{square}</span>
                {pieceKey ? (
                  <PieceImage
                    pieceKey={pieceKey}
                    owner={0}
                    name={pieceName}
                    className="hero-rest-slot-piece"
                  />
                ) : (
                  <span className="hero-rest-slot-empty-mark" aria-hidden="true">+</span>
                )}
                <small className="hero-rest-slot-tag">
                  {isDead && resident
                    ? `${resident.name} · 전사`
                    : resident
                      ? `${isRoyal ? "★ " : ""}${pieceName ?? resident.name}`
                      : "빈 자리"}
                </small>
              </button>
            );
          })}
        </div>

        {selectedGhost && !selectedOffer && (
          <div className="hero-rest-ghost-actions" role="region" aria-label="사망 기물 관리">
            <div className="hero-rest-ghost-info">
              <div className="hero-rest-ghost-portrait">
                <PieceImage pieceKey={selectedGhost.key} name={selectedGhost.name} />
              </div>
              <div>
                <strong>{selectedGhost.name} · {selectedGhost.square} (전사)</strong>
                <p>
                  {selectedGhost.upgrades.length > 0
                    ? `강화 ${selectedGhost.upgrades.length}단계 유지 · `
                    : ""}
                  {selectedGhostCost
                    ? `상점가 ${selectedGhostCost.shop_price}G · 부활 비용 ${selectedGhostCost.revive_cost}G (35%)`
                    : "부활 비용 정보 없음"}
                </p>
                {selectedGhostCost && state.gold < selectedGhostCost.revive_cost && (
                  <p className="hero-rest-warning">
                    금화가 부족합니다. 필요 금액: {selectedGhostCost.revive_cost}G (보유 {state.gold}G)
                  </p>
                )}
                {!selectedGhost.can_revive && (
                  <p className="hero-rest-warning">
                    초기 위치가 다른 기물로 점유되어 부활할 수 없습니다. 자리를 비워 공간을 정리하세요.
                  </p>
                )}
              </div>
            </div>
            <div className="hero-rest-ghost-buttons">
              <button
                type="button"
                className="primary"
                disabled={
                  !selectedGhost.can_revive
                  || !selectedGhostCost
                  || state.gold < selectedGhostCost.revive_cost
                }
                onClick={() => send({ type: "rest_revive", id: selectedGhost.id })}
              >
                {selectedGhostCost
                  ? state.gold < selectedGhostCost.revive_cost
                    ? `부활 (${selectedGhostCost.revive_cost}G 필요 · 금화 부족)`
                    : `부활 (${selectedGhostCost.revive_cost}G)`
                  : "부활"}
              </button>
              <button
                type="button"
                onClick={() => send({
                  type: "mode",
                  game_mode: state.game_mode,
                  command: { type: "rest_clear_slot", piece_id: selectedGhost.id },
                })}
              >
                자리 비우기
              </button>
              <button
                type="button"
                className="text-button"
                onClick={() => setSelectedGhostId(null)}
              >
                닫기
              </button>
            </div>
          </div>
        )}
      </section>

      <section className="hero-rest-card" aria-labelledby="hero-rest-recruit-title">
        <div className="hero-rest-section-head">
          <div>
            <h3 id="hero-rest-recruit-title">시작 기물 영입</h3>
            <p className="hero-rest-help">
              {hub.recruit_done
                ? hub.recruit_skipped
                  ? `영입을 스킵하고 금화 ${hub.skip_gold}G를 획득했습니다.`
                  : "이번 휴식의 시작 기물 영입을 완료했습니다."
                : "제시된 시작 기물 3종 중 1기를 선택해 부대에 합류시킬 수 있습니다."}
            </p>
          </div>
          <span className={`rest-budget ${hub.recruit_done ? "is-done" : ""}`}>
            {hub.recruit_done ? (hub.recruit_skipped ? "스킵 완료" : "영입 완료") : "휴식당 1회"}
          </span>
        </div>

        <div className="hero-rest-recruit-grid" role="group" aria-label="시작 기물 영입 후보">
          {hub.recruit_offers.map((offer) => {
            const spec = compendiumPieces.find((piece) => piece.kind === offer.kind);
            const active = selectedOffer?.index === offer.index;
            return (
              <button
                key={offer.index}
                type="button"
                className={`hero-rest-recruit-card ${active ? "is-selected" : ""}`}
                disabled={hub.recruit_done}
                aria-pressed={active}
                onClick={() => chooseStarterOffer(offer.index)}
              >
                <PieceImage pieceKey={offer.key} name={offer.name} />
                <div className="hero-rest-recruit-copy">
                  <strong>{offer.name}</strong>
                  {spec?.starting_stats && (
                    <small>체력 {spec.starting_stats[0]} · 공격 {spec.starting_stats[1]}</small>
                  )}
                  <p>{offer.description}</p>
                </div>
              </button>
            );
          })}
        </div>

        {!hub.recruit_done && !hub.has_free_slot && (
          <div className="hero-rest-full-notice" role="note">
            <p>
              부대 슬롯이 가득 찼습니다. 위 부대 배치에서 기존/사망 기물과 교체하거나 영입을 스킵하고 소량의 금화를 받을 수 있습니다.
            </p>
            <button
              type="button"
              onClick={() => send({
                type: "mode",
                game_mode: state.game_mode,
                command: { type: "rest_skip_recruit" },
              })}
            >
              영입 스킵 (+{hub.skip_gold}G)
            </button>
          </div>
        )}

        {selectedOffer && selectedPlacement && (
          <div className={`hero-recruit-confirm ${replacedPiece ? "is-replace" : "is-empty"}`} role="status">
            <p>
              {replacedPiece ? (
                <>
                  <strong>{cellSquareName(selectedPlacement.cell)}</strong>의{" "}
                  <strong>{replacedPiece.name}{replacedPiece.dead ? "(전사)" : ""}</strong>을(를){" "}
                  <strong>{selectedOffer.name}</strong>(으)로 교체합니다.
                </>
              ) : (
                <>
                  <strong>{cellSquareName(selectedPlacement.cell)}</strong> 빈 칸에{" "}
                  <strong>{selectedOffer.name}</strong>을(를) 영입합니다.
                </>
              )}
            </p>
            <div className="hero-recruit-confirm-actions">
              <button type="button" className="primary" onClick={confirmRecruit}>
                {replacedPiece ? `${replacedPiece.name} 교체 확정` : "영입 확정"}
              </button>
              <button
                type="button"
                className="text-button"
                onClick={() => {
                  setSelectedOfferIndex(null);
                  setSelectedRecruitCell(null);
                }}
              >
                취소
              </button>
            </div>
          </div>
        )}

        {selectedOffer && !selectedPlacement && (
          <p className="hero-rest-help">
            위 부대 배치 그리드에서 {selectedOffer.name}과(와) 교체할 기물 슬롯을 클릭하세요.
          </p>
        )}
      </section>
    </section>
  );
}
