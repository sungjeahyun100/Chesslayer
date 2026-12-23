import { useEffect, type RefObject } from "react";
import type { BattleSearchRequestJson, EnemyWorkerReply, SearchTicket } from "../enemyWorker";
import type { WebGame } from "../wasm/chesslayer_web";
import type { Command, Snapshot } from "../types";

let nextRequestId = 0n;

export function useEnemyTurn(active: boolean, snapshot: Snapshot | null, engine: RefObject<WebGame | null>, send: (command: Command) => boolean, setError: (message: string) => void) {
  useEffect(() => {
    if (!active || snapshot?.phase !== "combat" || snapshot.turn !== 1 || snapshot.effect_choice)
      return;
    const game = engine.current;
    if (!game) return;
    const revision = game.state_revision;
    const isCurrent = () => engine.current === game && game.state_revision === revision;
    let worker: Worker | null = null;

    const timer = setTimeout(() => {
      if (!isCurrent()) return;
      try {
        const requestId = ++nextRequestId;
        const ticket: SearchTicket = {
          session_id: String(game.session_id),
          revision: String(revision),
          request_id: String(requestId),
        };
        const request: BattleSearchRequestJson = game.battle_search_request(requestId);
        const pendingWorker = new Worker(new URL("../enemyWorker.ts", import.meta.url), { type: "module" });
        worker = pendingWorker;
        const finish = () => {
          if (worker !== pendingWorker) return false;
          worker = null;
          pendingWorker.terminate();
          return isCurrent();
        };
        pendingWorker.onmessage = ({ data }: MessageEvent<EnemyWorkerReply>) => {
          if ("error" in data) {
            if (finish()) setError(`적 AI 오류: ${data.error}`);
            return;
          }
          if (data.ticket.session_id !== ticket.session_id
            || data.ticket.revision !== ticket.revision
            || data.ticket.request_id !== ticket.request_id
            || !finish()) return;
          send(data.recommendation ?? { type: "enemy_step_selected", from: null, index: null });
        };
        pendingWorker.onerror = (event) => {
          if (finish()) setError(`적 AI 오류: ${event.message}`);
        };
        pendingWorker.postMessage(request);
      } catch (cause) {
        worker?.terminate();
        worker = null;
        if (isCurrent()) setError(`적 AI 오류: ${String(cause)}`);
      }
    }, 650);
    return () => {
      clearTimeout(timer);
      worker?.terminate();
      worker = null;
    };
  }, [active, snapshot, engine, send, setError]);
}
