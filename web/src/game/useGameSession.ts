import { useCallback, useEffect, useRef, useState } from "react";
import init, { WebGame, catalog, compendium, encounter_catalog_for_mode, encounter_status_catalog } from "../wasm/chesslayer_web";
import type { Character, Command, EnemyInspection, GameModeId, RunMode, Snapshot } from "../types";
import type { CompendiumSquad } from "../Compendium";
import type { EncounterEntry } from "../encounters";
import type { StatusCatalogEntry } from "./statusCatalog";
import { developerProgress } from "../progress";
import { useRunStorage } from "./useRunStorage";
import { useGamePresentation } from "./useGamePresentation";
import { useEnemyTurn } from "./useEnemyTurn";

export function useGameSession(active: boolean, onEnterGame: () => void) {
  const engine = useRef<WebGame | null>(null);
  const developerRun = useRef(false);
  const runRequest = useRef(0);
  const [ready, setReady] = useState(false);
  const [choices, setChoices] = useState<Character[]>([]);
  const [entries, setEntries] = useState<CompendiumSquad[]>([]);
  const [encountersByMode, setEncountersByMode] = useState<Record<GameModeId, EncounterEntry[]>>({});
  const [encounterStatuses, setEncounterStatuses] = useState<StatusCatalogEntry[]>([]);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [cardMovement, setCardMovement] = useState<{ sequence: number; before: Snapshot; next: Snapshot } | null>(null);
  const cardSequence = useRef(0);
  const [runId, setRunId] = useState(0);
  const [error, setError] = useState("");
  const storage = useRunStorage();
  const { load, persist, recordProgress } = storage;
  const presentation = useGamePresentation(onEnterGame);
  const { present } = presentation;

  useEffect(() => {
    let mounted = true;
    init().then(async () => {
      if (!mounted) return;
      const characters: Character[] = JSON.parse(catalog());
      setChoices(characters);
      setEntries(JSON.parse(compendium()));
      setEncountersByMode(Object.fromEntries(characters.map(({ id }) =>
        [id, JSON.parse(encounter_catalog_for_mode(id)) as EncounterEntry[]])));
      setEncounterStatuses(JSON.parse(encounter_status_catalog()));
      await load();
      if (mounted) setReady(true);
    }).catch((cause) => { if (mounted) setError(`게임 엔진을 불러오지 못했습니다. ${String(cause)}`); });
    return () => { mounted = false; };
  }, [load]);

  // A new run frees the previous engine. Do not free live state during Vite HMR;
  // the browser releases this WASM instance when the document closes.
  const send = useCallback((command: Command, directDrag = false): boolean => {
    if (!engine.current) return false;
    try {
      const before: Snapshot = JSON.parse(engine.current.snapshot());
      const next: Snapshot = JSON.parse(engine.current.dispatch(JSON.stringify(command)));
      setCardMovement({ sequence: ++cardSequence.current, before, next });
      setSnapshot(next);
      present(next, before, command, directDrag);
      persist(engine.current.export_state(), next.mode, developerRun.current);
      recordProgress(next, developerRun.current);
      setError("");
      return true;
    } catch (cause) { setError(String(cause)); return false; }
  }, [persist, present, recordProgress]);
  useEnemyTurn(active && !presentation.presentationBusy, snapshot, engine, send, setError);

  function install(game: WebGame, isDeveloperRun: boolean, source: "start" | "resume") {
    game.set_developer_mode(storage.developerMode);
    engine.current?.free();
    engine.current = game;
    developerRun.current = isDeveloperRun;
    const next: Snapshot = JSON.parse(game.snapshot());
    setSnapshot(next);
    setCardMovement(null);
    setRunId((id) => id + 1);
    present(next, null, source);
    if (source === "start") persist(game.export_state(), next.mode, isDeveloperRun);
    setError("");
  }
  function start(gameMode: GameModeId, floor: number, format: RunMode = "campaign") {
    runRequest.current++;
    try {
      const progress = storage.developerMode ? developerProgress(storage.progress, choices.map((choice) => choice.id)) : storage.progress;
      const seed = crypto.getRandomValues(new Uint32Array(1))[0];
      const game = WebGame.start_game_mode(gameMode, seed, format === "endless" ? 1 : floor, JSON.stringify(progress), format);
      if (format === "endless") storage.beginEndlessRun();
      install(game, storage.developerMode, "start");
    } catch (cause) { setError(String(cause)); }
  }
  async function resume(mode: RunMode = "campaign") {
    const request = ++runRequest.current;
    try {
      const run = await storage.readRun(mode);
      if (runRequest.current !== request) return;
      if (!run) {
        storage.rejectRun(mode);
        return;
      }
      let game: WebGame;
      try {
        game = WebGame.restore_slot(run.state, mode);
      } catch (cause) {
        storage.rejectRun(mode, String(cause));
        return;
      }
      if (mode === "endless") storage.beginEndlessRun(run.previousBest);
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
  return { ready, choices, entries, encountersByMode, encounterStatuses, snapshot, cardMovement, runId, error, setError, send, start, resume, inspectEnemy, storage, presentation };
}
