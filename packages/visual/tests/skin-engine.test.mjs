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
