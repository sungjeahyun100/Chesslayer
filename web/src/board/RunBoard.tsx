import { useCallback, useEffect, useState, type RefObject } from "react";
import type { EnemyInspection, Piece, Snapshot } from "../types";
import type { GameInput } from "../game/useGameInput";
import type { BoardDrag } from "../game/useBoardDrag";
import type { BoardMove } from "../game/useGamePresentation";
import type { CombatPlan } from "../game/combatPlan";
import { PieceImage } from "../PieceImage";
import { PromotionPicker } from "../PromotionPicker";
import { CardUpgradePanel } from "../CardUpgradePanel";
import { ChessBoard, BoardSquare } from "./ChessBoard";
import { BoardPiece } from "./BoardPiece";
import { TargetPreview } from "./TargetPreview";
import { SubspaceRing } from "./SubspaceRing";
import { cellCenterPoint, SUBSPACE_RING } from "./boardCoords";
import { useBoardAnnotations } from "./useBoardAnnotations";
import { CombatEffects } from "./CombatEffects";
import { StatusEffects } from "./StatusEffects";
import type { StatusChange } from "../game/statusVisuals";
import { statusVisuals } from "../game/statusVisuals";
import { movementInfo } from "../components/pieceInfo";
import { PieceStatuses } from "../PieceStatuses";

type EnemyEffectPreview = NonNullable<EnemyInspection["effects"]>[number];
const hasExplosiveStatus = (piece: Piece | undefined) => Boolean(piece?.statuses.some((status) => status.id === "explosive"));

