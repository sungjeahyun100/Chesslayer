import { useEffect, useMemo, useRef, useState } from "react";
import { PieceImage } from "../PieceImage";
import { randomAbilityCategoryLabels } from "../components/pieceInfo";
import type { OwnedPieceView, RandomAbilityView, RerollAbilityResult } from "../types";

const MAX_SACRIFICE_SLOTS = 3;
const MAX_ABILITY_SLOTS = 3;
const PENALTY_ABILITY_KEYS = new Set(["move_mana_plus_1", "move_mana_plus_2", "move_mana_plus_3"]);

function isPenaltyAbility(ability: RandomAbilityView): boolean {
  return PENALTY_ABILITY_KEYS.has(ability.key);
}

function AbilityComparisonList({
  abilities,
  label,
}: {
  abilities: RandomAbilityView[];
  label: string;
}) {
  return (
    <section className="sacrifice-compare-group" aria-label={label}>
      <h4>{label}</h4>
      {abilities.length === 0 ? (
        <p className="sacrifice-compare-empty">없음</p>
      ) : (
        <ul className="sacrifice-compare-list">
          {abilities.map((ability, index) => {
            const penalty = isPenaltyAbility(ability);
            return (
              <li
                key={`${ability.id}-${index}`}
                className={`sacrifice-compare-item ${penalty ? "is-penalty" : "is-benefit"}`}
              >
                <div className="sacrifice-compare-head">
                  <strong>
                    <span aria-hidden="true">{ability.icon}</span> {ability.name}
                  </strong>
                  <span className={`sacrifice-tone-tag ${penalty ? "is-penalty" : "is-benefit"}`}>
                    {penalty ? "페널티" : "이득"}
                  </span>
                </div>
                <span className="sacrifice-compare-desc">
                  {randomAbilityCategoryLabels[ability.category]} · {ability.description}
                </span>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}

export function SacrificeRoomScreen({
  inventory,
  onReroll,
  onInspectPiece,
}: {
  inventory: readonly OwnedPieceView[];
  onReroll: (
    targetPieceId: number,
    sacrificePieceIds: number[],
  ) => Promise<RerollAbilityResult | null>;
  onInspectPiece: (piece: OwnedPieceView, sourceRect: DOMRect | null) => void;
}) {
  const [step, setStep] = useState<"target" | "sacrifice">("target");
  const [targetId, setTargetId] = useState<number | null>(null);
  const [sacrificeIds, setSacrificeIds] = useState<number[]>([]);
  const [result, setResult] = useState<RerollAbilityResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [snapPhase, setSnapPhase] = useState<"idle" | "consumed" | "reveal">("idle");
  const busyRef = useRef(false);
  const dialogRef = useRef<HTMLDialogElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const triggerBtnRef = useRef<HTMLButtonElement>(null);
  const resultRef = useRef<HTMLElement>(null);
  const snapTimersRef = useRef<number[]>([]);

  const clearSnapTimers = () => {
    for (const id of snapTimersRef.current) {
      window.clearTimeout(id);
    }
    snapTimersRef.current = [];
  };

  useEffect(() => {
    return () => clearSnapTimers();
  }, []);

  const inventoryById = useMemo(() => {
    const map = new Map<number, OwnedPieceView>();
    for (const piece of inventory) {
      map.set(piece.id, piece);
    }
    return map;
  }, [inventory]);

  const target = targetId !== null ? inventoryById.get(targetId) ?? null : null;

  // Derive valid sacrifices safely when inventory changes
  const activeSacrificeIds = useMemo(
    () =>
      sacrificeIds.filter((id) => {
        if (id === target?.id) return false;
        const piece = inventoryById.get(id);
        return piece !== undefined && !piece.deployed;
      }),
    [inventoryById, sacrificeIds, target?.id],
  );

  const selectedSacrifices = useMemo(
    () =>
      activeSacrificeIds
        .map((id) => inventoryById.get(id))
        .filter((piece): piece is OwnedPieceView => piece !== undefined),
    [activeSacrificeIds, inventoryById],
  );

  const sacrificeCandidates = useMemo(
    () => inventory.filter((piece) => !piece.deployed && piece.id !== target?.id),
    [inventory, target?.id],
  );

  const sacrificeCount = selectedSacrifices.length;
  const currentAbilityCount = target?.random_abilities.length ?? 0;
  const isAbilityReduction =
    Boolean(target) && sacrificeCount > 0 && currentAbilityCount > sacrificeCount;
  const lostAbilityCount = isAbilityReduction ? currentAbilityCount - sacrificeCount : 0;

  const handleSelectTarget = (piece: OwnedPieceView) => {
    if (busy) return;
    setTargetId(piece.id);
    setSacrificeIds((prev) => prev.filter((id) => id !== piece.id));
    if (piece.id !== targetId) {
      setResult(null);
    }
    setStep("sacrifice");
  };

  const handleToggleSacrifice = (piece: OwnedPieceView) => {
    if (busy || !target || piece.id === target.id || piece.deployed) return;
    setSacrificeIds((prev) => {
      const cleaned = prev.filter((id) => {
        const entry = inventoryById.get(id);
        return entry !== undefined && !entry.deployed && id !== target.id;
      });
      if (cleaned.includes(piece.id)) {
        return cleaned.filter((id) => id !== piece.id);
      }
      if (cleaned.length >= MAX_SACRIFICE_SLOTS) {
        return cleaned;
      }
      return [...cleaned, piece.id];
    });
  };

  const handleRemoveSacrifice = (pieceId: number) => {
    if (busy) return;
    setSacrificeIds((prev) => prev.filter((id) => id !== pieceId));
  };

  const openConfirmDialog = () => {
    if (!target || sacrificeCount === 0 || busy) return;
    dialogRef.current?.showModal();
    cancelRef.current?.focus();
  };

  const closeConfirmDialog = () => {
    dialogRef.current?.close();
    triggerBtnRef.current?.focus();
  };

  async function confirmReroll() {
    if (!target || activeSacrificeIds.length === 0 || busyRef.current) return;
    busyRef.current = true;
    setBusy(true);
    try {
      const rerolled = await onReroll(target.id, activeSacrificeIds);
      if (rerolled) {
        clearSnapTimers();
        setSnapPhase("consumed");
        const t1 = window.setTimeout(() => {
          setSacrificeIds([]);
          setResult(rerolled);
          setSnapPhase("reveal");
          resultRef.current?.focus({ preventScroll: true });
          const t2 = window.setTimeout(() => {
            setSnapPhase("idle");
          }, 260);
          snapTimersRef.current.push(t2);
        }, 120);
        snapTimersRef.current.push(t1);
      }
    } finally {
      dialogRef.current?.close();
      busyRef.current = false;
      setBusy(false);
    }
  }

  return (
    <div
      className="sacrifice-altar-layout"
      data-sacrifice-step={step}
      aria-label="제물방 의식 제단"
    >
      {/* 좌측 — 인벤토리 선택 트레이 */}
      <section className="sacrifice-tray" aria-label="인벤토리 선택 트레이">
        <div className="sacrifice-step-tabs" role="tablist" aria-label="제물방 선택 단계">
          <button
            type="button"
            role="tab"
            aria-selected={step === "target"}
            className={`sacrifice-step-tab${step === "target" ? " is-active" : ""}`}
            onClick={() => setStep("target")}
          >
            1. 대상 기물 선택
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={step === "sacrifice"}
            disabled={!target}
            className={`sacrifice-step-tab${step === "sacrifice" ? " is-active" : ""}`}
            onClick={() => {
              if (target) setStep("sacrifice");
            }}
          >
            2. 제물 선택 ({sacrificeCount}/{MAX_SACRIFICE_SLOTS})
          </button>
        </div>

        <div className="sacrifice-tray-summary">
          {step === "target" ? (
            <span>능력을 바꿀 대상 기물 1기를 고르세요 (배치 중 기물 가능).</span>
          ) : (
            <span>
              {sacrificeCandidates.length > 0
                ? "미배치 제물 기물을 1~3기 고르세요. 선택한 수만큼 능력이 재추첨됩니다."
                : "제물로 바칠 다른 미배치 기물이 없습니다."}
            </span>
          )}
        </div>

        {inventory.length === 0 ? (
          <div className="sacrifice-tray-empty">
            <p>보유 중인 영구 기물이 없습니다.</p>
          </div>
        ) : (
          <div className="sacrifice-piece-grid" role="list" aria-label="보유 기물 목록">
            {inventory.map((piece) => {
              const isTarget = target?.id === piece.id;
              const sacrificeIndex = activeSacrificeIds.indexOf(piece.id);
              const isSelectedSacrifice = sacrificeIndex !== -1;
              const disabledReason =
                step === "sacrifice"
                  ? isTarget
                    ? "대상"
                    : piece.deployed
                      ? "배치 중"
                      : !isSelectedSacrifice && sacrificeCount >= MAX_SACRIFICE_SLOTS
                        ? "최대 3기"
                        : null
                  : null;
              const isDisabled = busy || disabledReason !== null;

              const tileClass = [
                "sacrifice-piece-tile",
                isTarget ? "is-target-selected" : "",
                isSelectedSacrifice ? "is-sacrifice-selected" : "",
                piece.deployed ? "is-deployed" : "",
                disabledReason ? "is-tile-disabled" : "",
              ]
                .filter(Boolean)
                .join(" ");

              return (
                <button
                  key={piece.id}
                  type="button"
                  role="listitem"
                  disabled={isDisabled}
                  data-owned-piece-id={piece.id}
                  aria-pressed={step === "target" ? isTarget : isSelectedSacrifice}
                  aria-label={`${piece.name} (ID ${piece.id})${piece.deployed ? " · 배치 중" : ""}${isTarget ? " · 대상 선택됨" : ""}${isSelectedSacrifice ? ` · 제물 ${sacrificeIndex + 1}` : ""}`}
                  className={tileClass}
                  onClick={() => {
                    if (step === "target") {
                      handleSelectTarget(piece);
                    } else {
                      handleToggleSacrifice(piece);
                    }
                  }}
                  onContextMenu={(event) => {
                    event.preventDefault();
                    const img =
                      event.currentTarget.querySelector<HTMLElement>(".piece-image") ??
                      event.currentTarget;
                    onInspectPiece(piece, img.getBoundingClientRect());
                  }}
                >
                  <div className="sacrifice-tile-badges">
                    {piece.random_abilities.length > 0 && (
                      <span
                        className="sacrifice-tile-ability-badge"
                        title={`랜덤 특수능력 ${piece.random_abilities.length}개`}
                      >
                        ✦{piece.random_abilities.length}
                      </span>
                    )}
                    {isTarget && <span className="sacrifice-tile-tag is-target">대상</span>}
                    {isSelectedSacrifice && (
                      <span className="sacrifice-tile-tag is-sacrifice">
                        제물 {sacrificeIndex + 1}
                      </span>
                    )}
                    {!isTarget && piece.deployed && (
                      <span className="sacrifice-tile-tag is-deployed">배치 중</span>
                    )}
                  </div>
                  <div className="sacrifice-tile-art">
                    <PieceImage pieceKey={piece.key} owner={0} name={piece.name} />
                  </div>
                  <div className="sacrifice-tile-meta">
                    <strong className="sacrifice-tile-name">{piece.name}</strong>
                    <span className="sacrifice-tile-id">#{piece.id}</span>
                  </div>
                  {disabledReason && disabledReason !== "배치 중" && disabledReason !== "대상" && (
                    <span className="sacrifice-tile-reason">{disabledReason}</span>
                  )}
                </button>
              );
            })}
          </div>
        )}
      </section>

      {/* 중앙 — 의식 제단 무대 */}
      <section className="sacrifice-altar-stage" aria-label="의식 제단 무대">
        <div
          className={`sacrifice-pedestal${snapPhase === "reveal" ? " is-reroll-pulse" : ""}`}
        >
          <div className="sacrifice-pedestal-header">
            <div className="sacrifice-pedestal-identity">
              <div className="sacrifice-pedestal-portrait">
                {target ? (
                  <PieceImage pieceKey={target.key} owner={0} name={target.name} />
                ) : (
                  <span className="sacrifice-pedestal-placeholder" aria-hidden="true">
                    ◇
                  </span>
                )}
              </div>
              <div>
                <p className="sacrifice-eyebrow">대상 기물 제단</p>
                <h2>{target ? `${target.name} (#${target.id})` : "대상 기물을 선택하세요"}</h2>
                {target && (
                  <div className="sacrifice-pedestal-tags">
                    {target.deployed && (
                      <span className="sacrifice-status-badge is-deployed">시작 포지션 배치 중</span>
                    )}
                    <span className="sacrifice-status-badge">
                      보유 능력 {target.random_abilities.length}/{MAX_ABILITY_SLOTS}
                    </span>
                  </div>
                )}
              </div>
            </div>
            {target && (
              <button
                type="button"
                className="sacrifice-change-btn"
                disabled={busy}
                onClick={() => setStep("target")}
              >
                대상 변경
              </button>
            )}
          </div>

          <div
            className="sacrifice-ability-slots"
            role="region"
            aria-label="현재 랜덤 특수능력"
          >
            {Array.from({ length: MAX_ABILITY_SLOTS }, (_, slotIndex) => {
              const ability = target?.random_abilities[slotIndex] ?? null;
              const isTargeted = Boolean(target) && sacrificeCount > 0 && slotIndex < sacrificeCount;
              const isWillBeLost =
                Boolean(target) &&
                sacrificeCount > 0 &&
                slotIndex >= sacrificeCount &&
                ability !== null;
              const penalty = ability ? isPenaltyAbility(ability) : false;

              const slotClasses = [
                "sacrifice-ability-slot",
                ability ? (penalty ? "is-penalty" : "is-benefit") : "is-empty",
                isTargeted ? "is-reroll-targeted" : "",
                isTargeted && ability ? "is-will-replace" : "",
                isWillBeLost ? "is-will-be-lost" : "",
                snapPhase === "reveal" && ability ? "is-ability-pop" : "",
              ]
                .filter(Boolean)
                .join(" ");

              return (
                <div
                  key={slotIndex}
                  data-ability-slot={slotIndex}
                  className={slotClasses}
                  style={
                    snapPhase === "reveal" && ability
                      ? { animationDelay: `${slotIndex * 55}ms` }
                      : undefined
                  }
                >
                  <div className="sacrifice-ability-slot-top">
                    <span className="sacrifice-slot-label">슬롯 {slotIndex + 1}</span>
                    {isTargeted ? (
                      <span className="sacrifice-slot-tag is-gold">
                        {ability ? "교체 예정" : "새 능력 부여"}
                      </span>
                    ) : isWillBeLost ? (
                      <span className="sacrifice-slot-tag is-lost">소멸 예정</span>
                    ) : ability ? (
                      <span
                        className={`sacrifice-tone-tag ${penalty ? "is-penalty" : "is-benefit"}`}
                      >
                        {penalty ? "페널티" : "이득"}
                      </span>
                    ) : null}
                  </div>
                  {ability ? (
                    <div className="sacrifice-ability-slot-body">
                      <strong className="sacrifice-ability-name">
                        <span aria-hidden="true">{ability.icon}</span> {ability.name}
                      </strong>
                      <span className="sacrifice-ability-desc">
                        {randomAbilityCategoryLabels[ability.category]} · {ability.description}
                      </span>
                    </div>
                  ) : (
                    <div className="sacrifice-ability-slot-empty">
                      <span>{isTargeted ? "새 능력 부여 예정" : "빈 슬롯"}</span>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </div>

        <div className="sacrifice-conduit" aria-hidden="true">
          <span className={`sacrifice-conduit-line${sacrificeCount > 0 ? " is-active" : ""}`} />
          <span className={`sacrifice-conduit-pill${sacrificeCount > 0 ? " is-active" : ""}`}>
            {isAbilityReduction
              ? `제물 ${sacrificeCount}기 → 전체 초기화 후 ${sacrificeCount}개 부여 (${currentAbilityCount}→${sacrificeCount})`
              : sacrificeCount > 0
                ? `제물 ${sacrificeCount}기 → 전체 초기화 후 능력 ${sacrificeCount}개 부여`
                : "제물 1~3기를 올려 연동"}
          </span>
          <span className={`sacrifice-conduit-line${sacrificeCount > 0 ? " is-active" : ""}`} />
        </div>

        <div
          className="sacrifice-offering-slots"
          role="region"
          aria-label="투입 제물 슬롯"
        >
          {Array.from({ length: MAX_SACRIFICE_SLOTS }, (_, slotIndex) => {
            const offering = selectedSacrifices[slotIndex] ?? null;
            const slotClass = [
              "sacrifice-offering-slot",
              offering ? "is-filled" : "is-empty",
              snapPhase === "consumed" && offering ? "is-offering-consumed" : "",
            ]
              .filter(Boolean)
              .join(" ");

            return (
              <button
                key={slotIndex}
                type="button"
                data-sacrifice-slot={slotIndex}
                data-occupied-piece-id={offering?.id}
                disabled={busy || (!offering && !target)}
                aria-label={
                  offering
                    ? `제물 ${slotIndex + 1}: ${offering.name} (#${offering.id}) · 클릭해 해제`
                    : `제물 ${slotIndex + 1} 빈 슬롯`
                }
                className={slotClass}
                onClick={() => {
                  if (offering) {
                    handleRemoveSacrifice(offering.id);
                  } else if (target) {
                    setStep("sacrifice");
                  }
                }}
              >
                <span className="sacrifice-offering-index">제물 {slotIndex + 1}</span>
                {offering ? (
                  <>
                    <div className="sacrifice-offering-art">
                      <PieceImage pieceKey={offering.key} owner={0} name={offering.name} />
                    </div>
                    <strong className="sacrifice-offering-name">{offering.name}</strong>
                    <span className="sacrifice-offering-hint">#{offering.id} · 해제</span>
                  </>
                ) : (
                  <>
                    <span className="sacrifice-offering-plus" aria-hidden="true">
                      +
                    </span>
                    <span className="sacrifice-offering-hint">
                      {target ? "클릭하여 선택" : "대상 먼저 선택"}
                    </span>
                  </>
                )}
              </button>
            );
          })}
        </div>

        <div className="sacrifice-altar-actions">
          {isAbilityReduction && (
            <p className="sacrifice-reduction-warning" role="status">
              주의: 현재 능력 {currentAbilityCount}개가 모두 초기화되고 {sacrificeCount}개만
              남습니다.
            </p>
          )}
          <button
            ref={triggerBtnRef}
            type="button"
            className={`primary sacrifice-execute-btn${isAbilityReduction ? " is-reduction-warning" : ""}`}
            disabled={!target || sacrificeCount === 0 || busy}
            onClick={openConfirmDialog}
          >
            {sacrificeCount === 0
              ? "제물 기물을 선택하세요"
              : isAbilityReduction
                ? `제물 ${sacrificeCount}기 바쳐 능력 ${sacrificeCount}개로 전체 교체 (기존 ${lostAbilityCount}개 소멸)`
                : `제물 ${sacrificeCount}기 바쳐 능력 ${sacrificeCount}개로 전체 교체`}
          </button>
        </div>

        <dialog
          ref={dialogRef}
          className="sacrifice-dialog"
          role="alertdialog"
          aria-label="랜덤 특수능력 재추첨 확인"
          onCancel={(event) => {
            if (busyRef.current) {
              event.preventDefault();
              return;
            }
            triggerBtnRef.current?.focus();
          }}
        >
          <div className="sacrifice-confirm-box">
            <h3>재추첨 의식 확인</h3>
            <p>
              아래 제물 기물 <strong>{sacrificeCount}기</strong>는 인벤토리에서{" "}
              <strong>영구 소멸</strong>합니다.{" "}
              <strong>
                {target?.name} (#{target?.id})
              </strong>
              의 기존 보유 능력은 모두 초기화되며, 바친 제물 수({sacrificeCount}기)만큼만 새로
              추첨됩니다.
            </p>
            {isAbilityReduction && target && (
              <div
                className="sacrifice-confirm-loss-box"
                role="region"
                aria-label="능력 감소 경고"
              >
                <strong>
                  능력 수가 {currentAbilityCount}개 → {sacrificeCount}개로 줄어듭니다.
                </strong>
                <span>초기화되어 사라지는 기존 능력:</span>
                <ul>
                  {target.random_abilities.map((ability, idx) => (
                    <li key={`${ability.id}-${idx}`}>
                      <span aria-hidden="true">{ability.icon}</span> {ability.name}
                    </li>
                  ))}
                </ul>
              </div>
            )}
            <ul className="sacrifice-confirm-list" aria-label="소멸될 제물 목록">
              {selectedSacrifices.map((piece, idx) => (
                <li key={piece.id}>
                  <span>제물 {idx + 1}</span>
                  <strong>
                    {piece.name} (#{piece.id})
                  </strong>
                </li>
              ))}
            </ul>
            <div className="sacrifice-confirm-actions">
              <button
                ref={cancelRef}
                type="button"
                className="expedition-board-pop-cancel"
                disabled={busy}
                onClick={closeConfirmDialog}
              >
                취소
              </button>
              <button
                type="button"
                className="primary danger"
                disabled={busy}
                onClick={confirmReroll}
              >
                {busy ? "처리 중…" : "제물 소멸 및 재추첨 확정"}
              </button>
            </div>
          </div>
        </dialog>
      </section>

      {/* 우측 — 재추첨 결과 비교 카드 */}
      <section
        ref={resultRef}
        tabIndex={-1}
        className="sacrifice-result-panel"
        aria-label="재추첨 결과"
      >
        <div className="sacrifice-result-header">
          <p className="sacrifice-eyebrow">결과 비교</p>
          <h3>{result ? "재추첨 완료" : "제단 규칙"}</h3>
        </div>

        {result ? (
          <div className="sacrifice-result-body">
            <div className="sacrifice-consumed-summary">
              <span className="sacrifice-consumed-label">소멸된 제물</span>
              <ul className="sacrifice-consumed-chips">
                {result.sacrificed_pieces.map((piece) => (
                  <li key={piece.id} className="sacrifice-consumed-chip">
                    <PieceImage pieceKey={piece.key} owner={0} name={piece.name} />
                    <span>
                      {piece.name} (#{piece.id})
                    </span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="sacrifice-compare-grid">
              <AbilityComparisonList abilities={result.previous_abilities} label="변경 전" />
              <div className="sacrifice-compare-arrow" aria-hidden="true">
                →
              </div>
              <AbilityComparisonList abilities={result.new_abilities} label="변경 후" />
            </div>

            <p className="sacrifice-continue-note">
              대상 기물은 유지됩니다. 다른 미배치 제물을 올려 바로 연속 재추첨할 수 있습니다.
            </p>
          </div>
        ) : (
          <div className="sacrifice-rules-card">
            <ul className="sacrifice-rules-list">
              <li>
                <strong>제물 1기</strong>
                <span>랜덤 특수능력 1개 재추첨</span>
              </li>
              <li>
                <strong>제물 2기</strong>
                <span>서로 다른 카테고리 2개 재추첨</span>
              </li>
              <li>
                <strong>제물 3기</strong>
                <span>서로 다른 카테고리 3개 재추첨</span>
              </li>
            </ul>
            <p className="sacrifice-rules-warning">
              <strong>
                항상 기존 능력 전체가 초기화되고, 바친 제물 수만큼만 새로 부여됩니다.
              </strong>
            </p>
            <p className="sacrifice-rules-note">
              배치 중인 기물도 대상이 될 수 있으며, 제물로는 미배치 기물만 사용할 수 있습니다.
            </p>
          </div>
        )}
      </section>
    </div>
  );
}
