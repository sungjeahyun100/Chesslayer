import { useEffect, useState, type ReactNode } from "react";
import type { CompendiumPiece } from "../Compendium";
import type { Snapshot } from "../types";
import type { GameInput } from "../game/useGameInput";
import { BattleHeading, TurnPill } from "../components/BattleHeading";
import { ActionHint } from "../components/ActionHint";
import { BattleSkillBar } from "../components/BattleSkillBar";
import { CombatResources } from "../components/CombatResources";
import { InventoryPanel } from "../components/InventoryPanel";
import { PieceInspector } from "../components/PieceInspector";
import { abilityVariantKey } from "../components/pieceInspectionData";
import { RelicList } from "../components/RelicList";
import { PieceImage } from "../PieceImage";

export function BattleScreen({ state, input, board, timeRemainingSeconds, battleNotice = null, compendiumPieces = [] }: { state: Snapshot; input: GameInput; board: ReactNode; timeRemainingSeconds: number | null; battleNotice?: string | null; compendiumPieces?: CompendiumPiece[]; }) {
  const { enemyInspection, selected, activeAbility, relicActor } = input;
  const [hoveredAbilityCost, setHoveredAbilityCost] = useState<number | null>(null);
  const armedRelicId = relicActor?.relicId
    ?? (activeAbility && state.relics.some((relic) => relic.id === activeAbility.id) ? activeAbility.id : null);
  const inspectedEnemy = state.phase === "combat" ? state.pieces.find((piece) => piece.id === enemyInspection?.piece_id && piece.cell === enemyInspection?.cell) : undefined;
  const selectedPiece = inspectedEnemy || state.pieces.find((piece) => piece.cell === selected);
  const selectedAbilities = state.abilities?.filter((ability) => ability.piece_id === selectedPiece?.id) ?? [];
  const initiativeRemaining = selectedPiece?.owner === 1 ? state.enemy_initiative_turns_left ?? 0 : state.initiative_turns_left ?? 0;
  const corpseCount = state.pieces.filter((piece) => piece.key === "corpse").length;
  const timeStopped = state.phase === "combat" && Boolean(state.time_stop);
  const concealedEnemies = state.phase === "combat" ? (state.concealed_enemies ?? []) : [];
  const mana = state.resources.mana;
  const manaAmount = mana?.amount ?? null;
  const recovery = mana?.policy.turn_start;
  const manaRule = (recovery && (recovery.kind === "add"
    ? `내 턴 시작 시 남은 마나에 ${recovery.amount}를 더합니다.`
    : `내 턴 시작 시 마나가 ${recovery.amount}로 회복됩니다.`));

  useEffect(() => {
    setHoveredAbilityCost(null);
  }, [selectedPiece?.id, state.turn, state.phase]);

  const activeAbilityCost =
    state.phase === "combat" && state.turn === 0 && input.policy.act && activeAbility
      ? (activeAbility.mana_cost
        ?? selectedPiece?.active_ability_info?.find(
          (entry) => abilityVariantKey(entry) === abilityVariantKey(activeAbility),
        )?.mana_cost
        ?? 0)
      : 0;
  const previewManaCost = hoveredAbilityCost !== null ? hoveredAbilityCost : activeAbilityCost;

  return <>
    <aside className="battle-hud-left">
      <div className="battle-hud-left-top">
        <BattleHeading state={state} compactCombat />
        {state.phase === "combat" && timeRemainingSeconds !== null && (
          <div className="battle-clock" data-warning={timeRemainingSeconds <= 30}>
            <span>남은 전투 시간</span>
            <strong role="timer">
              {String(Math.floor(timeRemainingSeconds / 60)).padStart(2, "0")}:{String(timeRemainingSeconds % 60).padStart(2, "0")}
            </strong>
          </div>
        )}
        {state.relics.some(r => r.id === "omnipotence") && <p className="battle-rule-note">전능: 적 로얄의 1랭크 도착을 막으세요.</p>}
        <RelicList relics={state.relics} onActivate={input.chooseRelic} armedRelicId={armedRelicId} />
      </div>
      {state.phase === "combat" && manaAmount !== null && (
        <div className="battle-hud-left-resources">
          <CombatResources
            mana={manaAmount}
            baseMana={mana?.policy.initial}
            round={state.round}
            turn={state.turn}
            encounter={state.encounter}
            manaRule={manaRule}
            previewManaCost={previewManaCost}
          />
        </div>
      )}
    </aside>
    <section className="battle-area" data-time-stop={timeStopped ? "active" : undefined}
      data-frozen-owner={timeStopped ? state.time_stop?.frozen_owner : undefined}>
      {state.phase === "combat" && battleNotice && <p className="battle-inline-notice" role="status" aria-live="polite">{battleNotice}</p>}
      {board}
      {state.phase === "combat" && selectedPiece && selectedPiece.owner === 0 && !inspectedEnemy && (
        <BattleSkillBar
          piece={selectedPiece}
          liveAbilities={selectedAbilities}
          relics={state.relics}
          activeAbility={activeAbility}
          canAct={state.turn === 0 && input.policy.act}
          inputBlocked={input.policy.blocked}
          manaAmount={manaAmount}
          onActivate={input.chooseAbility}
          onCancelAbility={input.cancelAbility}
          onHoverCost={setHoveredAbilityCost}
        />
      )}
      <ActionHint state={state} input={input} />
    </section>
    <aside className="battle-hud-right">
      <div className="battle-hud-right-top">
        <TurnPill state={state} />
      </div>
      <div className="battle-hud-right-context">
        {state.phase === "combat" && <InventoryPanel state={state} input={input} />}
        {selectedPiece && <PieceInspector piece={selectedPiece} enemy={!!inspectedEnemy}
          usesMoveRights={false} usesManaMovement={!!mana?.pays_for_movement}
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
      {state.phase === "combat" && (
        <div className="battle-hud-right-actions" data-time-stop={state.time_stop?.frozen_owner === 0 ? "active" : undefined}>
          <button
            type="button"
            className="battle-undo-button"
            disabled={!state.can_undo || state.turn !== 0 || input.policy.blocked}
            onClick={() => input.send({ type: "undo_battle_action" })}
          >
            무르기
          </button>
          {state.can_end_turn && (
            <button
              type="button"
              className="primary turn-end-button"
              disabled={!input.policy.endTurn}
              onClick={() => input.send({ type: "end_turn" })}
            >
              턴 종료
            </button>
          )}
        </div>
      )}
    </aside>
  </>;
}
