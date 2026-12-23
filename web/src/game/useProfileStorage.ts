import { useCallback, useEffect, useRef, useState } from "react";
import { WebProfile, type WebGame } from "../wasm/chesslayer_web";
import type {
  DeveloperFormationAction,
  DeveloperInventoryAction,
  EnhancePieceResult,
  ProfileSnapshot,
  RerollAbilityResult,
} from "../types";
import { localProfileSaves, type ProfileSaveAdapter } from "./profileSaveAdapter";

const unavailable = "브라우저 저장소를 사용할 수 없어 영구 프로필이 저장되지 않습니다.";

function nextRequestId(prefix: string, counter: { current: number }): string {
  counter.current += 1;
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return `${prefix}:${crypto.randomUUID()}`;
  }
  return `${prefix}:${Date.now()}-${counter.current}`;
}

function randomProfileSeed(): number {
  if (typeof crypto !== "undefined" && typeof crypto.getRandomValues === "function") {
    return crypto.getRandomValues(new Uint32Array(1))[0];
  }
  return Math.floor(Math.random() * 0xffffffff) >>> 0;
}

export function useProfileStorage(adapter: ProfileSaveAdapter = localProfileSaves, developerMode = false) {
  const profileRef = useRef<WebProfile | null>(null);
  const [profileSnapshot, setProfileSnapshot] = useState<ProfileSnapshot | null>(null);
  const [profileNotice, setProfileNotice] = useState("");
  const [profileError, setProfileError] = useState("");
  const pendingWrite = useRef<Promise<unknown>>(Promise.resolve());
  const requestCounter = useRef(0);
  const corruptedRef = useRef(false);
  const mounted = useRef(false);
  const loadRequest = useRef(0);
  const flush = useCallback(() => pendingWrite.current, []);

  const installProfile = useCallback((next: WebProfile) => {
    profileRef.current?.free();
    profileRef.current = next;
    setProfileSnapshot(JSON.parse(next.snapshot()));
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
    <T>(mutate: (profile: WebProfile) => T): Promise<{ ok: true; value: T } | { ok: false; error: string }> => {
      const job = pendingWrite.current.then(async () => {
        const current = profileRef.current;
        if (!mounted.current || !current) {
          const message = "영구 프로필이 아직 초기화되지 않았습니다.";
          setProfileError(message);
          return { ok: false as const, error: message };
        }
        if (corruptedRef.current) {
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
          await adapter.save(nextState);
          if (!mounted.current || profileRef.current !== current) return { ok: false as const, error: "계정이 변경되었습니다." };
          setProfileSnapshot(JSON.parse(current.snapshot()));
          setProfileNotice("");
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

  const useJoinContract = useCallback(
    async (ownedPieceId: number, cell: number): Promise<boolean> => {
      const requestId = nextRequestId("join", requestCounter);
      const result = await runMutation((profile) =>
        profile.use_join_contract(BigInt(ownedPieceId), cell, requestId),
      );
      return result.ok;
    },
    [runMutation],
  );

  const usePositionSwap = useCallback(
    async (fromCell: number, toCell: number): Promise<boolean> => {
      const requestId = nextRequestId("swap", requestCounter);
      const result = await runMutation((profile) =>
        profile.use_position_swap(fromCell, toCell, requestId),
      );
      return result.ok;
    },
    [runMutation],
  );

  const returnStartingPiece = useCallback(
    async (cell: number): Promise<boolean> => {
      const requestId = nextRequestId("return", requestCounter);
      const result = await runMutation((profile) => profile.return_starting_piece(cell, requestId));
      return result.ok;
    },
    [runMutation],
  );

  const applyRewardGrant = useCallback(
    async (grantJson: string): Promise<string | null> => {
      const result = await runMutation((profile) => profile.apply_reward_grant(grantJson));
      return result.ok ? result.value : null;
    },
    [runMutation],
  );

  const prepareClearReward = useCallback(
    async (game: WebGame): Promise<boolean> => {
      const result = await runMutation((profile) => profile.prepare_clear_reward(game));
      return result.ok;
    },
    [runMutation],
  );

  const claimClearReward = useCallback(
    async (
      expeditionId: string,
      sourcePieceId: number,
    ): Promise<{ ownedPieceId: number; snapshot: ProfileSnapshot } | null> => {
      const result = await runMutation((profile) => {
        const raw = profile.claim_clear_reward(expeditionId, sourcePieceId);
        const parsed: { owned_piece_id: number; snapshot: ProfileSnapshot } = JSON.parse(raw);
        return { ownedPieceId: parsed.owned_piece_id, snapshot: parsed.snapshot };
      });
      return result.ok ? result.value : null;
    },
    [runMutation],
  );

  const rerollRandomAbilities = useCallback(
    async (
      targetPieceId: number,
      sacrificePieceIds: number[],
      seed?: number,
    ): Promise<RerollAbilityResult | null> => {
      const requestId = nextRequestId("reroll", requestCounter);
      const resolvedSeed = seed ?? randomProfileSeed();
      const result = await runMutation((profile) => {
        const raw = profile.reroll_random_abilities(
          BigInt(targetPieceId),
          JSON.stringify(sacrificePieceIds),
          resolvedSeed,
          requestId,
        );
        const parsed: { result: RerollAbilityResult } = JSON.parse(raw);
        return parsed.result;
      });
      return result.ok ? result.value : null;
    },
    [runMutation],
  );

  const enhancePiece = useCallback(
    async (
      targetPieceId: number,
      targetKind: number,
      materialPieceIds: number[],
    ): Promise<EnhancePieceResult | null> => {
      const requestId = nextRequestId("enhance", requestCounter);
      const seed = randomProfileSeed();
      const result = await runMutation((profile) => {
        const raw = profile.enhance_piece(
          BigInt(targetPieceId),
          targetKind,
          JSON.stringify(materialPieceIds),
          seed,
          requestId,
        );
        const parsed: { result: EnhancePieceResult } = JSON.parse(raw);
        return parsed.result;
      });
      return result.ok ? result.value : null;
    },
    [runMutation],
  );

  const developerSetCurrencies = useCallback(
    async (currencies: {
      join_contracts: number;
      position_swaps: number;
      join_shards: number;
      position_shards: number;
    }): Promise<boolean> => {
      if (!developerMode) return false;
      const clamp = (value: number) => Math.max(0, Math.min(999999, Math.floor(Number.isFinite(value) ? value : 0)));
      const result = await runMutation((profile) =>
        profile.developer_set_currencies(
          clamp(currencies.join_contracts),
          clamp(currencies.position_swaps),
          clamp(currencies.join_shards),
          clamp(currencies.position_shards),
        ),
      );
      return result.ok;
    },
    [runMutation, developerMode],
  );

  const developerAddOwnedPieces = useCallback(
    async (pieceKey: string, count: number): Promise<boolean> => {
      if (!developerMode) return false;
      const clampedCount = Math.max(1, Math.min(64, Math.floor(Number.isFinite(count) ? count : 1)));
      const result = await runMutation((profile) =>
        profile.developer_add_owned_pieces(pieceKey, clampedCount),
      );
      return result.ok;
    },
    [runMutation, developerMode],
  );

  const developerFormationAction = useCallback(
    async (action: DeveloperFormationAction): Promise<boolean> => {
      if (!developerMode) return false;
      const result = await runMutation((profile) => {
        switch (action.type) {
          case "return_piece":
            profile.developer_return_starting_piece(action.cell);
            break;
          case "remove_piece":
            profile.developer_remove_starting_piece(action.cell);
            break;
          case "clear":
            profile.developer_clear_starting_position();
            break;
          case "delete_all":
            profile.developer_delete_starting_pieces();
            break;
          case "reset":
            profile.developer_reset_starting_position();
            break;
        }
      });
      return result.ok;
    },
    [runMutation, developerMode],
  );

  const developerInventoryAction = useCallback(
    async (action: DeveloperInventoryAction): Promise<boolean> => {
      if (!developerMode) return false;
      const result = await runMutation((profile) => {
        switch (action.type) {
          case "remove_piece":
            profile.developer_remove_owned_piece(BigInt(action.pieceId));
            break;
          case "clear":
            profile.developer_clear_inventory();
            break;
        }
      });
      return result.ok;
    },
    [runMutation, developerMode],
  );

  return {
    profileRef,
    profileSnapshot,
    profileNotice,
    profileError,
    setProfileError,
    load,
    flush,
    useJoinContract,
    usePositionSwap,
    returnStartingPiece,
    applyRewardGrant,
    prepareClearReward,
    claimClearReward,
    rerollRandomAbilities,
    enhancePiece,
    developerSetCurrencies,
    developerAddOwnedPieces,
    developerFormationAction,
    developerInventoryAction,
  };
}
