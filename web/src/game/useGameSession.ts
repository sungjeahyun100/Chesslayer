import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import init, { WebGame, compendium, relic_catalog, status_catalog, encounter_catalog, encounter_status_catalog } from "../wasm/chesslayer_web";
import type {
  Command,
  EnemyInspection,
  ExpeditionSettlementResult,
  ExpeditionSummary,
  Snapshot,
} from "../types";
import type { CompendiumPiece, CompendiumRelic } from "../Compendium";
import type { EncounterEntry } from "../encounters";
import { loadStatusCatalog, type StatusCatalogEntry } from "./statusCatalog";
import { useRunStorage } from "./useRunStorage";
import { useProfileStorage } from "./useProfileStorage";
import { useGamePresentation } from "./useGamePresentation";
import { useEnemyTurn } from "./useEnemyTurn";

import { localProfileSaves } from "./profileSaveAdapter";
import { localRunSaves } from "./runSaveAdapter";
import { clearChesslayerBrowserStorage } from "./factoryReset";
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
  const starting = useRef(false);
  const settling = useRef(false);
  const resetting = useRef(false);
  const [ready, setReady] = useState(false);
  const [wasmReady, setWasmReady] = useState(false);
  const [storageLoadFailed, setStorageLoadFailed] = useState(false);
  const [loadAttempt, setLoadAttempt] = useState(0);
  const retryStorage = useCallback(() => setLoadAttempt((n) => n + 1), []);
  const [relicEntries, setRelicEntries] = useState<CompendiumRelic[]>([]);
  const [entries, setEntries] = useState<CompendiumPiece[]>([]);
  const [encounters, setEncounters] = useState<EncounterEntry[]>([]);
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
  const { load, persist, factoryReset: factoryResetRun } = storage;
  const { load: loadProfile, settleExpedition, runMutation, factoryReset: factoryResetProfile } = profileStorage;
  const presentation = useGamePresentation(onEnterGame);
  const { present, reset: resetPresentation } = presentation;

  useEffect(() => {
    let mounted = true;
    initializeWasm().then(() => {
      if (!mounted) return;
      const encounterEntries = JSON.parse(encounter_status_catalog());
      loadStatusCatalog([...JSON.parse(status_catalog()), ...encounterEntries]);
      setRelicEntries(JSON.parse(relic_catalog()));
      setEntries(JSON.parse(compendium()));
      setEncounters(JSON.parse(encounter_catalog()));
      setEncounterStatuses(encounterEntries);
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

  const retrySettlement = useCallback(async () => {
    const game = engine.current;
    if (!game || settling.current) return;
    const summary: ExpeditionSummary = JSON.parse(game.expedition_summary());
    if (!summary.outcome || !summary.earns_meta_rewards) return;
    settling.current = true;
    try {
      const result = await settleExpedition(game.export_state());
      if (engine.current === game) setSettlement(result);
    } finally {
      settling.current = false;
    }
  }, [settleExpedition]);

  const syncOutcomeSummary = useCallback((game: WebGame, nextSnapshot: Snapshot) => {
    if (nextSnapshot.phase === "victory" || nextSnapshot.phase === "defeat") {
      setExpeditionSummary(JSON.parse(game.expedition_summary()));
      void retrySettlement();
    } else {
      setExpeditionSummary(null);
      setSettlement(null);
    }
  }, [retrySettlement]);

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
      persist(engine.current.export_state(), developerRun.current);
      setError("");
      return true;
    } catch (cause) { setError(String(cause)); return false; }
  }, [persist, present, syncOutcomeSummary, userId, storage.developerMode]);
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
    setSettlement(null);
    syncOutcomeSummary(game, next);
    setLastDispatch(null);
    setRunId((id) => id + 1);
    present(next, null, source);
    if (source === "start") persist(game.export_state(), isDeveloperRun);
    setError("");
  }
  async function startExpedition(ascension: number) {
    if (!ready || starting.current || presentation.presentationBusy) return;
    starting.current = true;
    const request = ++runRequest.current;
    const isDeveloperRun = storage.developerMode;
    let created: WebGame | undefined;
    try {
      const seed = crypto.getRandomValues(new Uint32Array(1))[0];
      const expeditionId = typeof crypto.randomUUID === "function"
        ? crypto.randomUUID()
        : `run-${Date.now()}-${seed}`;
      const result = await runMutation((profile) => {
        created = WebGame.start_expedition(seed, profile, expeditionId, ascension, isDeveloperRun);
        return created;
      }, true);
      if (!result.ok || runRequest.current !== request) return;
      install(result.value, isDeveloperRun, "start");
      created = undefined;
    } catch (cause) {
      setError(String(cause));
    } finally {
      created?.free();
      starting.current = false;
    }
  }

  async function resume() {
    if (!ready || starting.current) return;
    const request = ++runRequest.current;
    try {
      const run = await storage.readRun();
      if (runRequest.current !== request) return;
      if (run?.developerRun && !canUseDeveloperMode) {
        storage.rejectRun("개발자 원정은 허가된 계정에서만 이어할 수 있습니다.", run);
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
        storage.rejectRun(String(cause), run);
        return;
      }
      storage.rememberOriginal(run);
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
  const factoryReset = useCallback(async (): Promise<boolean> => {
    if (!storage.developerMode || resetting.current) return false;
    resetting.current = true;
    try {
      // Dispose the live engine synchronously so timers/AI cannot enqueue new writes during reset.
      runRequest.current++;
      engine.current?.free();
      engine.current = null;
      developerRun.current = false;
      setSnapshot(null);
      setExpeditionSummary(null);
      setSettlement(null);
      setLastDispatch(null);
      setError("");
      resetPresentation();
      const [profileOk, runOk] = await Promise.all([factoryResetProfile(), factoryResetRun()]);
      clearChesslayerBrowserStorage();
      if (!profileOk || !runOk) {
        setError("공장 초기화에 실패했습니다. 잠시 후 다시 시도해 주세요.");
        return false;
      }
      return true;
    } finally {
      resetting.current = false;
    }
  }, [storage.developerMode, resetPresentation, factoryResetProfile, factoryResetRun]);

  return {
    ready, storageLoadFailed, retryStorage, entries, relicEntries, encounters, encounterStatuses, snapshot, expeditionSummary, settlement, lastDispatch, runId, error, setError,
    send, developerSetResources, startExpedition, resume, inspectEnemy, retrySettlement, factoryReset, storage, profileStorage, presentation,
  };
}