export function RunBoard({ state, input, drag, rewardUpgradeOpen, lastEnemyMove, boardRevision, boardRef, animation, statusEffects, inspectEnemy, presentationBusy = false }: {
  state: Snapshot; input: GameInput; drag: BoardDrag; rewardUpgradeOpen: boolean; lastEnemyMove: BoardMove | null;
  boardRevision: number; boardRef: RefObject<HTMLDivElement | null>; animation: CombatPlan | null; statusEffects: StatusChange[];
  inspectEnemy?: (cell: number) => EnemyInspection | null; presentationBusy?: boolean;
}) {
  const { selected, enemyInspection, activeAbility, abilityTargets, hoveredAbilityTarget, restChoice, promotion, targetCard, cardTargets, cardUpgrades } = input;
  const draggedPiece = drag.drag?.kind === "piece" && !drag.drag.returning ? drag.drag.piece : null;
  const draggedCard = drag.drag?.kind === "card" && !drag.drag.returning ? drag.drag.card : null;
  const turn = state.turn === 0;
  const restView = state.phase === "rest" || rewardUpgradeOpen;
  const boardPieces = rewardUpgradeOpen ? state.next_battle_pieces : state.pieces;
  const subspaceOpening = animation?.kind === "space_expansion_open";
  const subspaceClosing = animation?.kind === "space_expansion_close";
  const subspaceActive = state.phase === "combat" && (Boolean(state.subspace) || subspaceOpening || subspaceClosing);
  const subspaceCells = state.subspace?.cells ?? animation?.subspaceCells;
  const concealedActive = state.phase === "combat" && (state.concealed_enemies?.length ?? 0) > 0;
  const timeStopped = state.phase === "combat" && Boolean(state.time_stop);
  const [detailId, setDetailId] = useState<number | null>(null);
  const [hoveredExplosiveSquare, setHoveredExplosiveSquare] = useState<number | null>(null);
  const [hoveredExplosiveBadge, setHoveredExplosiveBadge] = useState<number | null>(null);
  const [cachedIgnite, setCachedIgnite] = useState<{ state: Snapshot; effect: EnemyEffectPreview | null } | null>(null);
  const detailPiece = boardPieces.find((piece) => piece.id === detailId);
  const restPiece = state.rest_options.find((piece) => piece.id === restChoice?.id);
  const previewKey = state.upgrade_paths.find((path) => path.from === restPiece?.kind && path.to === restChoice?.target)?.to_key;
  const inspectedEnemy = state.phase === "combat" ? state.pieces.find((piece) => piece.id === enemyInspection?.piece_id && piece.cell === enemyInspection?.cell) : undefined;
  const selectedPiece = state.phase === "combat" && selected !== null ? state.pieces.find((piece) => piece.cell === selected) : undefined;
  const inspectedEffects = inspectedEnemy && !presentationBusy ? (enemyInspection?.effects ?? []) : [];
  const inspectedIgnite = inspectedEffects.find((effect) => effect.effect_id === "ignite_explosives") ?? null;
  const inspectedPlant = inspectedEffects.find((effect) => effect.effect_id === "plant_explosive") ?? null;
  const inspectedHatch = inspectedEffects.find((effect) => effect.effect_id === "divine_egg_hatch") ?? null;
  const inspectedShift = inspectedEffects.find((effect) => effect.effect_id === "position_shift") ?? null;
  const inspectedExchange = inspectedEffects.find((effect) => effect.effect_id === "unequal_exchange") ?? null;
  const inspectedVampirism = inspectedEffects.find((effect) => effect.effect_id === "vampirism") ?? null;
  const inspectedWhirlwind = inspectedEffects.find((effect) => effect.effect_id === "whirlwind") ?? null;
  const inspectedEscort = inspectedEffects.find((effect) => effect.effect_id === "escort") ?? null;
  const inspectedSpaceExpansion = inspectedEffects.find((effect) => effect.effect_id === "space_expansion") ?? null;
  const inspectedSpaceErasure = inspectedEffects.find((effect) => effect.effect_id === "space_erasure") ?? null;
  const inspectedAnnihilation = inspectedEffects.find((effect) => effect.effect_id === "annihilation") ?? null;
  const explosiveFocused = state.phase === "combat" && !presentationBusy && (
    hoveredExplosiveSquare !== null || hoveredExplosiveBadge !== null || hasExplosiveStatus(selectedPiece) || hasExplosiveStatus(inspectedEnemy)
  );
  const queryIgnitePreview = useCallback(() => {
    if (!inspectEnemy || presentationBusy || state.phase !== "combat" || cachedIgnite?.state === state) return;
    let found: EnemyEffectPreview | null = null;
    for (const enemy of state.pieces) {
      if (enemy.owner !== 1 || enemy.cell >= 64) continue;
      const inspection = inspectEnemy(enemy.cell);
      const ignite = inspection?.effects?.find((effect) => effect.effect_id === "ignite_explosives");
      if (ignite) { found = ignite; break; }
    }
    setCachedIgnite({ state, effect: found });
  }, [inspectEnemy, presentationBusy, state, cachedIgnite]);
  useEffect(() => {
    if (detailId !== null && !boardPieces.some((piece) => piece.id === detailId)) {
      setDetailId(null);
    }
  }, [detailId, boardPieces]);
  useEffect(() => {
    setHoveredExplosiveSquare(null);
    setHoveredExplosiveBadge(null);
  }, [state, presentationBusy]);
  useEffect(() => {
    if (explosiveFocused && !inspectedIgnite) queryIgnitePreview();
  }, [explosiveFocused, inspectedIgnite, queryIgnitePreview]);
  const activeIgnite = inspectedIgnite ?? (explosiveFocused && cachedIgnite?.state === state ? cachedIgnite.effect : null);
  const effectPreviewArea = new Set<number>([...(activeIgnite?.area ?? []), ...(inspectedHatch?.area ?? [])]);
  const effectPreviewCenters = new Set<number>(activeIgnite?.targets ?? []);
  const effectPreviewPlant = new Set<number>(inspectedPlant?.targets ?? []);
  const swapTargets = new Set<number>(inspectedShift?.targets ?? []);
  const exchangeCorpses = new Set<number>(inspectedExchange?.area ?? []);
  const exchangeRisks = new Set<number>(inspectedExchange?.possible_hits ?? []);
  const vampirismTargets = new Set<number>(inspectedVampirism?.targets ?? []);
  const whirlwindArea = new Set<number>(inspectedWhirlwind?.area ?? []);
  const escortTargets = new Set<number>(inspectedEscort?.targets ?? []);
  const escortDest = new Set<number>(inspectedEscort?.area ?? []);
  const erasureTargets = new Set<number>(inspectedSpaceErasure?.targets ?? []);
  const erasureDest = new Set<number>(inspectedSpaceErasure?.area ?? []);
  const annihilationArea = new Set<number>(inspectedAnnihilation?.area ?? []);
  const subspacePreviewCells = new Set<number>(inspectedSpaceExpansion?.area ?? []);
  const bossPlans = state.boss?.plans ?? (state.boss?.plan ? [state.boss.plan] : []);
  const bossRisk = new Set(bossPlans.flatMap((plan) => plan.area));
  const bossTargets = new Set(bossPlans.flatMap((plan) => plan.targets.map((target) => target.cell)));
  const enemyCaptures = new Set(enemyInspection?.moves.flatMap((move) => move.captures) ?? []);
  const enemyMoves = new Set(enemyInspection?.moves.map((move) => move.to) ?? []);
  const enemyRoutes = [...new Map((enemyInspection?.moves ?? []).filter((move) => move.route && move.route.length > 1).map((move) => [move.route!.join(","), move.route!])).values()];
  const annotations = useBoardAnnotations(state.phase === "combat", input.policy.board, boardRevision,
    (cell) => boardPieces.some((piece) => piece.cell === cell));
  const { boardAnnotations, annotationPreview } = annotations;
  const keepHiddenInPieceLayer = (p: Piece) => {
    if (animation?.actor?.id === p.id && (
      animation.kind === "return"
      || (animation.kind === "move" && !animation.impactDone)
      || (animation.kind === "form_change" && !animation.impactDone)
    )) return true;
    if (animation?.kind === "chain" && !animation.impactDone && animation.chain?.piece.id === p.id) return true;
    if (animation?.relocations?.some((rel) => rel.piece.id === p.id)) {
      if (animation.kind === "position_shift" || animation.kind === "space_erasure") return true;
      if (!animation.impactDone) return true;
    }
    if (animation?.kind === "stealth_hide" && animation.stealthPieces?.some((piece) => piece.id === p.id)) return true;
    if (animation?.kind === "stealth_reveal" && !animation.impactDone && animation.stealthPieces?.some((piece) => piece.id === p.id)) return true;
    return false;
  };
  return (
    <div
      className={`board-frame${subspaceActive ? " subspace-active" : ""}${subspaceOpening ? " subspace-opening" : ""}${subspaceClosing ? " subspace-closing" : ""}`}
      ref={boardRef}
      data-time-stop={timeStopped ? "active" : undefined}
      data-concealed-active={concealedActive ? "true" : undefined}
    >
      {state.phase === "combat" && (state.subspace || state.time_stop) && (
        <div className="board-timed-badges" aria-live="polite">
          {state.subspace && (
            <span className="timed-badge subspace" data-testid="subspace-status">
              아공간 개방 · 남은 {state.subspace.remaining}수
            </span>
          )}
          {state.time_stop && (
            <span className="timed-badge time-stop" data-testid="time-stop-status">
              시간정지 · 남은 {state.time_stop.remaining}수 · 턴 종료만 가능
            </span>
          )}
        </div>
      )}
      <div className="rank-labels">
        {"87654321".split("").map((r) => (
          <span key={r}>{r}</span>
        ))}
      </div>
      <div className="board-stage">
        <ChessBoard role="group" aria-label="체스 보드" {...annotations.handlers}
          className={`${subspaceActive ? "subspace-active" : ""}${inspectedSpaceExpansion ? " effect-preview-subspace-ready" : ""}`}
          subspace={subspaceActive ? (
            <SubspaceRing
              state={state}
              input={input}
              inspectedEnemy={inspectedEnemy}
              enemyInspection={enemyInspection}
              previewCells={subspacePreviewCells}
              opening={subspaceOpening}
              closing={subspaceClosing}
            />
          ) : null}
          onContextMenu={(event) => {
            annotations.handlers.onContextMenu(event);
            if (annotations.consumeContextDrag()) return;
            const bounds = event.currentTarget.getBoundingClientRect();
            const file = Math.floor((event.clientX - bounds.left) / bounds.width * 8);
            const rank = Math.floor((event.clientY - bounds.top) / bounds.height * 8);
            let targetCell: number | null = null;
            if (file >= 0 && file < 8 && rank >= 0 && rank < 8) {
              targetCell = rank * 8 + file;
            } else if (subspaceActive) {
              targetCell = (subspaceCells ?? SUBSPACE_RING).find((entry) => entry.file === file && entry.rank === rank)?.cell ?? null;
            }
            const piece = targetCell !== null ? boardPieces.find((candidate) => candidate.cell === targetCell) : undefined;
            if (piece) { event.preventDefault(); setDetailId(piece.id); }
          }}
          renderSquare={(i) => {
            const piece = boardPieces.find((p) => p.cell === i);
            const legal =
              !activeAbility &&
              (selected !== null || draggedPiece !== null) &&
              state.moves.some(
                (m) => m.from === (draggedPiece?.cell ?? selected) && m.to === i,
              );
            const enemyCapture = !!inspectedEnemy && enemyCaptures.has(i);
            const enemyMove = !!inspectedEnemy && !piece && enemyMoves.has(i);
            const abilityTarget = activeAbility?.targets.find((target) => target.cell === i);
            const preview = activeAbility?.targets.find((target) => target.cell === hoveredAbilityTarget) ?? (activeAbility?.targets.length === 1 ? activeAbility.targets[0] : undefined);
            const fallout = state.cell_effects.find((effect) => effect.cell === i && effect.id === "fallout");
            const plague = state.cell_effects.find((effect) => effect.cell === i && effect.id === "plague");
            const pathIndex = preview?.paths.findIndex((path) => path.includes(i)) ?? -1;
            const targetId = piece?.id ?? 10000 + i;
            const effectTarget = state.effect_choice?.targets.includes(targetId);
            const cardTarget = draggedCard
              ? !draggedCard.disabled_reason && draggedCard.definition.targeted && draggedCard.targets.includes(targetId)
              : targetCard?.targets.includes(targetId);
            const target = cardTarget || !!abilityTarget || effectTarget;
            const dropCandidate = !!drag.drag && drag.drag.cell === i;
            const dropValid = dropCandidate && !!drag.drag?.valid;
            const staged = cardTargets.includes(targetId) || abilityTargets.includes(i) || (piece && cardUpgrades.some((u) => u.id === piece.id));
            const square = `${"abcdefgh"[i % 8]}${8 - Math.floor(i / 8)}`;
            const pieceHasExplosive = state.phase === "combat" && hasExplosiveStatus(piece);
            const previewArea = effectPreviewArea.has(i);
            const previewCenter = effectPreviewCenters.has(i);
            const previewPlant = effectPreviewPlant.has(i);
            const previewSwap = swapTargets.has(i);
            const previewCorpse = exchangeCorpses.has(i);
            const previewRisk = exchangeRisks.has(i);
            const previewVamp = vampirismTargets.has(i);
            const previewWhirl = whirlwindArea.has(i);
            const previewPullTarget = escortTargets.has(i);
            const previewPullDest = escortDest.has(i);
            const previewErasureTarget = erasureTargets.has(i);
            const previewErasureDest = erasureDest.has(i);
            const previewAnnihilation = annihilationArea.has(i);
            const enemyEffectAttr = previewArea ? "area"
              : previewPlant ? "plant"
              : previewAnnihilation ? "annihilation"
              : previewSwap ? "position_shift"
              : previewVamp ? "vampirism"
              : previewCorpse ? "corpse"
              : previewRisk ? "risk"
              : previewWhirl ? "whirlwind"
              : previewPullTarget ? "pull_target"
              : previewPullDest ? "pull_dest"
              : previewErasureTarget ? "erasure_target"
              : previewErasureDest ? "erasure_dest"
              : undefined;
            const lastEnemyHighlight = !concealedActive && state.phase === "combat" && (lastEnemyMove?.from === i || lastEnemyMove?.to === i);
            const timeStopTooltip = timeStopped && piece?.owner === 0 ? "시간정지 중에는 턴 종료만 할 수 있습니다." : undefined;
            return (
              <BoardSquare cell={i}
                key={i}
                data-square={square}
                data-legal={legal || undefined}
                data-drop={dropCandidate ? (dropValid ? "valid" : "invalid") : undefined}
                data-enemy-move={enemyMove || undefined}
                data-enemy-capture={enemyCapture || undefined}
                data-effect-preview={enemyEffectAttr}
                data-effect-preview-center={previewCenter || undefined}
                data-last-enemy-move={lastEnemyHighlight || undefined}
                className={`${lastEnemyHighlight ? "last-enemy-move" : ""} ${(restView ? restChoice?.cell : selected) === i ? "selected" : ""} ${inspectedEnemy?.cell === i ? "enemy-selected" : ""} ${restView && restChoice?.cell === i ? "rest-selected" : ""} ${legal ? "legal" : ""} ${target ? "targetable" : ""} ${staged ? "card-staged" : ""} ${dropCandidate ? dropValid ? "drop-valid" : "drop-invalid" : ""} ${fallout ? "fallout-cell" : ""} ${plague ? "plague-cell" : ""} ${preview?.blast.includes(i) ? "blast-preview" : ""} ${previewArea ? "effect-preview-area" : ""} ${previewCenter ? "effect-preview-center" : ""} ${previewPlant ? "effect-preview-plant" : ""} ${previewSwap ? "effect-preview-swap" : ""} ${previewCorpse ? "effect-preview-corpse" : ""} ${previewRisk ? "effect-preview-risk" : ""} ${previewVamp ? "effect-preview-vampirism" : ""} ${previewWhirl ? "effect-preview-whirlwind" : ""} ${previewPullTarget ? "effect-preview-pull-target" : ""} ${previewPullDest ? "effect-preview-pull-dest" : ""} ${previewErasureTarget ? "effect-preview-erasure-target" : ""} ${previewErasureDest ? "effect-preview-erasure-dest" : ""} ${previewAnnihilation ? "effect-preview-annihilation" : ""} ${pathIndex >= 0 ? `pierce-path path-${pathIndex}` : ""} ${bossRisk.has(i) ? "boss-risk" : ""} ${bossTargets.has(i) ? "boss-target" : ""} ${state.boss?.hook_target === i ? "boss-hook-target" : ""}`}
                title={abilityTarget ? `${activeAbility?.name}${abilityTarget.chance !== null ? ` · 명중률 ${abilityTarget.chance}%` : ""}` : plague ? `역병 · 남은 ${plague.remaining}라운드 · 진입 시 식재료와 페스트 3` : fallout ? `방사성 낙진 · 남은 ${fallout.remaining}라운드 · 턴 종료 시 제거` : timeStopTooltip ? timeStopTooltip : piece ? [typeof piece.hatch_turns_remaining === "number" ? `부화까지 적 턴 종료 ${piece.hatch_turns_remaining}회` : "", ...statusVisuals(piece).map((status) => `${status.label}: ${status.description}`), piece.self_defense ? "호신용품: 적에게 직접 포획되어 사망하면 포획한 적도 사망합니다." : ""].filter(Boolean).join("\n") || undefined : undefined}
                onMouseEnter={() => {
                  if (abilityTarget) input.hoverAbility(i);
                  if (pieceHasExplosive && !presentationBusy) {
                    setHoveredExplosiveSquare(i);
                    if (!inspectedIgnite) queryIgnitePreview();
                  }
                }}
                onMouseLeave={() => {
                  if (hoveredAbilityTarget === i) input.hoverAbility(null);
                  if (hoveredExplosiveSquare === i) setHoveredExplosiveSquare(null);
                }}
                onFocus={() => {
                  if (pieceHasExplosive && !presentationBusy) {
                    setHoveredExplosiveSquare(i);
                    if (!inspectedIgnite) queryIgnitePreview();
                  }
                }}
                onBlur={() => {
                  if (hoveredExplosiveSquare === i) setHoveredExplosiveSquare(null);
                }}
                onPointerDown={(event) => { if (piece) drag.startPiece(event, piece); }}
                onDragStart={(event) => event.preventDefault()}
                onClick={() => input.clickSquare(i)}
                disabled={
                  !input.policy.board || (!restView &&
                  (state.phase !== "combat" || !!promotion || (!!state.effect_choice && !effectTarget) || (!state.effect_choice && !turn && piece?.owner !== 1 && !(!piece && inspectedEnemy))))
                }
                aria-label={`${square}${piece ? ` ${piece.owner === 0 ? "백" : piece.owner === 1 ? "흑" : "중립"} ${piece.name}${piece.stats ? ` 체력 ${piece.stats.health} 공격력 ${piece.stats.attack} 행마권 ${piece.stats.move_rights}` : ""}${piece.royal ? " 로얄" : ""}${typeof piece.hatch_turns_remaining === "number" ? ` 부화까지 적 턴 종료 ${piece.hatch_turns_remaining}회` : ""}${pieceHasExplosive ? " 폭발물" : ""}${piece.dice_roll ? ` 주사위 ${piece.dice_roll}` : ""}${piece.ward ? " 가호" : ""}${piece.self_defense ? " 호신용품 보호 대상" : ""}${piece.limiter ? ` 리미터 해제 남은 이동 ${piece.limiter.moves_left}회 0회가 되면 사망하고 턴 종료` : ""}` : " 빈 칸"}${fallout ? ` 방사성 낙진 ${fallout.remaining}라운드` : ""}${previewArea || previewAnnihilation ? " 효과 예정 범위" : ""}${bossRisk.has(i) ? " 보스 예고 위험 범위" : ""}${state.boss?.hook_target === i ? " 갈고리 반격 대상" : ""}${legal ? " 이동 가능" : ""}${enemyMove ? " 적 이동 가능" : ""}${enemyCapture ? " 적 포획 가능" : ""}${abilityTargets.includes(i) ? " 능력 선택됨" : cardTargets.includes(targetId) ? " 카드 선택됨" : ""}`}
                aria-pressed={abilityTargets.includes(i) || (restView
                  ? restChoice?.cell
                  : inspectedEnemy?.cell ?? selected) === i}
              >
                <TargetPreview legal={legal} occupied={!!piece} enemyMove={enemyMove} enemyCapture={enemyCapture}
                  bossTarget={bossTargets.has(i)} hookTarget={state.boss?.hook_target === i}
                  abilityTarget={abilityTarget} fallout={fallout} staged={!!staged}
                  effectPreviewCenter={previewCenter} effectPreviewPlant={previewPlant}
                  selectionNumber={abilityTargets.includes(i) ? abilityTargets.indexOf(i) + 1 : cardTargets.indexOf(targetId) + 1 || "✓"} />
              </BoardSquare>
            );
          }}
          paths={<>
            {inspectedEnemy && enemyRoutes.length > 0 && <svg className="enemy-routes" viewBox="0 0 8 8" preserveAspectRatio="none" aria-hidden="true">
            {enemyRoutes.map((route) => <polyline key={route.join(",")} points={route.map((cell) => {
              const p = cellCenterPoint(cell, subspaceCells);
              return `${p.x},${p.y}`;
            }).join(" ")} />)}
          </svg>}
          </>}
          pieces={<div className="piece-layer">
            {boardPieces.filter((p) => !keepHiddenInPieceLayer(p)).map((p) => (
              <BoardPiece
                key={p.id}
                piece={p}
                subspaceCells={subspaceCells}
                dragGhost={drag.drag?.kind === "piece" && drag.drag.piece.id === p.id}
                noTransition={Boolean(
                  (animation?.dragged && animation.actor?.id === p.id)
                  || (animation?.impactDone && (
                    animation.relocations?.some((rel) => rel.piece.id === p.id)
                    || animation.stealthPieces?.some((piece) => piece.id === p.id)
                  ))
                )}
                onSelect={() => input.clickSquare(p.cell)}
                onHoverStatus={(kind) => {
                  if (kind === "explosive" && !presentationBusy) {
                    setHoveredExplosiveBadge(p.cell);
                    if (!inspectedIgnite) queryIgnitePreview();
                  } else {
                    setHoveredExplosiveBadge((current) => current === p.cell ? null : current);
                  }
                }}
                focused={
                  restView && restChoice?.id === p.id
                }
                previewKey={
                  restChoice?.id === p.id ? previewKey : undefined
                }
              />
            ))}
            {state.phase === "rest" &&
              restPiece?.dead &&
              restChoice && (
                <span
                  className="piece rest-ghost rest-focused"
                  style={{
                    left: `${(restChoice.cell % 8) * 12.5}%`,
                    top: `${Math.floor(restChoice.cell / 8) * 12.5}%`,
                  }}
                >
                  <PieceImage pieceKey={restPiece.key} />
                  <small>미리보기</small>
                </span>
              )}
          </div>}
          annotations={state.phase === "combat" && (boardAnnotations.length > 0 || annotationPreview) &&
            <svg className="board-annotations" viewBox="0 0 8 8" preserveAspectRatio="none" aria-hidden="true">
              <defs><marker id="board-annotation-head" markerWidth=".42" markerHeight=".42" refX=".36" refY=".21" viewBox="0 0 .42 .42" orient="auto" markerUnits="userSpaceOnUse"><path d="M 0 0 L .42 .21 L 0 .42 Z" /></marker></defs>
              {[...boardAnnotations, ...(annotationPreview ? [annotationPreview] : [])].map(({ from, to }, index) =>
                from === to
                  ? <circle key={`${from}-${to}-${index}`} className={`board-annotation-mark ${index === boardAnnotations.length ? "preview" : ""}`} data-cell={from} cx={from % 8 + .5} cy={Math.floor(from / 8) + .5} r=".38" />
                  : <line key={`${from}-${to}-${index}`} className={`board-annotation-arrow ${index === boardAnnotations.length ? "preview" : ""}`} data-from={from} data-to={to}
                      x1={from % 8 + .5} y1={Math.floor(from / 8) + .5} x2={to % 8 + .5} y2={Math.floor(to / 8) + .5} markerEnd="url(#board-annotation-head)" />)}
            </svg>}
          effects={<><CombatEffects key={animation?.sequence ?? "idle"} plan={animation} /><StatusEffects effects={statusEffects} subspaceCells={subspaceCells} /></>}
        />
      </div>
      {detailPiece && <div className="piece-detail-backdrop" role="presentation" onClick={() => setDetailId(null)}>
        <section className="piece-detail-popup" role="dialog" aria-modal="true" aria-label={`${detailPiece.name} 상세정보`} onClick={(event) => event.stopPropagation()} onKeyDown={(event) => { if (event.key === "Escape") setDetailId(null); }}>
          <button type="button" className="text-button piece-detail-close" autoFocus onClick={() => setDetailId(null)}>닫기 ×</button>
          <header><PieceImage pieceKey={detailPiece.key} owner={detailPiece.owner} /><div><h2>{detailPiece.name}</h2><p>{detailPiece.royal ? "★ 로얄 · " : ""}{detailPiece.owner === 0 ? "아군" : detailPiece.owner === 1 ? "적군" : "중립"}</p></div></header>
          <h3>행마법</h3><p>{movementInfo(detailPiece).movement}</p>
          <h3>특수능력</h3><p>{movementInfo(detailPiece).special || detailPiece.description || "없음"}</p>
          {detailPiece.description && <p>{detailPiece.description}</p>}
          {state.abilities?.filter((ability) => ability.piece_id === detailPiece.id).map((ability) => <p key={ability.id}><b>{ability.name}</b> · {ability.description}</p>)}
          <h3>상태이상</h3><PieceStatuses statuses={detailPiece.statuses} details />
        </section>
      </div>}
      {promotion && (
        <PromotionPicker
          options={promotion.options}
          square={`${"abcdefgh"[promotion.to % 8]}${8 - Math.floor(promotion.to / 8)}`}
          onChoose={input.confirmPromotion}
          onCancel={input.cancelPromotion}
        />
      )}
      {targetCard?.definition.selection_mode === "upgrade" && input.focusedUpgrade && (
        <CardUpgradePanel key={input.focusedUpgrade.id} card={targetCard} piece={input.focusedUpgrade}
          paths={state.upgrade_paths} onConfirm={input.confirmCardUpgrade} onCancel={input.closeCardUpgrade} />
      )}
      <div className="file-labels">
        {"abcdefgh".split("").map((f) => (
          <span key={f}>{f}</span>
        ))}
      </div>
    </div>
  );
}
