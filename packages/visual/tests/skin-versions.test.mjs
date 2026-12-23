import test from "node:test";
import assert from "node:assert/strict";
import { createSkinSession } from "../skin/session.mjs";
import { createBrowserStorage } from "../skin/browser-storage.mjs";
import { fresh, exportConfig } from "../runtime.mjs";

function memoryStorage() {
  const map = new Map();
  return {
    load: () => map.get("k") ?? null,
    save: raw => map.set("k", raw),
    clear: () => map.delete("k"),
    dump: () => map.get("k")
  };
}

test("saveVersion stores an audited draft snapshot and lists metadata", () => {
  const session = createSkinSession();
  session.edit(d => { d.skin.name = "Versioned"; d.skin.fontSize = 18; return d; });
  const meta = session.saveVersion("  Dark v2  ");
  assert.deepEqual(meta, [{ name: "Dark v2", skin: "Versioned" }]);
  assert.deepEqual(session.current().versions, [{ name: "Dark v2", skin: "Versioned" }]);
  // Saving a version does not activate the draft.
  assert.equal(session.current().active.skin.name, "Industrial Glass");
  assert.equal(session.current().draft.skin.name, "Versioned");
});

test("saveVersion rejects invalid names, duplicates, and unaudited drafts", () => {
  const session = createSkinSession();
  assert.throws(() => session.saveVersion(""));
  assert.throws(() => session.saveVersion("   "));
  assert.throws(() => session.saveVersion("x".repeat(81)));
  assert.throws(() => session.saveVersion(42));
  session.saveVersion("Base");
  assert.throws(() => session.saveVersion("Base"), /уже существует/);
  session.edit(d => { d.skin.palette.text = d.skin.palette.bg; return d; });
  assert.throws(() => session.saveVersion("Low contrast"), /аудит/);
  assert.deepEqual(session.current().versions.map(v => v.name), ["Base"]);
  session.edit(d => { d.skin.fontSize = 99; return d; });
  assert.throws(() => session.saveVersion("Bad schema"));
  assert.deepEqual(session.current().versions.map(v => v.name), ["Base"]);
});

test("loadVersion loads into draft only; Apply keeps the audit gate", () => {
  const session = createSkinSession();
  session.edit(d => { d.skin.name = "Stored"; d.skin.fontSize = 19; return d; });
  session.saveVersion("V1");
  session.edit(d => { d.skin.name = "Other"; d.skin.fontSize = 12; return d; });
  session.loadVersion("V1");
  assert.equal(session.current().draft.skin.name, "Stored");
  assert.equal(session.current().draft.skin.fontSize, 19);
  assert.equal(session.current().active.skin.name, "Industrial Glass");
  assert.equal(session.apply().applied, true);
  assert.equal(session.current().active.skin.name, "Stored");
  assert.throws(() => session.loadVersion("missing"), /не найдена/);
});

test("deleteVersion removes versions and reports missing names", () => {
  const session = createSkinSession();
  session.saveVersion("A");
  session.saveVersion("B");
  assert.equal(session.deleteVersion("A"), true);
  assert.deepEqual(session.current().versions.map(v => v.name), ["B"]);
  assert.equal(session.deleteVersion("A"), false);
  assert.throws(() => session.loadVersion("A"));
});

test("version history is bounded and drops the oldest entries", () => {
  const session = createSkinSession(fresh(), { versionLimit: 3 });
  for (const name of ["one", "two", "three", "four"]) session.saveVersion(name);
  assert.deepEqual(session.current().versions.map(v => v.name), ["two", "three", "four"]);
  assert.throws(() => createSkinSession(fresh(), { versionLimit: 0 }));
  assert.throws(() => createSkinSession(fresh(), { versionLimit: 1.5 }));
});

test("storage roundtrip restores active config and versions in a new session", () => {
  const storage = memoryStorage();
  const first = createSkinSession(fresh(), { storage });
  first.edit(d => { d.skin.name = "Persisted"; d.skin.fontSize = 17; return d; });
  assert.equal(first.apply().applied, true);
  first.saveVersion("Keep me");
  const second = createSkinSession(fresh(), { storage });
  assert.equal(second.current().active.skin.name, "Persisted");
  assert.equal(second.current().active.skin.fontSize, 17);
  assert.equal(second.current().draft.skin.name, "Persisted");
  assert.deepEqual(second.current().versions, [{ name: "Keep me", skin: "Persisted" }]);
  second.loadVersion("Keep me");
  assert.equal(second.current().draft.skin.fontSize, 17);
});

