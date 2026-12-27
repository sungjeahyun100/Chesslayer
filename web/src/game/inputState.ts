import type { Ability, EnemyInspection, MoveView, Promotion, Snapshot } from "../types";

export type InputState =
  | { mode: "idle" }
  | { mode: "piece"; cell: number }
  | { mode: "enemy"; inspection: EnemyInspection }
  | { mode: "ability"; cell: number; ability: Ability; targets: number[]; hovered: number | null }
  | { mode: "relic-actor"; relicId: string; name: string; cells: number[]; abilities?: Ability[] }
  | { mode: "item"; id: string }
  | { mode: "ambush"; from: number; to: number; options: MoveView[]; dragged: boolean }
  | { mode: "promotion"; from: number; to: number; options: Promotion[]; dragged?: boolean }

export type InputAction =
  | { type: "reset" }
  | { type: "select-piece"; cell: number }
  | { type: "inspect-enemy"; inspection: EnemyInspection }
  | { type: "select-item"; id: string }
  | { type: "select-ability"; cell: number; ability: Ability }
  | { type: "select-relic-actor"; relicId: string; name: string; cells: number[]; abilities?: Ability[] }
  | { type: "cancel-ability" }
  | { type: "toggle-ability-target"; cell: number; limit: number }
  | { type: "hover-ability"; cell: number | null }
  | { type: "choose-move"; from: number; to: number; options: MoveView[]; dragged: boolean }
  | { type: "promote"; from: number; to: number; options: Promotion[]; dragged?: boolean }
  | { type: "cancel-promotion" };

export const idleInput: InputState = { mode: "idle" };

export function movePreview(moves: MoveView[], from: number | null, to: number) {
  const options = from == null ? [] : moves.filter((move) => move.from === from && move.to === to);
  return {
    legal: options.length > 0,
    manaCost: options[0]?.mana_cost ?? null,
    ambushLabel: options.map((move) => move.ambush_label).filter(Boolean).join("\n"),
  };
}

const toggle = (values: number[], value: number) => values.includes(value)
  ? values.filter((item) => item !== value) : [...values, value];

// The reducer only stores UI choices. Legal targets and actions come from WASM.
export function inputReducer(state: InputState, action: InputAction): InputState {
  switch (action.type) {
    case "reset": return idleInput;
    case "select-piece": return { mode: "piece", cell: action.cell };
    case "inspect-enemy": return { mode: "enemy", inspection: action.inspection };
    case "select-item": return { mode: "item", id: action.id };
    case "select-ability": return { mode: "ability", cell: action.cell, ability: action.ability, targets: [], hovered: null };
    case "select-relic-actor": return { mode: "relic-actor", relicId: action.relicId, name: action.name, cells: action.cells, abilities: action.abilities };
    case "cancel-ability": return state.mode === "ability" ? { mode: "piece", cell: state.cell } : state;
    case "toggle-ability-target": return state.mode === "ability" && (state.targets.includes(action.cell) || state.targets.length < action.limit)
      ? { ...state, targets: toggle(state.targets, action.cell) } : state;
    case "hover-ability": return state.mode === "ability" ? { ...state, hovered: action.cell } : state;
    case "choose-move": return { mode: "ambush", from: action.from, to: action.to, options: action.options, dragged: action.dragged };
    case "promote": return { mode: "promotion", from: action.from, to: action.to, options: action.options, dragged: action.dragged };
    case "cancel-promotion": return state.mode === "promotion" ? { mode: "piece", cell: state.from } : state;
  }
}

// Read-only projections keep renderers independent of reducer actions.
export function inputView(input: InputState) {
  return {
    selected: input.mode === "piece" || input.mode === "ability" ? input.cell : "from" in input ? input.from : null,
    enemyInspection: input.mode === "enemy" ? input.inspection : null,
    activeAbility: input.mode === "ability" ? input.ability : null,
    relicActor: input.mode === "relic-actor" ? input : null,
    abilityTargets: input.mode === "ability" ? input.targets : [],
    hoveredAbilityTarget: input.mode === "ability" ? input.hovered : null,
    promotion: input.mode === "promotion" ? input : null,
    ambush: input.mode === "ambush" ? input : null,
  };
}

export interface InputGate {
  modalOpen: boolean;
  presentationBusy: boolean;
  inventoryInModal?: boolean;
}

// Future animation playback can use presentationBusy without changing handlers.
// Enemy inspection remains available during the enemy turn, as before.
export function inputPolicy(
  state: Pick<Snapshot, "phase" | "turn" | "effect_choice"> & { time_stop?: Snapshot["time_stop"] },
  input: InputState,
  gate: InputGate,
) {
  const blocked = gate.modalOpen || gate.presentationBusy;
  const board = !blocked && input.mode !== "promotion" && input.mode !== "ambush";
  const timeStopped = state.time_stop?.frozen_owner === 0;
  const combatTurn = board && state.phase === "combat" && state.turn === 0 && !state.effect_choice;
  const act = combatTurn && !timeStopped;
  return {
    blocked,
    board,
    act,
    item: state.phase === "combat" ? act : !gate.presentationBusy && (!gate.modalOpen || !!gate.inventoryInModal),
    endTurn: combatTurn,
    inspect: board && state.phase === "combat" && !state.effect_choice,
    effect: board && state.phase === "combat" && !!state.effect_choice,
  };
}
