import { useEffect, useRef, useState } from "react";
import { PieceImage } from "../PieceImage";
import { randomAbilityCategoryLabels } from "../components/pieceInfo";
import type { OwnedPieceView, RandomAbilityView, RerollAbilityResult } from "../types";

function AbilityList({ abilities }: { abilities: RandomAbilityView[] }) {
  if (abilities.length === 0) return <p>없음</p>;

  return (
    <ul className="sacrifice-ability-list">
      {abilities.map((ability, index) => (
        <li key={`${ability.id}-${index}`}>
          <strong><span aria-hidden="true">{ability.icon}</span> {ability.name}</strong>
          <span>{randomAbilityCategoryLabels[ability.category]} · {ability.description}</span>
        </li>
      ))}
    </ul>
  );
}

export function SacrificeRoomScreen({
  inventory,
  target,
  onReroll,
}: {
  inventory: readonly OwnedPieceView[];
  target: OwnedPieceView | null;
  onReroll: (targetPieceId: number, sacrificePieceId: number) => Promise<RerollAbilityResult | null>;
}) {
  const [sacrificeId, setSacrificeId] = useState<number | null>(null);
  const [result, setResult] = useState<RerollAbilityResult | null>(null);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const dialogRef = useRef<HTMLDialogElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const resultRef = useRef<HTMLElement>(null);

  const candidates = inventory.filter((piece) => !piece.deployed && piece.id !== target?.id);
  const sacrifice = candidates.find((piece) => piece.id === sacrificeId);

  useEffect(() => {
    if (result) resultRef.current?.focus();
  }, [result]);

  async function confirmReroll() {
    if (!target || !sacrifice || busyRef.current) return;
    busyRef.current = true;
    setBusy(true);
    try {
      const rerolled = await onReroll(target.id, sacrifice.id);
      if (rerolled) {
        setSacrificeId(null);
        setResult(rerolled);
      }
    } finally {
      dialogRef.current?.close();
      busyRef.current = false;
      setBusy(false);
    }
  }

  if (!target) {
    return (
      <section className="sacrifice-detail-panel">
        <div className="sacrifice-empty-detail">
          <h2>재추첨할 기물을 선택하세요</h2>
          <p>인벤토리 보드에서 능력을 바꿀 기물을 선택하세요. 시작 포지션에 배치된 기물도 선택할 수 있습니다.</p>
        </div>
      </section>
    );
  }

  return (
    <div className="inventory-mode-panel" aria-label="랜덤 특수능력 재추첨">
      <section className="sacrifice-detail-panel" aria-label="재추첨 대상 및 제물">
        <div className="sacrifice-selected-head">
          <div className="sacrifice-selected-art">
            <PieceImage pieceKey={target.key} owner={0} name={target.name} />
          </div>
          <div>
            <h2>{target.name} (#{target.id})</h2>
            {target.deployed && <p className="clear-reward-score">시작 포지션 배치 중</p>}
          </div>
        </div>

        <section className="sacrifice-ability-group" aria-label="현재 랜덤 특수능력">
          <h3>현재 랜덤 특수능력</h3>
          <AbilityList abilities={target.random_abilities} />
        </section>

        {candidates.length > 0 ? (
          <label className="sacrifice-material-picker">
            제물 기물
            <select
              value={sacrifice?.id ?? ""}
              disabled={busy}
              onChange={(event) => setSacrificeId(event.target.value ? Number(event.target.value) : null)}
            >
              <option value="">미배치 기물 선택</option>
              {candidates.map((piece) => (
                <option key={piece.id} value={piece.id}>{piece.name} (#{piece.id})</option>
              ))}
            </select>
          </label>
        ) : (
          <p className="sacrifice-warning-note">제물로 바칠 다른 미배치 기물이 없습니다.</p>
        )}

        <button
          type="button"
          className="primary"
          disabled={!sacrifice || busy}
          onClick={() => {
            dialogRef.current?.showModal();
            cancelRef.current?.focus();
          }}
        >
          재추첨
        </button>

        <dialog
          ref={dialogRef}
          className="sacrifice-dialog"
          role="alertdialog"
          aria-label="랜덤 특수능력 재추첨 확인"
          onCancel={(event) => {
            if (busyRef.current) event.preventDefault();
          }}
        >
          <div className="sacrifice-confirm-box">
            <p>
              <strong>{sacrifice?.name} (#{sacrifice?.id})</strong> 기물은 인벤토리에서 영구 소멸합니다.
              {" "}{target.name} (#{target.id})의 랜덤 특수능력을 재추첨하시겠습니까?
            </p>
            <div className="sacrifice-confirm-actions">
              <button
                ref={cancelRef}
                type="button"
                className="expedition-board-pop-cancel"
                disabled={busy}
                onClick={() => dialogRef.current?.close()}
              >
                취소
              </button>
              <button type="button" className="primary danger" disabled={busy} onClick={confirmReroll}>
                {busy ? "처리 중…" : "제물 소멸 및 재추첨 확정"}
              </button>
            </div>
          </div>
        </dialog>
      </section>

      {result && (
        <section ref={resultRef} tabIndex={-1} className="sacrifice-detail-panel" aria-label="재추첨 결과">
          <div className="sacrifice-selected-head">
            <div className="sacrifice-selected-art">
              <PieceImage pieceKey={result.sacrificed_key} owner={0} name={result.sacrificed_name} />
            </div>
            <div>
              <h2>재추첨 완료</h2>
              <p className="clear-reward-score">
                {result.sacrificed_name} (#{result.sacrificed_piece_id}) 제물 소멸
              </p>
            </div>
          </div>
          <section className="sacrifice-ability-group" aria-label="변경 전">
            <h3>변경 전</h3>
            <AbilityList abilities={result.previous_abilities} />
          </section>
          <section className="sacrifice-ability-group" aria-label="변경 후">
            <h3>변경 후</h3>
            <AbilityList abilities={result.new_abilities} />
          </section>
        </section>
      )}
    </div>
  );
}