test("deleteVersion and restore persist through the storage port", () => {
  const storage = memoryStorage();
  const session = createSkinSession(fresh(), { storage });
  session.saveVersion("Temporary");
  session.edit(d => { d.skin.fontSize = 20; return d; });
  assert.equal(session.apply().applied, true);
  assert.equal(session.restore(), true);
  assert.equal(session.deleteVersion("Temporary"), true);
  const reloaded = createSkinSession(fresh(), { storage });
  assert.equal(reloaded.current().active.skin.fontSize, 14);
  assert.deepEqual(reloaded.current().versions, []);
});

test("corrupt, foreign, or failing-audit stored state is discarded safely", () => {
  for (const raw of [
    "{",
    "null",
    '{"format":"other","version":1}',
    '{"format":"drmskinstudio","version":2,"active":{}}',
    "x".repeat(262145),
    JSON.stringify({ format: "drmskinstudio", version: 1, active: { ...fresh(), skin: { ...fresh().skin, palette: { ...fresh().skin.palette, text: fresh().skin.palette.bg } } }, versions: [] })
  ]) {
    const storage = memoryStorage();
    storage.save(raw);
    const session = createSkinSession(fresh(), { storage });
    assert.equal(session.current().active.skin.name, "Industrial Glass");
    assert.deepEqual(session.current().versions, []);
  }
});

test("invalid stored versions are skipped while valid ones survive", () => {
  const storage = memoryStorage();
  const good = fresh(); good.skin.name = "Good";
  const bad = fresh(); bad.skin.palette.accent = "not-a-color";
  storage.save(JSON.stringify({
    format: "drmskinstudio", version: 1, active: fresh(),
    versions: [
      { name: "Good", config: good },
      { name: "Bad", config: bad },
      { name: "", config: good },
      { name: "Good", config: good },
      "nonsense"
    ]
  }));
  const session = createSkinSession(fresh(), { storage });
  assert.deepEqual(session.current().versions, [{ name: "Good", skin: "Good" }]);
});

test("storage load and save failures never break the session", () => {
  const failing = {
    load() { throw Error("denied"); },
    save() { throw Error("quota"); },
    clear() {}
  };
  const session = createSkinSession(fresh(), { storage: failing });
  session.edit(d => { d.skin.fontSize = 16; return d; });
  assert.equal(session.apply().applied, true);
  session.saveVersion("V");
  assert.equal(session.current().active.skin.fontSize, 16);
  assert.deepEqual(session.current().versions.map(v => v.name), ["V"]);
});

test("rebase persists the host config through the storage port", () => {
  const storage = memoryStorage();
  const session = createSkinSession(fresh(), { storage });
  const host = fresh(); host.skin.name = "Host pushed";
  session.rebase(host);
  const reloaded = createSkinSession(fresh(), { storage });
  assert.equal(reloaded.current().active.skin.name, "Host pushed");
});

test("browser storage adapter falls back to memory outside the browser", () => {
  assert.equal(typeof globalThis.localStorage, "undefined");
  const storage = createBrowserStorage("test-key");
  assert.equal(storage.load(), null);
  storage.save("payload");
  assert.equal(storage.load(), "payload");
  storage.clear();
  assert.equal(storage.load(), null);
});

test("browser storage adapter drives a full session persistence cycle", () => {
  const storage = createBrowserStorage("test-session-key");
  const first = createSkinSession(fresh(), { storage });
  first.edit(d => { d.skin.name = "Browser saved"; return d; });
  assert.equal(first.apply().applied, true);
  first.saveVersion("Browser version");
  const second = createSkinSession(fresh(), { storage });
  assert.equal(second.current().active.skin.name, "Browser saved");
  assert.deepEqual(second.current().versions, [{ name: "Browser version", skin: "Browser saved" }]);
  storage.clear();
  const third = createSkinSession(fresh(), { storage });
  assert.equal(third.current().active.skin.name, "Industrial Glass");
});

test("sessions without storage keep working exactly as before", () => {
  const session = createSkinSession();
  assert.deepEqual(session.current().versions, []);
  session.edit(d => ({ ...d, skin: { ...d.skin, name: "No storage" } }));
  assert.equal(session.apply().applied, true);
  session.saveVersion("Volatile");
  assert.deepEqual(session.current().versions, [{ name: "Volatile", skin: "No storage" }]);
  assert.equal(exportConfig(session.current().active, "skin").includes("No storage"), true);
});
