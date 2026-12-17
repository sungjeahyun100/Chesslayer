import { useCallback, useMemo, useState } from "react";
import type { CompendiumPiece } from "../Compendium";
import { BoardPiece } from "../board/BoardPiece";
import { BoardFrame, BoardSquare, ChessBoard } from "../board/ChessBoard";
import { cellSquareName } from "../board/boardCoords";
import { PieceImage } from "../PieceImage";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import { buildSyntheticInspectPiece } from "../expedition/expeditionView";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type {
  ContractExchangeResult,
  ContractKind,
  OwnedPieceView,
  ProfileSnapshot,
  SacrificeResult,
} from "../types";
import { DeveloperProfilePanel, type DeveloperCurrencyValues } from "./DeveloperProfilePanel";

const BOARD_SLOTS = 64;

export type InventoryRoomMode = "inventory" | "sacrifice" | "enhancement";

function shardLabel(shardKind: SacrificeResult["shard_kind"]): string {
  return shardKind === "join_shard" ? "합류 조각" : "위치 조각";
}

function contractLabel(contract: ContractKind): string {
  return contract === "join_contract" ? "합류 계약서" : "위치 계약서";
}

function modeMeta(mode: InventoryRoomMode): {
  eyebrow: string;
  title: string;
  subtitle: string;
  boardHint: string;
} {
  switch (mode) {
    case "inventory":
      return {
        eyebrow: "CHESSLAYER · INVENTORY",
        title: "인벤토리",
        subtitle:
          "원정에서 획득한 모든 기물이 보관됩니다. 보드에서 기물을 선택해 정보를 확인하거나 제물방·강화방 모드로 전환하세요.",
        boardHint: "칸을 클릭해 정보 확인 · 우클릭으로 상세창 열기",
      };
    case "sacrifice":
      return {
        eyebrow: "CHESSLAYER · SACRIFICE ROOM",
        title: "제물방",
        subtitle:
          "인벤토리 보드 위에서 제물로 바칠 기물을 직접 선택해 조각을 얻고, 조각을 계약서로 교환하세요.",
        boardHint: "보드에서 제물로 바칠 미배치 기물을 클릭해 선택하세요",
      };
    case "enhancement":
      return {
        eyebrow: "CHESSLAYER · ENHANCEMENT ROOM",
        title: "강화방",
        subtitle:
          "인벤토리 보드 위에서 기물을 선택해 영구 강화 슬롯 및 개체별 특수능력 상태를 확인하세요.",
        boardHint: "보드에서 강화 대상 기물을 클릭해 선택하세요",
      };
  }
}

