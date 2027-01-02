import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import init, {
  WebGame,
  WebProfile,
  expedition_debug_boss_lineup,
  compendium,
  encounter_catalog,
  encounter_status_catalog,
  status_catalog,
  expedition_debug_catalog,
  playtest_preset_catalog,
  expedition_debug_piece_catalog,
  expedition_debug_status_catalog,
  expedition_total_floors,
  simulator_catalog,
} from "../wasm/chesslayer_web";
import { FloorOverlay } from "../app/FloorOverlay";
import type { CompendiumPiece } from "../Compendium";
import type { EncounterEntry } from "../encounters";
import { loadStatusCatalog, type StatusCatalogEntry } from "../game/statusCatalog";
import { localProfileSaves } from "../game/profileSaveAdapter";
import { localRunSaves } from "../game/runSaveAdapter";
import { useEnemyTurn } from "../game/useEnemyTurn";
import { useGamePresentation } from "../game/useGamePresentation";
import { floorLabel } from "../progress";
import { GameScreen } from "../screens/GameScreen";
import type { Command, EnemyInspection, ProfileSnapshot, Snapshot } from "../types";
import {
  allocatePieceId,
  lobbyRoster,
  createDefaultMapNodes,
  createDefaultRoster,
  createDefaultScenario,
  buildExpeditionDebugConfig,
  validateEditorMap,
} from "./configBuilder";
import { FormationBoard } from "./FormationBoard";
import { PlaytestPresetBoard, type PlaytestPreset } from "./PlaytestPresetBoard";
import { InGameToolbar } from "./InGameToolbar";
import { LiveStatusPopover } from "./LiveStatusPopover";
import { MapBuilder } from "./MapBuilder";
import { PieceConfigPopover } from "./PieceConfigPopover";
import { PiecePalette } from "./PiecePalette";
import { PresetDrawer } from "./PresetDrawer";
import {
  loadDraft,
  loadPresets,
  saveDraft,
  savePresets,
} from "./presets";
import { ResourcePanel } from "./ResourcePanel";
import type {
  DebugCatalog,
  DebugPieceEntry,
  DebugStatusEntry,
  ScenarioPreset,
  ScenarioState,
  StarterPiece,
} from "./types";

