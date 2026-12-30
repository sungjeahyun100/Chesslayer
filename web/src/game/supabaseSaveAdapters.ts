import { supabase } from "../auth/supabaseClient";
import type { ProfileSaveAdapter } from "./profileSaveAdapter";
import { decodeStoredRun, encodeStoredRun, localRunSaves, type RunSaveAdapter } from "./runSaveAdapter";

function client() {
  if (!supabase) throw new Error("Supabase가 설정되지 않았습니다.");
  return supabase;
}
export function createSupabaseProfileSaves(userId: string): ProfileSaveAdapter & { userId: string } {
  return {
    userId,
    async load() {
      const { data, error } = await client().from("user_profiles")
        .select("state_json").eq("user_id", userId).maybeSingle();
      if (error) throw error;
      return data?.state_json ?? null;
    },
    async save(state) {
      const { error } = await client().from("user_profiles").upsert({
        user_id: userId, state_json: state, updated_at: new Date().toISOString(),
      }, { onConflict: "user_id" });
      if (error) throw error;
    },
  };
}
export function createSupabaseRunSaves(userId: string): RunSaveAdapter {
  return {
    async load(slot) {
      if (slot === "debugger") return localRunSaves.load(slot);
      const { data, error } = await client().from("user_runs")
        .select("state_json, developer_run").eq("user_id", userId).eq("slot", slot).maybeSingle();
      if (error) throw error;
      return data ? decodeStoredRun(data.state_json, data.developer_run) : null;
    },
    async save(slot, run) {
      if (slot === "debugger") return localRunSaves.save(slot, run);
      const { error } = await client().from("user_runs").upsert({
        user_id: userId, slot, state_json: run.preserved ? encodeStoredRun(run) : run.state,
        developer_run: run.developerRun,
        updated_at: new Date().toISOString(),
      }, { onConflict: "user_id,slot" });
      if (error) throw error;
    },
    async clear(slot) {
      if (slot === "debugger") return localRunSaves.clear(slot);
      const { error } = await client().from("user_runs").delete().eq("user_id", userId).eq("slot", slot);
      if (error) throw error;
    },
  };
}
