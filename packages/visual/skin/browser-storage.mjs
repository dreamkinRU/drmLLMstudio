// Browser host adapter for the skin session storage port (localStorage with
// an in-memory fallback). Not imported by the session itself; browser entries
// such as the standalone skin editor opt in explicitly. No network, no Tauri.
export function createBrowserStorage(key = "drm.skin-studio.v1") {
  const memory = new Map();
  let backend = null;
  try {
    if (typeof globalThis.localStorage !== "undefined" && globalThis.localStorage) {
      const probe = "__drm_skin_probe__";
      globalThis.localStorage.setItem(probe, "1");
      globalThis.localStorage.removeItem(probe);
      backend = globalThis.localStorage;
    }
  } catch {
    backend = null;
  }
  return {
    load() {
      if (backend) {
        try {
          const value = backend.getItem(key);
          if (value !== null) return value;
        } catch {
          backend = null;
        }
      }
      return memory.get(key) ?? null;
    },
    save(raw) {
      memory.set(key, raw);
      if (backend) {
        try {
          backend.setItem(key, raw);
        } catch {
          backend = null;
        }
      }
    },
    clear() {
      memory.delete(key);
      if (backend) {
        try { backend.removeItem(key); } catch { backend = null; }
      }
    }
  };
}
