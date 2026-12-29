import test from "node:test";
import assert from "node:assert/strict";
import { createSkinSession } from "../session.mjs";
import { freshLayout, moveBlock, toggleLock, exportLayout } from "../layout.mjs";
import { fresh } from "../../runtime.mjs";

function memoryStorage(initial = null) {
  let raw = initial;
  return {
    load: () => raw,
    save: value => { raw = value; },
    clear: () => { raw = null; },
    dump: () => raw
  };
}

test("layout draft is isolated from the active layout until apply", () => {
  const session = createSkinSession(fresh());
  const before = session.current().layout;
  session.editLayout(l => moveBlock(l, "hardware", 0, 1));
  assert.notDeepEqual(session.current().layoutDraft.blocks.hardware, before.blocks.hardware);
  assert.deepEqual(session.current().layout.blocks.hardware, before.blocks.hardware);
  const applied = session.apply();
  assert.equal(applied.applied, true);
  assert.deepEqual(session.current().layout.blocks.hardware, session.current().layoutDraft.blocks.hardware);
});

test("layout undo/redo steps through individual edits", () => {
  const session = createSkinSession(fresh());
  const start = session.current().layoutDraft.blocks.plugins;
  session.editLayout(l => moveBlock(l, "plugins", 0, 1));
  session.editLayout(l => moveBlock(l, "plugins", 0, 1));
  assert.equal(session.current().canUndoLayout, true);
  assert.equal(session.current().layoutDraft.blocks.plugins.y, start.y + 2);
  session.undoLayout();
  assert.equal(session.current().layoutDraft.blocks.plugins.y, start.y + 1);
  session.undoLayout();
  assert.equal(session.current().layoutDraft.blocks.plugins.y, start.y);
  assert.equal(session.current().canUndoLayout, false);
  session.redoLayout();
  assert.equal(session.current().layoutDraft.blocks.plugins.y, start.y + 1);
  assert.equal(session.current().canRedoLayout, true);
});

test("invalid or locked layout edits throw and leave the draft untouched", () => {
  const session = createSkinSession(fresh());
  const before = session.current().layoutDraft;
  session.editLayout(l => toggleLock(l));
  assert.throws(() => session.editLayout(l => moveBlock(l, "console", 1, 0)), /заблокирована/);
  assert.deepEqual(session.current().layoutDraft.blocks, before.blocks);
  assert.equal(session.current().layoutDraft.locked, true);
  session.editLayout(l => toggleLock(l));
  assert.throws(() => session.editLayout(() => null), /Некорректная раскладка/);
});

test("cancel discards layout draft edits; apply persists layout through storage", () => {
  const storage = memoryStorage();
  const session = createSkinSession(fresh(), { storage });
  session.editLayout(l => moveBlock(l, "status", 0, 1));
  session.cancel();
  assert.deepEqual(session.current().layoutDraft, freshLayout());
  session.editLayout(l => moveBlock(l, "status", 0, 1));
  session.apply();
  const stored = JSON.parse(storage.dump());
  assert.equal(stored.layout.blocks.status.y, 7);
  const reloaded = createSkinSession(fresh(), { storage });
  assert.equal(reloaded.current().layout.blocks.status.y, 7);
});

test("stored payloads without a layout field stay readable (backward compatibility)", () => {
  const legacy = memoryStorage(JSON.stringify({
    format: "drmskinstudio", version: 1, active: fresh(), versions: []
  }));
  const session = createSkinSession(fresh(), { storage: legacy });
  assert.deepEqual(session.current().layout, freshLayout());
  const corrupt = memoryStorage(JSON.stringify({
    format: "drmskinstudio", version: 1, active: fresh(), versions: [], layout: { version: 1 }
  }));
  const session2 = createSkinSession(fresh(), { storage: corrupt });
  assert.deepEqual(session2.current().layout, freshLayout());
});

test("restore brings back the previous layout together with the skin", () => {
  const session = createSkinSession(fresh());
  const layoutBefore = session.current().layout;
  session.editLayout(l => moveBlock(l, "plugins", 0, 1));
  session.apply();
  assert.equal(session.current().canRestore, true);
  assert.equal(session.restore(), true);
  assert.deepEqual(session.current().layout, layoutBefore);
});

test("layout draft export/import round-trips through the session", () => {
  const session = createSkinSession(fresh());
  session.editLayout(l => moveBlock(l, "hardware", 0, 2));
  const raw = session.exportLayoutDraft();
  const other = createSkinSession(fresh());
  other.importLayoutDraft(raw);
  assert.deepEqual(other.current().layoutDraft, session.current().layoutDraft);
  assert.throws(() => other.importLayoutDraft(exportLayout(freshLayout()).replace("drmlayout", "drmskin")), /Несовместимый формат/);
});