export function InventoryScreen({
  snapshot,
  error,
  compendiumPieces,
  encounterStatuses,
  developerMode,
  initialMode = "inventory",
  onClearError,
  onSacrificePiece,
  onExchangeContract,
  onDeveloperSetCurrencies,
  onDeveloperAddPieces,
  onBack,
}: {
  snapshot: ProfileSnapshot | null;
  error: string;
  compendiumPieces: CompendiumPiece[];
  encounterStatuses: StatusCatalogEntry[];
  developerMode: boolean;
  initialMode?: InventoryRoomMode;
  onClearError: () => void;
  onSacrificePiece: (ownedPieceId: number) => Promise<SacrificeResult | null>;
  onExchangeContract: (contractKind: ContractKind) => Promise<ContractExchangeResult | null>;
  onDeveloperSetCurrencies: (currencies: DeveloperCurrencyValues) => Promise<boolean>;
  onDeveloperAddPieces: (pieceKey: string, count: number) => Promise<boolean>;
  onBack: () => void;
}) {
  const [mode, setMode] = useState<InventoryRoomMode>(initialMode);
  const inventory = snapshot?.inventory ?? [];
  const totalPages = Math.max(1, Math.ceil(inventory.length / BOARD_SLOTS));
  const [rawPage, setRawPage] = useState(0);
  const page = Math.min(rawPage, totalPages - 1);
  const [selectedPieceId, setSelectedPieceId] = useState<number | null>(null);
  const [confirmingSacrifice, setConfirmingSacrifice] = useState(false);
  const [busy, setBusy] = useState(false);
  const [lastSacrifice, setLastSacrifice] = useState<SacrificeResult | null>(null);
  const [lastExchange, setLastExchange] = useState<ContractExchangeResult | null>(null);
  const [inspecting, setInspecting] = useState<{
    owned: OwnedPieceView;
    sourceRect: DOMRect | null;
  } | null>(null);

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
  const enhancementEnabled = snapshot?.enhancement_enabled ?? false;

  const compendiumByKind = useMemo(
    () => new Map(compendiumPieces.map((entry) => [entry.kind, entry])),
    [compendiumPieces],
  );

  const deployedCellByOwnedId = useMemo(() => {
    const map = new Map<number, number>();
    for (const slot of snapshot?.starting_position ?? []) {
      if (slot.owned_piece_id !== null) {
        map.set(slot.owned_piece_id, slot.cell);
      }
    }
    return map;
  }, [snapshot?.starting_position]);

  const pageStart = page * BOARD_SLOTS;
  const pageItems = useMemo(
    () => inventory.slice(pageStart, pageStart + BOARD_SLOTS),
    [inventory, pageStart],
  );

  const boardPieces = useMemo(
    () =>
      pageItems.map((owned, cell) => {
        const spec = compendiumByKind.get(owned.kind);
        const deployedCell = deployedCellByOwnedId.get(owned.id);
        return {
          cell,
          owned,
          piece: buildSyntheticInspectPiece({
            id: 870000 + owned.id,
            kind: owned.kind,
            key: owned.key,
            name: owned.name,
            description: spec?.description ?? "",
            square:
              deployedCell !== undefined
                ? `${cellSquareName(deployedCell).toUpperCase()} 배치됨`
                : "인벤토리",
            cell,
            spec,
            randomAbilities: owned.random_abilities,
          }),
        };
      }),
    [compendiumByKind, deployedCellByOwnedId, pageItems],
  );

  const selectedPiece: OwnedPieceView | null = useMemo(
    () => inventory.find((piece) => piece.id === selectedPieceId) ?? pageItems[0] ?? null,
    [inventory, pageItems, selectedPieceId],
  );

  const inspectedPiece = useMemo(() => {
    if (!inspecting) return null;
    const spec = compendiumByKind.get(inspecting.owned.kind);
    const deployedCell = deployedCellByOwnedId.get(inspecting.owned.id);
    return buildSyntheticInspectPiece({
      id: 870000 + inspecting.owned.id,
      kind: inspecting.owned.kind,
      key: inspecting.owned.key,
      name: inspecting.owned.name,
      description: spec?.description ?? "",
      square:
        deployedCell !== undefined
          ? `${cellSquareName(deployedCell).toUpperCase()} 배치됨`
          : "인벤토리",
      cell: deployedCell ?? 35,
      spec,
      randomAbilities: inspecting.owned.random_abilities,
    });
  }, [compendiumByKind, deployedCellByOwnedId, inspecting]);

  const closeInspection = useCallback(() => setInspecting(null), []);
  const getSourceRect = useCallback(() => inspecting?.sourceRect ?? null, [inspecting]);

  const canAffordJoin = currencies.join_shards >= exchangeRates.join_contract_cost;
  const canAffordPosition = currencies.position_shards >= exchangeRates.position_contract_cost;

  const switchMode = (nextMode: InventoryRoomMode) => {
    onClearError();
    setMode(nextMode);
    setConfirmingSacrifice(false);
  };

  async function handleConfirmSacrifice() {
    if (!selectedPiece || selectedPiece.deployed || busy) return;
    onClearError();
    setBusy(true);
    try {
      const result = await onSacrificePiece(selectedPiece.id);
      if (result) {
        setLastSacrifice(result);
        setSelectedPieceId(null);
        setConfirmingSacrifice(false);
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

  const meta = modeMeta(mode);

  return (
    <main className="inventory-screen" data-room-mode={mode} aria-label={meta.title}>
      {error && (
        <div className="error" role="alert">
          {error}
          <button type="button" className="text-button" onClick={onClearError}>
            닫기
          </button>
        </div>
      )}

      {developerMode && (
        <DeveloperProfilePanel
          snapshot={snapshot}
          compendiumPieces={compendiumPieces}
          onSetCurrencies={onDeveloperSetCurrencies}
          onAddOwnedPieces={onDeveloperAddPieces}
        />
      )}

      <div className="inventory-layout">
        <div className="inventory-topline">
          <div className="inventory-mode-tabs" role="tablist" aria-label="인벤토리 방 모드">
            <button
              type="button"
              role="tab"
              aria-selected={mode === "inventory"}
              className={`inventory-mode-tab${mode === "inventory" ? " is-active" : ""}`}
              onClick={() => switchMode("inventory")}
            >
              인벤토리
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={mode === "sacrifice"}
              className={`inventory-mode-tab${mode === "sacrifice" ? " is-active" : ""}`}
              onClick={() => switchMode("sacrifice")}
            >
              제물방
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={mode === "enhancement"}
              className={`inventory-mode-tab${mode === "enhancement" ? " is-active" : ""}`}
              onClick={() => switchMode("enhancement")}
            >
              강화방
            </button>
          </div>
          <button type="button" className="resume-button" onClick={onBack}>
            ← 메인 허브로 돌아가기
          </button>
        </div>
        <section className="inventory-board-panel" aria-label="인벤토리 체스 보드">
          <div className="inventory-board-toolbar">
            <div>
              <strong>보유 기물 {inventory.length}기</strong>
              <span className="inventory-board-hint">
                {inventory.length === 0
                  ? "던전을 클리어해 첫 영구 기물을 획득하세요."
                  : meta.boardHint}
              </span>
            </div>
            {totalPages > 1 && (
              <div className="inventory-pagination" aria-label="인벤토리 페이지">
                <button
                  type="button"
                  className="text-button"
                  disabled={page <= 0}
                  onClick={() => setRawPage((p) => Math.max(0, p - 1))}
                >
                  이전
                </button>
                <span>
                  {page + 1} / {totalPages} 페이지
                </span>
                <button
                  type="button"
                  className="text-button"
                  disabled={page >= totalPages - 1}
                  onClick={() => setRawPage((p) => Math.min(totalPages - 1, p + 1))}
                >
                  다음
                </button>
              </div>
            )}
          </div>

          <div className="expedition-board-stage-wrap inventory-board-stage-wrap">
            <BoardFrame showCoords={false} className="inventory-board-frame">
              <ChessBoard
                role="grid"
                aria-label="8x8 인벤토리 보관 보드"
                renderSquare={(cell) => {
                  const owned = pageItems[cell] ?? null;
                  const isSelected = owned !== null && selectedPiece?.id === owned.id;
                  const isSacrificeTarget = mode === "sacrifice" && owned !== null && !owned.deployed;
                  const isSacrificeBlocked = mode === "sacrifice" && owned !== null && owned.deployed;
                  const isEnhancementTarget = mode === "enhancement" && owned !== null;

                  return (
                    <BoardSquare
                      key={cell}
                      cell={cell}
                      role="gridcell"
                      disabled={owned === null}
                      data-inventory-slot={cell}
                      data-owned-piece-id={owned?.id}
                      aria-selected={isSelected}
                      aria-label={owned ? `${owned.name} (ID ${owned.id})` : `빈 보관 칸 ${cell + 1}`}
                      className={[
                        "inventory-board-square",
                        owned ? "has-piece" : "is-empty",
                        isSelected ? "selected is-selected" : "",
                        owned?.deployed ? "is-deployed" : "",
                        isSacrificeTarget ? "is-sacrifice-target" : "",
                        isSacrificeBlocked ? "is-sacrifice-blocked" : "",
                        isEnhancementTarget ? "is-enhancement-target" : "",
                      ]
                        .filter(Boolean)
                        .join(" ")}
                      onClick={() => {
                        if (!owned) return;
                        setSelectedPieceId(owned.id);
                        setConfirmingSacrifice(false);
                      }}
                      onContextMenu={(event) => {
                        if (!owned) return;
                        event.preventDefault();
                        const boardEl = event.currentTarget.closest(".board");
                        const pieceEl =
                          boardEl?.querySelector<HTMLElement>(
                            `.piece[data-cell="${cell}"] .piece-image`,
                          ) ?? event.currentTarget;
                        setInspecting({ owned, sourceRect: pieceEl.getBoundingClientRect() });
                      }}
                    />
                  );
                }}
                pieces={
                  <div className="piece-layer">
                    {boardPieces.map(({ cell, owned, piece }) => {
                      const isSelected = selectedPiece?.id === owned.id;
                      const isBlockedInSacrifice = mode === "sacrifice" && owned.deployed;
                      return (
                        <div
                          key={owned.id}
                          className={[
                            "expedition-board-piece-wrap",
                            isSelected ? "is-hovered" : "",
                            isBlockedInSacrifice ? "is-sacrifice-dimmed" : "",
                          ]
                            .filter(Boolean)
                            .join(" ")}
                        >
                          <BoardPiece
                            piece={piece}
                            usesMoveRights={false}
                            inspectHidden={inspecting?.owned.id === owned.id}
                          />
                          {(owned.random_abilities.length > 0 || owned.deployed) && (
                            <span
                              className="inventory-piece-badges"
                              style={{
                                left: `${(cell % 8) * 12.5}%`,
                                top: `${Math.floor(cell / 8) * 12.5}%`,
                              }}
                              aria-hidden="true"
                            >
                              {owned.random_abilities.length > 0 && (
                                <span className="inventory-cell-badge" title="개체별 랜덤 특수능력 보유">
                                  ✦
                                </span>
                              )}
                              {owned.deployed && (
                                <span className="inventory-cell-deployed" title="시작 포지션 배치 중">
                                  배치
                                </span>
                              )}
                            </span>
                          )}
                        </div>
                      );
                    })}
                  </div>
                }
              />
            </BoardFrame>
          </div>
        </section>

        {mode !== "inventory" && (
        <aside className="inventory-detail-panel" aria-label="선택된 기물 및 모드 액션">
          {mode === "sacrifice" && (
            <div className="inventory-mode-panel" aria-label="제물방 액션">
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
                        합류 조각 {exchangeRates.join_contract_cost}개 → 합류 계약서 1장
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
                        위치 조각 {exchangeRates.position_contract_cost}개 → 위치 계약서 1장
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
                      인벤토리에서 소멸하고{" "}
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

              <section className="sacrifice-detail-panel" aria-label="제물 확인 및 실행">
                {selectedPiece ? (
                  <>
                    <div className="sacrifice-selected-head">
                      <div className="sacrifice-selected-art">
                        <PieceImage pieceKey={selectedPiece.key} owner={0} name={selectedPiece.name} />
                      </div>
                      <div>
                        <h2>{selectedPiece.name}</h2>
                        <p className="clear-reward-score">
                          기물 점수 {selectedPiece.score}점 · 개체 #{selectedPiece.id}
                        </p>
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
                        <dd>합류 조각 50% 또는 위치 조각 50% (단일 종류 일괄 지급)</dd>
                      </div>
                    </dl>

                    {selectedPiece.deployed ? (
                      <p className="sacrifice-warning-note">
                        시작 포지션에 배치된 기물은 제물로 바칠 수 없습니다.
                      </p>
                    ) : confirmingSacrifice ? (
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
                            onClick={() => setConfirmingSacrifice(false)}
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
                        onClick={() => setConfirmingSacrifice(true)}
                      >
                        제물 바치기 →
                      </button>
                    )}
                  </>
                ) : (
                  <div className="sacrifice-empty-detail">
                    <h2>제물 기물을 선택하세요</h2>
                    <p>
                      인벤토리 보드에서 기물을 선택하면 기물 점수, 랜덤 특수능력, 획득 조각 수량을 확인할 수 있습니다.
                    </p>
                  </div>
                )}
              </section>
            </div>
          )}

          {mode === "enhancement" && (
            <div className="inventory-mode-panel" aria-label="강화방 액션">
              <section className="enhancement-policy-banner" role="status" aria-live="polite">
                <div>
                  <strong>영구 강화 규칙 준비 중</strong>
                  <p>
                    현재 버전에서는 강화방 진입 경로와 확장 지점만 연결되어 있습니다. 강화 방식,
                    필요 자원 및 연계 규칙은 기획 확정 후 적용됩니다.
                  </p>
                </div>
                <span className="enhancement-status-pill">
                  {enhancementEnabled ? "활성화됨" : "규칙 확정 대기"}
                </span>
              </section>

              <section className="sacrifice-detail-panel" aria-label="기물 정보 및 확장 상태">
                {selectedPiece ? (
                  <>
                    <div className="sacrifice-selected-head">
                      <div className="sacrifice-selected-art">
                        <PieceImage pieceKey={selectedPiece.key} owner={0} name={selectedPiece.name} />
                      </div>
                      <div>
                        <h2>{selectedPiece.name}</h2>
                        <p className="clear-reward-score">
                          기물 점수 {selectedPiece.score}점 · 개체 #{selectedPiece.id}
                        </p>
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
                        <dt>영구 강화 상태</dt>
                        <dd>미적용 (향후 영구 강화 슬롯 `permanent_enhancement` 연동 예정)</dd>
                      </div>
                    </dl>

                    <div className="clear-reward-actions">
                      <button
                        type="button"
                        className="secondary"
                        onClick={(event) => {
                          const panel = event.currentTarget.closest(".sacrifice-detail-panel");
                          const rect =
                            panel
                              ?.querySelector<HTMLElement>(".sacrifice-selected-art .piece-image")
                              ?.getBoundingClientRect() ?? null;
                          setInspecting({ owned: selectedPiece, sourceRect: rect });
                        }}
                      >
                        기물 상세 정보 보기
                      </button>
                    </div>
                  </>
                ) : (
                  <div className="sacrifice-empty-detail">
                    <h2>보유 기물을 선택하세요</h2>
                    <p>
                      인벤토리 보드에서 기물을 선택해 기본 정보, 랜덤 특수능력 및 상세 행마법을 확인할 수 있습니다.
                    </p>
                  </div>
                )}
              </section>
            </div>
          )}
        </aside>
        )}
      </div>

      {inspectedPiece && (
        <PieceInspectionScreen
          key={`inventory-${inspectedPiece.id}`}
          piece={inspectedPiece}
          sourceRect={inspecting?.sourceRect ?? null}
          getSourceRect={getSourceRect}
          compendiumPieces={compendiumPieces}
          encounterStatuses={encounterStatuses}
          onClosed={closeInspection}
        />
      )}
    </main>
  );
}
