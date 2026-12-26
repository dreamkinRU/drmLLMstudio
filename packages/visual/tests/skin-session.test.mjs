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

test("custom ERROR findings and invalid Custom Rule schemas never replace last known good", () => {
  const session = createSkinSession();
  session.edit(d => {
    d.skin.palette.bg = "#000000";
    d.skin.palette.text = "#777777";
    d.rules.custom = [{
      version: 1, id: "CUSTOM-TEST", enabled: true, severity: "ERROR",
      condition: { type: "contrast", foreground: "text", background: "bg", minContrast: 6 },
      message: "Контраст ниже пользовательского порога", fix: "Настроить цвета",
    }];
    return d;
  });
  const blocked = session.apply();
  assert.equal(blocked.applied, false);
  assert.equal(blocked.findings.some(f => f.id === "CUSTOM-TEST" && f.severity === "ERROR"), true);
  assert.equal(session.current().active.skin.palette.bg, fresh().skin.palette.bg);
  session.edit(d => {
    d.rules.custom = [{ version: 1, id: "CORE-CONTRAST" }];
    return d;
  });
  const invalid = session.apply();
  assert.equal(invalid.applied, false);
  assert.equal(invalid.findings.some(f => f.id === "SKIN-SCHEMA" && f.severity === "CRITICAL"), true);
  assert.deepEqual(session.current().active.rules.custom, []);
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

test("rebase preserves in-progress draft edits over new host baseline", () => {
  const session = createSkinSession(fresh());
  session.edit(d => { d.skin.fontSize = 18; return d; });
  session.edit(d => { d.skin.palette.accent = "#ff6600"; return d; });

  const hostUpdate = fresh();
  hostUpdate.behavior.interval = 60;
  hostUpdate.skin.fontSize = 16;
  hostUpdate.workspace.profile = "diagnostics";

  session.rebase(hostUpdate);
  const after = session.current();
  assert.equal(after.draft.behavior.interval, 60);
  assert.equal(after.draft.workspace.profile, "diagnostics");
  assert.equal(after.draft.skin.fontSize, 18);
  assert.equal(after.draft.skin.palette.accent, "#ff6600");
  assert.equal(after.active.behavior.interval, 60);
  assert.equal(after.canRestore, false);
});

test("rebase then apply merges correctly with latest host", () => {
  const session = createSkinSession(fresh());
  session.edit(d => { d.skin.name = "MyTheme"; return d; });

  const hostV2 = fresh();
  hostV2.behavior.interval = 120;
  session.rebase(hostV2);

  session.edit(d => { d.skin.density = "spacious"; return d; });

  const hostV3 = fresh();
  hostV3.behavior.interval = 90;
  hostV3.component.cardPadding = 20;

  const report = session.apply(hostV3);
  assert.equal(report.applied, true);
  const result = session.current().active;
  assert.equal(result.behavior.interval, 90);
  assert.equal(result.component.cardPadding, 20);
  assert.equal(result.skin.name, "MyTheme");
  assert.equal(result.skin.density, "spacious");
});

test("rebase clears stale restore point", () => {
  const session = createSkinSession(fresh());
  session.edit(d => { d.skin.fontSize = 20; return d; });
  session.apply();
  assert.equal(session.current().canRestore, true);

  session.rebase(fresh());
  assert.equal(session.current().canRestore, false);
  assert.equal(session.restore(), false);
});

test("rebase preserves Studio rollback after an unrelated Desktop setting update", () => {
  const initial = fresh();
  const session = createSkinSession(initial);
  session.edit(d => { d.skin.name = "Custom"; return d; });
  assert.equal(session.apply().applied, true);
  assert.equal(session.current().canRestore, true);

  const hostUpdate = session.current().active;
  hostUpdate.behavior.interval = 90;
  session.rebase(hostUpdate);
  assert.equal(session.current().canRestore, true);
  assert.equal(session.restore(hostUpdate), true);
  assert.equal(session.current().active.skin.name, initial.skin.name);
  assert.equal(session.current().active.behavior.interval, 90);
});

test("rebase clears rollback if the host replaces the applied skin", () => {
  const session = createSkinSession(fresh());
  session.edit(d => { d.skin.name = "Custom"; return d; });
  assert.equal(session.apply().applied, true);

  const replacement = session.current().active;
  replacement.skin.name = "Externally Replaced";
  session.rebase(replacement);
  assert.equal(session.current().canRestore, false);
  assert.equal(session.restore(replacement), false);
});
