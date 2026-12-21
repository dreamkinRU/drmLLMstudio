import test from "node:test";
import assert from "node:assert/strict";
import { presetSkin, validateSkin } from "../skin/engine.mjs";
import { fresh, applyPreset, importConfig, exportConfig } from "../runtime.mjs";

test("isolated palettes preserve typography and round-trip through desktop v1", () => {
  const config = fresh();
  config.skin.fontSize = 19;
  const before = structuredClone(config);
  for (const id of ["minimal", "industrial"]) {
    const skin = presetSkin(config.skin, id);
    assert.equal(skin.fontSize, 19);
    const next = applyPreset(config, id);
    assert.deepEqual(next.skin, skin);
    assert.deepEqual(importConfig(exportConfig(next,"skin"), config), next);
    skin.palette.bg = "#010203";
    assert.notEqual(presetSkin(config.skin,id).palette.bg, skin.palette.bg);
  }
  assert.deepEqual(config,before);
});

test("unknown presets, executable styling and malformed colors are rejected", () => {
  const {skin} = fresh();
  assert.throws(() => presetSkin(skin, "constructor"));
  assert.throws(() => validateSkin({...skin, css:"body{}"}));
  assert.throws(() => validateSkin({...skin, palette:{...skin.palette, bg:"red"}}));
});

import { createSkinSession } from "../skin/session.mjs";

test("repeated apply and restore preserve non-skin state and isolate snapshots", () => {
  const initial = fresh();
  initial.behavior.interval = 60;
  const session = createSkinSession(initial);
  for (let i = 0; i < 30; i++) {
    const before = session.current().active;
    session.edit(c => ({...c, skin:{...c.skin,fontSize: i % 2 ? 18 : 19}}));
    assert.deepEqual(session.current().active, before);
    assert.equal(session.apply().applied, true);
    assert.deepEqual(session.current().active.behavior, initial.behavior);
    assert.deepEqual(session.current().active.workspace, initial.workspace);
    const snapshot = session.current();
    snapshot.active.skin.fontSize = 99;
    assert.notEqual(session.current().active.skin.fontSize, 99);
    assert.equal(session.restore(), true);
    assert.deepEqual(session.current().active, before);
  }
});

test("invalid imports and failed apply preserve active and rollback state", () => {
  const session = createSkinSession();
  session.edit(c => ({...c,skin:{...c.skin,fontSize:18}}));
  assert.equal(session.apply().applied,true);
  const before = session.current();
  for (const raw of ["{", "x".repeat(65537), '{"format":"drmskin","version":2}']) {
    assert.throws(() => session.importDraft(raw));
    assert.deepEqual(session.current(),before);
  }
  session.edit(c => ({...c,skin:{...c.skin,palette:{...c.skin.palette,accent:"invalid"}}}));
  assert.equal(session.apply().applied,false);
  assert.deepEqual(session.current().active,before.active);
  session.cancel();
  assert.deepEqual(session.current(),before);
  assert.equal(session.restore(),true);
  assert.deepEqual(session.current().active,fresh());
});
