// Transactional drmSkin draft state. No React, native host, DOM, or network.
// A valid draft does not become active until it passes the full audit.
import { fresh, validateConfig, auditConfig, importConfig, exportConfig } from "../runtime.mjs";

// Only replay Studio edits over the latest host draft. Lists are atomic.
function mergeEdits(base, edited, host) {
  if (Array.isArray(base) && Array.isArray(edited)) {
    return JSON.stringify(base) === JSON.stringify(edited) ? host : edited;
  }
  if (base && edited && host && typeof base === "object" &&
      typeof edited === "object" && typeof host === "object") {
    return Object.fromEntries(Object.keys(edited).map(key =>
      [key, mergeEdits(base[key], edited[key], host[key])]));
  }
  return Object.is(base, edited) ? host : edited;
}

export function createSkinSession(initial = fresh()) {
  let active = validateConfig(initial);
  let draft = validateConfig(active);
  let previous = null;
  const clone = value => structuredClone(value);
  return {
    current() { return { active: clone(active), draft: clone(draft), canRestore: previous !== null }; },
    edit(transform) {
      if (typeof transform !== "function") throw Error("Skin edit must be a function");
      const next = transform(clone(draft));
      if (!next || typeof next !== "object") throw Error("Invalid skin draft");
      // Draft editing is intentionally allowed to be incomplete until Apply.
      draft = clone(next);
      return clone(draft);
    },
    preview() { return clone(draft); },
    cancel() { draft = clone(active); return clone(draft); },
    resetDraft() { draft = fresh(); return clone(draft); },
    importDraft(raw) { draft = importConfig(raw, draft); return clone(draft); },
    exportDraft(kind = "skin") { return exportConfig(draft, kind); },
    apply(host = active) {
      let candidate, findings;
      try {
        candidate = validateConfig(mergeEdits(active, validateConfig(draft), host));
        findings = auditConfig(candidate);
      } catch (error) {
        return { applied: false, findings: [{ id: "SKIN-SCHEMA", severity: "CRITICAL", message: error instanceof Error ? error.message : "Invalid skin" }] };
      }
      if (findings.some(x => x.severity === "CRITICAL" || x.severity === "ERROR")) {
        return { applied: false, findings };
      }
      previous = clone(host);
      active = candidate;
      draft = clone(active);
      return { applied: true, findings };
    },
    restore(host = active) {
      if (previous === null) return false;
      let restored;
      try {
        restored = validateConfig(mergeEdits(active, previous, host));
        if (auditConfig(restored).some(x => x.severity === "CRITICAL" || x.severity === "ERROR")) return false;
      } catch { return false; }
      previous = clone(host);
      active = restored;
      draft = clone(active);
      return true;
    },
    rebase(host) {
      const validated = validateConfig(host);
      draft = validateConfig(mergeEdits(active, draft, validated));
      // A host update must not discard the rollback from the most recent
      // Studio Apply. Restore merges that snapshot over the current host,
      // leaving unrelated settings (such as behavior.interval) untouched.
      // Clear only when the host has replaced the applied skin itself.
      if (previous !== null && JSON.stringify(active.skin) !== JSON.stringify(validated.skin)) {
        previous = null;
      }
      active = validated;
      return clone(draft);
    }
  };
}
