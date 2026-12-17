import { useCallback, useState } from "react";
import { useGameSession } from "../game/useGameSession";
import { Compendium } from "../Compendium";
import { PieceSandbox } from "../PieceSandbox";
import { DungeonSelectScreen } from "../hub/DungeonSelectScreen";
import { EnhancementRoomScreen } from "../hub/EnhancementRoomScreen";
import { InventoryScreen } from "../hub/InventoryScreen";
import { MainHubScreen } from "../hub/MainHubScreen";
import { SacrificeRoomScreen } from "../hub/SacrificeRoomScreen";
import { HomeScreen } from "../screens/HomeScreen";
import { GameScreen } from "../screens/GameScreen";
import { AppChrome, type AppScreen } from "./AppChrome";
import { FloorOverlay } from "./FloorOverlay";

export function App() {
  const [screen, setScreen] = useState<AppScreen>("title");
  const enterGame = useCallback(() => setScreen("game"), []);
  const session = useGameSession(screen === "game", enterGame);
  const {
    ready,
    entries,
    encounters,
    dungeonCatalog,
    encounterStatuses,
    snapshot,
    expeditionSummary,
    settlement,
    error,
    setError,
    storage,
    profileStorage,
    presentation,
  } = session;
  const { developerMode, hasSave, saveNotice } = storage;
  const { displayState, floorTransition, skipFloorTransition } = presentation;

  const handleBrandHome = useCallback(() => {
    setError("");
    if (screen === "hub") {
      setScreen("title");
    } else if (screen !== "game") {
      setScreen("hub");
    }
  }, [screen, setError]);

  return (
    <>
      <FloorOverlay floorTransition={floorTransition} skipFloorTransition={skipFloorTransition} />
      <AppChrome screen={screen} state={displayState} onHome={handleBrandHome} />
      {error && (
        <div className="error" role="alert">
          {error}
          <button type="button" className="text-button" onClick={() => setError("")}>
            닫기
          </button>
        </div>
      )}
      {screen === "title" && saveNotice && (
        <p className="save-notice" role="status">
          {saveNotice}
        </p>
      )}
      {screen === "title" && (
        <HomeScreen
          ready={ready}
          hasSave={hasSave}
          resume={session.resume}
          onEnterHub={() => {
            setError("");
            setScreen("hub");
          }}
        />
      )}
      {screen === "hub" && (
        <MainHubScreen
          ready={ready}
          hasSave={hasSave}
          saveNotice={saveNotice}
          snapshot={profileStorage.profileSnapshot}
          notice={profileStorage.profileNotice}
          error={profileStorage.profileError}
          compendiumPieces={entries}
          encounterStatuses={encounterStatuses}
          developerMode={developerMode}
          onClearError={() => profileStorage.setProfileError("")}
          onUseJoinContract={profileStorage.useJoinContract}
          onUsePositionSwap={profileStorage.usePositionSwap}
          onResume={session.resume}
          onOpenDungeons={() => {
            setError("");
            setScreen("dungeons");
          }}
          onOpenInventory={() => {
            setError("");
            profileStorage.setProfileError("");
            setScreen("inventory");
          }}
          onOpenSacrifice={() => {
            setError("");
            profileStorage.setProfileError("");
            setScreen("sacrifice");
          }}
          onOpenEnhancement={() => {
            setError("");
            profileStorage.setProfileError("");
            setScreen("enhancement");
          }}
          onOpenCompendium={() => {
            setError("");
            setScreen("compendium");
          }}
          onOpenSandbox={() => {
            setError("");
            setScreen("sandbox");
          }}
          onOpenTitle={() => {
            setError("");
            setScreen("title");
          }}
          onToggleDeveloperMode={storage.toggleDeveloperMode}
        />
      )}
      {screen === "dungeons" && (
        <DungeonSelectScreen
          ready={ready}
          hasSave={hasSave}
          dungeonCatalog={dungeonCatalog}
          startingPieceCount={profileStorage.profileSnapshot?.starting_position.length ?? 2}
          onBack={() => {
            setError("");
            setScreen("hub");
          }}
          onResume={session.resume}
          onStartDungeon={(dungeonId) => session.startDungeon(dungeonId)}
          onStartChronicle={session.startChronicle}
        />
      )}
      {screen === "inventory" && (
        <InventoryScreen
          snapshot={profileStorage.profileSnapshot}
          compendiumPieces={entries}
          encounterStatuses={encounterStatuses}
          onOpenSacrifice={() => {
            setError("");
            profileStorage.setProfileError("");
            setScreen("sacrifice");
          }}
          onOpenEnhancement={() => {
            setError("");
            profileStorage.setProfileError("");
            setScreen("enhancement");
          }}
          onBack={() => {
            setError("");
            profileStorage.setProfileError("");
            setScreen("hub");
          }}
        />
      )}
      {screen === "sacrifice" && (
        <SacrificeRoomScreen
          snapshot={profileStorage.profileSnapshot}
          error={profileStorage.profileError}
          onClearError={() => profileStorage.setProfileError("")}
          onSacrificePiece={profileStorage.sacrificePiece}
          onExchangeContract={profileStorage.exchangeContract}
          onBack={() => {
            setError("");
            profileStorage.setProfileError("");
            setScreen("hub");
          }}
        />
      )}
      {screen === "enhancement" && (
        <EnhancementRoomScreen
          snapshot={profileStorage.profileSnapshot}
          compendiumPieces={entries}
          encounterStatuses={encounterStatuses}
          onOpenSacrifice={() => {
            setError("");
            profileStorage.setProfileError("");
            setScreen("sacrifice");
          }}
          onBack={() => {
            setError("");
            profileStorage.setProfileError("");
            setScreen("hub");
          }}
        />
      )}
      {screen === "compendium" && (
        <Compendium
          pieces={entries}
          encounters={encounters}
          encounterStatuses={encounterStatuses}
          onBack={() => setScreen("hub")}
        />
      )}
      {screen === "sandbox" && <PieceSandbox pieces={entries} onBack={() => setScreen("hub")} />}
      {screen === "game" && snapshot && displayState && (
        <GameScreen
          key={session.runId}
          snapshot={snapshot}
          displayState={displayState}
          expeditionSummary={expeditionSummary}
          settlement={settlement}
          profileSnapshot={profileStorage.profileSnapshot}
          profileError={profileStorage.profileError}
          onClaimClearReward={session.claimClearReward}
          onClearProfileError={() => profileStorage.setProfileError("")}
          lastDispatch={session.lastDispatch}
          send={session.send}
          inspectEnemy={session.inspectEnemy}
          setError={setError}
          developerMode={developerMode}
          presentationBusy={presentation.presentationBusy}
          lastEnemyMove={presentation.lastEnemyMove}
          boardRevision={presentation.boardRevision}
          animation={presentation.animation}
          eventPresentation={presentation.eventPresentation}
          onSkipEventPresentation={presentation.skipAnimation}
          statusEffects={presentation.statusEffects}
          battleNotice={presentation.battleNotice}
          compendiumPieces={entries}
          encounterStatuses={encounterStatuses}
          onRestart={() => {
            setError("");
            setScreen("hub");
          }}
        />
      )}
      <footer>
        CHESSLAYER <span>원정 진행은 이 브라우저에 저장됩니다.</span>
      </footer>
    </>
  );
}
