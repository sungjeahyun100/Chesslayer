import type { Snapshot } from "../types";
import type { GameInput } from "../game/useGameInput";

export function ActionHint({ state, input }: { state: Snapshot; input: GameInput }) {
  const { activeAbility, abilityTargets, send } = input;
  return <>
    {state.phase === "combat" && (state.effect_choice || activeAbility) && (
      <div
        className="action-hint"
        aria-live="polite"
      >
        {state.effect_choice ? <><strong>{state.effect_choice.name}</strong><span>표시된 대상을 선택하세요.</span>{state.effect_choice.can_finish && <button className="primary" onClick={() => send({ type: "resolve_effect", target: 0 })}>배치 완료</button>}</> : activeAbility ? <>
          <strong>{activeAbility.name}</strong>
          {activeAbility.max_targets > 1 ? <>
            <span>대상 {abilityTargets.length}개 선택 · {activeAbility.min_targets === activeAbility.max_targets
              ? activeAbility.min_targets : `${activeAbility.min_targets}~${activeAbility.max_targets}`}개 필요</span>
            <button className="primary" disabled={abilityTargets.length < activeAbility.min_targets} onClick={input.confirmAbility}>확정</button>
          </> : <span>표시된 대상 칸을 선택하세요.</span>}
          <button className="text-button" onClick={input.cancelAbility}>취소 Esc</button>
        </> : null}
      </div>
    )}
  </>;
}
