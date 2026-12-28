import test from "node:test";
import assert from "node:assert/strict";
import { contrastFixes, minimumContrast, suggestContrastColor } from "../contrast-fix.mjs";
import { contrastFixesFor, runPresetRules, runRules } from "../rules.mjs";
import { contrast, fresh, validateConfig } from "../runtime.mjs";
import { skinProfiles } from "../skin/profiles.mjs";

test("runRules audits all seven Desktop presets and reports their weakest pair", () => {
  const reports = runPresetRules();
  assert.equal(reports.length, 7);
  assert.deepEqual(reports.map(report => report.id), ["industrial", "minimal", "cyber", "terminal", "minimal-studio", "command-center", "aurora"]);
  for (const report of reports) {
    const profile = skinProfiles.find(item => item.id === report.id);
    const config = validateConfig({ ...fresh(), skin: structuredClone(profile.skin), ...(profile.layout ?? {}) });
    assert.deepEqual(report.findings, runRules(config));
    assert.equal(report.status, "PASS", report.id);
    assert.deepEqual(report.findings, []);
    assert.deepEqual(report.fixes, []);
    assert.ok(report.minimum.ratio >= 4.5, `${report.id}: ${report.minimum.ratio}`);
  }
});

test("low-contrast preset receives measured findings and advisory HEX without mutation", () => {
  const profile = structuredClone(skinProfiles[0]);
  const original = profile.skin.palette.text;
  profile.skin.palette.text = profile.skin.palette.bg;
  const [report] = runPresetRules([profile]);
  assert.equal(report.status, "FAIL");
  assert.ok(report.findings.some(finding => finding.id === "CORE-CONTRAST"));
  assert.ok(report.fixes.length > 0);
  assert.equal(profile.skin.palette.text, profile.skin.palette.bg);
  assert.notEqual(original, profile.skin.palette.text);
  for (const fix of report.fixes) {
    assert.ok(contrast(fix.color, profile.skin.palette[fix.background]) >= 4.5);
    assert.match(fix.note, /Авто-fix note/);
    assert.match(fix.note, /не применён автоматически/);
  }
});

test("draft auto-fix honors the configured threshold and leaves config unchanged", () => {
  const config = fresh();
  config.skin.palette.muted = "#777777";
  config.skin.palette.bg = "#000000";
  config.rules.minContrast = 7;
  const before = structuredClone(config);
  const fixes = contrastFixesFor(config);
  assert.ok(fixes.length > 0);
  assert.deepEqual(config, before);
  for (const fix of fixes) assert.ok(contrast(fix.color, config.skin.palette[fix.background]) >= 7);
  config.behavior.interval = Number.NaN;
  assert.doesNotThrow(() => contrastFixesFor(config));
});

test("contrast helpers reject invalid input and preserve already passing colors", () => {
  assert.throws(() => minimumContrast({}), /#RRGGBB/);
  assert.throws(() => contrastFixes(fresh().skin.palette, 0), /Invalid contrast threshold/);
  assert.throws(() => suggestContrastColor("#777777", "#777777", 21), /unreachable/);
  const passing = suggestContrastColor("#ffffff", "#000000", 4.5);
  assert.deepEqual(passing, { color: "#ffffff", ratio: 21, changed: false });
});
