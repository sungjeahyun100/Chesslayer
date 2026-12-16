import type { ReactNode } from "react";
import type { CompendiumPiece } from "../Compendium";
import type { Snapshot } from "../types";
import type { GameInput } from "../game/useGameInput";
import type { BoardDrag } from "../game/useBoardDrag";
import { BattleHeading, TurnPill } from "../components/BattleHeading";
import { ActionHint } from "../components/ActionHint";
import { CardHand } from "../components/CardHand";
import { CombatResources } from "../components/CombatResources";
import { InventoryPanel } from "../components/InventoryPanel";
import { EnemyIntentPanel } from "../components/EnemyIntentPanel";
import { PieceInspector } from "../components/PieceInspector";
import { RelicList } from "../components/RelicList";
import { PieceImage } from "../PieceImage";

export function BattleScreen({ state, cardState, cardMovement, input, drag, board, battleNotice = null, compendiumPieces = [] }: { state: Snapshot; cardState: Snapshot;
  cardMovement: { sequence: number; before: Snapshot; next: Snapshot } | null; input: GameInput; drag: BoardDrag; board: ReactNode; battleNotice?: string | null; compendiumPieces?: CompendiumPiece[]; }) {
  const { enemyInspection, selected, activeAbility, targetCard } = input;
  const inspectedEnemy = state.phase === "combat" ? state.pieces.find((piece) => piece.id === enemyInspection?.piece_id && piece.cell === enemyInspection?.cell) : undefined;
  const selectedPiece = inspectedEnemy || state.pieces.find((piece) => piece.cell === selected);
  const selectedAbilities = state.abilities?.filter((ability) => ability.piece_id === selectedPiece?.id) ?? [];
  const initiativeRemaining = selectedPiece?.owner === 1 ? state.enemy_initiative_turns_left ?? 0 : state.initiative_turns_left ?? 0;
  const corpseCount = state.pieces.filter((piece) => piece.key === "corpse").length;
  const timeStopped = state.phase === "combat" && Boolean(state.time_stop);
  const concealedEnemies = state.phase === "combat" ? (state.concealed_enemies ?? []) : [];
  const cardResources = state.mode_state?.cards;
  const mana = state.resources.mana;
  const manaAmount = mana?.amount ?? cardResources?.mana ?? null;
  const recovery = mana?.policy.turn_start;
  const manaRule = cardResources?.mana_rule ?? (recovery && (recovery.kind === "add"
    ? `내 턴 시작 시 남은 마나에 ${recovery.amount}를 더합니다.`
    : `내 턴 시작 시 마나가 ${recovery.amount}로 회복됩니다.`));
  return <>
    <aside className="battle-hud-left">
      <div className="battle-hud-left-top">
        <BattleHeading state={state} compactCombat />
        {state.endless_scaling && <p className="endless-modifiers">{state.endless_scaling.stage}단계 · {state.endless_scaling.special} · {state.endless_scaling.modifiers.join(" / ") || "특수 강화 없음"}</p>}
        {state.relics.some(r => r.id === "omnipotence") && <p className="battle-rule-note">전능: 적 로얄의 1랭크 도착을 막으세요.</p>}
        <EnemyIntentPanel state={state} />
      </div>
      {state.phase === "combat" && (manaAmount !== null || state.ammo !== null) && (
        <div className="battle-hud-left-resources">
          <CombatResources
            mana={manaAmount}
            baseMana={mana?.policy.initial}
            ammo={state.ammo}
            ammoCapacity={state.ammo_capacity}
            round={state.round}
            turn={state.turn}
            encounter={state.encounter}
            manaRule={manaRule}
          />
        </div>
      )}
    </aside>
    <section className="battle-area" data-time-stop={timeStopped ? "active" : undefined}
      data-frozen-owner={timeStopped ? state.time_stop?.frozen_owner : undefined}>
      {state.phase === "combat" && battleNotice && <p className="battle-inline-notice" role="status" aria-live="polite">{battleNotice}</p>}
      {board}
      <ActionHint state={state} input={input} />
    </section>
    <aside className="battle-hud-right">
      <div className="battle-hud-right-top">
        <TurnPill state={state} />
        <RelicList relics={state.relics} />
      </div>
      <div className="battle-hud-right-context">
        {state.phase === "combat" && <InventoryPanel state={state} input={input} />}
        {selectedPiece && <PieceInspector piece={selectedPiece} enemy={!!inspectedEnemy} abilities={selectedAbilities}
          activeAbility={activeAbility} canUseAbility={state.turn === 0} inputEnabled={input.policy.act} onAbility={input.chooseAbility}
          usesMoveRights={state.capabilities.uses_move_rights} usesManaMovement={state.capabilities.uses_mana_movement}
          compendiumPieces={compendiumPieces}
          boss={state.boss} initiativeRemaining={initiativeRemaining} enemyEffects={inspectedEnemy ? enemyInspection?.effects : undefined}
          subspace={state.subspace} timeStop={state.time_stop} corpseCount={corpseCount} />}
        {concealedEnemies.map((concealed) => (
          <section
            key={concealed.id}
            className="selected-piece-info enemy-piece-info concealed-enemy-info"
            data-testid="concealed-enemy-info"
            aria-label={`은신 적 정보: ${concealed.name}`}
          >
            <PieceImage pieceKey={concealed.image_key ?? concealed.key} owner={1} />
            <div>
              <strong>
                {concealed.name} {concealed.royal && <span className="royal-info">★ 로얄</span>}
              </strong>
              <p>{concealed.description}</p>
              <small className="effect-note timed-note">은신 상태 · 시야 밖이라 움직임과 위치가 숨겨져 있습니다.</small>
            </div>
          </section>
        ))}
      </div>
      {state.phase === "combat" && state.capabilities.can_end_turn && (
        <div className="battle-hud-right-actions" data-time-stop={state.time_stop?.frozen_owner === 0 ? "active" : undefined}>
          <button
            className="primary turn-end-button"
            disabled={!input.policy.endTurn}
            onClick={() => input.send({ type: "end_turn" })}
          >
            턴 종료
          </button>
        </div>
      )}
    </aside>
    {state.phase === "combat" && cardState.capabilities.has_cards && <CardHand state={cardState} movement={cardMovement} selectedCardId={targetCard?.id} selectedCount={input.stagedCount}
      onChoose={input.chooseCard} onDragStart={drag.startCard} draggingCard={drag.drag} disabled={!input.policy.act} />}
  </>;
}