export function ExpeditionDebugger() {
  const engine = useRef<WebGame | null>(null);
  const sequence = useRef(0);

  const [ready, setReady] = useState(false);
  const [error, setError] = useState("");
  const [screen, setScreen] = useState<"setup" | "run">("setup");
  const [activeTab, setActiveTab] = useState<"formation" | "map" | "playtest">("formation");
  const [catalog, setCatalog] = useState<PlaytestPreset[]>([]);
  const [playtest, setPlaytest] = useState<{ entry: PlaytestPreset; enemy: boolean } | null>(null);
  const [presetDrawerOpen, setPresetDrawerOpen] = useState(false);

  const [entries, setEntries] = useState<CompendiumPiece[]>([]);
  const [encounterStatuses, setEncounterStatuses] = useState<StatusCatalogEntry[]>([]);
  const [pieceCatalog, setPieceCatalog] = useState<DebugPieceEntry[]>([]);
  const [statusCatalog, setStatusCatalog] = useState<DebugStatusEntry[]>([]);

  const [starters, setStarters] = useState<StarterPiece[]>([]);
  const [debugCatalog, setDebugCatalog] = useState<DebugCatalog | null>(null);
  const [activeEncounters, setEncounters] = useState<EncounterEntry[]>([]);
  const [maxFloors, setMaxFloors] = useState(1);
  const [scenario, setScenario] = useState<ScenarioState | null>(null);
  const [presets, setPresets] = useState<ScenarioPreset[]>(() => loadPresets());
  const [hasSavedRun, setHasSavedRun] = useState(false);
  const [formationNotice, setFormationNotice] = useState("");
  const [saveNotice, setSaveNotice] = useState("");

  const [selectedPieceId, setSelectedPieceId] = useState<number | null>(null);
  const [brushKind, setBrushKind] = useState<number | null>(null);

  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [revision, setRevision] = useState(0);
  const [lastDispatch, setLastDispatch] = useState<{ sequence: number; before: Snapshot; next: Snapshot } | null>(null);
  const [statusEditMode, setStatusEditMode] = useState(false);
  const [liveStatusTarget, setLiveStatusTarget] = useState<{ pieceId: number; anchorRect: DOMRect | null } | null>(null);

  const enterRun = useCallback(() => setScreen("run"), []);
  const presentation = useGamePresentation(enterRun);
  const { present } = presentation;

  useEffect(() => {
    let active = true;
    init()
      .then(async () => {
        if (!active) return;
        const simCatalog = JSON.parse(simulator_catalog()) as { pieces: StarterPiece[]; encounters: Omit<EncounterEntry, "formations">[] };
        const compEntries = JSON.parse(compendium()) as CompendiumPiece[];
        const catalog: DebugCatalog = JSON.parse(expedition_debug_catalog());
        const encStatuses = JSON.parse(encounter_status_catalog()) as StatusCatalogEntry[];
        loadStatusCatalog([...JSON.parse(status_catalog()), ...encStatuses]);
        const pieces = JSON.parse(expedition_debug_piece_catalog()) as DebugPieceEntry[];
        const statuses = JSON.parse(expedition_debug_status_catalog()) as DebugStatusEntry[];

        setStarters(simCatalog.pieces);
        setEntries(compEntries);
        setEncounterStatuses(encStatuses);
        setPieceCatalog(pieces);
        setStatusCatalog(statuses);
        setDebugCatalog(catalog);
        setCatalog(JSON.parse(playtest_preset_catalog()));
        const authored: EncounterEntry[] = JSON.parse(encounter_catalog());
        const indices = new Set(authored.map((entry) => entry.index));
        setEncounters([...authored, ...simCatalog.encounters
          .filter((entry) => !indices.has(entry.index))
          .map((entry) => ({ ...entry, formations: [] }))]);
        setMaxFloors(expedition_total_floors());
        setScenario(loadDraft() ?? createDefaultScenario(simCatalog.pieces, catalog));
        try {
          const saved = await localRunSaves.load("debugger");
          if (!active) return;
          const problem = saved && WebGame.resume_problem(saved.state, "debugger");
          setHasSavedRun(Boolean(saved && !problem));
          if (problem) setSaveNotice(`${problem} 저장 데이터는 보존됩니다.`);
        } catch {
          if (active) setSaveNotice("브라우저 저장소를 사용할 수 없어 디버거 원정을 저장할 수 없습니다.");
        }
        if (active) setReady(true);
      })
      .catch((cause) => setError(`엔진을 불러오지 못했습니다: ${String(cause)}`));
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (ready && scenario) {
      saveDraft(scenario);
    }
  }, [ready, scenario]);

  useEffect(() => () => {
    engine.current?.free();
    engine.current = null;
  }, []);

  useEffect(() => {
    if (snapshot?.phase !== "combat") {
      setStatusEditMode(false);
      setLiveStatusTarget(null);
    }
  }, [snapshot?.phase]);

  useEffect(() => {
    if (liveStatusTarget && snapshot && !snapshot.pieces.some((p) => p.id === liveStatusTarget.pieceId)) {
      setLiveStatusTarget(null);
    }
  }, [liveStatusTarget, snapshot]);

  const mapValidation = useMemo(
    () => (scenario?.useCustomMap ? validateEditorMap(scenario.mapNodes) : null),
    [scenario],
  );

  const saveDebugGame = useCallback((game: WebGame) => {
    void localRunSaves.save("debugger", { state: game.export_state(), developerRun: true }).then(() => {
      setHasSavedRun(true);
      setSaveNotice("");
    }, () => setSaveNotice("디버거 원정을 브라우저에 저장하지 못했습니다."));
  }, []);

  const persist = useCallback((game: WebGame) => {
    if (!playtest) saveDebugGame(game);
  }, [playtest, saveDebugGame]);

  function startPlaytest(entry: PlaytestPreset, enemy: boolean) {
    try {
      installGame(WebGame.start_playtest_preset(entry.id, enemy), "resume", { entry, enemy });
    } catch (cause) {
      setError(String(cause));
    }
  }

  function installGame(game: WebGame, source: "start" | "resume", preset: typeof playtest = null) {
    setPlaytest(preset);
    engine.current?.free();
    engine.current = game;
    const currentSnapshot = JSON.parse(game.snapshot()) as Snapshot;
    setSnapshot(currentSnapshot);
    setLastDispatch(null);
    setStatusEditMode(false);
    setLiveStatusTarget(null);
    setRevision((n) => n + 1);
    present(currentSnapshot, null, source);
    setScreen("run");
    setError("");
    if (source === "start") saveDebugGame(game);
  }

  const send = useCallback(
    (command: Command, directDrag = false): boolean => {
      const game = engine.current;
      if (!game) return false;
      const before = JSON.parse(game.snapshot()) as Snapshot;
      try {
        const next = JSON.parse(game.dispatch(JSON.stringify(command))) as Snapshot;
        if (command.type === "sync_battle_timer" && next.phase === "combat") {
          persist(game);
          return true;
        }
        setSnapshot(next);
        setLastDispatch({ sequence: ++sequence.current, before, next });
        present(next, before, command, directDrag);
        if (!playtest && command.type === "abandon_expedition") {
          void localRunSaves.clear("debugger").then(() => {
            setHasSavedRun(false);
            setSaveNotice("");
          }, () => setSaveNotice("디버거 원정 저장을 정리하지 못했습니다."));
        } else {
          persist(game);
        }
        setError("");
        return true;
      } catch (cause) {
        setError(String(cause));
        return false;
      }
    },
    [persist, present, playtest],
  );

  const debugDispatch = useCallback(
    (op: Record<string, unknown>): boolean => {
      const game = engine.current;
      if (!game) return false;
      const before = JSON.parse(game.snapshot()) as Snapshot;
      try {
        const next = JSON.parse(game.debug_dispatch(JSON.stringify(op))) as Snapshot;
        setSnapshot(next);
        setLastDispatch({ sequence: ++sequence.current, before, next });
        present(next, before, "resume");
        persist(game);
        setError("");
        return true;
      } catch (cause) {
        setError(String(cause));
        return false;
      }
    },
    [persist, present],
  );

  useEnemyTurn(
    screen === "run" && !presentation.presentationBusy && !statusEditMode,
    snapshot,
    engine,
    send,
    setError,
  );

  function startRun() {
    if (!scenario || !debugCatalog) return;
    if (scenario.useCustomMap && mapValidation && !mapValidation.valid) {
      setError(mapValidation.messages[0] ?? "원정 경로를 먼저 완성해 주세요.");
      setActiveTab("map");
      return;
    }
    try {
      const cfg = buildExpeditionDebugConfig(
        scenario,
        debugCatalog,
        statusCatalog,
        pieceCatalog,
        activeEncounters,
      );
      const game = WebGame.start_expedition_debugger(JSON.stringify(cfg));
      installGame(game, "start");
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function resumeSavedRun() {
    try {
      const saved = await localRunSaves.load("debugger");
      if (!saved) {
        setHasSavedRun(false);
        setSaveNotice("이어할 수 있는 진행 중 원정이 없습니다.");
        return;
      }
      let game: WebGame;
      try {
        game = WebGame.restore_slot(saved.state, "debugger");
      } catch (cause) {
        setHasSavedRun(false);
        setSaveNotice(`${String(cause)} 저장 데이터는 보존됩니다.`);
        return;
      }
      setSaveNotice("");
      installGame(game, "resume");
    } catch (cause) {
      setError(`저장된 원정을 불러오지 못했습니다. ${String(cause)}`);
    }
  }

  function updateScenario(updater: (current: ScenarioState) => ScenarioState) {
    setScenario((current) => (current ? updater(current) : current));
  }

  async function importLobby() {
    try {
      const saved = await localProfileSaves.load();
      if (!saved) {
        setFormationNotice("저장된 로비 프로필이 없어 현재 편성을 유지합니다.");
        return;
      }
      const profile = WebProfile.restore_state(saved);
      try {
        const view: ProfileSnapshot = JSON.parse(profile.snapshot());
        if (!view.starting_position.length) {
          setFormationNotice("로비 출정 진형이 비어 있어 현재 편성을 유지합니다.");
          return;
        }
        const formation = lobbyRoster(view, pieceCatalog);
        updateScenario((cur) => ({
          ...cur, ...formation, statuses: {}, carriedHealth: {}, carriedAttack: {},
        }));
        setSelectedPieceId(null);
        setBrushKind(null);
        setFormationNotice(`로비 출정 진형 ${formation.roster.length}기를 불러왔습니다.`);
      } finally {
        profile.free();
      }
    } catch (cause) {
      setFormationNotice(`현재 편성을 유지합니다. ${String(cause)}`);
    }
  }

  const seed = scenario?.seed;
  const bossLineup = useMemo<number[]>(() => seed === undefined
    ? [] : JSON.parse(expedition_debug_boss_lineup(seed >>> 0)), [seed]);
  const ascension = debugCatalog?.ascension_entries.find((entry) => entry.level === scenario?.ascension);
  const pieceMap = useMemo(
    () => new Map(pieceCatalog.map((entry) => [entry.kind, entry])),
    [pieceCatalog],
  );

  const selectedEditorPiece = scenario && selectedPieceId !== null
    ? scenario.roster.find((piece) => piece.id === selectedPieceId) ?? null
    : null;

  const livePickedPiece =
    screen === "run" && snapshot && liveStatusTarget
      ? snapshot.pieces.find((piece) => piece.id === liveStatusTarget.pieceId) ?? null
      : null;

  const isDarkPhase =
    screen === "run" &&
    (presentation.displayState?.phase === "combat" || presentation.displayState?.phase === "event");

  if (!ready || !scenario || !debugCatalog) {
    return (
      <main className="ed-loading">
        <p className="eyebrow">CHESSLAYER · CUSTOM EXPEDITION</p>
        <h1>커스텀 원정 준비 중</h1>
        {error ? (
          <p className="ed-error-banner" role="alert">{error}</p>
        ) : (
          <p className="muted">게임 엔진과 기물 카탈로그를 불러오고 있습니다…</p>
        )}
      </main>
    );
  }

  if (screen === "run" && snapshot && presentation.displayState) {
    const displayState = presentation.displayState;
    const statusEditHook = {
      active: statusEditMode,
      selectedPieceId: liveStatusTarget?.pieceId ?? null,
      onPickPiece: (piece: Snapshot["pieces"][number], anchorRect: DOMRect | null) => {
        setLiveStatusTarget({ pieceId: piece.id, anchorRect });
      },
    };

    return (
      <section className="ed-run" data-playtest={Boolean(playtest)} aria-label="실제 게임 화면" data-stage={isDarkPhase ? "dark" : "light"}>
        <FloorOverlay
          floorTransition={presentation.floorTransition}
          skipFloorTransition={presentation.skipFloorTransition}
        />
        {error && (
          <div className="ed-run-error" role="alert">
            <span>{error}</span>
            <button type="button" onClick={() => setError("")}>닫기</button>
          </div>
        )}
        <GameScreen
          key={revision}
          debuggerMode={false}
          snapshot={snapshot}
          displayState={displayState}
          lastDispatch={lastDispatch}
          send={send}
          inspectEnemy={(cell): EnemyInspection | null => {
            try {
              return engine.current ? JSON.parse(engine.current.inspect_enemy(cell)) : null;
            } catch (cause) {
              setError(String(cause));
              return null;
            }
          }}
          setError={setError}
          onRestart={() => {
            setStatusEditMode(false);
            setLiveStatusTarget(null);
            setScreen("setup");
          }}
          developerMode
          presentationBusy={presentation.presentationBusy}
          lastEnemyMove={presentation.lastEnemyMove}
          boardRevision={presentation.boardRevision}
          animation={presentation.animation}
          statusEffects={presentation.statusEffects}
          battleNotice={presentation.battleNotice}
          eventPresentation={presentation.eventPresentation}
          onSkipEventPresentation={presentation.skipAnimation}
          compendiumPieces={entries}
          encounterStatuses={encounterStatuses}
          debugStatusEdit={statusEditHook}
          returnLabel="편성실로 돌아가기 →"
        />

        <InGameToolbar
          key={`tools-${revision}`}
          playtest={playtest && { ...playtest, catalog, start: startPlaytest }}
          snapshot={snapshot}
          debugCatalog={debugCatalog}
          isDarkPhase={isDarkPhase}
          canRestartNode={snapshot.map.current !== null}
          statusEditMode={statusEditMode}
          onToggleStatusEdit={() => {
            setStatusEditMode((on) => {
              if (on) setLiveStatusTarget(null);
              return !on;
            });
          }}
          onRestartNode={() => debugDispatch({ type: "restart_node" })}
          onFinishBattle={(victory) => debugDispatch({ type: "finish_battle", victory })}
          onSetGold={(gold) => debugDispatch({ type: "set_resources", gold })}
          onSetMana={(mana) => debugDispatch({ type: "set_resources", mana })}
          onSetItem={(id, quantity) => debugDispatch({ type: "set_resources", inventory: { [id]: quantity } })}
          onReturnToSetup={() => {
            setStatusEditMode(false);
            setLiveStatusTarget(null);
            setScreen("setup");
          }}
        />

        {statusEditMode && livePickedPiece && (
          <LiveStatusPopover
            piece={livePickedPiece}
            snapshot={snapshot}
            anchorRect={liveStatusTarget?.anchorRect ?? null}
            statusCatalog={statusCatalog}
            onSetStatus={(pieceId, statusId, stacks, ignoreCap) => {
              debugDispatch({
                type: "set_status",
                id: pieceId,
                status: statusId,
                stacks,
                ignore_cap: ignoreCap,
              });
            }}
            onClose={() => setLiveStatusTarget(null)}
          />
        )}
      </section>
    );
  }

  return (
    <div className="ed-lobby">
      <header className="ed-lobby-header">
        <div className="ed-lobby-brand">
          <p className="eyebrow">CHESSLAYER · SANDBOX EXPEDITION</p>
          <h1>커스텀 원정 편성실</h1>
        </div>
        {saveNotice && <p className="save-notice" role="status">{saveNotice}</p>}
        <div className="ed-lobby-actions">
          <a className="ed-btn-soft" href="./index.html">일반 게임</a>
          <a className="ed-btn-soft" href="./battle-simulator.html">전투 시뮬레이터</a>
          <button type="button" className="ed-btn-soft" onClick={() => setPresetDrawerOpen(true)}>
            시나리오 프리셋 ({presets.length})
          </button>
          {hasSavedRun && (
            <button type="button" className="ed-btn-soft is-resume" onClick={resumeSavedRun}>
              진행 중 원정 이어하기
            </button>
          )}
          <button
            type="button"
            className="primary ed-start-btn"
            disabled={Boolean(scenario.useCustomMap && mapValidation && !mapValidation.valid)}
            onClick={startRun}
          >
            원정 시작 <span>→</span>
          </button>
        </div>
      </header>

      {error && (
        <div className="ed-error-banner" role="alert">
          <span>{error}</span>
          <button type="button" onClick={() => setError("")}>닫기</button>
        </div>
      )}

      {activeTab !== "playtest" && <section className="ed-start-settings" aria-label="출발 환경">
        <div className="ed-env-controls">
          <div className="ed-env-item">
            <span>출발 층</span>
            <div className="ed-chip-tabs" role="group" aria-label="출발 층 선택">
              {Array.from({ length: maxFloors }, (_, index) => index + 1).map((value) => (
                  <button
                    key={value}
                    type="button"
                    className={scenario.floor === value ? "is-active" : ""}
                    aria-pressed={scenario.floor === value}
                    onClick={() => updateScenario((cur) => ({ ...cur, floor: value }))}
                  >
                    {floorLabel(value)}
                  </button>
              ))}
            </div>
          </div>

          <div className="ed-env-item">
            <span>원정 시드</span>
            <div className="ed-seed-control">
              <div className="ed-stepper">
                <button type="button" onClick={() => updateScenario((cur) => ({ ...cur, seed: Math.max(0, cur.seed - 1) }))}>−</button>
                <span>#{scenario.seed}</span>
                <button type="button" onClick={() => updateScenario((cur) => ({ ...cur, seed: cur.seed + 1 }))}>+</button>
              </div>
              <button
                type="button"
                className="ed-btn-soft"
                title="무작위 시드"
                onClick={() =>
                  updateScenario((cur) => ({
                    ...cur,
                    seed: Math.floor(Math.random() * 99999) + 1,
                  }))
                }
              >
                🎲 무작위
              </button>
            </div>
          </div>
          <div className="ed-env-item">
            <span>승천</span>
            <div className="ed-chip-tabs" role="group" aria-label="승천 단계 선택">
              {debugCatalog.ascension_entries.map(({ level }) => (
                <button key={level} type="button" aria-pressed={level === scenario.ascension}
                  className={level === scenario.ascension ? "is-active" : ""}
                  onClick={() => updateScenario((cur) => ({ ...cur, ascension: level }))}>
                  {level}단계
                </button>
              ))}
            </div>
          </div>
          {ascension && <p className="ed-ascension" aria-live="polite">
            {[
              ascension.battle_time_limit_ms && `아군 턴 누적 ${ascension.battle_time_limit_ms / 60000}분`,
              ascension.enemy_budget_bonus_percent && `일반·정예 편성 예산 +${ascension.enemy_budget_bonus_percent}%`,
              ascension.shop_markup_percent && `상점 가격·새로고침 +${ascension.shop_markup_percent}%`,
              !ascension.revive_on_floor_change && "층 이동 시 자동 부활 없음",
            ].filter(Boolean).join(" · ") || "승천 제약 없음"}
          </p>}
        </div>
      </section>}

      <nav className="ed-lobby-tabs" aria-label="원정 준비 단계">
        <button
          type="button"
          className={activeTab === "formation" ? "is-active" : ""}
          aria-selected={activeTab === "formation"}
          onClick={() => setActiveTab("formation")}
        >
          <span>1. 진형·자원 편성</span>
          <small>{scenario.roster.filter((p) => p.alive).length}기 배치 · 금화 {scenario.gold}</small>
        </button>
        <button
          type="button"
          className={activeTab === "map" ? "is-active" : ""}
          aria-selected={activeTab === "map"}
          onClick={() => setActiveTab("map")}
        >
          <span>2. 원정 경로 빌더</span>
          <small>
            {scenario.useCustomMap
              ? mapValidation && !mapValidation.valid
                ? "⚠ 경로 확인 필요"
                : `${scenario.mapNodes.length}개 지점 연결됨`
              : "자동 생성 지도"}
          </small>
        </button>
        <button type="button" className={activeTab === "playtest" ? "is-active" : ""}
          aria-selected={activeTab === "playtest"} onClick={() => setActiveTab("playtest")}>
          <span>3. 전투 프리셋 보드</span>
          <small>{catalog.length}개 보드</small>
        </button>
      </nav>

      {activeTab === "playtest" ? (
        <PlaytestPresetBoard catalog={catalog} start={startPlaytest} />
      ) : activeTab === "formation" ? (
        <div className="ed-formation-layout">
          <PiecePalette
            pieces={pieceCatalog}
            selectedKind={brushKind}
            onSelectKind={setBrushKind}
          />

          <div className="ed-panel ed-board-center">
            {formationNotice && <p className="ed-inline-hint" role="status">{formationNotice}</p>}
            <FormationBoard
              onImportLobby={importLobby}
              roster={scenario.roster}
              kingId={scenario.kingId}
              statuses={scenario.statuses}
              pieceCatalog={pieceCatalog}
              statusCatalog={statusCatalog}
              selectedPieceId={selectedPieceId}
              brushKind={brushKind}
              onSelectPiece={(id) => setSelectedPieceId(id)}
              onPlaceBrush={(file, rank, kind) => {
                const newId = allocatePieceId(scenario.roster);
                updateScenario((cur) => {
                  if (cur.roster.some((p) => p.file === file && p.rank === rank)) return cur;
                  return {
                    ...cur,
                    roster: [...cur.roster, { id: newId, kind, file, rank, alive: true, random_abilities: [] }],
                  };
                });
                setSelectedPieceId(newId);
              }}
              onMoveOrSwapPiece={(pieceId, targetFile, targetRank) => {
                updateScenario((cur) => {
                  const moving = cur.roster.find((p) => p.id === pieceId);
                  if (!moving) return cur;
                  if (moving.file === targetFile && moving.rank === targetRank) return cur;
                  const occupant = cur.roster.find((p) => p.file === targetFile && p.rank === targetRank);
                  return {
                    ...cur,
                    roster: cur.roster.map((p) => {
                      if (p.id === moving.id) return { ...p, file: targetFile, rank: targetRank };
                      if (occupant && p.id === occupant.id) return { ...p, file: moving.file, rank: moving.rank };
                      return p;
                    }),
                  };
                });
              }}
              onReplaceKind={(pieceId, nextKind) => {
                updateScenario((cur) => ({
                  ...cur,
                  roster: cur.roster.map((p) => (p.id === pieceId ? { ...p, kind: nextKind } : p)),
                }));
              }}
              onResetDefault={() => {
                setFormationNotice("");
                const { roster, kingId } = createDefaultRoster(starters);
                updateScenario((cur) => ({
                  ...cur,
                  roster,
                  kingId,
                  statuses: {},
                  carriedHealth: {},
                  carriedAttack: {},
                }));
                setSelectedPieceId(null);
              }}
              onKeepOnlyRoyal={() => {
                updateScenario((cur) => {
                  const royal = cur.roster.find((p) => p.id === cur.kingId && p.alive) ?? cur.roster.find((p) => p.alive);
                  if (!royal) return cur;
                  return {
                    ...cur,
                    roster: [royal],
                    kingId: royal.id,
                    statuses: royal.id in cur.statuses ? { [royal.id]: cur.statuses[royal.id] } : {},
                  };
                });
                setSelectedPieceId(null);
              }}
              onClearBrush={() => setBrushKind(null)}
            />

            {selectedEditorPiece && (
              <PieceConfigPopover
                piece={selectedEditorPiece}
                debugCatalog={debugCatalog}
                onAbilities={(random_abilities) => updateScenario((cur) => ({
                  ...cur,
                  roster: cur.roster.map((piece) => piece.id === selectedEditorPiece.id
                    ? { ...piece, random_abilities } : piece),
                }))}
                pieceMeta={pieceMap.get(selectedEditorPiece.kind)}
                isRoyal={scenario.kingId === selectedEditorPiece.id}
                canRemove={
                  scenario.roster.filter((p) => p.alive).length > 1 || !selectedEditorPiece.alive
                }
                statuses={scenario.statuses[selectedEditorPiece.id] ?? {}}
                statusCatalog={statusCatalog}
                carriedHealth={scenario.carriedHealth[selectedEditorPiece.id]}
                carriedAttack={scenario.carriedAttack[selectedEditorPiece.id]}
                onToggleAlive={() => {
                  if (scenario.kingId === selectedEditorPiece.id && selectedEditorPiece.alive) return;
                  updateScenario((cur) => ({
                    ...cur,
                    roster: cur.roster.map((p) =>
                      p.id === selectedEditorPiece.id ? { ...p, alive: !p.alive } : p,
                    ),
                  }));
                }}
                onMakeRoyal={() => {
                  if (!selectedEditorPiece.alive) return;
                  updateScenario((cur) => ({ ...cur, kingId: selectedEditorPiece.id }));
                }}
                onRemove={() => {
                  updateScenario((cur) => {
                    const remaining = cur.roster.filter((p) => p.id !== selectedEditorPiece.id);
                    const nextKing =
                      cur.kingId === selectedEditorPiece.id
                        ? remaining.find((p) => p.alive)?.id ??
                          0
                        : cur.kingId;
                    const { [selectedEditorPiece.id]: _, ...restStatuses } = cur.statuses;
                    const { [selectedEditorPiece.id]: _h, ...restHealth } = cur.carriedHealth;
                    const { [selectedEditorPiece.id]: _a, ...restAttack } = cur.carriedAttack;
                    return {
                      ...cur,
                      roster: remaining,
                      kingId: nextKing,
                      statuses: restStatuses,
                      carriedHealth: restHealth,
                      carriedAttack: restAttack,
                    };
                  });
                  setSelectedPieceId(null);
                }}
                onSetStatus={(statusId, stacks) => {
                  updateScenario((cur) => {
                    const currentPieceStatuses = { ...(cur.statuses[selectedEditorPiece.id] ?? {}) };
                    if (stacks <= 0) delete currentPieceStatuses[statusId];
                    else currentPieceStatuses[statusId] = stacks;
                    return {
                      ...cur,
                      statuses: {
                        ...cur.statuses,
                        [selectedEditorPiece.id]: currentPieceStatuses,
                      },
                    };
                  });
                }}
                onSetCarriedHealth={(next) => {
                  updateScenario((cur) => {
                    const copy = { ...cur.carriedHealth };
                    if (!next) delete copy[selectedEditorPiece.id];
                    else copy[selectedEditorPiece.id] = next;
                    return { ...cur, carriedHealth: copy };
                  });
                }}
                onSetCarriedAttack={(next) => {
                  updateScenario((cur) => {
                    const copy = { ...cur.carriedAttack };
                    if (next === undefined) delete copy[selectedEditorPiece.id];
                    else copy[selectedEditorPiece.id] = next;
                    return { ...cur, carriedAttack: copy };
                  });
                }}
                onClose={() => setSelectedPieceId(null)}
              />
            )}
          </div>

          <ResourcePanel
            debugCatalog={debugCatalog}
            gold={scenario.gold}
            relics={scenario.relics}
            inventory={scenario.inventory}
            flags={scenario.flags}
            onChangeGold={(gold) => updateScenario((cur) => ({ ...cur, gold }))}
            onChangeRelics={(relics) => updateScenario((cur) => ({ ...cur, relics }))}
            onChangeInventory={(id, qty) =>
              updateScenario((cur) => {
                const next = { ...cur.inventory };
                if (qty <= 0) delete next[id];
                else next[id] = qty;
                return { ...cur, inventory: next };
              })
            }
            onChangeFlags={(partial) =>
              updateScenario((cur) => ({ ...cur, flags: { ...cur.flags, ...partial } }))
            }
          />
        </div>
      ) : (
        <MapBuilder
          useCustomMap={scenario.useCustomMap}
          mapRows={scenario.mapRows}
          bossPolicy={scenario.bossPolicy}
          nodes={scenario.mapNodes}
          debugCatalog={debugCatalog}
          encounters={activeEncounters}
          pieceCatalog={pieceCatalog}
          roster={scenario.roster}
          bossPreview={`${scenario.floor}층 · 시드 #${scenario.seed} · ${pieceMap.get(bossLineup[scenario.floor - 1])?.name ?? "미배정"}`}
          maxFloors={maxFloors}
          onToggleCustomMap={(useCustomMap) =>
            updateScenario((cur) => ({
              ...cur,
              useCustomMap,
              mapNodes:
                useCustomMap && cur.mapNodes.length === 0
                  ? createDefaultMapNodes(debugCatalog.nodes)
                  : cur.mapNodes,
            }))
          }
          onChangeMapRows={(mapRows) => updateScenario((cur) => ({ ...cur, mapRows }))}
          onChangeBossPolicy={(bossPolicy) => updateScenario((cur) => ({ ...cur, bossPolicy }))}
          onChangeNodes={(mapNodes) => updateScenario((cur) => ({ ...cur, mapNodes }))}
        />
      )}

      {presetDrawerOpen && (
        <PresetDrawer
          presets={presets}
          currentState={scenario}
          pieceCatalog={pieceCatalog}
          onSavePreset={(name) => {
            const created: ScenarioPreset = {
              id: `preset_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 6)}`,
              name,
              updatedAt: Date.now(),
              state: JSON.parse(JSON.stringify(scenario)) as ScenarioState,
            };
            const next = [created, ...presets];
            setPresets(next);
            savePresets(next);
          }}
          onLoadPreset={(preset) => {
            const loaded = JSON.parse(JSON.stringify(preset.state)) as ScenarioState;
            setSelectedPieceId(null);
            setBrushKind(null);
            setFormationNotice("");
            setScenario(loaded);
            setPresetDrawerOpen(false);
          }}
          onDuplicatePreset={(preset) => {
            const copy: ScenarioPreset = {
              id: `preset_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 6)}`,
              name: `${preset.name} (복사본)`,
              updatedAt: Date.now(),
              state: JSON.parse(JSON.stringify(preset.state)) as ScenarioState,
            };
            const next = [copy, ...presets];
            setPresets(next);
            savePresets(next);
          }}
          onDeletePreset={(id) => {
            const next = presets.filter((item) => item.id !== id);
            setPresets(next);
            savePresets(next);
          }}
          onClose={() => setPresetDrawerOpen(false)}
        />
      )}
    </div>
  );
}
