import { useCallback, useEffect, useRef, useState } from "react";
import { WebProfile } from "../wasm/chesslayer_web";
import type { DrawResult, ExpeditionSettlementResult, ProfileSnapshot } from "../types";
import { localProfileSaves, type ProfileSaveAdapter } from "./profileSaveAdapter";

const unavailable = "브라우저 저장소를 사용할 수 없어 영구 프로필이 저장되지 않습니다.";

export function useProfileStorage(adapter: ProfileSaveAdapter = localProfileSaves, developerMode = false) {
  const profileRef = useRef<WebProfile | null>(null);
  const [profileSnapshot, setProfileSnapshot] = useState<ProfileSnapshot | null>(null);
  const [highestFloor, setHighestFloor] = useState(0);
  const [profileNotice, setProfileNotice] = useState("");
  const [profileError, setProfileError] = useState("");
  const pendingWrite = useRef<Promise<unknown>>(Promise.resolve());
  const corruptedRef = useRef(false);
  const mounted = useRef(false);
  const loadRequest = useRef(0);
  const flush = useCallback(() => pendingWrite.current, []);

  const installProfile = useCallback((next: WebProfile) => {
    profileRef.current?.free();
    profileRef.current = next;
    setProfileSnapshot(JSON.parse(next.snapshot()));
    // Only the validated profile export contains the history of settled runs.
    const { settlements }: { settlements: Record<string, ExpeditionSettlementResult> } = JSON.parse(next.export_state());
    setHighestFloor(Object.values(settlements).reduce((best, { reward }) => Math.max(best, reward.reached_floor), 0));
  }, []);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      loadRequest.current++;
      profileRef.current?.free();
      profileRef.current = null;
    };
  }, []);

  const load = useCallback(async (): Promise<boolean> => {
    const request = ++loadRequest.current;
    const isCurrent = () => mounted.current && request === loadRequest.current;
    try {
      const raw = await adapter.load();
      if (!isCurrent()) return false;
      if (raw === null) {
        corruptedRef.current = false;
        const fresh = new WebProfile();
        installProfile(fresh);
        setProfileNotice("");
        setProfileError("");
        return true;
      }
      try {
        const restored = WebProfile.restore_state(raw);
        corruptedRef.current = false;
        installProfile(restored);
        setProfileNotice("");
        setProfileError("");
      } catch (cause) {
        // Keep unreadable raw storage untouched and prevent mutations from overwriting it.
        corruptedRef.current = true;
        const fresh = new WebProfile();
        installProfile(fresh);
        setProfileNotice(`${String(cause)} 저장 원본은 보존됩니다.`);
      }
      return true;
    } catch {
      if (!isCurrent()) return false;
      if (adapter !== localProfileSaves) {
        corruptedRef.current = true;
        setProfileNotice("원격 프로필을 읽지 못했습니다. 기존 저장을 보호하기 위해 진행을 중단했습니다.");
        return false;
      }
      const fresh = new WebProfile();
      installProfile(fresh);
      setProfileNotice(unavailable);
      return true;
    }
  }, [adapter, installProfile]);

  const runMutation = useCallback(
    <T>(mutate: (profile: WebProfile) => T, allowReadOnly = false): Promise<{ ok: true; value: T } | { ok: false; error: string }> => {
      const job = pendingWrite.current.then(async () => {
        const current = profileRef.current;
        if (!mounted.current || !current) {
          const message = "영구 프로필이 아직 초기화되지 않았습니다.";
          setProfileError(message);
          return { ok: false as const, error: message };
        }
        if (corruptedRef.current && !allowReadOnly) {
          const message = "기존 영구 프로필 저장 원본을 보호하기 위해 변경을 저장하지 않았습니다.";
          setProfileError(message);
          return { ok: false as const, error: message };
        }
        const previousState = current.export_state();
        let value: T;
        try {
          value = mutate(current);
        } catch (cause) {
          const message = String(cause);
          setProfileError(message);
          return { ok: false as const, error: message };
        }
        const nextState = current.export_state();
        try {
          if (nextState !== previousState) {
            if (corruptedRef.current) throw new Error("기존 프로필 저장이 보호되어 있습니다.");
            await adapter.save(nextState);
          }
          if (!mounted.current || profileRef.current !== current) return { ok: false as const, error: "계정이 변경되었습니다." };
          if (nextState !== previousState) setProfileNotice("");
          setProfileSnapshot(JSON.parse(current.snapshot()));
          setProfileError("");
          return { ok: true as const, value };
        } catch {
          if (!mounted.current || profileRef.current !== current) return { ok: false as const, error: "계정이 변경되었습니다." };
          try {
            const rolledBack = WebProfile.restore_state(previousState);
            installProfile(rolledBack);
          } catch {
            // If restore somehow fails, keep the previous error message.
          }
          const message = "영구 프로필 저장에 실패하여 변경 사항을 되돌렸습니다.";
          setProfileError(message);
          return { ok: false as const, error: message };
        }
      });
      pendingWrite.current = job.then(() => undefined, () => undefined);
      return job;
    },
    [adapter, installProfile],
  );

  const craft = useCallback(async (key: string) => {
    const result = await runMutation((profile) => profile.craft(key));
    return result.ok ? result.value : null;
  }, [runMutation]);

  const placePiece = useCallback(async (id: number, cell: number) =>
    (await runMutation((profile) => profile.place_piece(id, cell))).ok, [runMutation]);

  const sacrifice = useCallback(async (ids: number[]) =>
    (await runMutation((profile) => profile.sacrifice(Uint32Array.from(ids)))).ok, [runMutation]);

  const enhance = useCallback(async (id: number, target: string, offerings: number[]) =>
    (await runMutation((profile) => profile.enhance(id, target, Uint32Array.from(offerings)))).ok, [runMutation]);

  const transferRoyal = useCallback(async (targetId: number) =>
    (await runMutation((profile) => profile.transfer_royal(targetId))).ok, [runMutation]);

  const draw = useCallback(async () => {
    const seed = crypto.getRandomValues(new Uint32Array(1))[0];
    const result = await runMutation((profile) => JSON.parse(profile.draw(seed)) as DrawResult);
    return result.ok ? result.value : null;
  }, [runMutation]);

  const removePreparedPiece = useCallback(async (cell: number) =>
    (await runMutation((profile) => profile.remove_prepared_piece(cell))).ok, [runMutation]);

  const settleExpedition = useCallback(async (run: string) => {
    const result = await runMutation((profile) => JSON.parse(profile.settle_expedition(run)) as ExpeditionSettlementResult);
    if (!result.ok) return null;
    setHighestFloor((best) => Math.max(best, result.value.reward.reached_floor));
    return result.value;
  }, [runMutation]);

  const developerSetMetaCurrency = useCallback(async (amount: number) =>
    developerMode && (await runMutation((profile) => profile.developer_set_meta_currency(amount))).ok,
  [developerMode, runMutation]);

  const developerAddDiscoveries = useCallback(async (key: string, count: number) =>
    developerMode && (await runMutation((profile) => profile.developer_add_discoveries(key, count))).ok,
  [developerMode, runMutation]);

  const developerAddLobbyPiece = useCallback(async (key: string) => {
    if (!developerMode) return null;
    const result = await runMutation((profile) => profile.developer_add_lobby_piece(key));
    return result.ok ? result.value : null;
  }, [developerMode, runMutation]);

  const developerRemoveLobbyPieces = useCallback(async (ids: number[]) =>
    developerMode && (await runMutation((profile) => profile.developer_remove_lobby_pieces(Uint32Array.from(ids)))).ok,
  [developerMode, runMutation]);

  const factoryReset = useCallback(async (): Promise<boolean> => {
    const job = pendingWrite.current.then(async () => {
      if (!mounted.current) return false;
      const fresh = new WebProfile();
      let installed = false;
      try {
        corruptedRef.current = false;
        if (adapter.clear) await adapter.clear();
        else await adapter.save(fresh.export_state());
        if (!mounted.current) return false;
        installProfile(fresh);
        installed = true;
        setProfileNotice("");
        setProfileError("");
        return true;
      } catch {
        if (mounted.current) {
          setProfileError("프로필을 초기화하지 못했습니다.");
        }
        return false;
      } finally {
        if (!installed) fresh.free();
      }
    });
    pendingWrite.current = job.then(() => undefined, () => undefined);
    return job;
  }, [adapter, installProfile]);

  return {
    load, flush, runMutation, factoryReset, profileSnapshot, highestFloor, profileNotice, profileError, setProfileError,
    craft, draw, placePiece, sacrifice, enhance, transferRoyal, removePreparedPiece, settleExpedition, developerSetMetaCurrency, developerAddDiscoveries, developerAddLobbyPiece, developerRemoveLobbyPieces,
  };
}
