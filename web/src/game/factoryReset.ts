const CHESSLAYER_STORAGE_PREFIX = "chesslayer.";

function removePrefixedKeys(storage: Storage) {
  try {
    const keys: string[] = [];
    for (let i = 0; i < storage.length; i++) {
      const key = storage.key(i);
      if (key && key.startsWith(CHESSLAYER_STORAGE_PREFIX)) {
        keys.push(key);
      }
    }
    for (const key of keys) {
      storage.removeItem(key);
    }
  } catch {
    // Storage may be unavailable in restricted contexts.
  }
}

export function clearChesslayerBrowserStorage() {
  removePrefixedKeys(localStorage);
  removePrefixedKeys(sessionStorage);
}
