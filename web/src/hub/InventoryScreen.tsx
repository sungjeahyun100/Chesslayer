import { useCallback, useEffect, useMemo, useRef, useState } from "react";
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
  EnhancePieceResult,
  OwnedPieceView,
  Piece,
  ProfileSnapshot,
  SacrificeResult,
} from "../types";
import { DeveloperProfilePanel, type DeveloperCurrencyValues } from "./DeveloperProfilePanel";
import { HubFormationBoard } from "./HubFormationBoard";
import { PermanentUpgradeScreen } from "./PermanentUpgradeScreen";
import { useFormationDrag } from "./useFormationDrag";

const BOARD_SLOTS = 64;

export type InventoryRoomMode = "inventory" | "join" | "sacrifice" | "enhancement";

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
          "원정에서 획득한 모든 기물이 보관됩니다. 보드에서 기물을 선택해 정보를 확인하거나 합류·제물방·강화방 모드로 전환하세요.",
        boardHint: "칸을 클릭해 정보 확인 · 우클릭으로 상세창 열기",
      };
    case "join":
      return {
        eyebrow: "CHESSLAYER · SQUAD JOIN",
        title: "합류",
        subtitle:
          "인벤토리의 미배치 기물을 부대 보드의 빈 칸으로 드래그하거나 선택해 시작 포지션에 합류시키세요.",
        boardHint: "미배치 기물을 부대 보드로 드래그하거나 클릭해 선택 · 우클릭으로 상세창",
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
          "인벤토리 보드 위에서 강화할 기물을 누르면 해당 기물의 테크트리가 열립니다. 인벤토리의 다른 미배치 기물 최대 3기를 재료로 투입해 강화를 시도하세요.",
        boardHint: "보드에서 강화할 기물을 클릭하면 테크트리가 열립니다",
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
  onUseJoinContract,
  onUsePositionSwap,
  onSacrificePiece,
  onExchangeContract,
  onEnhancePiece,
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
  onUseJoinContract: (ownedPieceId: number, cell: number) => Promise<boolean>;
  onUsePositionSwap: (fromCell: number, toCell: number) => Promise<boolean>;
  onSacrificePiece: (ownedPieceId: number) => Promise<SacrificeResult | null>;
  onExchangeContract: (contractKind: ContractKind) => Promise<ContractExchangeResult | null>;
  onEnhancePiece: (
    targetPieceId: number,
    targetKind: number,
    materialPieceIds: number[],
  ) => Promise<EnhancePieceResult | null>;
  onDeveloperSetCurrencies: (currencies: DeveloperCurrencyValues) => Promise<boolean>;
  onDeveloperAddPieces: (pieceKey: string, count: number) => Promise<boolean>;
  onBack: () => void;
}) {
  const squadBoardRef = useRef<HTMLDivElement>(null);
  const [mode, setMode] = useState<InventoryRoomMode>(initialMode);
  const inventory = snapshot?.inventory ?? [];
  const totalPages = Math.max(1, Math.ceil(inventory.length / BOARD_SLOTS));
  const [rawPage, setRawPage] = useState(0);
  const page = Math.min(rawPage, totalPages - 1);
  const [selectedPieceId, setSelectedPieceId] = useState<number | null>(null);
  const [confirmingSacrifice, setConfirmingSacrifice] = useState(false);
  const [busy, setBusy] = useState(false);
  const [hint, setHint] = useState<string | null>(null);
  const [landingCells, setLandingCells] = useState<Set<number>>(() => new Set());
  const [lastSacrifice, setLastSacrifice] = useState<SacrificeResult | null>(null);
  const [lastExchange, setLastExchange] = useState<ContractExchangeResult | null>(null);
  const [inspecting, setInspecting] = useState<{
    piece: Piece;
    sourceRect: DOMRect | null;
    lookupSelector?: string;
  } | null>(null);
  const [enhancingTarget, setEnhancingTarget] = useState<{
    pieceId: number;
    entryRect: DOMRect | null;
  } | null>(null);

  useEffect(() => {
    if (!hint) return;
    const id = window.setTimeout(() => setHint(null), 3000);
    return () => window.clearTimeout(id);
  }, [hint]);

  useEffect(() => {
    if (landingCells.size === 0) return;
    const id = window.setTimeout(() => setLandingCells(new Set()), 450);
    return () => window.clearTimeout(id);
  }, [landingCells]);

  const handleJoinApplied = useCallback((cells: number[]) => {
    setHint(null);
    setLandingCells(new Set(cells));
  }, []);

  const drag = useFormationDrag({
    snapshot,
    boardRef: squadBoardRef,
    disabled: mode !== "join" || inspecting !== null || enhancingTarget !== null,
    onUseJoinContract,
    onUsePositionSwap,
    onClearError,
    onHint: setHint,
    onApplied: handleJoinApplied,
  });

  useEffect(() => {
    if (mode !== "join" || inspecting !== null || enhancingTarget !== null) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      if (drag.pendingAction || drag.selectedJoinId !== null || drag.selectedSwapCell !== null) {
        event.preventDefault();
        drag.resetSelection();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [mode, inspecting, enhancingTarget, drag]);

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

  const inspectedPiece = inspecting?.piece ?? null;

  const closeInspection = useCallback(() => setInspecting(null), []);
  const getSourceRect = useCallback(() => {
    if (!inspecting) return null;
    if (inspecting.lookupSelector) {
      const el = document.querySelector<HTMLElement>(inspecting.lookupSelector);
      if (el) return el.getBoundingClientRect();
    }
    return inspecting.sourceRect;
  }, [inspecting]);

  const inspectOwnedPiece = useCallback(
    (owned: OwnedPieceView, sourceRect: DOMRect | null) => {
      const spec = compendiumByKind.get(owned.kind);
      const deployedCell = deployedCellByOwnedId.get(owned.id);
      const piece = buildSyntheticInspectPiece({
        id: 870000 + owned.id,
        kind: owned.kind,
        key: owned.key,
        name: owned.name,
        description: spec?.description ?? "",
        square:
          deployedCell !== undefined
            ? `${cellSquareName(deployedCell).toUpperCase()} 배치됨`
            : "인벤토리",
        cell: deployedCell ?? 35,
        spec,
        randomAbilities: owned.random_abilities,
      });
      setInspecting({ piece, sourceRect });
    },
    [compendiumByKind, deployedCellByOwnedId],
  );

  const inspectSquadPiece = useCallback((piece: Piece, sourceRect: DOMRect | null, lookupSelector: string) => {
    setInspecting({ piece, sourceRect, lookupSelector });
  }, []);

  const canAffordJoin = currencies.join_shards >= exchangeRates.join_contract_cost;
  const canAffordPosition = currencies.position_shards >= exchangeRates.position_contract_cost;

  const switchMode = (nextMode: InventoryRoomMode) => {
    onClearError();
    drag.resetSelection();
    setHint(null);
    setMode(nextMode);
    setConfirmingSacrifice(false);
    setEnhancingTarget(null);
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
      {hint && (
        <p className="hub-hint-banner" role="status">
          {hint}
        </p>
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
              aria-selected={mode === "join"}
              className={`inventory-mode-tab${mode === "join" ? " is-active" : ""}`}
              onClick={() => switchMode("join")}
            >
              합류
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
                  const isJoinSelected = mode === "join" && owned !== null && drag.selectedJoinId === owned.id;
                  const isSelected =
                    mode === "join"
                      ? isJoinSelected
                      : owned !== null && selectedPiece?.id === owned.id;
                  const isJoinDraggable =
                    mode === "join" && owned !== null && !owned.deployed && currencies.join_contracts > 0;
                  const isJoinBlocked = mode === "join" && owned !== null && owned.deployed;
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
                        isJoinDraggable ? "is-join-draggable" : "",
                        isJoinBlocked ? "is-join-blocked" : "",
                        isSacrificeTarget ? "is-sacrifice-target" : "",
                        isSacrificeBlocked ? "is-sacrifice-blocked" : "",
                        isEnhancementTarget ? "is-enhancement-target" : "",
                      ]
                        .filter(Boolean)
                        .join(" ")}
                      onPointerDown={(event) => {
                        if (mode !== "join" || !owned || owned.deployed) return;
                        drag.startJoinDrag(event, owned);
                      }}
                      onDragStart={(event) => event.preventDefault()}
                      onClick={(event) => {
                        if (mode === "join") {
                          if (drag.consumeSuppressedClick()) return;
                          if (!owned) return;
                          setSelectedPieceId(owned.id);
                          drag.selectInventoryPiece(owned, event.currentTarget);
                          return;
                        }
                        if (!owned) return;
                        setSelectedPieceId(owned.id);
                        setConfirmingSacrifice(false);
                        if (mode === "enhancement") {
                          const boardEl = event.currentTarget.closest(".board");
                          const pieceEl =
                            boardEl?.querySelector<HTMLElement>(
                              `.piece[data-cell="${cell}"] .piece-image`,
                            ) ?? event.currentTarget;
                          setEnhancingTarget({
                            pieceId: owned.id,
                            entryRect: pieceEl.getBoundingClientRect(),
                          });
                        }
                      }}
                      onContextMenu={(event) => {
                        if (!owned) return;
                        event.preventDefault();
                        const boardEl = event.currentTarget.closest(".board");
                        const pieceEl =
                          boardEl?.querySelector<HTMLElement>(
                            `.piece[data-cell="${cell}"] .piece-image`,
                          ) ?? event.currentTarget;
                        inspectOwnedPiece(owned, pieceEl.getBoundingClientRect());
                      }}
                    />
                  );
                }}
                pieces={
                  <div className="piece-layer">
                    {boardPieces.map(({ cell, owned, piece }) => {
                      const isSelected =
                        mode === "join"
                          ? drag.selectedJoinId === owned.id
                          : selectedPiece?.id === owned.id;
                      const isJoinDragSource =
                        mode === "join" && drag.isDragging && drag.draggingOwnedId === owned.id;
                      const isBlockedDimmed =
                        (mode === "sacrifice" || mode === "join") && owned.deployed;
                      return (
                        <div
                          key={owned.id}
                          className={[
                            "expedition-board-piece-wrap",
                            isSelected ? "is-hovered" : "",
                            isJoinDragSource ? "is-drag-source-fade" : "",
                            isBlockedDimmed ? "is-sacrifice-dimmed" : "",
                          ]
                            .filter(Boolean)
                            .join(" ")}
                        >
                          <BoardPiece
                            piece={piece}
                            usesMoveRights={false}
                            inspectHidden={inspecting?.piece.id === piece.id}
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
          {mode === "join" && (
            <section className="inventory-squad-panel" aria-label="부대 보드">
              <div className="inventory-board-toolbar">
                <div>
                  <strong>부대 보드 · 시작 포지션 {snapshot?.starting_position.length ?? 0}기</strong>
                  <span className="inventory-board-hint">
                    빈 칸에 드래그/클릭해 합류 · 배치 기물 드래그로 위치 이동
                  </span>
                </div>
                <div className="inventory-join-currencies" aria-label="계약서 보유 현황">
                  <span className={`inventory-join-pill${currencies.join_contracts <= 0 ? " is-empty" : ""}`}>
                    합류 계약서{" "}
                    <strong data-testid="inventory-join-contracts-count">
                      {currencies.join_contracts}장
                    </strong>
                  </span>
                  <span className={`inventory-join-pill${currencies.position_swaps <= 0 ? " is-empty" : ""}`}>
                    위치 교환서{" "}
                    <strong data-testid="inventory-position-swaps-count">
                      {currencies.position_swaps}장
                    </strong>
                  </span>
                </div>
              </div>

              <HubFormationBoard
                snapshot={snapshot}
                compendiumPieces={compendiumPieces}
                boardRef={squadBoardRef}
                drag={drag}
                landingCells={landingCells}
                inspectingPieceId={inspecting?.piece.id ?? null}
                enableEmptyCellJoinPicker={false}
                onInspectPiece={inspectSquadPiece}
                onHint={setHint}
              />
            </section>
          )}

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
                  <strong>영구 기물 강화</strong>
                  <p>
                    보드에서 기물을 클릭하면 해당 기물의 테크트리가 열립니다. 미배치 기물 최대
                    3기를 재료로 투입하며, 성공 확률은 재료 기물 점수 합계의 2배(%)입니다. 성공 시
                    랜덤 특성 1종이 추가 부여되고, 실패 시 재료만 소멸합니다.
                  </p>
                </div>
                <span className="enhancement-status-pill">
                  {enhancementEnabled ? "강화 가능" : "비활성"}
                </span>
              </section>

              <section className="sacrifice-detail-panel" aria-label="기물 정보 및 강화 진입">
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
                        <dt>강화 안내</dt>
                        <dd>
                          인벤토리의 미배치 기물을 최대 3기까지 재료로 소모해 상위 기물로 영구
                          강화합니다.
                        </dd>
                      </div>
                    </dl>

                    <div className="clear-reward-actions">
                      <button
                        type="button"
                        className="primary"
                        onClick={(event) => {
                          const panel = event.currentTarget.closest(".sacrifice-detail-panel");
                          const rect =
                            panel
                              ?.querySelector<HTMLElement>(".sacrifice-selected-art .piece-image")
                              ?.getBoundingClientRect() ?? null;
                          setEnhancingTarget({ pieceId: selectedPiece.id, entryRect: rect });
                        }}
                      >
                        강화 테크트리 열기 →
                      </button>
                      <button
                        type="button"
                        className="secondary"
                        onClick={(event) => {
                          const panel = event.currentTarget.closest(".sacrifice-detail-panel");
                          const rect =
                            panel
                              ?.querySelector<HTMLElement>(".sacrifice-selected-art .piece-image")
                              ?.getBoundingClientRect() ?? null;
                          inspectOwnedPiece(selectedPiece, rect);
                        }}
                      >
                        기물 상세 정보 보기
                      </button>
                    </div>
                  </>
                ) : (
                  <div className="sacrifice-empty-detail">
                    <h2>강화할 기물을 선택하세요</h2>
                    <p>
                      인벤토리 보드에서 기물을 클릭하면 해당 기물의 테크트리가 열립니다.
                    </p>
                  </div>
                )}
              </section>
            </div>
          )}
        </aside>
        )}
      </div>

      {mode === "join" && drag.overlay}

      {enhancingTarget && snapshot && (
        <PermanentUpgradeScreen
          snapshot={snapshot}
          pieceId={enhancingTarget.pieceId}
          entryRect={enhancingTarget.entryRect}
          compendiumPieces={compendiumPieces}
          encounterStatuses={encounterStatuses}
          onEnhancePiece={onEnhancePiece}
          onBack={() => setEnhancingTarget(null)}
        />
      )}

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
