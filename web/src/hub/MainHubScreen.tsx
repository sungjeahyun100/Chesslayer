import { useCallback, useEffect, useRef, useState } from "react";
import type { CompendiumPiece } from "../Compendium";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type { Piece, ProfileSnapshot } from "../types";
import { DeveloperProfilePanel, type DeveloperCurrencyValues } from "./DeveloperProfilePanel";
import { HubFormationBoard } from "./HubFormationBoard";
import { useFormationDrag } from "./useFormationDrag";

interface InspectTarget {
  piece: Piece;
  sourceRect: DOMRect | null;
  lookupSelector: string;
}

export function MainHubScreen({
  ready,
  hasSave,
  saveNotice,
  snapshot,
  notice,
  error,
  compendiumPieces,
  encounterStatuses,
  developerMode,
  onClearError,
  onUseJoinContract,
  onUsePositionSwap,
  onDeveloperSetCurrencies,
  onDeveloperAddPieces,
  onResume,
  onOpenDungeons,
  onOpenInventory,
  onOpenCompendium,
  onOpenSandbox,
  onOpenTitle,
  onToggleDeveloperMode,
}: {
  ready: boolean;
  hasSave: boolean;
  saveNotice: string;
  snapshot: ProfileSnapshot | null;
  notice: string;
  error: string;
  compendiumPieces: CompendiumPiece[];
  encounterStatuses: StatusCatalogEntry[];
  developerMode: boolean;
  onClearError: () => void;
  onUseJoinContract: (ownedPieceId: number, cell: number) => Promise<boolean>;
  onUsePositionSwap: (fromCell: number, toCell: number) => Promise<boolean>;
  onDeveloperSetCurrencies: (currencies: DeveloperCurrencyValues) => Promise<boolean>;
  onDeveloperAddPieces: (pieceKey: string, count: number) => Promise<boolean>;
  onResume: () => void;
  onOpenDungeons: () => void;
  onOpenInventory: () => void;
  onOpenCompendium: () => void;
  onOpenSandbox: () => void;
  onOpenTitle: () => void;
  onToggleDeveloperMode: () => void;
}) {
  const boardRef = useRef<HTMLDivElement>(null);
  const settingsRef = useRef<HTMLDivElement>(null);

  const [settingsOpen, setSettingsOpen] = useState(false);
  const [hint, setHint] = useState<string | null>(null);
  const [landingCells, setLandingCells] = useState<Set<number>>(() => new Set());
  const [inspection, setInspection] = useState<InspectTarget | null>(null);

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

  useEffect(() => {
    if (!settingsOpen) return;
    const onPointerDown = (event: PointerEvent) => {
      if (settingsRef.current && !settingsRef.current.contains(event.target as Node)) {
        setSettingsOpen(false);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setSettingsOpen(false);
    };
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [settingsOpen]);

  const handleApplied = useCallback((cells: number[]) => {
    setHint(null);
    setLandingCells(new Set(cells));
  }, []);

  const drag = useFormationDrag({
    snapshot,
    boardRef,
    disabled: inspection !== null,
    onUseJoinContract,
    onUsePositionSwap,
    onClearError,
    onHint: setHint,
    onApplied: handleApplied,
  });

  useEffect(() => {
    if (inspection !== null || settingsOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      if (drag.pendingAction || drag.selectedJoinId !== null || drag.selectedSwapCell !== null) {
        event.preventDefault();
        drag.resetSelection();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [inspection, settingsOpen, drag]);

  const inspectPiece = useCallback((piece: Piece, rect: DOMRect | null, lookupSelector: string) => {
    setInspection({ piece, sourceRect: rect, lookupSelector });
  }, []);

  const getInspectSourceRect = useCallback((): DOMRect | null => {
    if (!inspection) return null;
    const el = document.querySelector<HTMLElement>(inspection.lookupSelector);
    return el?.getBoundingClientRect() ?? inspection.sourceRect;
  }, [inspection]);

  const joinShards = snapshot?.currencies.join_shards ?? 0;
  const positionShards = snapshot?.currencies.position_shards ?? 0;
  const joinContracts = snapshot?.currencies.join_contracts ?? 0;
  const positionSwaps = snapshot?.currencies.position_swaps ?? 0;
  const inventoryCount = snapshot?.inventory.length ?? 0;

  return (
    <main className="main-hub-screen" aria-label="메인 허브">
      {saveNotice && (
        <p className="save-notice" role="status">
          {saveNotice}
        </p>
      )}
      {notice && (
        <p className="save-notice" role="status">
          {notice}
        </p>
      )}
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

      <div className="hub-main-stage">
        <div className="profile-currencies hub-board-currencies" aria-label="영구 재화">
          <div className={`currency-badge ${joinContracts <= 0 ? "is-empty" : ""}`}>
            <span>합류 계약서</span>
            <strong data-testid="join-contracts-count">{joinContracts}장</strong>
          </div>
          <div className={`currency-badge ${positionSwaps <= 0 ? "is-empty" : ""}`}>
            <span>위치 교환서</span>
            <strong data-testid="position-swaps-count">{positionSwaps}장</strong>
          </div>
          <div className={`currency-badge ${joinShards <= 0 ? "is-empty" : ""}`}>
            <span>합류 조각</span>
            <strong data-testid="join-shards-count">{joinShards}개</strong>
          </div>
          <div className={`currency-badge ${positionShards <= 0 ? "is-empty" : ""}`}>
            <span>위치 조각</span>
            <strong data-testid="position-shards-count">{positionShards}개</strong>
          </div>
        </div>
        <div className="hub-board-column">
          <h1 className="hub-board-title">부대 편성</h1>
          <HubFormationBoard
            snapshot={snapshot}
            compendiumPieces={compendiumPieces}
            boardRef={boardRef}
            drag={drag}
            landingCells={landingCells}
            inspectingPieceId={inspection?.piece.id ?? null}
            onInspectPiece={inspectPiece}
            onHint={setHint}
          />
          <p className="hub-board-caption">
            기물 드래그/클릭으로 위치 이동 · 빈 칸 클릭으로 보유 기물 합류 · 우클릭으로 상세 정보
          </p>
        </div>

        <nav className="hub-side-menu" aria-label="허브 메뉴">
          {ready && hasSave && (
            <button
              type="button"
              className="resume-button hub-menu-btn is-resume"
              onClick={onResume}
            >
              <span>저장된 원정 이어하기</span>
              <span aria-hidden="true">→</span>
            </button>
          )}
          <button
            type="button"
            className="primary hub-menu-btn is-primary"
            disabled={!ready}
            onClick={onOpenDungeons}
          >
            <span>던전</span>
            <span aria-hidden="true">→</span>
          </button>
          <button
            type="button"
            className="resume-button hub-menu-btn"
            disabled={!ready}
            onClick={onOpenInventory}
          >
            <span>인벤토리</span>
            <span className="hub-menu-count">보유 {inventoryCount}기</span>
          </button>
          <button
            type="button"
            className="resume-button hub-menu-btn"
            disabled={!ready}
            onClick={onOpenCompendium}
          >
            <span>도감</span>
            <span aria-hidden="true">→</span>
          </button>
          <div className="hub-settings-wrap" ref={settingsRef}>
            <button
              type="button"
              className="resume-button hub-menu-btn"
              aria-expanded={settingsOpen}
              aria-haspopup="menu"
              onClick={() => setSettingsOpen((open) => !open)}
            >
              <span>설정</span>
              <span aria-hidden="true">{settingsOpen ? "▴" : "▾"}</span>
            </button>
            {settingsOpen && (
              <div className="hub-settings-menu" role="menu" aria-label="설정 메뉴">
                <button
                  type="button"
                  role="menuitemcheckbox"
                  aria-checked={developerMode}
                  aria-pressed={developerMode}
                  onClick={onToggleDeveloperMode}
                >
                  <span>개발자 모드</span>
                  <strong>{developerMode ? "켜짐" : "꺼짐"}</strong>
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setSettingsOpen(false);
                    window.location.assign("./expedition-debugger.html");
                  }}
                >
                  <span>원정 레코드</span>
                  <small>↗</small>
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setSettingsOpen(false);
                    window.location.assign("./battle-simulator.html");
                  }}
                >
                  <span>전투 레코드</span>
                  <small>↗</small>
                </button>
                <button
                  type="button"
                  role="menuitem"
                  disabled={!ready}
                  onClick={() => {
                    setSettingsOpen(false);
                    onOpenSandbox();
                  }}
                >
                  <span>기물 테스트</span>
                  <small>↗</small>
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setSettingsOpen(false);
                    onOpenTitle();
                  }}
                >
                  <span>타이틀 화면으로 돌아가기</span>
                  <small>←</small>
                </button>
              </div>
            )}
          </div>
        </nav>
      </div>

      {drag.overlay}

      {inspection && (
        <PieceInspectionScreen
          key={inspection.piece.id}
          piece={inspection.piece}
          sourceRect={inspection.sourceRect}
          getSourceRect={getInspectSourceRect}
          compendiumPieces={compendiumPieces}
          encounterStatuses={encounterStatuses}
          onClosed={() => setInspection(null)}
        />
      )}
    </main>
  );
}
