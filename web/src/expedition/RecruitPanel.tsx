import { useState, type DragEvent } from "react";
import type { CompendiumPiece } from "../Compendium";
import { cellSquareName } from "../board/boardCoords";
import { ManaIcon } from "../components/ManaIcon";
import { PieceImage } from "../PieceImage";
import type { Command, Reward, RewardOffer, Snapshot } from "../types";
import { getRecruitPlacements, type RecruitPlacement } from "./expeditionView";

const RECRUIT_CELLS = Array.from({ length: 16 }, (_, index) => 48 + index);

export type RecruitOffer = RewardOffer & { reward: Extract<Reward, { type: "recruit" }> };

export function isRecruitOffer(offer: RewardOffer): offer is RecruitOffer {
  return offer.reward.type === "recruit";
}

function candidateTooltip(offer: RecruitOffer, spec?: CompendiumPiece): string {
  const lines = [offer.reward.name];
  if (spec?.starting_stats) {
    lines.push(`체력 ${spec.starting_stats[0]} · 공격력 ${spec.starting_stats[1]}`);
  }
  if (spec?.move_mana_cost != null) {
    lines.push(`영입 시 행마 마나 ${spec.move_mana_cost}`);
  }
  const movement = spec?.presentation?.quick_movement ?? spec?.presentation?.movement_archetype;
  if (movement) lines.push(`행마: ${movement}`);
  const abilities = [
    ...(spec?.abilities ?? []).map((entry) => entry.name),
    ...(spec?.presentation?.passive_abilities ?? []).map((entry) => entry.name),
  ];
  if (abilities.length > 0) lines.push(`능력: ${abilities.join(", ")}`);
  lines.push(offer.reward.description);
  return lines.join("\n");
}

