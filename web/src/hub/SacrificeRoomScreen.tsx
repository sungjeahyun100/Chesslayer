import { useMemo, useState } from "react";
import { PieceImage } from "../PieceImage";
import type {
  ContractExchangeResult,
  ContractKind,
  OwnedPieceView,
  ProfileSnapshot,
  SacrificeResult,
} from "../types";

function shardLabel(shardKind: SacrificeResult["shard_kind"]): string {
  return shardKind === "join_shard" ? "합류 조각" : "위치 조각";
}

function contractLabel(contract: ContractKind): string {
  return contract === "join_contract" ? "합류 계약서" : "위치 계약서";
}

export function SacrificeRoomScreen({
  snapshot,
  error,
  onClearError,
  onSacrificePiece,
  onExchangeContract,
  onBack,
}: {
  snapshot: ProfileSnapshot | null;
  error: string;
  onClearError: () => void;
  onSacrificePiece: (ownedPieceId: number) => Promise<SacrificeResult | null>;
  onExchangeContract: (contractKind: ContractKind) => Promise<ContractExchangeResult | null>;
  onBack: () => void;
}) {
  const [selectedPieceId, setSelectedPieceId] = useState<number | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [lastSacrifice, setLastSacrifice] = useState<SacrificeResult | null>(null);
  const [lastExchange, setLastExchange] = useState<ContractExchangeResult | null>(null);

  const inventory = snapshot?.inventory ?? [];
  const currencies = snapshot?.currencies ?? {
    join_shards: 0,
    position_shards: 0,
    join_contracts: 0,
    position_swaps: 0,
  };
  const exchangeRates = snapshot?.exchange_rates ?? {
    join_contract_cost: 50,
    position_contract_cost: 30,
  };

  const selectedPiece: OwnedPieceView | null = useMemo(
    () => inventory.find((piece) => piece.id === selectedPieceId) ?? null,
    [inventory, selectedPieceId],
  );

  const canAffordJoin = currencies.join_shards >= exchangeRates.join_contract_cost;
  const canAffordPosition = currencies.position_shards >= exchangeRates.position_contract_cost;

  async function handleConfirmSacrifice() {
    if (!selectedPiece || selectedPiece.deployed || busy) return;
    onClearError();
    setBusy(true);
    try {
      const result = await onSacrificePiece(selectedPiece.id);
      if (result) {
        setLastSacrifice(result);
        setSelectedPieceId(null);
        setConfirming(false);
      }
    } finally {
      setBusy(false);
    }
  }

  async function handleExchange(kind: ContractKind) {
    if (busy) return;
    onClearError();
    setBusy(true);
    try {
      const result = await onExchangeContract(kind);
      if (result) {
        setLastExchange(result);
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="sacrifice-room-screen" aria-label="제물방">
      <header className="main-hub-header">
        <div className="main-hub-title">
          <p className="eyebrow">CHESSLAYER · SACRIFICE ROOM</p>
          <h1>제물방</h1>
          <p className="main-hub-subtitle">
            영구 인벤토리의 기물을 제물로 바쳐 조각을 얻고, 조각을 계약서로 교환하세요.
          </p>
        </div>

        <div className="main-hub-controls">
          <button type="button" className="resume-button" onClick={onBack}>
            ← 메인 허브로 돌아가기
          </button>
        </div>
      </header>

      {error && (
        <div className="error" role="alert">
          {error}
          <button type="button" className="text-button" onClick={onClearError}>
            닫기
          </button>
        </div>
      )}

      <section className="sacrifice-resources-panel" aria-label="보유 자원 및 계약서 교환">
        <div className="sacrifice-currency-strip">
          <div className="sacrifice-currency-tile">
            <span>합류 조각</span>
            <strong data-testid="join-shards-count">{currencies.join_shards}개</strong>
          </div>
          <div className="sacrifice-currency-tile">
            <span>위치 조각</span>
            <strong data-testid="position-shards-count">{currencies.position_shards}개</strong>
          </div>
          <div className="sacrifice-currency-tile">
            <span>합류 계약서</span>
            <strong data-testid="sacrifice-join-contracts-count">{currencies.join_contracts}장</strong>
          </div>
          <div className="sacrifice-currency-tile">
            <span>위치 계약서</span>
            <strong data-testid="sacrifice-position-swaps-count">{currencies.position_swaps}장</strong>
          </div>
        </div>

        <div className="sacrifice-exchange-grid">
          <article className="sacrifice-exchange-card">
            <div>
              <h3>합류 계약서 교환</h3>
              <p>
                필요 비용: 합류 조각 {exchangeRates.join_contract_cost}개 → 합류 계약서 1장
              </p>
            </div>
            <button
              type="button"
              className="primary"
              disabled={busy || !canAffordJoin}
              onClick={() => handleExchange("join_contract")}
            >
              {canAffordJoin
                ? `합류 계약서 1장 교환 (${exchangeRates.join_contract_cost} 조각)`
                : `합류 조각 부족 (${currencies.join_shards} / ${exchangeRates.join_contract_cost})`}
            </button>
          </article>

          <article className="sacrifice-exchange-card">
            <div>
              <h3>위치 계약서 교환</h3>
              <p>
                필요 비용: 위치 조각 {exchangeRates.position_contract_cost}개 → 위치 계약서 1장
              </p>
            </div>
            <button
              type="button"
              className="primary"
              disabled={busy || !canAffordPosition}
              onClick={() => handleExchange("position_contract")}
            >
              {canAffordPosition
                ? `위치 계약서 1장 교환 (${exchangeRates.position_contract_cost} 조각)`
                : `위치 조각 부족 (${currencies.position_shards} / ${exchangeRates.position_contract_cost})`}
            </button>
          </article>
        </div>

        {lastExchange && (
          <p className="sacrifice-exchange-toast" role="status">
            {shardLabel(lastExchange.shard_kind)} {lastExchange.shards_spent}개를 소모하여{" "}
            <strong>{contractLabel(lastExchange.contract)} {lastExchange.contracts_gained}장</strong>을 교환했습니다.
          </p>
        )}
      </section>

      {lastSacrifice && (
        <section className="sacrifice-reveal-card" aria-live="polite">
          <div className="sacrifice-reveal-piece">
            <PieceImage pieceKey={lastSacrifice.key} owner={0} name={lastSacrifice.name} />
          </div>
          <div className="sacrifice-reveal-body">
            <span className="eyebrow">SACRIFICE COMPLETE</span>
            <h3>
              {lastSacrifice.name} 제물 소멸 → {shardLabel(lastSacrifice.shard_kind)}{" "}
              +{lastSacrifice.shard_amount}개 획득
            </h3>
            <p>
              영구 인벤토리에서 {lastSacrifice.name} 기물이 소멸하고{" "}
              <strong>
                {shardLabel(lastSacrifice.shard_kind)} {lastSacrifice.shard_amount}개
              </strong>
              가 지급되었습니다.
            </p>
          </div>
          <button
            type="button"
            className="text-button"
            onClick={() => setLastSacrifice(null)}
          >
            확인
          </button>
        </section>
      )}

      <div className="sacrifice-layout">
        <section className="sacrifice-list-panel" aria-label="영구 인벤토리 기물 선택">
          <div className="sacrifice-panel-head">
            <h2>보유 기물 선택</h2>
            <span>{inventory.length}기 보관 중</span>
          </div>

          {inventory.length === 0 ? (
            <p className="outcome-reward-empty">
              영구 인벤토리에 제물로 바칠 기물이 없습니다.
            </p>
          ) : (
            <div className="sacrifice-piece-list" role="radiogroup" aria-label="제물 기물 목록">
              {inventory.map((owned) => {
                const isSelected = selectedPiece?.id === owned.id;
                return (
                  <button
                    key={owned.id}
                    type="button"
                    role="radio"
                    aria-checked={isSelected}
                    className={`sacrifice-piece-row${isSelected ? " is-selected" : ""}${owned.deployed ? " is-deployed" : ""}`}
                    onClick={() => {
                      setSelectedPieceId(owned.id);
                      setConfirming(false);
                    }}
                  >
                    <span className="hub-inventory-thumb">
                      <PieceImage pieceKey={owned.key} owner={0} name={owned.name} />
                    </span>
                    <span className="sacrifice-piece-info">
                      <strong>{owned.name}</strong>
                      <small>
                        점수 {owned.score}점
                        {owned.deployed ? " · 시작 포지션 배치 중 (제물 불가)" : " · 제물 가능"}
                        {owned.random_abilities.length > 0
                          ? ` · ${owned.random_abilities.map((a) => a.name).join(", ")}`
                          : ""}
                      </small>
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </section>

        <section className="sacrifice-detail-panel" aria-label="제물 확인 및 실행">
          {selectedPiece ? (
            <>
              <div className="sacrifice-selected-head">
                <div className="sacrifice-selected-art">
                  <PieceImage pieceKey={selectedPiece.key} owner={0} name={selectedPiece.name} />
                </div>
                <div>
                  <h2>{selectedPiece.name}</h2>
                  <p className="clear-reward-score">기물 점수 {selectedPiece.score}점</p>
                </div>
              </div>

              <dl className="sacrifice-detail-grid">
                <div>
                  <dt>개체별 랜덤 특수능력</dt>
                  <dd>
                    {selectedPiece.random_abilities.length > 0
                      ? selectedPiece.random_abilities
                          .map((ab) => `${ab.icon} ${ab.name} (${ab.description})`)
                          .join(" · ")
                      : "없음"}
                  </dd>
                </div>
                <div>
                  <dt>제물로 획득할 조각 수량</dt>
                  <dd>
                    <strong>{selectedPiece.score}개</strong> (기물 점수와 동일 · 랜덤 특수능력 추가 보상 없음)
                  </dd>
                </div>
                <div>
                  <dt>조각 종류 및 등장 확률</dt>
                  <dd>합류 조각 50% 또는 위치 조각 50% (단일 종류로만 일괄 지급, 혼합 지급 없음)</dd>
                </div>
              </dl>

              {selectedPiece.deployed ? (
                <p className="sacrifice-warning-note">
                  시작 포지션에 배치된 기물은 제물로 바칠 수 없습니다.
                </p>
              ) : confirming ? (
                <div className="sacrifice-confirm-box" role="alertdialog" aria-label="제물 소멸 최종 확인">
                  <p>
                    <strong>주의:</strong> <strong>{selectedPiece.name}</strong> 기물은{" "}
                    <strong>영구적으로 소멸</strong>하며 되돌릴 수 없습니다. 계속하시겠습니까?
                  </p>
                  <div className="sacrifice-confirm-actions">
                    <button
                      type="button"
                      className="secondary"
                      disabled={busy}
                      onClick={() => setConfirming(false)}
                    >
                      취소
                    </button>
                    <button
                      type="button"
                      className="primary danger"
                      disabled={busy}
                      onClick={handleConfirmSacrifice}
                    >
                      {busy ? "처리 중..." : "영구 소멸 확인 · 제물 바치기"}
                    </button>
                  </div>
                </div>
              ) : (
                <button
                  type="button"
                  className="primary large"
                  disabled={busy}
                  onClick={() => setConfirming(true)}
                >
                  제물 바치기 →
                </button>
              )}
            </>
          ) : (
            <div className="sacrifice-empty-detail">
              <h2>제물 기물을 선택하세요</h2>
              <p>
                왼쪽 목록에서 기물을 선택하면 기물 점수, 랜덤 특수능력, 획득 조각 수량 및 확률을 확인할 수 있습니다.
              </p>
            </div>
          )}
        </section>
      </div>
    </main>
  );
}
