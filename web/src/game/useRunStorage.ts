import { useCallback, useEffect, useRef, useState } from "react";
import { WebGame } from "../wasm/chesslayer_web";
import { DEVELOPER_MODE_KEY } from "../progress";
import { localRunSaves, type RunSaveAdapter } from "./runSaveAdapter";

const unavailable = "브라우저 저장소를 사용할 수 없어 이번 원정은 저장되지 않습니다.";

export function useRunStorage(adapter: RunSaveAdapter = localRunSaves, canUseDeveloperMode = false) {
  const [developerPreference, setDeveloperMode] = useState(false);
  const developerMode = canUseDeveloperMode && developerPreference;
  const [hasSave, setHasSave] = useState(false);
  const [saveNotice, setSaveNotice] = useState("");
  const pendingWrite = useRef<Promise<void>>(Promise.resolve());
  const mounted = useRef(false);
  const loadRequest = useRef(0);
  const flush = useCallback(() => pendingWrite.current, []);
  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; loadRequest.current++; };
  }, []);

  const readRun = useCallback(async () => {
    await pendingWrite.current;
    return adapter.load("campaign");
  }, [adapter]);

  const rejectRun = useCallback((problem?: string) => {
    setHasSave(false);
    setSaveNotice(problem ? `${problem} 저장 원본은 보존됩니다.` : "이어할 수 있는 저장된 원정이 없습니다.");
  }, []);

  const load = useCallback(async (): Promise<boolean> => {
    const request = ++loadRequest.current;
    try { setDeveloperMode(canUseDeveloperMode && localStorage.getItem(DEVELOPER_MODE_KEY) === "true"); } catch { /* Local preference is optional. */ }
    try {
      const run = await readRun();
      if (!mounted.current || request !== loadRequest.current) return false;
      const problem = run && (run.developerRun && !canUseDeveloperMode ? "개발자 원정은 허가된 계정에서만 이어할 수 있습니다." : WebGame.resume_problem(run.state, "campaign"));
      if (problem) rejectRun(problem);
      else { setHasSave(run !== null); setSaveNotice(""); }
      return true;
    } catch {
      if (!mounted.current || request !== loadRequest.current) return false;
      setHasSave(false);
      setSaveNotice(adapter === localRunSaves ? unavailable : "원격 원정을 읽지 못했습니다. 기존 저장은 보호됩니다.");
      return adapter === localRunSaves;
    }
  }, [adapter, readRun, rejectRun, canUseDeveloperMode]);

  const persist = useCallback((state: string, developerRun: boolean) => {
    if (developerRun && !canUseDeveloperMode) return;
    pendingWrite.current = pendingWrite.current
      .then(() => { if (mounted.current) return adapter.save("campaign", { state, developerRun }); })
      .then(() => {
        if (mounted.current) { setHasSave(true); setSaveNotice(""); }
      }, () => setSaveNotice("진행 상태를 저장하지 못했습니다."));
  }, [adapter, canUseDeveloperMode]);

  const clearRun = useCallback(async () => {
    const next = pendingWrite.current
      .then(() => { if (mounted.current) return adapter.clear("campaign"); })
      .then(() => {
        setHasSave(false);
        setSaveNotice("");
      }, () => setSaveNotice("저장된 원정을 정리하지 못했습니다."));
    pendingWrite.current = next;
    await next;
  }, [adapter]);

  function toggleDeveloperMode() {
    if (!canUseDeveloperMode) return;
    const next = !developerMode;
    setDeveloperMode(next);
    try {
      localStorage.setItem(DEVELOPER_MODE_KEY, String(next));
    } catch {
      setSaveNotice("개발자 모드 상태를 브라우저에 저장하지 못했습니다.");
    }
  }

  return { developerMode, hasSave, saveNotice, load, readRun, rejectRun, persist, clearRun, toggleDeveloperMode, flush };
}
