import { useCallback, useRef, useState } from "react";
import { useGameSession } from "../game/useGameSession";
import { Compendium } from "../Compendium";
import { PieceSandbox } from "../PieceSandbox";
import { MainHubScreen } from "../hub/MainHubScreen";
import { resetLobbyWorld } from "../hub/lobbyWorldStore";
import { HomeScreen } from "../screens/HomeScreen";
import { BetaNoticeScreen, LoginActions, shouldShowBetaNotice } from "../screens/LoginGateScreen";
import { GameScreen } from "../screens/GameScreen";
import { AppChrome, type AppScreen } from "./AppChrome";
import { FloorOverlay } from "./FloorOverlay";
import { useAuthSession, type AuthSession } from "../auth/useAuthSession";
import { AccountControls } from "../auth/AccountControls";
import { FactoryResetConfirmDialog } from "../components/FactoryResetConfirmDialog";

export function App() {
  const auth = useAuthSession();
  if (auth.status === "loading" || !auth.permissionReady) {
    return <main className="entry-message"><p role="status">계정 확인 중…</p></main>;
  }
  // Changing identity (including sign-out) resets guest entry, game and profile together.
  const key = `${auth.user?.id ?? "guest"}:${auth.canUseDeveloperMode}`;
  return <GameApp key={key} auth={auth} />;
}

