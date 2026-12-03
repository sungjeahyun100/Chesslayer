import type { ReactNode } from "react";
import type { Snapshot } from "../types";
import type { GameInput } from "../game/useGameInput";
import type { BoardDrag } from "../game/useBoardDrag";
import { BattleHeading } from "../components/BattleHeading";
import { ActionHint } from "../components/ActionHint";
import { CardHand } from "../components/CardHand";
import { PieceInspector } from "../components/PieceInspector";
import { RelicList } from "../components/RelicList";

export function BattleScreen({ state, cardState, cardMovement, input, drag, board, battleNotice = null }: { state: Snapshot; cardState: Snapshot;
  cardMovement: { sequence: number; before: Snapshot; next: Snapshot } | null; input: GameInput; drag: BoardDrag; board: ReactNode; battleNotice?: string | null; }) {
  const { enemyInspection, selected, activeAbility, targetCard } = input;
  const inspectedEnemy = state.phase === "combat" ? state.pieces.find((piece) => piece.id === enemyInspection?.piece_id && piece.cell === enemyInspection?.cell) : undefined;
  const selectedPiece = inspectedEnemy || state.pieces.find((piece) => piece.cell === selected);
  const selectedAbilities = state.abilities?.filter((ability) => ability.piece_id === selectedPiece?.id) ?? [];
  const initiativeRemaining = selectedPiece?.owner === 1 ? state.enemy_initiative_turns_left ?? 0 : state.initiative_turns_left ?? 0;
  return <>
    <div className="battle-column">
      <section className="battle-area">
        <BattleHeading state={state} onEndTurn={() => input.send({ type: "end_turn" })} endTurnDisabled={!input.policy.act} />
        {state.endless_scaling && <p className="endless-modifiers">{state.endless_scaling.stage}단계 · {state.endless_scaling.special} · {state.endless_scaling.modifiers.join(" / ") || "특수 강화 없음"}</p>}
        {state.relics.some(r => r.id === "omnipotence") && <p className="muted">전능: 적 로얄의 1랭크 도착을 막으세요.</p>}
        {state.squad_id === "avenger" && <p className="muted">카드로 행마권을 부여하세요. 이동 후에도 턴이 계속됩니다.</p>}
        {state.phase === "combat" && battleNotice && <p className="battle-inline-notice" role="status" aria-live="polite">{battleNotice}</p>}
        {board}
        <ActionHint state={state} input={input} />
      </section>
      {state.phase === "combat" && <CardHand state={cardState} movement={cardMovement} selectedCardId={targetCard?.id} selectedCount={input.stagedCount}
        onChoose={input.chooseCard} onDragStart={drag.startCard} draggingCard={drag.drag} disabled={!input.policy.act} />}
    </div>
    <aside className="sidebar">
      {selectedPiece && <PieceInspector piece={selectedPiece} enemy={!!inspectedEnemy} abilities={selectedAbilities}
        activeAbility={activeAbility} canUseAbility={state.turn === 0} inputEnabled={input.policy.act} onAbility={input.chooseAbility}
        boss={state.boss} initiativeRemaining={initiativeRemaining} enemyEffects={inspectedEnemy ? enemyInspection?.effects : undefined} />}
      <div className="combat-resources" aria-label={`마나 ${state.mana}, 포탄량 ${state.ammo ?? 0}`}>
        <div className="combat-resource"><span className="mana-orb">{state.mana}</span><span>마나 {state.mana} / {Math.max(3, state.mana)}</span></div>
        <div className="combat-resource"><span className="mana-orb">{state.ammo ?? 0}</span><span>포탄량 {state.ammo ?? 0} / {state.ammo_capacity ?? 10}</span></div>
      </div>
      <RelicList relics={state.relics} />
    </aside>
  </>;
}
