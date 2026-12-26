import test from "node:test";
import assert from "node:assert/strict";
import { filterBySeverity, severities } from "../rules.mjs";
import { auditConfig, fresh, validateConfig, validateCustomRules } from "../runtime.mjs";

const findings = severities.map((severity, index) => ({ id: String(index), severity, message: severity }));
const validRule = () => ({
  version: 1,
  id: "CUSTOM-TEST",
  enabled: true,
  severity: "WARNING",
  condition: { type: "contrast", foreground: "text", background: "bg", minContrast: 6 },
  message: "Проверить основной текст",
  fix: "Настроить текст и фон",
});

test("Rule Editor severity filter covers every approved level", () => {
  assert.deepEqual(severities, ["INFO", "SUGGESTION", "WARNING", "ERROR", "CRITICAL"]);
  assert.deepEqual(filterBySeverity(findings), findings);
  assert.notEqual(filterBySeverity(findings), findings);
  for (const severity of severities) {
    const filtered = filterBySeverity(findings, severity);
    assert.equal(filtered.length, 1);
    assert.equal(filtered[0].severity, severity);
  }
});

test("Rule Editor severity filter rejects invalid input", () => {
  assert.throws(() => filterBySeverity(findings, "NOTICE"), /Unknown severity/);
  assert.throws(() => filterBySeverity(null), /Rules must be an array/);
});

test("Custom Rule validator accepts bounded v1 rules and returns isolated copies", () => {
  const rule = validRule();
  const validated = validateCustomRules([rule]);
  assert.deepEqual(validated, [rule]);
  assert.notEqual(validated[0], rule);
  assert.notEqual(validated[0].condition, rule.condition);
});

test("Custom Rule validator rejects reserved IDs, duplicates and unsupported DSL", () => {
  const invalid = [
    { ...validRule(), id: "CORE-CONTRAST" },
    { ...validRule(), id: "CUSTOM-CONTRAST" },
    { ...validRule(), version: 2 },
    { ...validRule(), severity: "NOTICE" },
    { ...validRule(), condition: { ...validRule().condition, type: "script" } },
    { ...validRule(), condition: { ...validRule().condition, minContrast: 4.4 } },
    { ...validRule(), condition: { ...validRule().condition, minContrast: 7.1 } },
    { ...validRule(), message: "" },
    { ...validRule(), extra: true },
  ];
  for (const rule of invalid) assert.throws(() => validateCustomRules([rule]));
  assert.throws(() => validateCustomRules([validRule(), validRule()]), /повторяющийся ID/);
  assert.throws(() => validateCustomRules(Array.from({ length: 17 }, (_, index) => ({ ...validRule(), id: `CUSTOM-RULE-${index + 1}` }))));
});

test("legacy configs without custom rules remain valid and normalize to an empty list", () => {
  const legacy = fresh();
  delete legacy.rules.custom;
  const normalized = validateConfig(legacy);
  assert.equal(normalized.rules.minContrast, 4.5);
  assert.deepEqual(normalized.rules.custom, []);
});

test("custom contrast findings are measured and can be disabled without weakening Core Rules", () => {
  const config = fresh();
  config.skin.palette.bg = "#000000";
  config.skin.palette.text = "#777777";
  config.rules.custom = [validRule()];
  const finding = auditConfig(config).find(item => item.id === "CUSTOM-TEST");
  assert.equal(finding?.severity, "WARNING");
  assert.match(finding?.message ?? "", /4\.69 < 6/);
  config.rules.custom = [{ ...validRule(), enabled: false, severity: "INFO" }];
  assert.equal(auditConfig(config).some(item => item.id === "CUSTOM-TEST"), false);
  config.skin.palette.text = config.skin.palette.bg;
  assert.equal(auditConfig(config).some(item => item.id === "CORE-CONTRAST" && item.severity === "CRITICAL"), true);
});

test("invalid custom rules cannot enter validated configuration", () => {
  const config = fresh();
  config.rules.custom = [{ ...validRule(), id: "DEFAULT-OVERFLOW" }];
  assert.throws(() => validateConfig(config));
});
