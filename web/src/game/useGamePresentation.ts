import { useCallback, useEffect, useRef, useState } from "react";
import { cellSquareName } from "../board/boardCoords";
import type { Command, Snapshot } from "../types";
import { combatPresentationSteps, combatTiming, disclosedEnemyMove, type CombatPlan, type CombatPresentationStep } from "./combatPlan";
import { statusChanges, type StatusChange } from "./statusVisuals";
import {
  buildEventPresentationPlan,
  pendingEventDisplaySnapshot,
  type ActiveEventPresentation,
  type EventPresentationPlan,
} from "../events/eventPresentation";

function combatImpactSnapshot(step: CombatPresentationStep): Snapshot {
  if (step.before.phase !== "combat" || step.after.phase === "combat") {
    return step.after;
  }
  if (step.after.event?.kind === "ambush") {
    const removedIds = new Set<number>();
    if (step.plan.victim) removedIds.add(step.plan.victim.id);
    for (const victim of step.plan.victims ?? []) removedIds.add(victim.id);
    for (const removal of step.plan.removals ?? []) removedIds.add(removal.piece_id);
    const pieces = step.before.pieces
      .filter((piece) => !removedIds.has(piece.id))
      .map((piece) =>
        step.plan.kind === "move" && step.plan.actor && piece.id === step.plan.actor.id
          ? {
              ...piece,
              cell: step.plan.target,
              square: cellSquareName(step.plan.target, step.plan.subspaceCells),
            }
          : piece,
      );
    return { ...step.after, phase: "combat", pieces };
  }
  return { ...step.after, phase: "combat" };
}

export type FloorTransitionStage = "out" | "hold" | "in";
export type FloorTransition = { next: Snapshot; stage: FloorTransitionStage };
export const FLOOR_TRANSITION_TIMING = {
  fadeInMs: 300,
  holdMs: 520,
  fadeOutMs: 350,
} as const;
export type BoardMove = { from: number; to: number };

