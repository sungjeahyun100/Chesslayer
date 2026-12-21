import { useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { CompendiumPiece } from "../Compendium";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type {
  Command,
  EnemyInspection,
  ExpeditionSettlementResult,
  ExpeditionSummary,
  ProfileSnapshot,
  Snapshot,
} from "../types";
import type { BoardMove } from "../game/useGamePresentation";
import type { ActiveEventPresentation } from "../events/eventPresentation";
import type { CombatPlan } from "../game/combatPlan";
import type { StatusChange } from "../game/statusVisuals";
import { useBattleClock } from "../game/useBattleClock";
import { useGameInput } from "../game/useGameInput";
import { useBoardDrag } from "../game/useBoardDrag";
import { RunBoard, type DebugStatusEdit } from "../board/RunBoard";
import { ActMap, nodeTypes } from "../ActMap";
import { BattleRewards } from "../BattleRewards";
import { AbandonConfirmDialog, ExpeditionStatus } from "../ExpeditionStatus";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import { InventoryPanel } from "../components/InventoryPanel";
import { expeditionLabel, expeditionStageLabel } from "../progress";
import { BattleScreen } from "./BattleScreen";
import { OutcomeScreen } from "./OutcomeScreen";
import { EventScreen } from "../expedition/EventScreen";
import { RestScreen } from "../expedition/RestScreen";
import { getRestHubView } from "../expedition/expeditionView";

interface Props {
  simulator?: boolean;
  debuggerMode?: boolean;
  snapshot: Snapshot;
  lastDispatch: { sequence: number; before: Snapshot; next: Snapshot } | null;
  displayState: Snapshot;
  send: (command: Command, directDrag?: boolean) => boolean;
  onDeveloperSetResources?: (resources: { gold?: number; mana?: number; inventory?: Record<string, number> }) => boolean;
  inspectEnemy: (cell: number) => EnemyInspection | null;
  setError: (message: string) => void;
  onRestart: () => void;
  developerMode: boolean;
  presentationBusy: boolean;
  lastEnemyMove: BoardMove | null;
  boardRevision: number;
  animation: CombatPlan | null;
  statusEffects: StatusChange[];
  battleNotice?: string | null;
  compendiumPieces?: CompendiumPiece[];
  encounterStatuses?: StatusCatalogEntry[];
  eventPresentation?: ActiveEventPresentation | null;
  onSkipEventPresentation?: () => void;
  debugStatusEdit?: DebugStatusEdit;
  expeditionSummary?: ExpeditionSummary | null;
  settlement?: ExpeditionSettlementResult | null;
  profileSnapshot?: ProfileSnapshot | null;
  profileError?: string;
  onClaimClearReward?: (expeditionId: string, sourcePieceId: number) => Promise<boolean>;
  onClearProfileError?: () => void;
  returnLabel?: string;
}

export function GameScreen({ snapshot, lastDispatch, displayState: state, send: dispatchCommand, onDeveloperSetResources, inspectEnemy, setError, onRestart,
  developerMode, presentationBusy, lastEnemyMove, boardRevision, animation, statusEffects, battleNotice = null, simulator = false, debuggerMode = false, compendiumPieces = [], encounterStatuses = [], eventPresentation = null, onSkipEventPresentation, debugStatusEdit, expeditionSummary = null, settlement = null, profileSnapshot = null, profileError = "", onClaimClearReward, onClearProfileError, returnLabel }: Props) {
  const [statusOpen, setStatusOpen] = useState(false);
  const [abandonConfirmOpen, setAbandonConfirmOpen] = useState(false);
  const [rewardGoldEarned, setRewardGoldEarned] = useState<number | null>(null);
  const [inspection, setInspection] = useState<{ pieceId: number; sourceRect: DOMRect | null } | null>(null);
  const closeStatus = useCallback(() => setStatusOpen(false), []);
  const closeAbandonConfirm = useCallback(() => setAbandonConfirmOpen(false), []);
  const modalBlocking = statusOpen || abandonConfirmOpen;
  const boardRef = useRef<HTMLDivElement>(null);
  const outcomeRef = useRef<HTMLElement>(null);
  const previousPhase = useRef<string | undefined>(undefined);
  const rewardOpen = !simulator && state.phase === "reward" && !presentationBusy;
  const boardPieces = state.pieces;
  const inspectedPiece = inspection ? boardPieces.find((piece) => piece.id === inspection.pieceId) ?? null : null;
  useEffect(() => {
    if (inspection && !inspectedPiece) {
      setInspection(null);
    }
  }, [inspection, inspectedPiece]);
  const getInspectSourceRect = useCallback((pieceId: number): DOMRect | null => {
    const el =
      boardRef.current?.querySelector<HTMLElement>(`.piece[data-piece-id="${pieceId}"] .piece-image`) ??
      boardRef.current?.querySelector<HTMLElement>(`.piece[data-piece-id="${pieceId}"]`);
    return el?.getBoundingClientRect() ?? null;
  }, []);
  const closeInspection = useCallback(() => setInspection(null), []);
  function send(command: Command, directDrag = false) {
    if (modalBlocking || presentationBusy) return false;
    return clock.flush() && dispatchCommand(command, directDrag);
  }
  const input = useGameInput({ state: snapshot, gate: { modalOpen: modalBlocking || rewardOpen || Boolean(inspectedPiece),
    presentationBusy, inventoryInModal: rewardOpen && !modalBlocking && !inspectedPiece },
    send, inspectEnemy, setError,
  });
  const clock = useBattleClock(
    snapshot,
    snapshot.phase === "combat" && snapshot.turn === 0 && !input.policy.blocked && !input.promotion,
    dispatchCommand,
  );
  const drag = useBoardDrag(snapshot, input, boardRef);
  useEffect(() => {
    if (lastDispatch?.before.phase === "combat" && lastDispatch.next.phase === "reward") {
      const delta = lastDispatch.next.gold - lastDispatch.before.gold;
      setRewardGoldEarned(delta > 0 ? delta : null);
    } else if (state.phase !== "reward") {
      setRewardGoldEarned(null);
    }
  }, [lastDispatch, state.phase]);
  useEffect(() => {
    if (state.phase !== previousPhase.current) {
      if (state.phase !== "combat" && state.phase !== "rest") outcomeRef.current?.scrollIntoView({ behavior: "smooth", block: "start" });
      else if (previousPhase.current) boardRef.current?.scrollIntoView({ behavior: "smooth", block: "center" });
    }
    previousPhase.current = state.phase;
  }, [state.phase]);
  const rewardRevisit = state.phase === "reward" && state.map.nodes.some((node) => node.current && node.visited);
  const showMap = !simulator && (state.phase === "map" || rewardRevisit);
  const restHub = state.phase === "rest" ? getRestHubView(state) : null;
  const inventory = state.phase !== "combat" && <InventoryPanel state={state} input={input} readOnly={showMap && state.phase === "map"} />;
  const board = <RunBoard state={state} input={input} drag={drag}
    lastEnemyMove={lastEnemyMove} boardRevision={boardRevision} boardRef={boardRef} animation={animation} statusEffects={statusEffects}
    inspectEnemy={inspectEnemy} presentationBusy={presentationBusy}
    inspectingPieceId={inspectedPiece?.id ?? null} onInspectPiece={setInspection} debugStatusEdit={debugStatusEdit} />;
  return <>
    {!simulator && createPortal(<div className="expedition-toolbar">
      <span className="expedition-gold" aria-label={`보유 금화 ${state.gold}`}><span aria-hidden="true">🪙</span>{state.gold}</span>
      {!presentationBusy && <button className="primary expedition-status-trigger" onClick={() => setStatusOpen(true)} aria-haspopup="dialog" aria-expanded={statusOpen}>원정 현황</button>}
      {!presentationBusy && state.phase !== "victory" && state.phase !== "defeat" && (
        <button
          type="button"
          className="expedition-abandon-trigger"
          onClick={() => setAbandonConfirmOpen(true)}
          aria-haspopup="dialog"
          aria-expanded={abandonConfirmOpen}
        >
          원정 포기
        </button>
      )}
    </div>, document.body)}
    {showMap ? <ActMap state={state} send={send} coveredByReward={rewardRevisit} inventory={rewardOpen ? null : inventory} /> : (
      <main className="game-layout" data-phase={state.phase} data-rest-hub={restHub ? "true" : undefined}>
        <nav className="node-navigation" aria-label="원정 위치">
          <span>
            {simulator
              ? `전투 시뮬레이터 · ${state.encounter}`
              : (
                <>
                  {expeditionStageLabel(state)} · {expeditionLabel(state)} /{" "}
                  {(state.map.nodes.find((node) => node.current)?.row ?? 0) + 1}번째 지점
                  {state.node_kind ? ` · ${nodeTypes[state.node_kind].label}` : ""}
                </>
              )}
          </span>
        </nav>
        {!rewardOpen && !restHub && state.phase !== "event" && inventory}
        {restHub && <RestScreen state={state} hub={restHub} send={send} compendiumPieces={compendiumPieces}
          encounterStatuses={encounterStatuses} blocked={modalBlocking || presentationBusy} />}
        {(state.phase === "combat" || state.phase === "reward") &&
          <BattleScreen state={state} input={input} board={board} timeRemainingSeconds={clock.seconds} battleNotice={battleNotice} compendiumPieces={compendiumPieces} />}
        {!simulator && state.phase === "event" && state.event && (
          <EventScreen
            key={state.event.instance_id}
            state={state}
            event={state.event}
            send={send}
            busy={modalBlocking || presentationBusy}
            compendiumPieces={compendiumPieces}
            encounterStatuses={encounterStatuses}
            eventPresentation={eventPresentation}
            onSkipPresentation={onSkipEventPresentation ?? (() => {})}
          />
        )}
        {!simulator && !["combat", "rest", "reward", "event"].includes(state.phase) && <OutcomeScreen state={state} send={send}
          summary={expeditionSummary}
          settlement={settlement}
          profileSnapshot={profileSnapshot}
          profileError={profileError}
          compendiumPieces={compendiumPieces}
          encounterStatuses={encounterStatuses}
          onClaimClearReward={onClaimClearReward}
          onClearProfileError={onClearProfileError}
          returnLabel={returnLabel}
          onRestart={() => { if (!modalBlocking && !presentationBusy) onRestart(); }}
          outcomeRef={outcomeRef} />}
      </main>
    )}
    {statusOpen && <ExpeditionStatus state={state} onClose={closeStatus} developerMode={developerMode}
      onUpgrade={(id, target) => { if (developerMode && !presentationBusy) dispatchCommand({ type: "developer_set_upgrade", id, target }); }}
      onDeveloperSetResources={developerMode && !simulator ? onDeveloperSetResources : undefined} />}
    {abandonConfirmOpen && !simulator && state.phase !== "victory" && state.phase !== "defeat" && (
      <AbandonConfirmDialog
        onCancel={closeAbandonConfirm}
        onConfirm={() => {
          setAbandonConfirmOpen(false);
          setStatusOpen(false);
          dispatchCommand({ type: "abandon_expedition" });
        }}
      />
    )}
    {rewardOpen && <BattleRewards state={state} send={send} revisit={!!rewardRevisit} embedded={debuggerMode} inventory={inventory}
      goldEarned={rewardGoldEarned} compendiumPieces={compendiumPieces} />}
    {inspectedPiece && inspection && (
      <PieceInspectionScreen
        key={inspectedPiece.id}
        piece={inspectedPiece}
        sourceRect={inspection.sourceRect}
        getSourceRect={getInspectSourceRect}
        compendiumPieces={compendiumPieces}
        encounterStatuses={encounterStatuses}
        state={state}
        enemyEffects={
          inspectedPiece.owner === 1 && input.enemyInspection?.piece_id === inspectedPiece.id
            ? input.enemyInspection.effects
            : undefined
        }
        onClosed={closeInspection}
      />
    )}
    {drag.overlay}
  </>;
}
