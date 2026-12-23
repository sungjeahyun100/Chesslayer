import type { AuthSession } from "./useAuthSession";

export function AccountControls({ auth, busy, onSwitch }: {
  auth: AuthSession; busy: boolean; onSwitch: () => void;
}) {
  if (!auth.isConfigured) return null;
  if (auth.status === "loading") return <span role="status">계정 확인 중…</span>;
  return (
    <div className="account-controls">
      {auth.user && <span className="account-email" title={auth.user.email}>{auth.user.email ?? "Google 계정"}</span>}
      <button type="button" className="text-button" disabled={busy} onClick={onSwitch}>
        {busy ? "처리 중…" : auth.user ? "로그아웃" : "Google 로그인"}
      </button>
    </div>
  );
}
