import { useCallback, useEffect, useState } from "react";
import type { User } from "@supabase/supabase-js";
import { supabase } from "./supabaseClient";

export function useAuthSession() {
  const isConfigured = supabase !== null;
  const [status, setStatus] = useState<"loading" | "guest" | "authenticated">(isConfigured ? "loading" : "guest");
  const [user, setUser] = useState<User | null>(null);
  const [authError, setAuthError] = useState("");
  const clearAuthError = useCallback(() => setAuthError(""), []);

  useEffect(() => {
    if (!supabase) return;
    let mounted = true;
    let receivedEvent = false;
    const applyUser = (next: User | null) => {
      if (!mounted) return;
      setUser(next);
      setStatus(next ? "authenticated" : "guest");
    };
    const { data: { subscription } } = supabase.auth.onAuthStateChange((_event, session) => {
      receivedEvent = true;
      applyUser(session?.user ?? null);
    });
    void supabase.auth.getSession().then(({ data, error }) => {
      if (!mounted || receivedEvent) return;
      if (error) setAuthError(error.message);
      applyUser(data.session?.user ?? null);
    }).catch((cause) => {
      if (!mounted || receivedEvent) return;
      setAuthError(String(cause));
      applyUser(null);
    });
    return () => { mounted = false; subscription.unsubscribe(); };
  }, []);

  const signInWithGoogle = useCallback(async () => {
    if (!supabase) return false;
    setAuthError("");
    try {
      const { error } = await supabase.auth.signInWithOAuth({
        provider: "google", options: { redirectTo: new URL("./", window.location.href).toString() },
      });
      if (error) throw error;
      return true;
    } catch (cause) { setAuthError(String(cause)); return false; }
  }, []);
  const signOut = useCallback(async () => {
    if (!supabase) return false;
    setAuthError("");
    try {
      const { error } = await supabase.auth.signOut({ scope: "local" });
      if (error) throw error;
      return true;
    } catch (cause) { setAuthError(String(cause)); return false; }
  }, []);
  return { isConfigured, status, user, authError, signInWithGoogle, signOut, clearAuthError };
}
export type AuthSession = ReturnType<typeof useAuthSession>;
