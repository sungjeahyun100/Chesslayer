import { useCallback, useLayoutEffect, useRef, useState } from "react";
import type { Command, Snapshot } from "../types";

export function useBattleClock(
  snapshot: Snapshot,
  running: boolean,
  send: (command: Command) => boolean,
) {
  const clock = useRef({
    remaining: snapshot.battle_time_remaining_ms,
    synced: snapshot.battle_time_remaining_ms,
    startedAt: null as number | null,
  });
  const dispatch = useRef(send);
  const [seconds, setSeconds] = useState<number | null>(null);

  const sample = useCallback(() => {
    const { remaining, startedAt } = clock.current;
    if (remaining === null) return null;
    return Math.max(0, Math.ceil(remaining - (startedAt === null ? 0 : performance.now() - startedAt)));
  }, []);

  const flush = useCallback(() => {
    const remaining = sample();
    if (remaining === null) return true;
    if (remaining !== clock.current.synced) {
      if (!dispatch.current({ type: "sync_battle_timer", remaining_ms: remaining })) return false;
      clock.current.synced = remaining;
    }
    return remaining > 0;
  }, [sample]);

  useLayoutEffect(() => {
    dispatch.current = send;
  }, [send]);

  useLayoutEffect(() => {
    const remaining = snapshot.battle_time_remaining_ms;
    clock.current = { remaining, synced: remaining, startedAt: null };
  }, [snapshot]);

  useLayoutEffect(() => {
    const current = clock.current;
    function update() {
      const remaining = sample();
      setSeconds(remaining === null ? null : Math.ceil(remaining / 1_000));
      if (remaining !== null && current.synced !== null
          && (remaining === 0 || current.synced - remaining >= 1_000)) {
        flush();
      }
    }
    if (!running || current.remaining === null) {
      if (current.startedAt !== null) {
        flush();
        current.remaining = sample();
        current.startedAt = null;
      }
      update();
      return;
    }
    current.startedAt = performance.now();
    update();
    const interval = window.setInterval(update, 100);
    window.addEventListener("pagehide", flush);
    document.addEventListener("visibilitychange", flush);
    return () => {
      window.clearInterval(interval);
      window.removeEventListener("pagehide", flush);
      document.removeEventListener("visibilitychange", flush);
    };
  }, [flush, running, sample, snapshot]);

  return { seconds, flush };
}
