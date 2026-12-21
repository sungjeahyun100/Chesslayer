import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CompendiumPiece } from "../Compendium";
import { BoardPiece } from "../board/BoardPiece";
import { BoardFrame, BoardSquare, ChessBoard } from "../board/ChessBoard";
import { cellSquareName } from "../board/boardCoords";
import { PieceImage } from "../PieceImage";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import { randomAbilityCategoryLabels } from "../components/pieceInfo";
import { buildSyntheticInspectPiece } from "../expedition/expeditionView";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type {
  DeveloperFormationAction,
  DeveloperInventoryAction,
  EnhancePieceResult,
  OwnedPieceView,
  Piece,
  ProfileSnapshot,
  RerollAbilityResult,
} from "../types";
import { DeveloperProfilePanel, type DeveloperCurrencyValues } from "./DeveloperProfilePanel";
import { HubFormationBoard } from "./HubFormationBoard";
import { PermanentUpgradeScreen } from "./PermanentUpgradeScreen";
import { useFormationDrag } from "./useFormationDrag";
import { SacrificeRoomScreen } from "./SacrificeRoomScreen";

const BOARD_SLOTS = 64;

export type InventoryRoomMode = "inventory" | "join" | "sacrifice" | "enhancement";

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
          "인벤토리의 미배치 기물을 부대 보드로 드래그하거나 선택해 합류·교체하고, 배치된 기물은 인벤토리 보드로 되돌리세요.",
        boardHint: "미배치 기물 드래그·선택으로 합류 · 배치 기물 클릭으로 해제 준비",
      };
    case "sacrifice":
      return {
        eyebrow: "CHESSLAYER · SACRIFICE ROOM",
        title: "제물방",
        subtitle:
          "미배치 기물 1~3기를 제물로 바쳐 대상 기물의 랜덤 특수능력 1~3개를 새로 추첨합니다.",
        boardHint: "대상 기물 선택 후 제물 1~3기를 올려 재추첨 · 우클릭으로 상세창",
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
  onReturnStartingPiece,
  onRerollRandomAbilities,
  onEnhancePiece,
  onDeveloperSetCurrencies,
  onDeveloperAddPieces,
  onDeveloperFormationAction,
  onDeveloperInventoryAction,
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
  onReturnStartingPiece: (cell: number) => Promise<boolean>;
  onRerollRandomAbilities: (
    targetPieceId: number,
    sacrificePieceIds: number[],
  ) => Promise<RerollAbilityResult | null>;
  onEnhancePiece: (
    targetPieceId: number,
    targetKind: number,
    materialPieceIds: number[],
  ) => Promise<EnhancePieceResult | null>;
  onDeveloperSetCurrencies: (currencies: DeveloperCurrencyValues) => Promise<boolean>;
  onDeveloperAddPieces: (pieceKey: string, count: number) => Promise<boolean>;
  onDeveloperFormationAction: (action: DeveloperFormationAction) => Promise<boolean>;
  onDeveloperInventoryAction: (action: DeveloperInventoryAction) => Promise<boolean>;
  onBack: () => void;
}) {
  const squadBoardRef = useRef<HTMLDivElement>(null);
  const inventoryBoardRef = useRef<HTMLDivElement>(null);
  const [mode, setMode] = useState<InventoryRoomMode>(initialMode);
  const inventory = snapshot?.inventory ?? [];
  const totalPages = Math.max(1, Math.ceil(inventory.length / BOARD_SLOTS));
  const [rawPage, setRawPage] = useState(0);
  const page = Math.min(rawPage, totalPages - 1);
  const [selectedPieceId, setSelectedPieceId] = useState<number | null>(null);
  const [hint, setHint] = useState<string | null>(null);
  const [landingCells, setLandingCells] = useState<Set<number>>(() => new Set());
  const [deleteConfirm, setDeleteConfirm] = useState<
    { kind: "piece"; piece: OwnedPieceView } | { kind: "all" } | null
  >(null);
  const [devDeleteBusy, setDevDeleteBusy] = useState(false);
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
    if (!developerMode || mode !== "inventory") {
      setDeleteConfirm(null);
    }
  }, [developerMode, mode]);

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
    inventoryBoardRef,
    disabled: mode !== "join" || inspecting !== null || enhancingTarget !== null,
    onUseJoinContract,
    onUsePositionSwap,
    onReturnStartingPiece,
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
            combatPreview: owned.combat_preview,
          }),
        };
      }),
    [compendiumByKind, deployedCellByOwnedId, pageItems],
  );

  const selectedPiece: OwnedPieceView | null = useMemo(
    () => inventory.find((piece) => piece.id === selectedPieceId) ?? pageItems[0] ?? null,
    [inventory, pageItems, selectedPieceId],
  );

  const selectedSquadSlot = useMemo(() => {
    if (drag.selectedSwapCell === null) return null;
    return (
      (snapshot?.starting_position ?? []).find((slot) => slot.cell === drag.selectedSwapCell) ??
      null
    );
  }, [drag.selectedSwapCell, snapshot?.starting_position]);

  const canClickToReturn =
    mode === "join" && selectedSquadSlot !== null && !selectedSquadSlot.royal;
  const isReturnTargetActive =
    mode === "join" && (drag.canReturnDraggedSlot || canClickToReturn);

  const boardSelectionId = mode === "join"
    ? (drag.selectedJoinId ?? selectedSquadSlot?.owned_piece_id ?? null)
    : selectedPiece?.id;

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
        combatPreview: owned.combat_preview,
      });
      setInspecting({ piece, sourceRect });
    },
    [compendiumByKind, deployedCellByOwnedId],
  );

  const inspectSquadPiece = useCallback((piece: Piece, sourceRect: DOMRect | null, lookupSelector: string) => {
    setInspecting({ piece, sourceRect, lookupSelector });
  }, []);

  const switchMode = (nextMode: InventoryRoomMode) => {
    onClearError();
    drag.resetSelection();
    setHint(null);
    setMode(nextMode);
    setEnhancingTarget(null);
  };

  async function handleConfirmDeveloperDelete() {
    if (!deleteConfirm || devDeleteBusy) return;
    onClearError();
    setDevDeleteBusy(true);
    try {
      const ok = await onDeveloperInventoryAction(
        deleteConfirm.kind === "piece"
          ? { type: "remove_piece", pieceId: deleteConfirm.piece.id }
          : { type: "clear" },
      );
      if (ok) {
        if (deleteConfirm.kind === "piece") {
          setHint(`${deleteConfirm.piece.name}을(를) 인벤토리에서 삭제했습니다.`);
          setSelectedPieceId((current) => (current === deleteConfirm.piece.id ? null : current));
        } else {
          setHint("인벤토리의 모든 기물을 삭제했습니다.");
          setSelectedPieceId(null);
        }
        setDeleteConfirm(null);
      }
    } finally {
      setDevDeleteBusy(false);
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
              제물방 · 재추첨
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
        {mode === "sacrifice" ? (
          <SacrificeRoomScreen
            inventory={inventory}
            onReroll={onRerollRandomAbilities}
            onInspectPiece={inspectOwnedPiece}
          />
        ) : (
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

          {developerMode && mode === "inventory" && (
            <div
              className="dev-board-toolbar"
              role="region"
              aria-label="개발자 모드 인벤토리 도구"
            >
              <div className="dev-board-toolbar-main">
                <span className="dev-badge">DEV</span>
                <p className="dev-board-shortcut-hint">
                  좌클릭: 기물 삭제 · 삭제 전 확인 · 되돌릴 수 없음
                </p>
                <div className="dev-board-toolbar-actions">
                  <button
                    type="button"
                    className="dev-board-btn is-danger"
                    disabled={devDeleteBusy || inventory.length === 0}
                    onClick={() => setDeleteConfirm({ kind: "all" })}
                  >
                    전체삭제
                  </button>
                </div>
              </div>
              {deleteConfirm && (
                <div
                  className="sacrifice-confirm-box"
                  role="alertdialog"
                  aria-label={
                    deleteConfirm.kind === "piece"
                      ? "기물 삭제 확인"
                      : "인벤토리 전체 삭제 확인"
                  }
                >
                  <p>
                    {deleteConfirm.kind === "piece" ? (
                      <>
                        정말 <strong>{deleteConfirm.piece.name}</strong> 기물을 인벤토리에서
                        삭제하시겠습니까?{" "}
                        {deleteConfirm.piece.deployed &&
                          "시작 진영 배치도 함께 해제되며 "}
                        되돌릴 수 없습니다.
                      </>
                    ) : (
                      <>
                        정말 인벤토리의 모든 기물 <strong>{inventory.length}기</strong>를
                        삭제하시겠습니까? 시작 진영에 배치된 기물도 함께 삭제되며 되돌릴 수
                        없습니다.
                      </>
                    )}
                  </p>
                  <div className="sacrifice-confirm-actions">
                    <button
                      type="button"
                      className="secondary"
                      disabled={devDeleteBusy}
                      onClick={() => setDeleteConfirm(null)}
                    >
                      취소
                    </button>
                    <button
                      type="button"
                      className="primary danger"
                      disabled={devDeleteBusy}
                      onClick={() => void handleConfirmDeveloperDelete()}
                    >
                      {devDeleteBusy
                        ? "삭제 중..."
                        : deleteConfirm.kind === "piece"
                          ? "삭제 확인"
                          : "전체 삭제 확인"}
                    </button>
                  </div>
                </div>
              )}
            </div>
          )}

          <div className="expedition-board-stage-wrap inventory-board-stage-wrap">
            <BoardFrame
              showCoords={false}
              frameRef={inventoryBoardRef}
              className={[
                "inventory-board-frame",
                isReturnTargetActive ? "is-return-drop-target" : "",
                mode === "join" && drag.isReturningToInventory ? "is-return-drop-hover" : "",
              ]
                .filter(Boolean)
                .join(" ")}
            >
              <ChessBoard
                role="grid"
                aria-label="8x8 인벤토리 보관 보드"
                renderSquare={(cell) => {
                  const owned = pageItems[cell] ?? null;
                  const isSelected = owned !== null && boardSelectionId === owned.id;
                  const isJoinDraggable =
                    mode === "join" && owned !== null && !owned.deployed;
                  const isJoinDeployed = mode === "join" && owned !== null && owned.deployed;
                  const isReturnEmptyTarget = owned === null && canClickToReturn;
                  const isEnhancementTarget = mode === "enhancement" && owned !== null;

                  return (
                    <BoardSquare
                      key={cell}
                      cell={cell}
                      role="gridcell"
                      disabled={owned === null && !isReturnEmptyTarget}
                      data-inventory-slot={cell}
                      data-owned-piece-id={owned?.id}
                      aria-selected={isSelected}
                      aria-label={
                        owned
                          ? `${owned.name} (ID ${owned.id})${isJoinDeployed ? " · 배치 중" : ""}`
                          : isReturnEmptyTarget
                            ? "선택한 기물을 인벤토리로 되돌리기"
                            : `빈 보관 칸 ${cell + 1}`
                      }
                      className={[
                        "inventory-board-square",
                        owned ? "has-piece" : "is-empty",
                        isSelected ? "selected is-selected" : "",
                        owned?.deployed ? "is-deployed" : "",
                        isJoinDraggable ? "is-join-draggable" : "",
                        isJoinDeployed ? "is-join-deployed" : "",
                        isReturnEmptyTarget ? "is-return-empty-target" : "",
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
                        if (developerMode && mode === "inventory") {
                          if (!owned) return;
                          setSelectedPieceId(owned.id);
                          setDeleteConfirm({ kind: "piece", piece: owned });
                          return;
                        }
                        if (mode === "join") {
                          if (drag.consumeSuppressedClick()) return;
                          if (!owned) {
                            if (isReturnEmptyTarget) {
                              void drag.returnSelectedPiece();
                            }
                            return;
                          }
                          setSelectedPieceId(owned.id);
                          drag.selectInventoryPiece(owned, event.currentTarget);
                          return;
                        }
                        if (!owned) return;
                        setSelectedPieceId(owned.id);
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
                      const isSelected = boardSelectionId === owned.id;
                      const isJoinDragSource =
                        mode === "join" && drag.isDragging && drag.draggingOwnedId === owned.id;
                      const isBlockedDimmed = mode === "join" && owned.deployed;
                      return (
                        <div
                          key={owned.id}
                          className={[
                            "expedition-board-piece-wrap",
                            isSelected ? "is-hovered" : "",
                            isJoinDragSource ? "is-drag-source-fade" : "",
                            isBlockedDimmed ? "is-join-blocked" : "",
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
            {mode === "join" && drag.isReturningToInventory && (
              <div className="inventory-return-drop-badge" aria-hidden="true">
                놓아서 인벤토리로 되돌리기
              </div>
            )}
          </div>
        </section>
        )}

        {mode !== "inventory" && mode !== "sacrifice" && (
        <aside className="inventory-detail-panel" aria-label="선택된 기물 및 모드 액션">
          {mode === "join" && (
            <section className="inventory-squad-panel" aria-label="부대 보드">
              <div className="inventory-board-toolbar">
                <div>
                  <strong>부대 보드 · 시작 포지션 {snapshot?.starting_position.length ?? 0}기</strong>
                  <span className="inventory-board-hint">
                    보유 기물을 배치·교체 · 배치 기물을 인벤토리로 드래그하거나 선택해 해제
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
                enableJoinPicker={false}
                developerMode={developerMode}
                onDeveloperFormationAction={onDeveloperFormationAction}
                onInspectPiece={inspectSquadPiece}
                onHint={setHint}
              />
            </section>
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
                                .map((ab) => `${randomAbilityCategoryLabels[ab.category]} · ${ab.icon} ${ab.name} (${ab.description})`)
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
