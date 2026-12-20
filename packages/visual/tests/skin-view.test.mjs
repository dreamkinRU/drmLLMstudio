import test from "node:test";
import assert from "node:assert/strict";
import { fresh, applyPreset, exportConfig, importConfig } from "../runtime.mjs";
import { skinVariables } from "../skin-view.mjs";

test("both desktop skins round-trip without mutating the source", () => {
  for (const id of ["minimal", "industrial"]) {
    const input = applyPreset(fresh(), id);
    const copy = structuredClone(input);
    const style = skinVariables(input);
    assert.deepEqual(input, copy);
    assert.equal(Object.keys(style).length, 12);
    for (const [k,v] of Object.entries(input.skin.palette)) assert.equal(style["--"+k],v);
    assert.deepEqual(skinVariables(importConfig(exportConfig(input,"skin"),fresh())),style);
  }
});
test("typography and card dimensions", () => {
  const c = fresh();
  Object.assign(c.skin, {density:"spacious",motion:true,font:"mono",fontSize:18});
  c.component={ cardPadding:16, cardRadius:10 };
  const style=skinVariables(c);
  assert.equal(style["--font"],"Consolas, monospace");
  assert.equal(style["--font-size"],"18px");
  assert.equal(style["--padding"],"16px");
  assert.equal(style["--radius"],"10px");
});
