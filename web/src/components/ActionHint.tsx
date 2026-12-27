import type { Snapshot } from "../types";
import type { GameInput } from "../game/useGameInput";

const relicSourcePrompt: Record<string, string> = {
  alekhine_battery: "위치를 바꿀 첫 번째 기물을 선택하세요.",
  frontline_leap: "이동시킬 아군 기물을 선택하세요.",
  irregular_ambush: "기습을 실행할 아군 기물을 선택하세요.",
};

const relicTargetPrompt: Record<string, string> = {
  alekhine_battery: "자리를 바꿀 상대 기물을 선택하세요.",
  frontline_leap: "도약할 빈 칸을 선택하세요.",
};

export function ActionHint({ state, input }: { state: Snapshot; input: GameInput }) {
  const { activeAbility, relicActor, abilityTargets, send } = input;
  return <>
    {state.phase === "combat" && (state.effect_choice || activeAbility || relicActor) && (
      <div
        className="action-hint"
        aria-live="polite"
      >
        {state.effect_choice ? <><strong>{state.effect_choice.name}</strong><span>표시된 대상을 선택하세요.</span>{state.effect_choice.can_finish && <button className="primary" onClick={() => send({ type: "resolve_effect", target: 0 })}>배치 완료</button>}</> : relicActor ? <>
          <strong>{relicActor.name}</strong>
          <span>{relicSourcePrompt[relicActor.relicId] ?? "사용할 아군 기물을 선택하세요."}</span>
          <button className="text-button" onClick={input.reset}>취소 Esc</button>
        </> : activeAbility ? <>
          <strong>{activeAbility.name}</strong>
          {activeAbility.max_targets > 1 ? <>
            <span>대상 {abilityTargets.length}개 선택 · {activeAbility.min_targets === activeAbility.max_targets
              ? activeAbility.min_targets : `${activeAbility.min_targets}~${activeAbility.max_targets}`}개 필요</span>
            <button className="primary" disabled={abilityTargets.length < activeAbility.min_targets} onClick={input.confirmAbility}>확정</button>
          </> : <span>{relicTargetPrompt[activeAbility.id] ?? "표시된 대상 칸을 선택하세요."}</span>}
          <button className="text-button" onClick={input.cancelAbility}>취소 Esc</button>
        </> : null}
      </div>
    )}
  </>;
}