export function RecruitPanel({ state, send, offers, compendiumPieces = [] }: {
  state: Snapshot;
  send: (command: Command) => void;
  offers: RecruitOffer[];
  compendiumPieces?: CompendiumPiece[];
}) {
  const [offerId, setOfferId] = useState<number>();
  const [cell, setCell] = useState<number>();
  const [draggingOfferId, setDraggingOfferId] = useState<number | null>(null);
  const [dragOverCell, setDragOverCell] = useState<number | null>(null);
  const [passed, setPassed] = useState(false);

  const placements = getRecruitPlacements(state);
  const placementByCell = new Map<number, RecruitPlacement>(
    placements.map((placement) => [placement.cell, placement]),
  );
  const recruitClaimed = state.reward_recruit_claimed || offers.some((entry) => entry.claimed);
  const hasUnclaimed = !recruitClaimed && offers.some((entry) => !entry.claimed && entry.can_claim);
  const activeOffer = offers.find(
    (entry) => entry.id === offerId && entry.can_claim && !entry.claimed && !recruitClaimed,
  );
  const draggedOffer = draggingOfferId === null
    ? undefined
    : offers.find(
        (entry) => entry.id === draggingOfferId && entry.can_claim && !entry.claimed && !recruitClaimed,
      );
  const targetOffer = draggedOffer ?? activeOffer;
  const selectedPlacement = cell === undefined ? undefined : placementByCell.get(cell);
  const replaced = selectedPlacement?.replace_id != null
    ? state.rest_options.find((piece) => piece.id === selectedPlacement.replace_id)
    : undefined;
  const activeSpec = activeOffer
    ? compendiumPieces.find((piece) => piece.kind === activeOffer.reward.kind)
    : undefined;

  function commitRecruit(targetOfferId: number, placement: RecruitPlacement) {
    send({
      
        type: "recruit",
        offer_id: targetOfferId,
        cell: placement.cell,
        replace_id: placement.replace_id,
      
    });
    setOfferId(undefined);
    setCell(undefined);
    setDraggingOfferId(null);
    setDragOverCell(null);
  }

  function handleDragStart(event: DragEvent<HTMLButtonElement>, id: number) {
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", String(id));
    setDraggingOfferId(id);
    setCell(undefined);
  }

  function handleDragEnd() {
    setDraggingOfferId(null);
    setDragOverCell(null);
  }

  function handleSquareDragOver(event: DragEvent<HTMLButtonElement>, squareCell: number, placement?: RecruitPlacement) {
    if (!placement) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "move";
    if (dragOverCell !== squareCell) setDragOverCell(squareCell);
  }

  function handleSquareDrop(event: DragEvent<HTMLButtonElement>, placement?: RecruitPlacement) {
    event.preventDefault();
    setDragOverCell(null);
    if (!placement) return;
    const rawId = draggingOfferId ?? Number(event.dataTransfer.getData("text/plain"));
    const dropped = offers.find(
      (entry) => entry.id === rawId && entry.can_claim && !entry.claimed && !recruitClaimed,
    );
    setDraggingOfferId(null);
    if (!dropped) return;
    if (placement.replace_id === null) {
      commitRecruit(dropped.id, placement);
    } else {
      setOfferId(dropped.id);
      setCell(placement.cell);
    }
  }

  return (
    <section className="postbattle-choice expedition-recruit" aria-labelledby="expedition-recruit-title">
      <div className="expedition-recruit-heading">
        <div>
          <h3 id="expedition-recruit-title">포획 영입</h3>
          <p className="expedition-recruit-help">
            {recruitClaimed
              ? "전투당 1기 영입 완료 · 이번 전투의 포획 기물 영입을 마쳤습니다."
              : passed
                ? "포획 기물 영입을 건너뛰었습니다."
                : hasUnclaimed
                  ? "후보를 선택하거나 드래그하여 아군 1~2랭크 칸에 배치하세요."
                  : "이번 전투의 포획 기물 영입을 마쳤습니다."}
          </p>
        </div>
        {hasUnclaimed && (
          <button
            type="button"
            className="text-button expedition-recruit-pass"
            onClick={() => {
              setPassed((prev) => !prev);
              setOfferId(undefined);
              setCell(undefined);
              setDraggingOfferId(null);
            }}
          >
            {passed ? "영입 다시 보기" : "영입 패스"}
          </button>
        )}
      </div>

      {!passed && (
        <>
          <div className="postbattle-options expedition-recruit-candidates" role="group" aria-label="포획 기물">
            {offers.map((entry) => {
              const { id, reward, claimed, can_claim } = entry;
              const spec = compendiumPieces.find((piece) => piece.kind === entry.reward.kind);
              const selectable = !claimed && can_claim && !recruitClaimed;
              return (
                <button
                  key={id}
                  type="button"
                  className={`expedition-recruit-candidate ${draggingOfferId === id ? "is-dragging" : ""}`}
                  disabled={!selectable}
                  draggable={selectable}
                  aria-pressed={activeOffer?.id === id}
                  title={candidateTooltip(entry, spec)}
                  onClick={() => {
                    setOfferId((current) => (current === id ? undefined : id));
                    setCell(undefined);
                  }}
                  onDragStart={(event) => selectable && handleDragStart(event, id)}
                  onDragEnd={handleDragEnd}
                >
                  {reward.image && (
                    <PieceImage pieceKey={reward.image} name={reward.name} />
                  )}
                  <span className="expedition-recruit-candidate-name">{reward.name}</span>
                  {spec?.starting_stats && (
                    <small className="expedition-recruit-candidate-stats">
                      체력 {spec.starting_stats[0]} · 공격 {spec.starting_stats[1]}
                    </small>
                  )}
                  {claimed ? (
                    <small className="expedition-recruit-claimed">영입 완료</small>
                  ) : recruitClaimed ? (
                    <small className="expedition-recruit-claimed">전투당 1기 영입 완료</small>
                  ) : null}
                </button>
              );
            })}
          </div>

          {activeOffer && (
            <div className="expedition-recruit-detail" role="note">
              <strong>{activeOffer.reward.name}</strong>
              {activeSpec?.starting_stats && (
                <span>
                  체력 {activeSpec.starting_stats[0]} · 공격력 {activeSpec.starting_stats[1]}
                  {activeSpec.presentation?.quick_movement ? ` · ${activeSpec.presentation.quick_movement}` : ""}
                </span>
              )}
              {activeSpec?.move_mana_cost != null && (
                <span className="expedition-recruit-mana">
                  <ManaIcon />
                  영입 시 행마 마나 <strong>{activeSpec.move_mana_cost}</strong>
                </span>
              )}
              <p>{activeOffer.reward.description}</p>
            </div>
          )}

          {hasUnclaimed && (
            <div className="expedition-recruit-board-wrap">
              <div
                className="expedition-recruit-board"
                role="group"
                aria-label="아군 1~2랭크 영입 배치 보드"
              >
                {RECRUIT_CELLS.map((squareCell) => {
                  const placement = placementByCell.get(squareCell);
                  const square = cellSquareName(squareCell);
                  const nextPiece = state.next_battle_pieces.find((piece) => piece.cell === squareCell);
                  const resident = (placement?.replace_id != null
                    ? state.rest_options.find((piece) => piece.id === placement.replace_id)
                    : undefined)
                    ?? state.rest_options.find((piece) => piece.origin === squareCell);
                  const isRoyal = Boolean(nextPiece?.royal);
                  const slotKind = !placement
                    ? (isRoyal ? "royal" : "blocked")
                    : placement.replace_id === null
                      ? "empty"
                      : "replace";
                  const isLight = (squareCell + Math.floor(squareCell / 8)) % 2 === 0;
                  const canDropHere = Boolean(placement && targetOffer);
                  const isSelected = Boolean(activeOffer && cell === squareCell && placement);
                  const pieceKey = nextPiece?.image_key ?? nextPiece?.key ?? resident?.key;
                  const pieceName = nextPiece?.name ?? resident?.name;
                  const slotLabel = slotKind === "royal"
                    ? `${square} ${pieceName ?? "로얄"} · 로얄 교체 불가`
                    : slotKind === "blocked"
                      ? `${square} 배치 불가`
                      : slotKind === "replace"
                        ? `${square} ${pieceName ?? "아군 기물"} 교체`
                        : `${square} 빈 칸 영입`;

                  return (
                    <button
                      key={squareCell}
                      type="button"
                      className={`expedition-recruit-square ${isLight ? "light" : "dark"} is-${slotKind} ${dragOverCell === squareCell && canDropHere ? "is-drag-over" : ""}`}
                      data-cell={squareCell}
                      data-square={square}
                      data-slot-kind={slotKind}
                      disabled={!placement}
                      aria-pressed={isSelected}
                      aria-label={slotLabel}
                      title={slotLabel}
                      onClick={() => {
                        if (activeOffer && placement) setCell(squareCell);
                      }}
                      onDragOver={(event) => handleSquareDragOver(event, squareCell, placement)}
                      onDragLeave={() => {
                        if (dragOverCell === squareCell) setDragOverCell(null);
                      }}
                      onDrop={(event) => handleSquareDrop(event, placement)}
                    >
                      <span className="expedition-recruit-coord">{square}</span>
                      {pieceKey && (
                        <PieceImage
                          pieceKey={pieceKey}
                          owner={0}
                          name={pieceName}
                          className="expedition-recruit-piece"
                        />
                      )}
                      <small className="expedition-recruit-slot-tag">
                        {slotKind === "royal"
                          ? "★ 교체 불가"
                          : slotKind === "blocked"
                            ? "배치 불가"
                            : slotKind === "replace"
                              ? `${pieceName ?? "기물"}${resident?.dead ? "(전사)" : ""} 교체`
                              : "빈 칸"}
                      </small>
                    </button>
                  );
                })}
              </div>

              {activeOffer && selectedPlacement && (
                <div className={`expedition-recruit-confirm ${replaced ? "is-replace" : "is-empty"}`} role="status">
                  <p>
                    {replaced ? (
                      <>
                        <strong>{cellSquareName(selectedPlacement.cell)}</strong>의{" "}
                        <strong>{replaced.name}</strong>을(를){" "}
                        <strong>{activeOffer.reward.name}</strong>(으)로 교체합니다.
                      </>
                    ) : (
                      <>
                        <strong>{cellSquareName(selectedPlacement.cell)}</strong> 빈 칸에{" "}
                        <strong>{activeOffer.reward.name}</strong>을(를) 영입합니다.
                      </>
                    )}
                  </p>
                  <div className="expedition-recruit-confirm-actions">
                    <button
                      type="button"
                      className="primary"
                      onClick={() => commitRecruit(activeOffer.id, selectedPlacement)}
                    >
                      {replaced ? `${replaced.name} 교체 확정` : "영입 확정"}
                    </button>
                    <button
                      type="button"
                      className="text-button"
                      onClick={() => setCell(undefined)}
                    >
                      취소
                    </button>
                  </div>
                </div>
              )}
            </div>
          )}
        </>
      )}
    </section>
  );
}
