import { useEffect, useReducer } from "react";
import type { Ability, Command, EnemyInspection, ItemTarget, MoveView, Snapshot } from "../types";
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
  const { selected, enemyInspection, activeAbility, relicActor, abilityTargets } = view;
  const policy = inputPolicy(state, input, gate);
  const boardPieces = state.pieces;
  const activeItem = input.mode === "item" ? state.inventory.find((item) => item.id === input.id) : undefined;

  // Includes worker turns and developer commands that arrive outside this controller.
  useEffect(() => { dispatch({ type: "reset" }); }, [state]);
  useEffect(() => {
    const cancel = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || input.mode === "ambush" || (policy.blocked && !(input.mode === "item" && policy.item))) return;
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
  function commitMove(move: MoveView, dragged: boolean) {
    const { from, to, ambush_target, promotion } = move;
    return execute(ambush_target != null
      ? { type: "ambush", from, to, victim: ambush_target }
      : { type: "move", from, to, promotion: promotion?.kind }, dragged);
  }
  function chooseMove(from: number, to: number, dragged: boolean) {
    const moves = state.moves.filter((move) => move.from === from && move.to === to);
    if (!moves.length) return false;
    if (moves.length > 1 && moves.some((move) => move.ambush_target != null)) {
      dispatch({ type: "choose-move", from, to, options: moves, dragged });
      return true;
    }
    const options = moves.flatMap((move) => move.promotion ? [move.promotion] : []);
    if (!options.length) return commitMove(moves[0], dragged);
    dispatch({ type: "promote", from, to, options, dragged });
    return true;
  }
  function dropPiece(from: number, to: number) {
    if (!policy.act || from === to || !state.pieces.some((piece) => piece.owner === 0 && piece.cell === from)) return false;
    return chooseMove(from, to, true);
  }
  function confirmMove(move: MoveView) {
    if (!policy.blocked && input.mode === "ambush" && input.options.includes(move)) commitMove(move, input.dragged);
  }
  function cancelMove() {
    if (!policy.blocked && input.mode === "ambush") dispatch({ type: "select-piece", cell: input.from });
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
  function chooseRelic(relicId: string) {
    if (!policy.act || state.phase !== "combat") return;
    if (activeAbility?.id === relicId || relicActor?.relicId === relicId) {
      dispatch({ type: "reset" });
      return;
    }
    const candidates = (state.abilities ?? []).filter((ability) =>
      ability.id === relicId
      && ((ability.min_targets === 0 && ability.max_targets === 0) || ability.targets.length >= ability.min_targets));
    if (candidates.length > 0) {
      const cells = [...new Set(candidates
        .map((ability) => state.pieces.find((piece) => piece.id === ability.piece_id)?.cell)
        .filter((cell): cell is number => cell !== undefined))];
      if (cells.length === 0) return;
      dispatch({ type: "select-relic-actor", relicId, name: candidates[0].name, cells, abilities: candidates });
      return;
    }
    if (relicId === "irregular_ambush") {
      const cells = [...new Set(state.moves
        .filter((move) => move.ambush_target != null)
        .map((move) => move.from))];
      if (cells.length === 0) return;
      dispatch({ type: "select-relic-actor", relicId, name: "변칙 기습", cells });
    }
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
    if (relicActor) {
      if (!policy.act) return;
      if (relicActor.cells.includes(cell)) {
        if (relicActor.abilities) {
          const actor = state.pieces.find((candidate) => candidate.cell === cell);
          const ability = actor ? relicActor.abilities.find((entry) => entry.piece_id === actor.id) : undefined;
          if (ability) {
            chooseAbility(ability);
            return;
          }
        } else {
          dispatch({ type: "select-piece", cell });
          return;
        }
      }
      dispatch({ type: "reset" });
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
      if (piece && piece.owner === 0 && piece.id !== activeAbility.piece_id
          && state.relics.some((relic) => relic.id === activeAbility.id)) {
        const otherAbility = (state.abilities ?? []).find((entry) =>
          entry.id === activeAbility.id
          && entry.piece_id === piece.id
          && ((entry.min_targets === 0 && entry.max_targets === 0) || entry.targets.length >= entry.min_targets));
        if (otherAbility) {
          chooseAbility(otherAbility);
          return;
        }
      }
      dispatch({ type: "cancel-ability" });
      return;
    }
    if (policy.act && selected !== null && chooseMove(selected, cell, false)) return;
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
  return { input, ...view, policy, clickSquare, chooseAbility, chooseRelic, confirmMove, cancelMove,
    activeItem, chooseItem, itemTargetsAt, useItemOnTarget, dropPiece,
    confirmAbility, cancelAbility, confirmPromotion, cancelPromotion, hoverAbility,
    send: execute, reset: () => dispatch({ type: "reset" }) };
}

export type GameInput = ReturnType<typeof useGameInput>;