function GameApp({ auth }: { auth: AuthSession }) {
  const [guestEntered, setGuestEntered] = useState(false);
  const waitingForGuest = auth.status === "guest" && !guestEntered;
  const [showBeta, setShowBeta] = useState(() => shouldShowBetaNotice(auth.status));
  const skipBeta = useCallback(() => setShowBeta(false), []);
  const [accountBusy, setAccountBusy] = useState(false);
  const [resetConfirmOpen, setResetConfirmOpen] = useState(false);
  const [resetting, setResetting] = useState(false);
  const switching = useRef(false);
  const [screen, setScreen] = useState<AppScreen>("hub");
  const enterGame = useCallback(() => setScreen("game"), []);
  const session = useGameSession(screen === "game" && !accountBusy && !resetting, enterGame, auth.user?.id ?? null, !waitingForGuest, auth.canUseDeveloperMode);
  const {
    ready,
    entries,
    relicEntries,
    encounters,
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

  const changeAccount = async () => {
    if (switching.current) return;
    switching.current = true;
    setAccountBusy(true);
    // Stop gameplay first, then drain this identity's queued writes before changing tokens.
    setScreen("hub");
    try {
      await profileStorage.flush();
      await storage.flush();
      if (auth.user) await auth.signOut();
      else await auth.signInWithGoogle();
    } finally {
      switching.current = false;
      setAccountBusy(false);
    }
  };
  const confirmFactoryReset = async () => {
    if (resetting) return;
    setResetting(true);
    try {
      const ok = await session.factoryReset();
      if (ok) {
        resetLobbyWorld(auth.user?.id ?? "guest");
        setResetConfirmOpen(false);
        setGuestEntered(false);
        setShowBeta(shouldShowBetaNotice(auth.status));
        setScreen("title");
        setError("");
      }
    } finally {
      setResetting(false);
    }
  };
  const openFactoryReset = developerMode ? () => setResetConfirmOpen(true) : undefined;

  const accountControls = auth.isConfigured
    ? <AccountControls auth={auth} busy={accountBusy} onSwitch={() => { void changeAccount(); }} />
    : null;

  // Returning to the title keeps the current identity and its loaded saves.
  if (waitingForGuest || screen === "title") {
    return (
      <HomeScreen signedIn={!!auth.user}>
        {auth.authError && <p className="login-warning" role="alert">{auth.authError}</p>}
        {auth.user ? (
          <>
            {accountControls}
            {error && <p className="login-warning" role="alert">{error}</p>}
            {saveNotice && <p className="login-save-note" role="status">{saveNotice}</p>}
            <button type="button" className="primary login-action-btn" onClick={() => setScreen("hub")}>
              <span>메인 허브 입장</span>
              <span aria-hidden="true">→</span>
            </button>
            {ready && hasSave && (
              <button type="button" className="login-action-btn" onClick={session.resume}>
                <span>저장된 원정 이어하기</span>
                <span aria-hidden="true">→</span>
              </button>
            )}
          </>
        ) : (
          <LoginActions auth={auth} onGuest={() => {
            setGuestEntered(true);
            setScreen("hub");
          }} />
        )}
      </HomeScreen>
    );
  }
  if (showBeta) return <BetaNoticeScreen onSkip={skipBeta} />;
  if (accountBusy) return <main className="entry-message"><p role="status">계정 전환 중…</p></main>;

  return (
    <>
      {resetConfirmOpen && (
        <FactoryResetConfirmDialog
          busy={resetting}
          onCancel={() => { if (!resetting) setResetConfirmOpen(false); }}
          onConfirm={() => { void confirmFactoryReset(); }}
        />
      )}
      <FloorOverlay floorTransition={floorTransition} skipFloorTransition={skipFloorTransition} />
      <AppChrome screen={screen} accountControls={accountControls} />
      {auth.authError && (
        <div className="error" role="alert">
          {auth.authError}
          <button type="button" className="text-button" onClick={auth.clearAuthError}>닫기</button>
        </div>
      )}
      {session.storageLoadFailed && (
        <button type="button" className="text-button" onClick={session.retryStorage}>저장 다시 불러오기</button>
      )}
      {error && (
        <div className="error" role="alert">
          {error}
          <button type="button" className="text-button" onClick={() => setError("")}>
            닫기
          </button>
        </div>
      )}
      {screen !== "hub" && saveNotice && (
        <p className="save-notice" role="status">
          {saveNotice}
        </p>
      )}
      {screen === "hub" && (
        <MainHubScreen
          identityKey={auth.user?.id ?? "guest"}
          accountControls={accountControls}
          ready={ready && !floorTransition}
          highestFloor={profileStorage.highestFloor}
          hasSave={hasSave}
          saveNotice={saveNotice}
          snapshot={profileStorage.profileSnapshot}
          notice={profileStorage.profileNotice}
          error={profileStorage.profileError}
          compendiumPieces={entries}
          developerMode={developerMode}
          canUseDeveloperMode={auth.canUseDeveloperMode}
          onCraft={profileStorage.craft}
          onDraw={profileStorage.draw}
          onPlace={profileStorage.placePiece}
          onSacrifice={profileStorage.sacrifice}
          onEnhance={profileStorage.enhance}
          onTransferRoyal={profileStorage.transferRoyal}
          onRemove={profileStorage.removePreparedPiece}
          onDeveloperSetMetaCurrency={profileStorage.developerSetMetaCurrency}
          onDeveloperAddDiscoveries={profileStorage.developerAddDiscoveries}
          onDeveloperAddLobbyPiece={profileStorage.developerAddLobbyPiece}
          onDeveloperRemoveLobbyPieces={profileStorage.developerRemoveLobbyPieces}
          onResume={session.resume}
          onStartExpedition={session.startExpedition}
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
          onRequestFactoryReset={openFactoryReset}
        />
      )}
      {screen === "compendium" && (
        <Compendium
          relics={relicEntries}
          pieces={entries}
          encounters={encounters}
          profileSnapshot={profileStorage.profileSnapshot}
          developerMode={developerMode}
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
          profileError={profileStorage.profileError}
          onRetrySettlement={session.retrySettlement}
          lastDispatch={session.lastDispatch}
          send={session.send}
          onDeveloperSetResources={session.developerSetResources}
          onRequestFactoryReset={openFactoryReset}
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
            if (settlement || expeditionSummary?.earns_meta_rewards === false) void storage.clearRun();
            setScreen("hub");
          }}
        />
      )}
      {screen !== "hub" && screen !== "compendium" && (
        <footer>
          CHESSLAYER <span>{auth.user ? "Google 계정에 자동 저장됩니다." : "게스트 모드 · 원정 진행은 이 브라우저에 저장됩니다."}</span>
        </footer>
      )}
    </>
  );
}
