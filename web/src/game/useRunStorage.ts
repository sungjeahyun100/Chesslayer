import { useCallback, useRef, useState } from "react";
import type { RunMode, Snapshot } from "../types";
import { WebGame } from "../wasm/chesslayer_web";
import { DEVELOPER_MODE_KEY, initialProgress, readProgress, updateProgress } from "../progress";
import { emptyEndlessRecord, readEndlessBest, mergeEndlessRecord, updateEndlessBest, type EndlessRecord } from "../endless";
import { localRunSaves, type RunSaveAdapter, type StoredRun } from "./runSaveAdapter";

const slotLabel: Record<RunMode, string> = { campaign: "일반 원정", endless: "무한 원정" };
const unavailable = "브라우저 저장소를 사용할 수 없어 이번 원정은 저장되지 않습니다.";
const writeFailed = "진행 상태를 저장하지 못했습니다. 이 탭을 닫으면 최근 진행을 잃을 수 있습니다.";

export function useRunStorage(adapter: RunSaveAdapter = localRunSaves) {
  const [progress, setProgress] = useState(initialProgress);
  const [developerMode, setDeveloperMode] = useState(false);
  const [available, setAvailable] = useState({ campaign: false, endless: false });
  const [notices, setNotices] = useState({ campaign: "", endless: "" });
  const [settingsNotice, setSettingsNotice] = useState("");
  const [accountNotice, setAccountNotice] = useState("");
  const [endlessBest, setEndlessBest] = useState(emptyEndlessRecord);
  const bestRef = useRef(emptyEndlessRecord);
  const [endlessRunBest, setEndlessRunBest] = useState(emptyEndlessRecord);
  const runBestRef = useRef(emptyEndlessRecord);
  const pendingWrites = useRef<Partial<Record<RunMode, Promise<void>>>>({});

  const setSlot = useCallback((mode: RunMode, canResume: boolean, notice = "") => {
    setAvailable((previous) => ({ ...previous, [mode]: canResume }));
    setNotices((previous) => ({ ...previous, [mode]: notice }));
  }, []);

  const readRun = useCallback(async (mode: RunMode) => {
    await pendingWrites.current[mode];
    return adapter.load(mode);
  }, [adapter]);

  const rejectRun = useCallback((mode: RunMode, problem?: string) => {
    const notice = problem ? `${problem} 저장 데이터는 보존됩니다.` : "이어할 수 있는 저장된 원정이 없습니다.";
    setSlot(mode, false, `${slotLabel[mode]} · ${notice}`);
  }, [setSlot]);

  const load = useCallback(async () => {
    bestRef.current = readEndlessBest();
    setEndlessBest(bestRef.current);
    try {
      setProgress(readProgress());
      setDeveloperMode(localStorage.getItem(DEVELOPER_MODE_KEY) === "true");
    } catch {
      setSettingsNotice(unavailable);
    }
    await Promise.all((["campaign", "endless"] as const).map(async (mode) => {
      try {
        const run = await readRun(mode);
        const problem = run && WebGame.resume_problem(run.state, mode);
        if (problem) rejectRun(mode, problem);
        else setSlot(mode, run !== null);
      } catch {
        setSlot(mode, false, unavailable);
      }
    }));
  }, [readRun, rejectRun, setSlot]);

  const persist = useCallback((state: string, mode: RunMode, developerRun: boolean) => {
    const run: StoredRun = { state, developerRun, previousBest: mode === "endless" ? runBestRef.current : undefined };
    // Chain each slot independently, including when an adapter completes writes asynchronously.
    const write = (pendingWrites.current[mode] ?? Promise.resolve())
      .then(() => adapter.save(mode, run))
      .then(() => setSlot(mode, true), () => {
        setNotices((previous) => ({ ...previous, [mode]: writeFailed }));
      });
    pendingWrites.current[mode] = write;
    void write.then(() => {
      if (pendingWrites.current[mode] === write) delete pendingWrites.current[mode];
    });
  }, [adapter, setSlot]);

  const recordProgress = useCallback((snapshot: Snapshot, developerRun: boolean) => {
    if (developerRun) return;
    if (snapshot.mode === "campaign") {
      try {
        setProgress(updateProgress(snapshot.progress));
        setAccountNotice("");
      } catch {
        setAccountNotice("계정 진행도 변경을 브라우저에 저장하지 못했습니다.");
      }
    } else if (snapshot.map.current !== null || snapshot.cleared_stages > 0) {
      bestRef.current = updateEndlessBest(mergeEndlessRecord(bestRef.current, {
        clearedStages: snapshot.cleared_stages, highestFloor: snapshot.floor,
        reachedStage: (snapshot.floor - 1) * 15 + (snapshot.map.nodes.find(n => n.current)?.row ?? 0) + 1, runSeed: snapshot.seed,
        squad: snapshot.character, achievedAt: new Date().toISOString(), bossesDefeated: snapshot.bosses_defeated ?? 0,
        deckSize: snapshot.deck_count, relicCount: snapshot.relics.length,
      }));
      setEndlessBest(bestRef.current);
    }
  }, []);

  function beginEndlessRun(previousBest?: EndlessRecord) {
    bestRef.current = mergeEndlessRecord(bestRef.current, readEndlessBest());
    setEndlessBest(bestRef.current);
    runBestRef.current = previousBest ?? bestRef.current;
    setEndlessRunBest(runBestRef.current);
  }

  function toggleDeveloperMode() {
    const next = !developerMode;
    setDeveloperMode(next);
    try {
      localStorage.setItem(DEVELOPER_MODE_KEY, String(next));
      setSettingsNotice("");
    } catch {
      setSettingsNotice("개발자 모드 상태를 저장하지 못했습니다. 새로고침 후에는 다시 설정해 주세요.");
    }
  }

  const saveNotice = [...new Set([notices.campaign, notices.endless, settingsNotice, accountNotice].filter(Boolean))].join(" ");
  return {
    progress, developerMode, hasSave: available.campaign, hasEndlessSave: available.endless, endlessBest, endlessRunBest,
    beginEndlessRun, saveNotice, load, readRun, rejectRun, persist, recordProgress, toggleDeveloperMode,
  };
}
