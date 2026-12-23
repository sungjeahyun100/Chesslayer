import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import init, { WebGame, compendium, dungeon_catalog, encounter_catalog, encounter_status_catalog } from "../wasm/chesslayer_web";
import type {
  Command,
  DungeonCatalog,
  EnemyInspection,
  ExpeditionSettlementResult,
  ExpeditionSummary,
  Snapshot,
} from "../types";
import type { CompendiumPiece } from "../Compendium";
import type { EncounterEntry } from "../encounters";
import type { StatusCatalogEntry } from "./statusCatalog";
import { useRunStorage } from "./useRunStorage";
import { useProfileStorage } from "./useProfileStorage";
import { useGamePresentation } from "./useGamePresentation";
import { useEnemyTurn } from "./useEnemyTurn";

import { localProfileSaves } from "./profileSaveAdapter";
import { localRunSaves } from "./runSaveAdapter";
import { createSupabaseProfileSaves, createSupabaseRunSaves } from "./supabaseSaveAdapters";
import { migrateGuestSavesIfRemoteEmpty } from "../auth/migrateGuestSaves";

// Auth identity changes remount the game session, but not the WASM module.
let wasmInit: ReturnType<typeof init> | undefined;
function initializeWasm() {
  return wasmInit ??= init().catch((cause) => { wasmInit = undefined; throw cause; });
}

