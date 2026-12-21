// Mock of host Tauri IPC with REAL host semantics (apps/desktop/src-tauri/src/main.rs):
// - read_dialogue_page: fixed page 20, nextCursor = 20th id when more pages exist
// - domain errors are structured (Result<T, StructuredError> wire).
// Used by entry.ts joint acceptance: Tauri adapter (via this mock) vs browser fixture
// must behave identically per docs/contracts/ADAPTER_CONTRACT.md §6.
// Records come from the fixture itself (single source of synthetic data).
import { fixtureRecords } from "../../../../packages/visual/adapter-fixture.ts";
const records = fixtureRecords;
const domainError = (code, category, operationId) => ({
  code, category, operationId, message: "Synthetic host domain failure.",
  retry: "forbidden", stateImpact: "none", suggestedAction: null, diagnosticId: null,
});

export async function invoke(cmd, args) {
  if (cmd === "read_status") {
    return { state: "ready", modelRequired: false, inferenceAvailable: false, appVersion: "0.0.0-fixture", releaseTag: "fixture", updateResult: null };
  }
  if (cmd === "read_hardware") {
    return { cpu: "Fixture CPU", logicalCpus: 8, ramTotalBytes: "17179869184", ramAvailableBytes: "8589934592", gpus: [{ name: "Fixture GPU", dedicatedBytes: "8589934592", software: false }], os: "Fixture OS", architecture: "x86_64" };
  }
  if (cmd === "read_dialogue_page") {
    const matching = records.filter((r) => r.sessionId === args.sessionId);
    if (matching.length === 0) throw domainError("storage.not_found", "storage", cmd);
    const idx = args.after === undefined || args.after === null ? -1 : matching.findIndex((r) => r.generationId === args.after);
    if (args.after != null && idx === -1) throw domainError("storage.not_found", "storage", cmd);
    const rest = matching.slice(idx + 1);
    const entries = rest.slice(0, 20);
    const nextCursor = rest.length > 20 ? rest[19].generationId : null;
    return { entries, nextCursor };
  }
  if (cmd === "read_generation") {
    const rec = records.find((r) => r.generationId === args.generationId);
    if (args.generationId === "__transport_failure__") throw "synthetic IPC disconnect";
    if (!rec) throw domainError("storage.not_found", "storage", cmd);
    return rec;
  }
  throw "unknown command";
}
