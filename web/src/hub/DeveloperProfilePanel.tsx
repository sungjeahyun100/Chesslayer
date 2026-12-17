import { useMemo, useState } from "react";
import type { CompendiumPiece } from "../Compendium";
import type { ProfileSnapshot } from "../types";

export interface DeveloperCurrencyValues {
  join_contracts: number;
  position_swaps: number;
  join_shards: number;
  position_shards: number;
}

const CURRENCY_FIELDS: Array<{
  key: keyof DeveloperCurrencyValues;
  label: string;
  unit: string;
  testId: string;
}> = [
  { key: "join_contracts", label: "합류 계약서", unit: "장", testId: "dev-input-join-contracts" },
  { key: "position_swaps", label: "위치 교환서", unit: "장", testId: "dev-input-position-swaps" },
  { key: "join_shards", label: "합류 조각", unit: "개", testId: "dev-input-join-shards" },
  { key: "position_shards", label: "위치 조각", unit: "개", testId: "dev-input-position-shards" },
];

export function DeveloperProfilePanel({
  snapshot,
  compendiumPieces,
  onSetCurrencies,
  onAddOwnedPieces,
}: {
  snapshot: ProfileSnapshot | null;
  compendiumPieces: CompendiumPiece[];
  onSetCurrencies: (currencies: DeveloperCurrencyValues) => Promise<boolean>;
  onAddOwnedPieces: (pieceKey: string, count: number) => Promise<boolean>;
}) {
  const [collapsed, setCollapsed] = useState(false);
  const [busy, setBusy] = useState(false);

  const playerPieces = useMemo(
    () => compendiumPieces.filter((piece) => !piece.monster_only && piece.key !== "corpse"),
    [compendiumPieces],
  );
  const [selectedPieceKey, setSelectedPieceKey] = useState<string>("knight");
  const [addCount, setAddCount] = useState<number>(1);

  const effectivePieceKey = playerPieces.some((p) => p.key === selectedPieceKey)
    ? selectedPieceKey
    : (playerPieces[0]?.key ?? "knight");

  const currencies: DeveloperCurrencyValues = {
    join_contracts: snapshot?.currencies.join_contracts ?? 0,
    position_swaps: snapshot?.currencies.position_swaps ?? 0,
    join_shards: snapshot?.currencies.join_shards ?? 0,
    position_shards: snapshot?.currencies.position_shards ?? 0,
  };

  const updateCurrency = async (key: keyof DeveloperCurrencyValues, nextValue: number) => {
    if (busy) return;
    const clamped = Math.max(0, Math.min(9999, Math.floor(Number.isFinite(nextValue) ? nextValue : 0)));
    setBusy(true);
    try {
      await onSetCurrencies({ ...currencies, [key]: clamped });
    } finally {
      setBusy(false);
    }
  };

  const handleAddPieces = async () => {
    if (busy) return;
    const clampedCount = Math.max(1, Math.min(20, Math.floor(Number.isFinite(addCount) ? addCount : 1)));
    setBusy(true);
    try {
      await onAddOwnedPieces(effectivePieceKey, clampedCount);
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="dev-profile-panel" aria-label="개발자 모드 수량 조절">
      <div className="dev-profile-head">
        <div className="dev-profile-title">
          <span className="dev-badge">DEV</span>
          <strong>개발자 테스트 도구 · 재화 및 기물 수량 조절</strong>
        </div>
        <button
          type="button"
          className="text-button"
          aria-expanded={!collapsed}
          onClick={() => setCollapsed((prev) => !prev)}
        >
          {collapsed ? "펼치기 +" : "접기 −"}
        </button>
      </div>

      {!collapsed && (
        <div className="dev-profile-body">
          <div className="dev-currency-grid">
            {CURRENCY_FIELDS.map(({ key, label, unit, testId }) => {
              const current = currencies[key];
              return (
                <div key={key} className="dev-qty-card">
                  <div className="dev-qty-label">
                    <span>{label}</span>
                    <small>{current}{unit}</small>
                  </div>
                  <div className="dev-qty-controls">
                    <button
                      type="button"
                      className="dev-step-btn"
                      disabled={busy || current <= 0}
                      aria-label={`${label} 10 감소`}
                      onClick={() => void updateCurrency(key, current - 10)}
                    >
                      -10
                    </button>
                    <button
                      type="button"
                      className="dev-step-btn"
                      disabled={busy || current <= 0}
                      aria-label={`${label} 1 감소`}
                      onClick={() => void updateCurrency(key, current - 1)}
                    >
                      -1
                    </button>
                    <input
                      type="number"
                      min={0}
                      max={9999}
                      aria-label={`${label} 수량 직접 입력`}
                      data-testid={testId}
                      value={current}
                      disabled={busy}
                      onChange={(event) => {
                        const raw = event.target.value;
                        const parsed = raw === "" ? 0 : Number(raw);
                        if (!Number.isNaN(parsed)) {
                          void updateCurrency(key, parsed);
                        }
                      }}
                    />
                    <button
                      type="button"
                      className="dev-step-btn"
                      disabled={busy || current >= 9999}
                      aria-label={`${label} 1 증가`}
                      onClick={() => void updateCurrency(key, current + 1)}
                    >
                      +1
                    </button>
                    <button
                      type="button"
                      className="dev-step-btn"
                      disabled={busy || current >= 9999}
                      aria-label={`${label} 10 증가`}
                      onClick={() => void updateCurrency(key, current + 10)}
                    >
                      +10
                    </button>
                  </div>
                </div>
              );
            })}
          </div>

          <div className="dev-piece-adder">
            <label className="dev-piece-select-label">
              <span>테스트 기물 지급</span>
              <select
                aria-label="지급할 테스트 기물 선택"
                data-testid="dev-piece-select"
                value={effectivePieceKey}
                disabled={busy}
                onChange={(event) => setSelectedPieceKey(event.target.value)}
              >
                {playerPieces.map((piece) => (
                  <option key={piece.key} value={piece.key}>
                    {piece.name} ({piece.key})
                  </option>
                ))}
              </select>
            </label>

            <div className="dev-qty-controls dev-piece-count-controls">
              <button
                type="button"
                className="dev-step-btn"
                disabled={busy || addCount <= 1}
                aria-label="추가 기물 수량 1 감소"
                onClick={() => setAddCount((c) => Math.max(1, c - 1))}
              >
                -
              </button>
              <input
                type="number"
                min={1}
                max={20}
                aria-label="추가할 기물 수량"
                data-testid="dev-input-piece-count"
                value={addCount}
                disabled={busy}
                onChange={(event) => {
                  const parsed = Number(event.target.value);
                  if (!Number.isNaN(parsed)) {
                    setAddCount(Math.max(1, Math.min(20, Math.floor(parsed))));
                  }
                }}
              />
              <button
                type="button"
                className="dev-step-btn"
                disabled={busy || addCount >= 20}
                aria-label="추가 기물 수량 1 증가"
                onClick={() => setAddCount((c) => Math.min(20, c + 1))}
              >
                +
              </button>
              <button
                type="button"
                className="secondary dev-add-piece-btn"
                disabled={busy}
                data-testid="dev-add-piece-btn"
                onClick={() => void handleAddPieces()}
              >
                인벤토리에 추가
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
