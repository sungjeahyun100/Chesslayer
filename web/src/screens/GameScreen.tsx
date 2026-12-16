import { useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { CompendiumPiece } from "../Compendium";
import type { EncounterEntry } from "../encounters";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type { Command, EnemyInspection, Snapshot } from "../types";
import type { BoardMove } from "../game/useGamePresentation";
import type { ActiveEventPresentation } from "../events/eventPresentation";
import type { CombatPlan } from "../game/combatPlan";
import type { StatusChange } from "../game/statusVisuals";
import { useGameInput } from "../game/useGameInput";
import { useBoardDrag } from "../game/useBoardDrag";
import { RunBoard, type DebugStatusEdit } from "../board/RunBoard";
import { ActMap, nodeTypes } from "../ActMap";
import { BattleRewards } from "../BattleRewards";
import { ExpeditionStatus } from "../ExpeditionStatus";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import { InventoryPanel } from "../components/InventoryPanel";
import { PieceImage } from "../PieceImage";
import { floorLabel } from "../progress";
import { BattleScreen } from "./BattleScreen";
import { RestScreen } from "./RestScreen";
import { OutcomeScreen } from "./OutcomeScreen";
import { EventScreen } from "./EventScreen";
import { HeroEventScreen } from "../hero/HeroEventScreen";
import { HeroRestScreen } from "../hero/HeroRestScreen";
import { getHeroRestHubView } from "../hero/heroView";
import type { EndlessRecord } from "../endless";

function PpongttaChoice({ pieces, send }: { pieces: Snapshot["ppongtta_options"]; send: Props["send"] }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const panel = dialog.current;
    panel?.showModal();
    return () => panel?.close();
  }, []);
  return <dialog className="battle-rewards ppongtta-choice" ref={dialog} aria-labelledby="ppongtta-title"
    onCancel={(event) => event.preventDefault()}>
    <h2 id="ppongtta-title">뽕따맛 아이스크림</h2>
    <p>턴이 지나도 남은 행마권을 유지할 기물을 선택하세요.</p>
    <div className="postbattle-options">
      {pieces.map((piece) => <button key={piece.id} onClick={() => send({ type: "choose_ppongtta_piece", id: piece.id })}>
        <PieceImage pieceKey={piece.key} name={piece.name} />
        <span>{piece.name}</span><small>{piece.square}</small>
      </button>)}
    </div>
  </dialog>;
}

interface Props {
  simulator?: boolean;
  debuggerMode?: boolean;
  snapshot: Snapshot;
  cardMovement: { sequence: number; before: Snapshot; next: Snapshot } | null;
  displayState: Snapshot;
  send: (command: Command, directDrag?: boolean) => boolean;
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
  endlessBest: EndlessRecord;
  endlessRunBest: EndlessRecord;
  compendiumPieces?: CompendiumPiece[];
  encounterStatuses?: StatusCatalogEntry[];
  encounters?: EncounterEntry[];
  eventPresentation?: ActiveEventPresentation | null;
  onSkipEventPresentation?: () => void;
  debugStatusEdit?: DebugStatusEdit;
}

