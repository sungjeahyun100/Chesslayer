import { useEffect, useState } from "react";
import type { AuthSession } from "../auth/useAuthSession";
import { PieceImage } from "../PieceImage";

const betaNoticeKey = "chesslayer.beta-notice.v1";

export function shouldShowBetaNotice(status: AuthSession["status"]) {
  // Only a login started here should show the notice on return from OAuth.
  // A previously authenticated session goes straight to the hub.
  try {
    const notice = sessionStorage.getItem(betaNoticeKey);
    return status === "guest" ? notice !== "seen" : notice === "pending";
  } catch {
    return status === "guest";
  }
}

function rememberNotice(state: "pending" | "seen") {
  try {
    sessionStorage.setItem(betaNoticeKey, state);
  } catch {
    // A blocked session store must not prevent entry.
  }
}

export function LoginActions({ auth, onGuest }: { auth: AuthSession; onGuest: () => void }) {
  const [signingIn, setSigningIn] = useState(false);

  function enterAsGuest() {
    auth.clearAuthError();
    onGuest();
  }

  async function enterWithGoogle() {
    setSigningIn(true);
    if (await auth.signInWithGoogle()) {
      if (shouldShowBetaNotice("guest")) rememberNotice("pending");
    } else {
      setSigningIn(false);
    }
  }

  return (
    <>
      {auth.isConfigured && (
        <button
          type="button"
          className="primary login-action-btn"
          disabled={signingIn}
          onClick={enterWithGoogle}
        >
          <span>{signingIn ? "Google 로그인 중…" : "Google 로그인"}</span>
          <span aria-hidden="true">↗</span>
        </button>
      )}
      <button
        type="button"
        className={auth.isConfigured ? "login-action-btn" : "primary login-action-btn"}
        disabled={signingIn}
        onClick={enterAsGuest}
      >
        <span>게스트 로그인</span>
        <span aria-hidden="true">→</span>
      </button>
    </>
  );
}

export function BetaNoticeScreen({ onSkip }: { onSkip: () => void }) {
  useEffect(() => {
    rememberNotice("seen");
    const timer = window.setTimeout(onSkip, 1800);
    return () => window.clearTimeout(timer);
  }, [onSkip]);

  return (
    <main className="entry-message" aria-label="베타 안내">
      <div className="entry-briefing-card">
        <PieceImage pieceKey="knight" owner={1} />
        <h1>베타 버전 안내</h1>
        <p>테스트 기간에는 게임 규칙과 밸런스가 바뀔 수 있습니다.</p>
      </div>
      <button type="button" aria-label="안내 건너뛰기" onClick={onSkip} autoFocus>
        건너뛰기 →
      </button>
    </main>
  );
}
