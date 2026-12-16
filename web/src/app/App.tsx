import { useCallback, useState } from "react";
import { useGameSession } from "../game/useGameSession";
import { Compendium } from "../Compendium";
import { PieceSandbox } from "../PieceSandbox";
import { HomeScreen } from "../screens/HomeScreen";
import { GameScreen } from "../screens/GameScreen";
import { AppChrome, type AppScreen } from "./AppChrome";
import { FloorOverlay } from "./FloorOverlay";

export function App() {
  const [screen, setScreen] = useState<AppScreen>("home");
  const [selectedDungeon, setSelectedDungeon] = useState("opening");
  const enterGame = useCallback(() => setScreen("game"), []);
  const session = useGameSession(screen === "game", enterGame);
  const { ready, entries, encounters, dungeonCatalog, encounterStatuses, snapshot, error, setError, storage, presentation } = session;
  const { developerMode, hasSave, saveNotice } = storage;
  const { displayState, floorTransition, skipFloorTransition } = presentation;
  return <>
    <FloorOverlay floorTransition={floorTransition} skipFloorTransition={skipFloorTransition} />
    <AppChrome screen={screen} state={displayState} onHome={() => setScreen("home")} />
    {error && <div className="error" role="alert">{error}<button className="text-button" onClick={() => setError("")}>닫기</button></div>}
    {screen === "home" && saveNotice && <p className="save-notice" role="status">{saveNotice}</p>}
    {screen === "home" && <HomeScreen ready={ready} hasSave={hasSave} resume={session.resume}
      dungeonCatalog={dungeonCatalog} selectedDungeon={selectedDungeon} onSelectDungeon={setSelectedDungeon}
      onStartDungeon={() => session.startDungeon(selectedDungeon)}
      onStartChronicle={session.startChronicle}
      onNavigate={setScreen}
      developerMode={developerMode} toggleDeveloperMode={storage.toggleDeveloperMode} />}
    {screen === "compendium" && <Compendium pieces={entries} encounters={encounters} encounterStatuses={encounterStatuses} onBack={() => setScreen("home")} />}
    {screen === "sandbox" && <PieceSandbox pieces={entries} onBack={() => setScreen("home")} />}
    {screen === "game" && snapshot && displayState && <GameScreen key={session.runId} snapshot={snapshot} displayState={displayState}
      lastDispatch={session.lastDispatch}
      send={session.send} inspectEnemy={session.inspectEnemy} setError={setError} developerMode={developerMode}
      presentationBusy={presentation.presentationBusy} lastEnemyMove={presentation.lastEnemyMove} boardRevision={presentation.boardRevision}
      animation={presentation.animation}
      eventPresentation={presentation.eventPresentation}
      onSkipEventPresentation={presentation.skipAnimation}
      statusEffects={presentation.statusEffects}
      battleNotice={presentation.battleNotice}
      compendiumPieces={entries}
      encounterStatuses={encounterStatuses}
      onRestart={() => { setError(""); setScreen("home"); }} />}
    <footer>CHESSLAYER <span>원정 진행은 이 브라우저에 저장됩니다.</span></footer>
  </>;
}
