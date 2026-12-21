// Synthetic browser fixture only; never evidence of a live Core or hardware.
import { ADAPTER_CONTRACT_VERSION, type CoreAdapter } from "./adapter";
import type { HistoryRecord, StructuredError } from "../contracts/enums.generated";

// Single source of synthetic history for the fixture AND the joint-acceptance
// host mock (apps/desktop/tests/adapter-joint/mock-tauri.mjs imports this).
// 45 records so host-level pagination (fixed page 20) and cursor recomputation
// across multiple host pages are exercised, not just single-page reads.
export const fixtureRecords: readonly HistoryRecord[] = Array.from(
  { length: 45 },
  (_, index): HistoryRecord => {
    const n = index + 1;
    return {
      generationId: `fixture-${n}`,
      sessionId: "fixture-session",
      prompt: `[fixture] Prompt ${n}`,
      text: `[fixture] Synthetic response ${n}.`,
      state: n % 3 === 0 ? "cancelled" : "completed",
      persistedSeq: String(n),
    };
  },
);
const records = fixtureRecords;

function fixtureError(code: string, category: string, message: string): StructuredError {
  return { code, category, operationId: "fixture-read", message: "[fixture] " + message,
    retry: "forbidden", stateImpact: "none", suggestedAction: null, diagnosticId: null };
}

export function createFixtureAdapter(): CoreAdapter {
  return {
    contractVersion: ADAPTER_CONTRACT_VERSION,
    async readStatus() {
      return { state: "ready", modelRequired: false, inferenceAvailable: false,
        appVersion: "0.0.0-fixture", releaseTag: "fixture", updateResult: null };
    },
    async readHardware() {
      return { cpu: "Fixture CPU", logicalCpus: 8, ramTotalBytes: "17179869184",
        ramAvailableBytes: "8589934592", gpus: [{ name: "Fixture GPU", dedicatedBytes: "8589934592", software: false }],
        os: "Fixture OS", architecture: "x86_64" };
    },
    async readHistory(sessionId, limit, after) {
      if (!Number.isInteger(limit) || limit < 1 || limit > 20) {
        throw fixtureError("contract.invalid_params", "contract", "Limit must be 1..20.");
      }
      const matching = records.filter(record => record.sessionId === sessionId);
      if (matching.length === 0) {
        throw fixtureError("storage.not_found", "storage", "Unknown session.");
      }
      const index = after === undefined ? -1 : matching.findIndex(record => record.generationId === after);
      if (after !== undefined && index === -1) {
        throw fixtureError("storage.not_found", "storage", "Unknown history cursor.");
      }
      const start = index + 1;
      const entries = matching.slice(start, start + limit).map(record => ({ ...record }));
      return { entries, nextCursor: start + entries.length < matching.length
        ? entries[entries.length - 1].generationId : null };
    },
    async readGeneration(generationId) {
      const record = records.find(entry => entry.generationId === generationId);
      if (!record) throw fixtureError("storage.not_found", "storage", "Unknown generation.");
      return { ...record };
    },
  };
}