export function GameScreen({ snapshot, cardMovement, displayState: state, send: dispatchCommand, inspectEnemy, setError, onRestart,
  developerMode, presentationBusy, lastEnemyMove, boardRevision, animation, statusEffects, battleNotice = null, endlessBest, endlessRunBest, simulator = false, debuggerMode = false, compendiumPieces = [], encounterStatuses = [], encounters = [], eventPresentation = null, onSkipEventPresentation, debugStatusEdit }: Props) {
  const [statusOpen, setStatusOpen] = useState(false);
  const [rewardUpgradeOpen, setRewardUpgradeOpen] = useState(false);
  const [rewardGoldEarned, setRewardGoldEarned] = useState<number | null>(null);
  const [inspection, setInspection] = useState<{ pieceId: number; sourceRect: DOMRect | null } | null>(null);
  const closeStatus = useCallback(() => setStatusOpen(false), []);
  const closeRewardUpgrade = useCallback(() => setRewardUpgradeOpen(false), []);
  const boardRef = useRef<HTMLDivElement>(null);
  const outcomeRef = useRef<HTMLElement>(null);
  const previousPhase = useRef<string | undefined>(undefined);
  const ppongttaChoice = snapshot.ppongtta_options?.length > 0;
  const rewardOpen = !simulator && state.phase === "reward" && !presentationBusy && !rewardUpgradeOpen && !ppongttaChoice;
  const boardPieces = rewardUpgradeOpen ? state.next_battle_pieces : state.pieces;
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
    if (statusOpen || presentationBusy) return false;
    const accepted = dispatchCommand(command, directDrag);
    if (accepted && command.type === "claim_upgrade") setRewardUpgradeOpen(false);
    return accepted;
  }
  const input = useGameInput({ state: snapshot, gate: { modalOpen: statusOpen || rewardOpen || ppongttaChoice || Boolean(inspectedPiece),
    presentationBusy, inventoryInModal: rewardOpen && !statusOpen && !inspectedPiece },
    rewardUpgradeOpen, send, inspectEnemy, setError, closeRewardUpgrade,
    returnToBoard: () => {
      if (window.matchMedia("(max-width: 1000px)").matches) boardRef.current?.scrollIntoView({ behavior: "smooth", block: "center" });
    },
  });
  const drag = useBoardDrag(snapshot, input, boardRef);
  useEffect(() => {
    if (cardMovement?.before.phase === "combat" && cardMovement.next.phase === "reward") {
      const delta = cardMovement.next.gold - cardMovement.before.gold;
      setRewardGoldEarned(delta > 0 ? delta : null);
    } else if (state.phase !== "reward") {
      setRewardGoldEarned(null);
    }
  }, [cardMovement, state.phase]);
  useEffect(() => {
    if (state.phase !== previousPhase.current) {
      if (state.phase !== "combat" && state.phase !== "rest") outcomeRef.current?.scrollIntoView({ behavior: "smooth", block: "start" });
      else if (previousPhase.current) boardRef.current?.scrollIntoView({ behavior: "smooth", block: "center" });
    }
    previousPhase.current = state.phase;
  }, [state.phase]);
  useEffect(() => {
    if (input.targetCard) boardRef.current?.scrollIntoView({ behavior: "smooth", block: "center" });
  }, [input.targetCard]);
  const rewardRevisit = state.phase === "reward" && state.map.nodes.some((node) => node.current && node.visited);
  const showMap = !simulator && (state.phase === "map" || rewardRevisit) && !rewardUpgradeOpen;
  const heroRestHub = state.phase === "rest" && !rewardUpgradeOpen ? getHeroRestHubView(state) : null;
  const isHeroRest = heroRestHub !== null;
  const restView = state.phase === "rest" || rewardUpgradeOpen;
  const restPiece = state.rest_options.find((piece) => piece.id === input.restChoice?.id);
  const upgradeOpen = restView && !!restPiece && !restPiece.dead;
  const inventory = state.phase !== "combat" && !rewardUpgradeOpen
    ? <InventoryPanel state={state} input={input} readOnly={showMap && state.phase === "map"} /> : null;
  const board = <RunBoard state={state} input={input} drag={drag} rewardUpgradeOpen={rewardUpgradeOpen}
    lastEnemyMove={lastEnemyMove} boardRevision={boardRevision} boardRef={boardRef} animation={animation} statusEffects={statusEffects}
    inspectEnemy={inspectEnemy} presentationBusy={presentationBusy}
    inspectingPieceId={inspectedPiece?.id ?? null} onInspectPiece={setInspection} debugStatusEdit={debugStatusEdit} />;
  return <>
    {!simulator && createPortal(<div className="expedition-toolbar">
      <span className="expedition-gold" aria-label={`보유 금화 ${state.gold}`}><span aria-hidden="true">🪙</span>{state.gold}</span>
      {!presentationBusy && <button className="primary expedition-status-trigger" onClick={() => setStatusOpen(true)} aria-haspopup="dialog" aria-expanded={statusOpen}>원정 현황</button>}
    </div>, document.body)}
    {showMap ? <ActMap state={state} send={send} coveredByReward={rewardRevisit} inventory={rewardOpen ? null : inventory} /> : (
      <main className="game-layout" data-phase={state.phase} data-mode={state.mode} data-game-mode={state.game_mode}
        data-has-cards={state.capabilities.has_cards} data-upgrade-open={upgradeOpen || undefined}
        data-rest-hub={isHeroRest ? "true" : undefined}>
        <nav className="node-navigation" aria-label="원정 위치">
          <span>{simulator ? `전투 시뮬레이터 · ${state.encounter}` : <>{floorLabel(state.floor, state.final_battle, state.mode)} / {(state.map.nodes.find((node) => node.current)?.row ?? 0) + 1}번째 지점
            · {state.node_kind && nodeTypes[state.node_kind].label}
            {state.mode === "endless" && ` · 무한 원정 · 누적 ${state.cleared_stages}단계 클리어`}</>}</span>
        </nav>
        {!rewardOpen && !isHeroRest && !(state.phase === "event" && state.event?.hero) && inventory}
        {!["treasure", "event", "shop", "victory", "defeat"].includes(state.phase) && (restView
          ? (isHeroRest && heroRestHub
            ? <HeroRestScreen state={state} hub={heroRestHub} send={send} compendiumPieces={compendiumPieces}
                encounterStatuses={encounterStatuses} blocked={statusOpen || presentationBusy} />
            : <RestScreen state={state} input={input} board={board} reward={rewardUpgradeOpen}
                onClose={() => { input.chooseRest(null); if (rewardUpgradeOpen) closeRewardUpgrade(); }} />)
          : <BattleScreen state={state} cardState={snapshot.phase === "combat" ? snapshot : state} cardMovement={cardMovement} input={input} drag={drag} board={board} battleNotice={battleNotice} compendiumPieces={compendiumPieces} />)}
        {!simulator && state.phase === "event" && state.event && (state.event.hero ? (
          <HeroEventScreen
            key={state.event.instance_id}
            state={state}
            event={state.event}
            send={send}
            busy={statusOpen || presentationBusy}
            compendiumPieces={compendiumPieces}
            encounterStatuses={encounterStatuses}
            eventPresentation={eventPresentation}
            onSkipPresentation={onSkipEventPresentation ?? (() => {})}
          />
        ) : (
          <EventScreen
            state={state}
            encounters={encounters}
            presentationBusy={presentationBusy}
            eventPresentation={eventPresentation}
            onSkipPresentation={onSkipEventPresentation ?? (() => {})}
            send={dispatchCommand}
          />
        ))}
        {!simulator && !["combat", "rest", "reward", "event"].includes(state.phase) && <OutcomeScreen state={state} send={send}
          endlessBest={endlessBest} endlessRunBest={endlessRunBest}
          onRestart={() => { if (!statusOpen && !presentationBusy) onRestart(); }}
          outcomeRef={outcomeRef} />}
      </main>
    )}
    {statusOpen && <ExpeditionStatus state={state} onClose={closeStatus} developerMode={developerMode}
      onUpgrade={(id, target) => { if (developerMode && !presentationBusy) dispatchCommand({ type: "developer_set_upgrade", id, target }); }} />}
    {rewardOpen && <BattleRewards state={state} send={send} revisit={!!rewardRevisit} embedded={debuggerMode} inventory={inventory}
      goldEarned={rewardGoldEarned} compendiumPieces={compendiumPieces}
      onUpgrade={() => { input.reset(); setRewardUpgradeOpen(true); }} />}
    {ppongttaChoice && !presentationBusy && <PpongttaChoice pieces={snapshot.ppongtta_options} send={send} />}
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
