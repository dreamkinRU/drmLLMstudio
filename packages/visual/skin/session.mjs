// Transactional drmSkin draft state. No React, native host, DOM, or network.
// A valid draft does not become active until it passes the full audit.
import { fresh, validateConfig, auditConfig, importConfig, exportConfig } from "../runtime.mjs";

export function createSkinSession(initial = fresh()) {
  let active = validateConfig(initial);
  let draft = validateConfig(active);
  let previous = null;
  let discarded = false;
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
    apply() {
      let candidate, findings;
      try {
        candidate = validateConfig(draft);
        findings = auditConfig(candidate);
      } catch (error) {
        return { applied: false, findings: [{ id: "SKIN-SCHEMA", severity: "CRITICAL", message: error instanceof Error ? error.message : "Invalid skin" }] };
      }
      if (findings.some(x => x.severity === "CRITICAL" || x.severity === "ERROR")) {
        return { applied: false, findings };
      }
      previous = clone(active);
      active = candidate;
      draft = clone(active);
      return { applied: true, findings };
    },
    restore() {
      if (previous === null) return false;
      const old = active;
      active = validateConfig(previous);
      previous = old;
      draft = clone(active);
      return true;
    }
  };
}
