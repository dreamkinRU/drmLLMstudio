import test from "node:test";
import assert from "node:assert/strict";
import { filterBySeverity, severities } from "../rules.mjs";

const findings = severities.map((severity, index) => ({ id: String(index), severity, message: severity }));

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
