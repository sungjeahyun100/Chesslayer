export interface ProfileSaveAdapter {
  load(): Promise<string | null>;
  save(state: string): Promise<void>;
}

export const PROFILE_STORAGE_KEY = "chesslayer.profile.v1";

export const localProfileSaves: ProfileSaveAdapter = {
  async load() {
    return localStorage.getItem(PROFILE_STORAGE_KEY);
  },
  async save(state) {
    localStorage.setItem(PROFILE_STORAGE_KEY, state);
  },
};
