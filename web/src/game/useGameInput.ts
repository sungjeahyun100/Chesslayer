import { useEffect, useReducer } from "react";
import type { Ability, Command, EnemyInspection, ItemTarget, Snapshot } from "../types";
import { idleInput, inputPolicy, inputReducer, inputView, type InputGate } from "./inputState";

interface Options {
  state: Snapshot;
  gate: InputGate;
  send: (command: Command, directDrag?: boolean) => boolean;
  inspectEnemy: (cell: number) => EnemyInspection | null;
  setError: (message: string) => void;
}

export function useGameInput({ state, gate, send, inspectEnemy, setError }: Options) {
  const [input, dispatch] = useReducer(inputReducer, idleInput);
  const view = inputView(input);
  const { selected, enemyInspection, activeAbility, abilityTargets } = view;
  const policy = inputPolicy(state, input, gate);
  const boardPieces = state.pieces;
  const activeItem = input.mode === "item" ? state.inventory.find((item) => item.id === input.id) : undefined;

  // Includes worker turns and developer commands that arrive outside this controller.
  useEffect(() => { dispatch({ type: "reset" }); }, [state]);
  useEffect(() => {
    const cancel = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || (policy.blocked && !(input.mode === "item" && policy.item))) return;
      dispatch({ type: "reset" });
      setError("");
    };
    window.addEventListener("keydown", cancel);
    return () => window.removeEventListener("keydown", cancel);
  }, [policy.blocked, policy.item, setError, input]);

  function execute(command: Command, directDrag = false) {
    if (command.type === "use_item" ? !policy.item : policy.blocked) return false;
    const accepted = send(command, directDrag);
    if (accepted) dispatch({ type: "reset" });
    return accepted;
  }
  function chooseItem(id: string) {
    const item = state.inventory.find((entry) => entry.id === id);
    if (!policy.item || !item?.usable) return;
    setError("");
    if (item.targets.length === 1 && item.targets[0].type === "none") {
      execute({ type: "use_item", id, target: item.targets[0] });
    } else {
      dispatch(activeItem?.id === id ? { type: "reset" } : { type: "select-item", id });
    }
  }
  function itemTargetsAt(cell: number) {
    if (!policy.item || !activeItem?.usable) return [];
    const piece = boardPieces.find((entry) => entry.cell === cell);
    return activeItem.targets.filter((target) => (target.type === "piece" && target.id === piece?.id)
      || (target.type === "cell" && target.cell === cell));
  }
  function useItemOnTarget(target: ItemTarget) {
    if (activeItem?.targets.includes(target)) execute({ type: "use_item", id: activeItem.id, target });
  }
  function dropPiece(from: number, to: number) {
    if (!policy.act || from === to || !state.pieces.some((piece) => piece.owner === 0 && piece.cell === from)) return false;
    const moves = state.moves.filter((move) => move.from === from && move.to === to);
    if (!moves.length) return false;
    const options = moves.flatMap((move) => move.promotion ? [move.promotion] : []);
    if (options.length) dispatch({ type: "promote", from, to, options, dragged: true });
    else return execute({ type: "move", from, to }, true);
    return true;
  }
  function chooseAbility(ability: Ability) {
    if (!policy.act) return;
    const actor = state.pieces.find((piece) => piece.id === ability.piece_id);
    if (!actor) return;
    if (ability.min_targets === 0 && ability.max_targets === 0) {
      execute({ type: "use_ability", from: actor.cell, ability: ability.id, targets: [], copied_kind: ability.copied_kind });
      return;
    }
    if (ability.targets.length < ability.min_targets) return;
    dispatch(activeAbility?.id === ability.id && activeAbility.copied_kind === ability.copied_kind && activeAbility.piece_id === ability.piece_id
      ? { type: "cancel-ability" }
      : { type: "select-ability", cell: actor.cell, ability });
  }
  function clickSquare(cell: number) {
    if (!policy.board) return;
    if (activeItem) {
      const targets = itemTargetsAt(cell);
      if (targets.length === 1) useItemOnTarget(targets[0]);
      return;
    }
    if (state.phase !== "combat") return;
    const piece = state.pieces.find((piece) => piece.cell === cell);
    const targetId = piece?.id ?? 10000 + cell;
    if (state.effect_choice) {
      if (policy.effect && state.effect_choice.targets.includes(targetId)) execute({ type: "resolve_effect", target: targetId });
      return;
    }
    if (activeAbility) {
      if (!policy.act) return;
      const actor = state.pieces.find((candidate) => candidate.id === activeAbility.piece_id);
      if (actor && activeAbility.targets.some((target) => target.cell === cell)) {
        if (activeAbility.max_targets > 1) {
          dispatch({ type: "toggle-ability-target", cell, limit: activeAbility.max_targets });
        } else execute({ type: "use_ability", from: actor.cell, ability: activeAbility.id, targets: [cell], copied_kind: activeAbility.copied_kind });
        return;
      }
      dispatch({ type: "cancel-ability" });
    }
    if (policy.act && selected !== null && state.moves.some((move) => move.from === selected && move.to === cell)) {
      const options = state.moves.filter((move) => move.from === selected && move.to === cell).flatMap((move) => move.promotion ? [move.promotion] : []);
      if (options.length) dispatch({ type: "promote", from: selected, to: cell, options });
      else execute({ type: "move", from: selected, to: cell });
      return;
    }
    if ((piece?.owner === 1 || piece?.key === "barrier") && policy.inspect) {
      const inspection = enemyInspection?.piece_id === piece.id ? null : inspectEnemy(cell);
      dispatch(inspection ? { type: "inspect-enemy", inspection } : { type: "reset" });
      return;
    }
    dispatch(policy.act && piece?.owner === 0 && selected !== cell ? { type: "select-piece", cell } : { type: "reset" });
  }
  function confirmAbility() {
    if (!policy.act || !activeAbility || abilityTargets.length < activeAbility.min_targets
        || abilityTargets.length > activeAbility.max_targets) return;
    const actor = state.pieces.find((piece) => piece.id === activeAbility.piece_id);
    if (actor) execute({ type: "use_ability", from: actor.cell, ability: activeAbility.id, targets: abilityTargets, copied_kind: activeAbility.copied_kind });
  }
  function confirmPromotion(kind: number) {
    if (policy.blocked || input.mode !== "promotion") return;
    execute({ type: "move", from: input.from, to: input.to, promotion: kind }, !!input.dragged);
  }
  function cancelAbility() {
    if (!policy.blocked) dispatch({ type: "cancel-ability" });
  }
  function cancelPromotion() {
    if (!policy.blocked) dispatch({ type: "cancel-promotion" });
  }
  function hoverAbility(cell: number | null) {
    if (!policy.blocked) dispatch({ type: "hover-ability", cell });
  }
  return { input, ...view, policy, clickSquare, chooseAbility,
    activeItem, chooseItem, itemTargetsAt, useItemOnTarget, dropPiece,
    confirmAbility, cancelAbility, confirmPromotion, cancelPromotion, hoverAbility,
    send: execute, reset: () => dispatch({ type: "reset" }) };
}

export type GameInput = ReturnType<typeof useGameInput>;
