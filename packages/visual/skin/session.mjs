// Transactional drmSkin draft state. No React, native host, DOM, or network.
// A valid draft does not become active until it passes the full audit.
import { fresh, validateConfig, auditConfig, importConfig, exportConfig } from "../runtime.mjs";
import { createHistory } from "../foundation.mjs";
import { freshLayout, validateLayout, exportLayout, importLayout, HISTORY_LIMIT } from "./layout.mjs";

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

const STORAGE_FORMAT = "drmskinstudio";
const STORAGE_VERSION = 1;
const STORAGE_MAX_BYTES = 262144;
const DEFAULT_VERSION_LIMIT = 12;
const MAX_VERSION_LIMIT = 50;

function validVersionName(name) {
  return typeof name === "string" && name.trim().length > 0 && name.trim().length <= 80;
}

function blockingFindings(config) {
  return auditConfig(config).filter(x => x.severity === "CRITICAL" || x.severity === "ERROR");
}

// Stored state is untrusted input: any schema or audit failure discards it
// wholesale and the session starts from the host-provided initial config.
function parseStored(raw, versionLimit) {
  if (typeof raw !== "string" || raw.length === 0 || raw.length > STORAGE_MAX_BYTES) return null;
  let payload;
  try { payload = JSON.parse(raw); } catch { return null; }
  if (!payload || payload.format !== STORAGE_FORMAT || payload.version !== STORAGE_VERSION) return null;
  let storedActive;
  try {
    storedActive = validateConfig(payload.active);
  } catch { return null; }
  if (blockingFindings(storedActive).length > 0) return null;
  const versions = [];
  if (Array.isArray(payload.versions)) {
    for (const entry of payload.versions) {
      if (versions.length >= versionLimit) break;
      if (!entry || !validVersionName(entry.name)) continue;
      if (versions.some(v => v.name === entry.name.trim())) continue;
      try {
        const config = validateConfig(entry.config);
        if (blockingFindings(config).length > 0) continue;
        versions.push({ name: entry.name.trim(), config });
      } catch { /* skip invalid stored version */ }
    }
  }
  // Layout is an auxiliary companion: a stored layout that fails validation
  // falls back to the default instead of discarding the whole saved state.
  let layout = null;
  if (payload.layout !== undefined) {
    try { layout = validateLayout(payload.layout); } catch { layout = null; }
  }
  return { active: storedActive, versions, layout };
}