export function useGameSession(active: boolean, onEnterGame: () => void, userId: string | null, authReady: boolean, canUseDeveloperMode: boolean) {
  const engine = useRef<WebGame | null>(null);
  const developerRun = useRef(false);
  const runRequest = useRef(0);
  const [ready, setReady] = useState(false);
  const [wasmReady, setWasmReady] = useState(false);
  const [storageLoadFailed, setStorageLoadFailed] = useState(false);
  const [loadAttempt, setLoadAttempt] = useState(0);
  const retryStorage = useCallback(() => setLoadAttempt((n) => n + 1), []);
  const [entries, setEntries] = useState<CompendiumPiece[]>([]);
  const [encounters, setEncounters] = useState<EncounterEntry[]>([]);
  const [dungeonCatalog, setDungeonCatalog] = useState<DungeonCatalog | null>(null);
  const [encounterStatuses, setEncounterStatuses] = useState<StatusCatalogEntry[]>([]);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [expeditionSummary, setExpeditionSummary] = useState<ExpeditionSummary | null>(null);
  const [settlement, setSettlement] = useState<ExpeditionSettlementResult | null>(null);
  const [lastDispatch, setLastDispatch] = useState<{ sequence: number; before: Snapshot; next: Snapshot } | null>(null);
  const dispatchSequence = useRef(0);
  const [runId, setRunId] = useState(0);
  const [error, setError] = useState("");
  const remoteProfile = useMemo(() => userId ? createSupabaseProfileSaves(userId) : null, [userId]);
  const runAdapter = useMemo(() => userId ? createSupabaseRunSaves(userId) : localRunSaves, [userId]);
  const storage = useRunStorage(runAdapter, canUseDeveloperMode);
  const profileStorage = useProfileStorage(remoteProfile ?? localProfileSaves, storage.developerMode);
  const { load, persist, clearRun } = storage;
  const { load: loadProfile, prepareClearReward, claimClearReward: claimProfileClearReward, profileRef } = profileStorage;
  const preparedClearExpeditionRef = useRef<string | null>(null);
  const presentation = useGamePresentation(onEnterGame);
  const { present } = presentation;

  useEffect(() => {
    let mounted = true;
    initializeWasm().then(() => {
      if (!mounted) return;
      setEntries(JSON.parse(compendium()));
      setEncounters(JSON.parse(encounter_catalog()));
      setDungeonCatalog(JSON.parse(dungeon_catalog()));
      setEncounterStatuses(JSON.parse(encounter_status_catalog()));
      setWasmReady(true);
    }).catch((cause) => { if (mounted) setError(`게임 엔진을 불러오지 못했습니다. ${String(cause)}`); });
    return () => { mounted = false; };
  }, []);

  useEffect(() => {
    if (!wasmReady || !authReady) return;
    let mounted = true;
    setReady(false);
    setStorageLoadFailed(false);
    setError("");
    void (async () => {
      if (remoteProfile) await migrateGuestSavesIfRemoteEmpty(remoteProfile, runAdapter, canUseDeveloperMode);
      if (!mounted) return;
      const results = await Promise.all([load(), loadProfile()]);
      if (!mounted) return;
      if (results.every(Boolean)) setReady(true);
      else { setStorageLoadFailed(true); setError("원격 저장을 불러오지 못했습니다. 다시 시도해 주세요."); }
    })().catch((cause) => {
      if (mounted) {
        setStorageLoadFailed(true);
        setError(`저장을 불러오지 못했습니다. ${String(cause)}`);
      }
    });
    return () => { mounted = false; };
  }, [wasmReady, authReady, userId, remoteProfile, runAdapter, load, loadProfile, loadAttempt, canUseDeveloperMode]);

  useEffect(() => () => {
    runRequest.current++;
    engine.current?.free();
    engine.current = null;
  }, []);

  const syncOutcomeSummary = useCallback((game: WebGame, nextSnapshot: Snapshot) => {
    if (nextSnapshot.phase === "victory" || nextSnapshot.phase === "defeat") {
      let summary: ExpeditionSummary | null = null;
      try {
        summary = JSON.parse(game.expedition_summary());
        setExpeditionSummary(summary);
      } catch {
        setExpeditionSummary(null);
      }
      if (
        nextSnapshot.phase === "victory" &&
        summary?.is_product_run &&
        profileRef.current
      ) {
        if (preparedClearExpeditionRef.current !== summary.expedition_id) {
          preparedClearExpeditionRef.current = summary.expedition_id;
          void prepareClearReward(game).then((ok) => {
            if (!ok && preparedClearExpeditionRef.current === summary?.expedition_id) {
              preparedClearExpeditionRef.current = null;
            }
          });
        }
      }
      const existingClaimed = summary
        ? profileStorage.profileSnapshot?.inventory
            .filter(
              (piece) =>
                piece.source?.type === "dungeon_clear" &&
                piece.source.expedition_id === summary.expedition_id,
            )
            .map((piece) => ({ id: piece.id, key: piece.key, name: piece.name })) ?? []
        : [];
      setSettlement((prev) => ({
        confirmed: existingClaimed.length > 0 || Boolean(prev?.confirmed),
        permanentPieces: existingClaimed.length > 0 ? existingClaimed : (prev?.permanentPieces ?? []),
        joinContractsAdded: prev?.joinContractsAdded ?? 0,
        positionSwapsAdded: prev?.positionSwapsAdded ?? 0,
      }));
    } else {
      preparedClearExpeditionRef.current = null;
      setExpeditionSummary(null);
      setSettlement(null);
    }
  }, [prepareClearReward, profileRef, profileStorage.profileSnapshot]);

  // A new run frees the previous engine. Do not free live state during Vite HMR;
  // the browser releases this WASM instance when the document closes.
  const send = useCallback((command: Command, directDrag = false): boolean => {
    if (!engine.current || (command.type === "developer_set_upgrade" && !storage.developerMode)) return false;
    try {
      const before: Snapshot = JSON.parse(engine.current.snapshot());
      const next: Snapshot = JSON.parse(engine.current.dispatch(JSON.stringify(command)));
      if (command.type === "developer_set_upgrade") developerRun.current = true;
      // Clock-only updates must preserve selections and ongoing board presentation.
      if (command.type === "sync_battle_timer" && next.phase === "combat") {
        if (userId === null) persist(engine.current.export_state(), developerRun.current);
        return true;
      }
      setLastDispatch({ sequence: ++dispatchSequence.current, before, next });
      setSnapshot(next);
      syncOutcomeSummary(engine.current, next);
      present(next, before, command, directDrag);
      if (command.type === "abandon_expedition") {
        void clearRun();
      } else {
        persist(engine.current.export_state(), developerRun.current);
      }
      setError("");
      return true;
    } catch (cause) { setError(String(cause)); return false; }
  }, [clearRun, persist, present, syncOutcomeSummary, userId, storage.developerMode]);
  useEnemyTurn(active && !presentation.presentationBusy, snapshot, engine, send, setError);

  useEffect(() => {
    engine.current?.set_developer_mode(storage.developerMode);
  }, [storage.developerMode]);

  const developerSetResources = useCallback(
    (resources: { gold?: number; mana?: number; inventory?: Record<string, number> }): boolean => {
      if (!engine.current || !storage.developerMode) return false;
      try {
        engine.current.set_developer_mode(true);
        const before: Snapshot = JSON.parse(engine.current.snapshot());
        const next: Snapshot = JSON.parse(
          engine.current.developer_set_resources(JSON.stringify(resources)),
        );
        developerRun.current = true;
        setLastDispatch({ sequence: ++dispatchSequence.current, before, next });
        setSnapshot(next);
        syncOutcomeSummary(engine.current, next);
        present(next, before, { type: "developer_set_upgrade", id: 0, target: 0 });
        persist(engine.current.export_state(), developerRun.current);
        setError("");
        return true;
      } catch (cause) {
        setError(String(cause));
        return false;
      }
    },
    [persist, present, storage.developerMode, syncOutcomeSummary],
  );

  function install(game: WebGame, isDeveloperRun: boolean, source: "start" | "resume") {
    game.set_developer_mode(storage.developerMode);
    engine.current?.free();
    engine.current = game;
    developerRun.current = isDeveloperRun;
    const next: Snapshot = JSON.parse(game.snapshot());
    setSnapshot(next);
    syncOutcomeSummary(game, next);
    setLastDispatch(null);
    setRunId((id) => id + 1);
    present(next, null, source);
    if (source === "start") persist(game.export_state(), isDeveloperRun);
    setError("");
  }
  function startDungeon(dungeonId = "opening") {
    if (!ready) return;
    runRequest.current++;
    try {
      const seed = crypto.getRandomValues(new Uint32Array(1))[0];
      const profile = profileStorage.profileRef.current;
      const expeditionId = typeof crypto.randomUUID === "function"
        ? crypto.randomUUID()
        : `run-${Date.now()}-${seed}`;
      const game = profile
        ? WebGame.start_dungeon_with_profile(seed, dungeonId, profile, expeditionId)
        : WebGame.start_dungeon(seed, dungeonId);
      install(game, storage.developerMode, "start");
    } catch (cause) { setError(String(cause)); }
  }
  function startChronicle(ascension = 0) {
    if (!ready) return;
    runRequest.current++;
    try {
      const seed = crypto.getRandomValues(new Uint32Array(1))[0];
      const profile = profileStorage.profileRef.current;
      const expeditionId = typeof crypto.randomUUID === "function"
        ? crypto.randomUUID()
        : `run-${Date.now()}-${seed}`;
      const game = profile
        ? WebGame.start_chronicle_with_profile(seed, profile, expeditionId, ascension, storage.developerMode)
        : WebGame.start_chronicle(seed);
      install(game, storage.developerMode, "start");
    } catch (cause) { setError(String(cause)); }
  }
  async function resume() {
    if (!ready) return;
    const request = ++runRequest.current;
    try {
      const run = await storage.readRun();
      if (runRequest.current !== request) return;
      if (run?.developerRun && !canUseDeveloperMode) {
        storage.rejectRun("개발자 원정은 허가된 계정에서만 이어할 수 있습니다.");
        return;
      }
      if (!run) {
        storage.rejectRun();
        return;
      }
      let game: WebGame;
      try {
        game = WebGame.restore_slot(run.state, "campaign");
      } catch (cause) {
        storage.rejectRun(String(cause));
        return;
      }
      install(game, run.developerRun, "resume");
    } catch (cause) {
      if (runRequest.current === request) setError(`저장된 원정을 불러오지 못했습니다. ${String(cause)}`);
    }
  }
  function inspectEnemy(cell: number): EnemyInspection | null {
    try {
      if (!engine.current) return null;
      const inspection: EnemyInspection = JSON.parse(engine.current.inspect_enemy(cell));
      setError("");
      return inspection;
    } catch (cause) { setError(String(cause)); return null; }
  }
  const claimClearReward = useCallback(
    async (expeditionId: string, sourcePieceId: number): Promise<boolean> => {
      const result = await claimProfileClearReward(expeditionId, sourcePieceId);
      if (!result) return false;
      const registered = result.snapshot.inventory.find(
        (piece) => piece.id === result.ownedPieceId,
      );
      if (registered) {
        setSettlement((prev) => ({
          confirmed: true,
          permanentPieces: [
            ...(prev?.permanentPieces.filter((p) => p.id !== registered.id) ?? []),
            { id: registered.id, key: registered.key, name: registered.name },
          ],
          joinContractsAdded: prev?.joinContractsAdded ?? 0,
          positionSwapsAdded: prev?.positionSwapsAdded ?? 0,
        }));
      }
      return true;
    },
    [claimProfileClearReward],
  );

  return {
    ready, storageLoadFailed, retryStorage, entries, encounters, dungeonCatalog, encounterStatuses, snapshot, expeditionSummary, settlement, lastDispatch, runId, error, setError,
    send, developerSetResources, startDungeon, startChronicle, resume, inspectEnemy, claimClearReward, storage, profileStorage, presentation,
  };
}
