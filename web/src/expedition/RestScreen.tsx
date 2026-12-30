import { useCallback, useEffect, useRef, useState } from "react";
import type { CompendiumPiece } from "../Compendium";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import { movementInfo } from "../components/pieceInfo";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type { Command, Piece, RestOption, Snapshot } from "../types";
import { ConsumableBar } from "./ConsumableBar";
import { RecruitDock } from "./RecruitDock";
import { RestBoard, type HoveredBoardInfo } from "./RestBoard";
import { UpgradeScreen } from "./UpgradeScreen";
import { buildSyntheticInspectPiece, type RestHubView, type RestStarterOffer } from "./expeditionView";
import { useRecruitDrag } from "./useRecruitDrag";

interface InspectTarget {
  piece: Piece;
  sourceRect: DOMRect | null;
  lookupSelector: string;
}

export function RestScreen({
  state,
  hub,
  send,
  compendiumPieces = [],
  encounterStatuses = [],
  blocked = false,
}: {
  state: Snapshot;
  hub: RestHubView;
  send: (command: Command) => boolean;
  compendiumPieces?: CompendiumPiece[];
  encounterStatuses?: StatusCatalogEntry[];
  blocked?: boolean;
}) {
  const boardRef = useRef<HTMLDivElement>(null);

  const [upgradeTarget, setUpgradeTarget] = useState<{ pieceId: number; entryRect: DOMRect | null } | null>(null);
  const [selectedGhostId, setSelectedGhostId] = useState<number | null>(null);
  const [hoveredInfo, setHoveredInfo] = useState<HoveredBoardInfo | null>(null);
  const [dragPrompt, setDragPrompt] = useState<string | null>(null);
  const [landingCell, setLandingCell] = useState<number | null>(null);
  const [revivedCell, setRevivedCell] = useState<number | null>(null);
  const [inspection, setInspection] = useState<InspectTarget | null>(null);

  useEffect(() => {
    if (selectedGhostId !== null && !state.rest_options.some((p) => p.id === selectedGhostId && p.dead)) {
      setSelectedGhostId(null);
    }
  }, [selectedGhostId, state.rest_options]);

  useEffect(() => {
    if (upgradeTarget && !state.rest_options.some((p) => p.id === upgradeTarget.pieceId && !p.dead)) {
      setUpgradeTarget(null);
    }
  }, [upgradeTarget, state.rest_options]);

  useEffect(() => {
    if (landingCell === null) return;
    const id = window.setTimeout(() => setLandingCell(null), 420);
    return () => window.clearTimeout(id);
  }, [landingCell]);

  useEffect(() => {
    if (revivedCell === null) return;
    const id = window.setTimeout(() => setRevivedCell(null), 360);
    return () => window.clearTimeout(id);
  }, [revivedCell]);

  useEffect(() => {
    if (!dragPrompt) return;
    const id = window.setTimeout(() => setDragPrompt(null), 2400);
    return () => window.clearTimeout(id);
  }, [dragPrompt]);

  const recruitDrag = useRecruitDrag({
    state,
    hub,
    boardRef,
    send,
    disabled: blocked || upgradeTarget !== null || inspection !== null,
    onRecruited: (cell) => {
      setLandingCell(cell);
      setSelectedGhostId(null);
    },
    onSimpleClickOffer: (offer) => {
      setDragPrompt(`${offer.name}을(를) 보드의 아군 1~2랭크 칸으로 드래그하세요.`);
    },
  });

  // Hub-level ESC handling (only when upgrade screen & inspection & outer modal are closed).
  useEffect(() => {
    if (blocked || upgradeTarget !== null || inspection !== null) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      if (recruitDrag.pendingConfirm) {
        event.preventDefault();
        recruitDrag.cancelConfirm();
      } else if (selectedGhostId !== null) {
        event.preventDefault();
        setSelectedGhostId(null);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [blocked, upgradeTarget, inspection, recruitDrag, selectedGhostId]);

  const inspectLivingPiece = useCallback((piece: Piece, rect: DOMRect | null) => {
    setInspection({
      piece,
      sourceRect: rect,
      lookupSelector: `.expedition-board-frame .piece[data-piece-id="${piece.id}"] .piece-image`,
    });
  }, []);

  const inspectDeadOption = useCallback(
    (option: RestOption, rect: DOMRect | null) => {
      const spec = compendiumPieces.find((p) => p.kind === option.kind);
      const synthetic = buildSyntheticInspectPiece({
        id: option.id,
        kind: option.kind,
        key: option.key,
        name: option.name,
        description: option.description,
        square: option.square,
        cell: option.origin ?? 35,
        spec,
        statuses: option.statuses,
      });
      setInspection({
        piece: synthetic,
        sourceRect: rect,
        lookupSelector: `.expedition-board-frame .piece[data-piece-id="${option.id}"] .piece-image`,
      });
    },
    [compendiumPieces],
  );

  const inspectRecruitOffer = useCallback(
    (offer: RestStarterOffer, rect: DOMRect | null) => {
      const spec = compendiumPieces.find((p) => p.kind === offer.kind);
      const synthetic = buildSyntheticInspectPiece({
        id: 800000 + offer.index,
        kind: offer.kind,
        key: offer.key,
        name: offer.name,
        description: offer.description,
        square: "영입 후보",
        spec,
      });
      setInspection({
        piece: synthetic,
        sourceRect: rect,
        lookupSelector: `[data-recruit-offer-index="${offer.index}"] .piece-image`,
      });
    },
    [compendiumPieces],
  );

  const inspectTreePiece = useCallback((piece: Piece, rect: DOMRect | null, lookupSelector: string) => {
    setInspection({
      piece,
      sourceRect: rect,
      lookupSelector,
    });
  }, []);

  const getInspectSourceRect = useCallback((): DOMRect | null => {
    if (!inspection) return null;
    const el = document.querySelector<HTMLElement>(inspection.lookupSelector);
    return el?.getBoundingClientRect() ?? inspection.sourceRect;
  }, [inspection]);

  const aliveCount = state.next_battle_pieces.length;
  const deadCount = state.rest_options.filter((p) => p.dead).length;

  const hoveredLiving = hoveredInfo?.piece;
  const hoveredDead = hoveredInfo?.deadOption;
  const hoveredMove = hoveredLiving ? movementInfo(hoveredLiving) : null;
  const hoveredDeadSpec = hoveredDead
    ? compendiumPieces.find((p) => p.kind === hoveredDead.kind)
    : undefined;

  return (
    <section className="expedition-rest-hub" aria-label="휴식 허브">
      <header className="expedition-rest-topbar">
        <ConsumableBar state={state} send={send} variant="hub" />
      </header>

      <div className="expedition-rest-stage-grid">
        <aside className="expedition-rest-left-column" aria-label="아군 상태 및 기물 요약">
          <div className="expedition-rest-roster-summary">
            <span className="expedition-rest-summary-eyebrow">아군 편성</span>
            <div className="expedition-rest-summary-pills">
              <span className="expedition-rest-pill is-alive">전투 참가 {aliveCount}기</span>
              {deadCount > 0 && <span className="expedition-rest-pill is-dead">전사 {deadCount}기</span>}
              {!hub.has_free_slot && <span className="expedition-rest-pill is-full">슬롯 가득 참</span>}
            </div>
            <span className="expedition-rest-summary-eyebrow">이번 방문 기회</span>
            <div className="expedition-rest-summary-pills" role="status" aria-label="이번 방문 기회">
              <span className={`expedition-rest-pill ${hub.recruit_done ? "is-full" : "is-alive"}`}>
                {hub.recruit_done ? "영입 완료 (0/1)" : "영입 1/1"}
              </span>
              <span className={`expedition-rest-pill ${hub.revive_done ? "is-full" : "is-alive"}`}>
                {hub.revive_done ? "부활 완료 (0/1)" : "부활 1/1"}
              </span>
              <span className={`expedition-rest-pill ${hub.evolve_done ? "is-full" : "is-alive"}`}>
                {hub.evolve_done ? "강화 완료 (0/1)" : "강화 1/1"}
              </span>
            </div>
          </div>

          <div className="expedition-rest-hover-card" aria-live="polite">
            {hoveredLiving ? (
              <>
                <div className="expedition-rest-hover-head">
                  <strong>{hoveredLiving.name}</strong>
                  <span>{hoveredInfo?.square.toUpperCase()}</span>
                </div>
                <div className="expedition-rest-hover-badges">
                  {hoveredLiving.royal && <span className="expedition-mini-tag is-royal">★ 로얄</span>}
                  {(() => {
                    const opt = state.rest_options.find((p) => p.id === hoveredLiving.id);
                    return opt && opt.upgrades.length > 0 ? (
                      <span className="expedition-mini-tag">{opt.upgrades.length}강</span>
                    ) : null;
                  })()}
                  {hoveredLiving.stats && (
                    <span className="expedition-mini-tag">
                      ♥{hoveredLiving.stats.health} ⚔{hoveredLiving.stats.attack}
                    </span>
                  )}
                </div>
                {hoveredMove && <p className="expedition-rest-hover-move">{hoveredMove.movement}</p>}
                <small className="expedition-rest-hover-hint">
                  {hub.evolve_done ? "강화 완료" : "좌클릭으로 강화 트리 열기"} · I 키로 상세정보
                </small>
              </>
            ) : hoveredDead ? (
              <>
                <div className="expedition-rest-hover-head">
                  <strong>{hoveredDead.name} (전사)</strong>
                  <span>{hoveredInfo?.square.toUpperCase()}</span>
                </div>
                {hoveredDeadSpec?.starting_stats && (
                  <div className="expedition-rest-hover-badges">
                    <span className="expedition-mini-tag">
                      ♥{hoveredDeadSpec.starting_stats[0]} ⚔{hoveredDeadSpec.starting_stats[1]}
                    </span>
                  </div>
                )}
                <p className="expedition-rest-hover-move">
                  {hub.revive_done ? "부활 기회를 사용했습니다. 자리는 비울 수 있습니다." : "금화로 부활하거나 자리를 비울 수 있습니다."}
                </p>
                <small className="expedition-rest-hover-hint">좌클릭으로 전사 기물 관리 · I 키로 상세정보</small>
              </>
            ) : (
              <div className="expedition-rest-hover-idle">
                <strong>다음 전투 시작 포지션</strong>
                {!hub.evolve_done && <p>보드 위 기물을 좌클릭해 강화 트리를 여세요.</p>}
                {!hub.recruit_done && <p>오른쪽 후보를 드래그해 새 기물을 영입하세요.</p>}
                {hub.recruit_done && hub.revive_done && hub.evolve_done && <p>이번 방문의 기회를 모두 사용했습니다.</p>}
                <small>기물 위에서 I 키로 상세정보를 확인하세요.</small>
              </div>
            )}
          </div>
        </aside>

        <div className="expedition-rest-board-column">
          <RestBoard
            state={state}
            hub={hub}
            boardRef={boardRef}
            drag={recruitDrag}
            selectedGhostId={selectedGhostId}
            landingCell={landingCell}
            revivedCell={revivedCell}
            inspectingPieceId={inspection?.piece.id ?? null}
            send={send}
            onSelectLivingPiece={(piece, rect) => {
              setSelectedGhostId(null);
              setUpgradeTarget({ pieceId: piece.id, entryRect: rect });
            }}
            onSelectGhost={(option) => {
              setSelectedGhostId((cur) => (cur === option.id ? null : option.id));
            }}
            onCloseGhost={() => setSelectedGhostId(null)}
            onInspectLiving={inspectLivingPiece}
            onInspectDead={inspectDeadOption}
            onHoverInfo={setHoveredInfo}
            onClearSlot={() => setSelectedGhostId(null)}
            onRevived={(cell) => {
              setRevivedCell(cell);
              setSelectedGhostId(null);
            }}
          />
        </div>

        <RecruitDock
          state={state}
          hub={hub}
          compendiumPieces={compendiumPieces}
          drag={recruitDrag}
          dragPrompt={dragPrompt}
          send={send}
          onInspectOffer={inspectRecruitOffer}
        />
      </div>

      <footer className="expedition-rest-footer">
        <button
          type="button"
          className="primary expedition-rest-continue-btn"
          onClick={() => send({ type: "rest_skip" })}
        >
          <span>휴식 종료 · 원정 계속하기</span>
          <span aria-hidden="true">→</span>
        </button>
      </footer>

      {recruitDrag.overlay}

      {upgradeTarget && (
        <UpgradeScreen
          state={state}
          pieceId={upgradeTarget.pieceId}
          entryRect={upgradeTarget.entryRect}
          compendiumPieces={compendiumPieces}
          blocked={blocked || inspection !== null}
          send={send}
          onInspectPiece={inspectTreePiece}
          onBack={() => setUpgradeTarget(null)}
        />
      )}

      {inspection && (
        <PieceInspectionScreen
          key={inspection.piece.id}
          piece={inspection.piece}
          sourceRect={inspection.sourceRect}
          getSourceRect={getInspectSourceRect}
          compendiumPieces={compendiumPieces}
          encounterStatuses={encounterStatuses}
          state={state}
          onClosed={() => setInspection(null)}
        />
      )}
    </section>
  );
}