export function createSkinSession(initial = fresh(), options = {}) {
  const storage = options && typeof options === "object" && options.storage &&
    typeof options.storage.load === "function" && typeof options.storage.save === "function"
    ? options.storage : null;
  const versionLimit = options && typeof options === "object" && options.versionLimit !== undefined
    ? options.versionLimit : DEFAULT_VERSION_LIMIT;
  if (!Number.isInteger(versionLimit) || versionLimit < 1 || versionLimit > MAX_VERSION_LIMIT) {
    throw Error("Invalid version limit");
  }
  let active = validateConfig(initial);
  let draft = validateConfig(active);
  let previous = null;
  let versions = [];
  const clone = value => structuredClone(value);
  let activeLayout = validateLayout(options && typeof options === "object" && options.layout !== undefined
    ? options.layout : freshLayout());
  let draftLayout = clone(activeLayout);
  let previousLayout = null;
  let layoutHistory = createHistory(draftLayout, HISTORY_LIMIT);

  if (storage) {
    let raw = null;
    try { raw = storage.load(); } catch { raw = null; }
    const stored = parseStored(raw, versionLimit);
    if (stored) {
      active = stored.active;
      draft = clone(active);
      versions = stored.versions;
      if (stored.layout) {
        activeLayout = stored.layout;
        draftLayout = clone(activeLayout);
        layoutHistory = createHistory(draftLayout, HISTORY_LIMIT);
      }
    }
  }

  function persist() {
    if (!storage) return;
    try {
      const raw = JSON.stringify({
        format: STORAGE_FORMAT, version: STORAGE_VERSION, active, versions, layout: activeLayout
      });
      if (raw.length <= STORAGE_MAX_BYTES) storage.save(raw);
    } catch { /* persistence is best-effort; the session keeps working */ }
  }

  function versionMeta() {
    return versions.map(v => ({ name: v.name, skin: v.config.skin.name }));
  }

  return {
    current() {
      return {
        active: clone(active), draft: clone(draft), canRestore: previous !== null, versions: versionMeta(),
        layout: clone(activeLayout), layoutDraft: clone(draftLayout),
        canUndoLayout: layoutHistory.canUndo(), canRedoLayout: layoutHistory.canRedo()
      };
    },
    edit(transform) {
      if (typeof transform !== "function") throw Error("Skin edit must be a function");
      const next = transform(clone(draft));
      if (!next || typeof next !== "object") throw Error("Invalid skin draft");
      // Draft editing is intentionally allowed to be incomplete until Apply.
      draft = clone(next);
      return clone(draft);
    },
    preview() { return clone(draft); },
    cancel() {
      draft = clone(active);
      draftLayout = clone(activeLayout);
      layoutHistory = createHistory(draftLayout, HISTORY_LIMIT);
      return clone(draft);
    },
    resetDraft() { draft = fresh(); return clone(draft); },
    importDraft(raw) { draft = importConfig(raw, draft); return clone(draft); },
    exportDraft(kind = "skin") { return exportConfig(draft, kind); },
    editLayout(transform) {
      if (typeof transform !== "function") throw Error("Layout edit must be a function");
      const next = validateLayout(transform(clone(draftLayout)));
      draftLayout = layoutHistory.commit(next);
      return clone(draftLayout);
    },
    undoLayout() {
      if (!layoutHistory.canUndo()) return clone(draftLayout);
      draftLayout = layoutHistory.undo();
      return clone(draftLayout);
    },
    redoLayout() {
      if (!layoutHistory.canRedo()) return clone(draftLayout);
      draftLayout = layoutHistory.redo();
      return clone(draftLayout);
    },
    exportLayoutDraft() { return exportLayout(draftLayout); },
    importLayoutDraft(raw) { draftLayout = layoutHistory.commit(importLayout(raw)); return clone(draftLayout); },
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
      previousLayout = clone(activeLayout);
      active = candidate;
      draft = clone(active);
      activeLayout = clone(draftLayout);
      layoutHistory = createHistory(activeLayout, HISTORY_LIMIT);
      persist();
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
      if (previousLayout !== null) {
        const restoredLayout = previousLayout;
        previousLayout = clone(activeLayout);
        activeLayout = restoredLayout;
        draftLayout = clone(activeLayout);
        layoutHistory = createHistory(activeLayout, HISTORY_LIMIT);
      }
      persist();
      return true;
    },
    rebase(host) {
      const validated = validateConfig(host);
      draft = validateConfig(mergeEdits(active, draft, validated));
      // Carry unrelated host changes into the rollback baseline, while
      // retaining the pre-Apply values of fields changed by Studio.
      // An external skin replacement invalidates the old rollback.
      if (previous !== null) {
        previous = JSON.stringify(active.skin) === JSON.stringify(validated.skin)
          ? validateConfig(mergeEdits(active, previous, validated))
          : null;
      }
      active = validated;
      persist();
      return clone(draft);
    },
    saveVersion(name) {
      if (!validVersionName(name)) throw Error("Название версии: 1–80 символов");
      const trimmed = name.trim();
      if (versions.some(v => v.name === trimmed)) throw Error("Версия с таким названием уже существует");
      const candidate = validateConfig(draft);
      const blocked = blockingFindings(candidate);
      if (blocked.length > 0) {
        throw Error("Версия не прошла аудит: " + blocked.map(x => x.message).join("; "));
      }
      versions.push({ name: trimmed, config: clone(candidate) });
      while (versions.length > versionLimit) versions.shift();
      persist();
      return versionMeta();
    },
    loadVersion(name) {
      const entry = versions.find(v => v.name === name);
      if (!entry) throw Error("Версия не найдена");
      // Stored configs were validated at save; revalidate in case the
      // storage backend was modified externally.
      const candidate = validateConfig(entry.config);
      const blocked = blockingFindings(candidate);
      if (blocked.length > 0) {
        throw Error("Версия не прошла аудит: " + blocked.map(x => x.message).join("; "));
      }
      // A version loads into the draft only; Apply keeps the audit gate.
      draft = clone(candidate);
      return clone(draft);
    },
    deleteVersion(name) {
      const index = versions.findIndex(v => v.name === name);
      if (index < 0) return false;
      versions.splice(index, 1);
      persist();
      return true;
    }
  };
}
