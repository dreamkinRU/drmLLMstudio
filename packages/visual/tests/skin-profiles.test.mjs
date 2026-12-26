import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { applySkinProfile, skinProfiles } from "../skin/profiles.mjs";
import { auditConfig, fresh, importConfig, validateConfig } from "../runtime.mjs";

test("skin profile catalog has four unique, valid and audited presets", () => {
  assert.equal(skinProfiles.length, 4);
  assert.equal(new Set(skinProfiles.map(profile => profile.id)).size, skinProfiles.length);
  assert.equal(new Set(skinProfiles.map(profile => profile.name)).size, skinProfiles.length);
  for (const profile of skinProfiles) {
    const config = validateConfig({ ...fresh(), skin: profile.skin });
    assert.equal(config.skin.name, profile.name);
    assert.equal(auditConfig(config).some(finding => finding.severity === "CRITICAL" || finding.severity === "ERROR"), false, profile.id);
    assert.equal(importConfig(profile.raw, fresh()).skin.name, profile.name);
  }
});

test("applying a built-in profile preserves unrelated draft settings", () => {
  const current = fresh();
  current.behavior.interval = 90;
  current.workspace.order = ["plugins", "status", "hardware", "console"];
  current.component.cardPadding = 20;
  const result = applySkinProfile(current, "cyber");
  assert.equal(result.skin.name, "Cyber Grid");
  assert.equal(result.behavior.interval, 90);
  assert.deepEqual(result.workspace.order, current.workspace.order);
  assert.equal(result.component.cardPadding, 20);
  assert.equal(current.skin.name, "Industrial Glass");
});

test("profile results are isolated and unknown IDs are rejected", () => {
  const first = applySkinProfile(fresh(), "terminal");
  first.skin.palette.accent = "#000000";
  first.skin.name = "Changed";
  const second = applySkinProfile(fresh(), "terminal");
  assert.equal(second.skin.name, "Terminal Classic");
  assert.equal(second.skin.palette.accent, "#79ef8e");
  assert.throws(() => applySkinProfile(fresh(), "missing"), /Unknown skin profile/);
});

test("shared cyber and terminal profiles stay synchronized with declarative theme files", () => {
  for (const [id, file] of [["cyber", "palette.drmskin"], ["terminal", "terminal.drmskin"]]) {
    const profile = skinProfiles.find(item => item.id === id);
    const raw = readFileSync(new URL("../themes/" + file, import.meta.url), "utf8");
    assert.deepEqual(importConfig(profile.raw, fresh()).skin, importConfig(raw, fresh()).skin);
  }
});
