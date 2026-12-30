import { supabase } from "./supabaseClient";
import { localProfileSaves, type ProfileSaveAdapter } from "../game/profileSaveAdapter";
import { encodeStoredRun, localRunSaves, type RunSaveAdapter } from "../game/runSaveAdapter";

// A successful import leaves the guest originals intact.
export async function migrateGuestSavesIfRemoteEmpty(
  remoteProfile: ProfileSaveAdapter & { userId: string }, remoteRuns: RunSaveAdapter, canUseDeveloperMode: boolean,
): Promise<boolean> {
  if (!supabase) return false;
  const marker = `chesslayer.guest-import.v1:${remoteProfile.userId}`;
  try { if (localStorage.getItem(marker) === "true") return false; } catch { /* Local storage may be unavailable. */ }
  const [existingProfile, existingRun] = await Promise.all([remoteProfile.load(), remoteRuns.load("campaign")]);
  if (existingProfile !== null || existingRun !== null) return false;
  const guest = await Promise.all([localProfileSaves.load(), localRunSaves.load("campaign")]).catch(() => null);
  if (!guest) return false;
  const [profile, run] = guest;
  if (profile === null && run === null) return false;
  // Preserve old local developer saves without importing them into ordinary accounts.
  if (!canUseDeveloperMode && (run?.developerRun || (profile && isDeveloperFormation(profile)))) return false;
  const { data, error } = await supabase.rpc("migrate_guest_saves", {
    expected_user_id: remoteProfile.userId, guest_profile: profile,
    guest_run: run?.preserved && (canUseDeveloperMode || !run.preserved.developerRun)
      ? encodeStoredRun(run) : run?.state ?? null,
    guest_developer_run: run?.developerRun ?? false,
  });
  if (error) throw error;
  if (data === true) {
    try { localStorage.setItem(marker, "true"); } catch { /* Remote import already committed. */ }
  }
  return data === true;
}

function isDeveloperFormation(profile: string): boolean {
  try { return JSON.parse(profile)?.starting_position?.developer_modified === true; }
  catch { return false; }
}
