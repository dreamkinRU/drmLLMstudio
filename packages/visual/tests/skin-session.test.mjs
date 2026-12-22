import test from "node:test";
import assert from "node:assert/strict";
import { createSkinSession } from "../skin/session.mjs";
import { fresh, exportConfig } from "../runtime.mjs";

test("draft preview does not mutate live skin until explicit apply", () => {
  const session = createSkinSession();
  session.edit(d => { d.skin.name = "Preview Only"; return d; });
  assert.equal(session.preview().skin.name, "Preview Only");
  assert.equal(session.current().active.skin.name, "Industrial Glass");
  session.cancel();
  assert.equal(session.preview().skin.name, "Industrial Glass");
  assert.equal(session.current().canRestore, false);
});

test("apply and restore are transactional, without modifying caller data", () => {
  const source = fresh(), session = createSkinSession(source);
  session.edit(d => { d.skin.fontSize = 17; return d; });
  const applied = session.apply();
  assert.equal(applied.applied, true);
  assert.equal(session.current().active.skin.fontSize, 17);
  assert.equal(source.skin.fontSize, 14);
  assert.equal(session.restore(), true);
  assert.equal(session.current().active.skin.fontSize, 14);
  assert.equal(session.current().draft.skin.fontSize, 14);
});

test("invalid skin and critical contrast never replace last known good", () => {
  const session = createSkinSession();
  session.edit(d => { d.skin.palette.text = d.skin.palette.bg; return d; });
  const report = session.apply();
  assert.equal(report.applied, false);
  assert.equal(report.findings.some(f => f.severity === "CRITICAL"), true);
  assert.notEqual(session.current().active.skin.palette.text, session.current().active.skin.palette.bg);
  session.edit(d => { d.skin.palette.bg = "url(https://invalid)"; return d; });
  const invalid = session.apply();
  assert.equal(invalid.applied, false);
  assert.equal(invalid.findings.some(f => f.id === "SKIN-SCHEMA" && f.severity === "CRITICAL"), true);
  assert.equal(session.current().active.skin.palette.bg, fresh().skin.palette.bg);
});

test("declarative .drmskin import preserves unrelated workspace", () => {
  const current = fresh(); current.workspace.profile = "diagnostics";
  const session = createSkinSession(current);
  const imported = fresh(); imported.skin.name = "Transferred";
  session.importDraft(exportConfig(imported,"skin"));
  assert.equal(session.preview().skin.name, "Transferred");
  assert.equal(session.preview().workspace.profile, "diagnostics");
  assert.equal(session.current().active.skin.name, current.skin.name);
  assert.equal(session.apply().applied, true);
  assert.equal(session.current().active.skin.name, "Transferred");
});

test("unknown versions and executable payloads do not change draft", () => {
  const session = createSkinSession();
  assert.throws(() => session.importDraft(JSON.stringify({format:"drmskin",version:2,skin:{}})));
  assert.throws(() => session.importDraft(JSON.stringify({format:"drmskin",version:1,skin:"<script>alert(1)</script>"})));
  assert.deepEqual(session.preview(), fresh());
});

test("Studio applies only edited fields over current Desktop settings", () => {
  const parent = fresh();
  const session = createSkinSession(parent);
  parent.behavior.interval = 60;
  parent.skin.fontSize = 17;
  session.edit(d => { d.skin.name = "Custom"; return d; });
  assert.equal(session.apply(parent).applied, true);
  const applied = session.current().active;
  assert.equal(applied.behavior.interval, 60);
  assert.equal(applied.skin.fontSize, 17);
  assert.equal(applied.skin.name, "Custom");
  applied.behavior.interval = 90;
  assert.equal(session.restore(applied), true);
  assert.equal(session.current().active.behavior.interval, 90);
  assert.equal(session.current().active.skin.name, parent.skin.name);
});