export function useGamePresentation(onEnterGame: () => void) {
  const [displayState, setDisplayState] = useState<Snapshot | null>(null);
  const [floorTransition, setFloorTransition] = useState<FloorTransition | null>(null);
  const [lastEnemyMove, setLastEnemyMove] = useState<BoardMove | null>(null);
  const [boardRevision, setBoardRevision] = useState(0);
  const [animation, setAnimation] = useState<CombatPlan | null>(null);
  const [eventPresentation, setEventPresentation] = useState<ActiveEventPresentation | null>(null);
  const [statusEffects, setStatusEffects] = useState<StatusChange[]>([]);
  const [battleNotice, setBattleNotice] = useState<string | null>(null);
  const timers = useRef<number[]>([]);
  const statusTimers = useRef<number[]>([]);
  const finalStateRef = useRef<Snapshot | null>(null);
  const eggNoticeShown = useRef(false);
  const animationSequence = useRef(0);
  const eventSequence = useRef(0);
  const statusSequence = useRef(0);
  const clearAnimation = useCallback(() => {
    timers.current.forEach(window.clearTimeout);
    timers.current = [];
    statusTimers.current.forEach(window.clearTimeout);
    statusTimers.current = [];
    finalStateRef.current = null;
    setAnimation(null);
    setEventPresentation(null);
    setStatusEffects([]);
  }, []);
  useEffect(() => clearAnimation, [clearAnimation]);

  // The engine result is committed before presentation starts. Keep the previous
  // snapshot on screen until contact, then reveal the committed next snapshot.
  const present = useCallback((next: Snapshot, before: Snapshot | null, source: "start" | "resume" | Command,
    directDrag = false) => {
    clearAnimation();
    if (typeof source !== "string" && (source.type === "undo_battle_action" || source.type === "retry_battle")) {
      setDisplayState(next);
      setFloorTransition(null);
      setLastEnemyMove(null);
      setBoardRevision((revision) => revision + 1);
      eggNoticeShown.current = false;
      setBattleNotice(null);
      return;
    }
    const newRun = typeof source === "string";
    if (newRun || (before?.phase !== "combat" && next.phase === "combat")) {
      setLastEnemyMove(null);
      setBoardRevision((revision) => revision + 1);
      eggNoticeShown.current = false;
      setBattleNotice(null);
    } else if (next.phase !== "combat") {
      setBattleNotice(null);
    } else {
      const firstEggTransform = next.combat_events.some(
        (event) => event.kind === "action_resolved" && event.effect_id === "nova_phoenix_to_egg",
      );
      if (firstEggTransform && !eggNoticeShown.current) {
        eggNoticeShown.current = true;
        setBattleNotice("부화 전에 알을 파괴하면 승리");
      } else if (!next.pieces.some((piece) => typeof piece.hatch_turns_remaining === "number" && piece.hatch_turns_remaining > 0)) {
        setBattleNotice(null);
      }
    }
    if (!newRun && before && before.phase === "combat" && next.phase === "combat") {
      if ((next.concealed_enemies?.length ?? 0) > 0) {
        setLastEnemyMove(null);
      } else if (before.turn === 1) {
        setLastEnemyMove(disclosedEnemyMove(before, next));
      }
    }
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const steps = before && typeof source !== "string" && !reducedMotion
      ? combatPresentationSteps(before, next) : [];
    const isReflectionMove = steps[0]?.plan.kind === "move" && (steps[0].plan.bounces?.length ?? 0) > 0;
    if (directDrag && steps[0] && ["move", "return"].includes(steps[0].plan.kind) && !isReflectionMove) {
      const plan = steps[0].plan;
      plan.dragged = true;
      plan.impact = 0;
      plan.duration = plan.kind === "return" ? combatTiming.return + combatTiming.impactFlash :
        plan.result === "none" ? 0 : combatTiming.impactFlash;
    }
    const showStatusChanges = (oldState: Snapshot, newState: Snapshot) => {
      const changes = statusChanges(oldState, newState);
      if (!changes.length || reducedMotion) return;
      const effects = changes.map((change) => ({ ...change, id: ++statusSequence.current }));
      setStatusEffects((current) => [...current, ...effects]);
      statusTimers.current.push(window.setTimeout(() => {
        const ids = new Set(effects.map((effect) => effect.id));
        setStatusEffects((current) => current.filter((effect) => !ids.has(effect.id)));
      }, 480));
    };
    const startEventPlan = (eventPlan: EventPresentationPlan, oldState: Snapshot, newState: Snapshot) => {
      setFloorTransition(null);
      finalStateRef.current = newState;
      setDisplayState(pendingEventDisplaySnapshot(oldState, newState, eventPlan));
      const playEventStep = (stepIndex: number) => {
        const step = eventPlan.steps[stepIndex];
        setEventPresentation({ plan: eventPlan, stepIndex });
        timers.current.push(window.setTimeout(() => {
          if (stepIndex + 1 < eventPlan.steps.length) {
            playEventStep(stepIndex + 1);
          } else {
            finalStateRef.current = null;
            setDisplayState(newState);
            setEventPresentation(null);
            timers.current = [];
          }
        }, step.durationMs));
      };
      playEventStep(0);
    };
    if (steps.length) {
      setFloorTransition(null);
      finalStateRef.current = next;
      const playStep = (index: number) => {
        const step = steps[index];
        const plan = { ...step.plan, sequence: ++animationSequence.current };
        setDisplayState(plan.dragged && plan.kind === "move" ? step.after : step.before);
        setAnimation(plan);
        timers.current.push(window.setTimeout(() => {
          // A finishing blow still needs its impact/fade on the board before
          // the victory, defeat, or event screen replaces that board.
          setDisplayState(combatImpactSnapshot(step));
          showStatusChanges(step.before, step.after);
          setAnimation((current) => current?.sequence === plan.sequence ? { ...current, impactDone: true } : current);
        }, plan.dragged && plan.kind === "return" ? combatTiming.return : plan.impact));
        timers.current.push(window.setTimeout(() => {
          if (index + 1 < steps.length) playStep(index + 1);
          else {
            const postEventPlan = before
              ? buildEventPresentationPlan(before, next, ++eventSequence.current, reducedMotion)
              : null;
            setAnimation(null);
            timers.current = [];
            if (postEventPlan && before) {
              startEventPlan(postEventPlan, before, next);
            } else {
              finalStateRef.current = null;
              setDisplayState(next);
            }
          }
        }, plan.duration));
      };
      playStep(0);
      return;
    }
    const eventPlan = buildEventPresentationPlan(before, next, ++eventSequence.current, reducedMotion);
    if (eventPlan && before) {
      startEventPlan(eventPlan, before, next);
      return;
    }
    const changesFloor = typeof source !== "string" && source.type === "continue_reward"
      && before?.floor !== next.floor && next.phase === "map";
    if ((source === "start" || changesFloor) && !reducedMotion) {
      setFloorTransition({ next, stage: "out" });
    } else {
      setDisplayState(next);
      if (before) showStatusChanges(before, next);
      setFloorTransition(null);
      if (newRun) onEnterGame();
    }
  }, [onEnterGame, clearAnimation]);

  useEffect(() => {
    if (!floorTransition) return;
    const delay =
      floorTransition.stage === "out"
        ? FLOOR_TRANSITION_TIMING.fadeInMs
        : floorTransition.stage === "hold"
          ? FLOOR_TRANSITION_TIMING.holdMs
          : FLOOR_TRANSITION_TIMING.fadeOutMs;
    const timer = window.setTimeout(() => {
      if (floorTransition.stage === "out") {
        setDisplayState(floorTransition.next);
        onEnterGame();
        setFloorTransition({ ...floorTransition, stage: "hold" });
      } else if (floorTransition.stage === "hold") {
        setFloorTransition({ ...floorTransition, stage: "in" });
      } else {
        setFloorTransition(null);
      }
    }, delay);
    return () => window.clearTimeout(timer);
  }, [floorTransition, onEnterGame]);

  const skipFloorTransition = useCallback(() => {
    if (!floorTransition) return;
    setDisplayState(floorTransition.next);
    onEnterGame();
    setFloorTransition(null);
  }, [floorTransition, onEnterGame]);
  useEffect(() => {
    if (!floorTransition) return;
    const escape = (event: KeyboardEvent) => { if (event.key === "Escape") skipFloorTransition(); };
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  }, [floorTransition, skipFloorTransition]);

  const skipAnimation = useCallback(() => {
    const settled = finalStateRef.current;
    if (!settled) return;
    clearAnimation();
    setDisplayState(settled);
  }, [clearAnimation]);
  useEffect(() => {
    if (!animation && !eventPresentation) return;
    const escape = (event: KeyboardEvent) => { if (event.key === "Escape") skipAnimation(); };
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  }, [animation, eventPresentation, skipAnimation]);

  const reset = useCallback(() => {
    clearAnimation();
    setDisplayState(null);
    setFloorTransition(null);
    setLastEnemyMove(null);
    eggNoticeShown.current = false;
    setBattleNotice(null);
  }, [clearAnimation]);

  return { displayState, floorTransition, lastEnemyMove, boardRevision, animation, eventPresentation, statusEffects, battleNotice,
    presentationBusy: !!floorTransition || !!animation || !!eventPresentation, present, reset, skipFloorTransition, skipAnimation };
}
