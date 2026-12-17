import { useCallback, useEffect, useRef, useState } from "react";
import type { CompendiumPiece } from "../Compendium";
import { cellSquareName } from "../board/boardCoords";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import { movementInfo } from "../components/pieceInfo";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type { Piece, ProfileSnapshot } from "../types";
import { HubFormationBoard, type HubHoverInfo } from "./HubFormationBoard";
import { HubInventoryDock } from "./HubInventoryDock";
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
  onResume,
  onOpenDungeons,
  onOpenInventory,
  onOpenSacrifice,
  onOpenEnhancement,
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
  onResume: () => void;
  onOpenDungeons: () => void;
  onOpenInventory: () => void;
  onOpenSacrifice: () => void;
  onOpenEnhancement: () => void;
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
  const [hoveredBoard, setHoveredBoard] = useState<HubHoverInfo | null>(null);
  const [hoveredInventory, setHoveredInventory] = useState<Piece | null>(null);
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
  const startingSlots = snapshot?.starting_position ?? [];
  const hoveredPiece = hoveredBoard?.piece ?? hoveredInventory ?? null;
  const hoveredMove = hoveredPiece ? movementInfo(hoveredPiece) : null;

  return (
    <main className="main-hub-screen" aria-label="메인 허브">
      <header className="main-hub-header">
        <div className="main-hub-title">
          <p className="eyebrow">CHESSLAYER · MAIN HUB</p>
          <h1>메인 허브</h1>
          <p className="main-hub-subtitle">
            시작 포지션과 영구 인벤토리를 정비하고 도전할 던전을 선택하세요.
          </p>
        </div>

        <div className="main-hub-controls">
          <div className="profile-currencies" aria-label="영구 재화">
            <div className={`currency-badge ${joinContracts <= 0 ? "is-empty" : ""}`}>
              <span>합류 계약서</span>
              <strong data-testid="join-contracts-count">{joinContracts}장</strong>
            </div>
            <div className={`currency-badge ${positionSwaps <= 0 ? "is-empty" : ""}`}>
              <span>위치 교환서</span>
              <strong data-testid="position-swaps-count">{positionSwaps}장</strong>
            </div>
          </div>

          <nav className="main-hub-nav" aria-label="허브 메뉴">
            {ready && hasSave && (
              <button type="button" className="resume-button hub-resume-btn" onClick={onResume}>
                저장된 원정 이어하기 →
              </button>
            )}
            <button
              type="button"
              className="primary hub-dungeons-btn"
              disabled={!ready}
              onClick={onOpenDungeons}
            >
              던전 →
            </button>
            <button
              type="button"
              className="resume-button"
              disabled={!ready}
              onClick={onOpenInventory}
            >
              인벤토리
            </button>
            <button
              type="button"
              className="resume-button"
              disabled={!ready}
              onClick={onOpenCompendium}
            >
              도감
            </button>
            <div className="hub-settings-wrap" ref={settingsRef}>
              <button
                type="button"
                className="resume-button"
                aria-expanded={settingsOpen}
                aria-haspopup="menu"
                onClick={() => setSettingsOpen((open) => !open)}
              >
                설정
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
      </header>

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

      <div className="expedition-rest-stage-grid hub-stage-grid">
        <aside className="expedition-rest-left-column" aria-label="시작 포지션 정보">
          <div className="expedition-rest-roster-summary">
            <span className="expedition-rest-summary-eyebrow">시작 포지션</span>
            <div className="expedition-rest-summary-pills">
              <span className="expedition-rest-pill is-alive">배치 기물 {startingSlots.length}기</span>
              <span className="expedition-rest-pill">보유 기물 {snapshot?.inventory.length ?? 0}기</span>
            </div>
            <ul className="hub-starting-slot-list">
              {startingSlots.map((slot) => (
                <li key={slot.cell}>
                  <span>
                    <code>{cellSquareName(slot.cell).toUpperCase()}</code> {slot.name}
                    {slot.royal ? " ★" : ""}
                  </span>
                </li>
              ))}
            </ul>
          </div>

          <div className="expedition-rest-hover-card" aria-live="polite">
            {hoveredPiece ? (
              <>
                <div className="expedition-rest-hover-head">
                  <strong>{hoveredPiece.name}</strong>
                  <span>{hoveredBoard?.square ? hoveredBoard.square.toUpperCase() : "보관 중"}</span>
                </div>
                <div className="expedition-rest-hover-badges">
                  {hoveredPiece.royal && <span className="expedition-mini-tag is-royal">★ 로얄</span>}
                  {hoveredPiece.stats && (
                    <span className="expedition-mini-tag">
                      ♥{hoveredPiece.stats.health} ⚔{hoveredPiece.stats.attack}
                    </span>
                  )}
                  {hoveredPiece.move_mana_cost != null && (
                    <span className="expedition-mini-tag">마나 {hoveredPiece.move_mana_cost}</span>
                  )}
                </div>
                {hoveredMove && <p className="expedition-rest-hover-move">{hoveredMove.movement}</p>}
                <small className="expedition-rest-hover-hint">
                  {hoveredBoard?.slot
                    ? "드래그: 위치 이동/교환 · 우클릭: 상세 정보"
                    : "드래그: 보드에 합류 · 우클릭: 상세 정보"}
                </small>
              </>
            ) : (
              <div className="expedition-rest-hover-idle">
                <strong>시작 포지션 편성</strong>
                <p>
                  보드의 기물을 드래그해 위치를 이동하거나 교환하고, 오른쪽 영구 인벤토리에서 보유 기물을 합류시키세요.
                </p>
                <small>모든 기물은 우클릭으로 행마법과 능력을 확인할 수 있습니다.</small>
              </div>
            )}
          </div>
          <section className="hub-profile-card" aria-label="프로필 및 업적">
            <span className="expedition-rest-summary-eyebrow">프로필 · 업적</span>
            <dl className="hub-profile-stats">
              <div>
                <dt>합류 조각</dt>
                <dd>{joinShards}개</dd>
              </div>
              <div>
                <dt>위치 조각</dt>
                <dd>{positionShards}개</dd>
              </div>
            </dl>
            <div className="hub-achievement-stub">
              <strong>업적</strong>
              <span>업적 시스템 확장 예정</span>
            </div>
          </section>
        </aside>

        <div className="expedition-rest-board-column">
          <HubFormationBoard
            snapshot={snapshot}
            compendiumPieces={compendiumPieces}
            boardRef={boardRef}
            drag={drag}
            landingCells={landingCells}
            inspectingPieceId={inspection?.piece.id ?? null}
            onInspectPiece={inspectPiece}
            onHoverInfo={setHoveredBoard}
          />
        </div>

        <HubInventoryDock
          snapshot={snapshot}
          compendiumPieces={compendiumPieces}
          drag={drag}
          onInspectPiece={inspectPiece}
          onHoverPiece={setHoveredInventory}
          onOpenInventory={onOpenInventory}
          onOpenSacrifice={onOpenSacrifice}
          onOpenEnhancement={onOpenEnhancement}
        />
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
