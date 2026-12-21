// Mock of host Tauri IPC with REAL host semantics (apps/desktop/src-tauri/src/main.rs):
// - read_dialogue_page: fixed page 20, nextCursor = 20th id when more pages exist
// - host errors are plain Strings (Result<T, String> wire), like the real host.
// Used by entry.ts joint acceptance: Tauri adapter (via this mock) vs browser fixture
// must behave identically per docs/contracts/ADAPTER_CONTRACT.md §6.
const records = [
  { generationId: "fixture-1", sessionId: "fixture-session", prompt: "[fixture] Hello", text: "[fixture] Hello from the browser.", state: "completed", persistedSeq: "1" },
  { generationId: "fixture-2", sessionId: "fixture-session", prompt: "[fixture] Explain the demo", text: "[fixture] Synthetic history.", state: "completed", persistedSeq: "2" },
  { generationId: "fixture-3", sessionId: "fixture-session", prompt: "[fixture] Stop example", text: "[fixture] Partial response.", state: "cancelled", persistedSeq: "3" },
];

export async function invoke(cmd, args) {
  if (cmd === "read_status") {
    return { state: "ready", modelRequired: false, inferenceAvailable: false, appVersion: "0.0.0-fixture", releaseTag: "fixture", updateResult: null };
  }
  if (cmd === "read_hardware") {
    return { cpu: "Fixture CPU", logicalCpus: 8, ramTotalBytes: "17179869184", ramAvailableBytes: "8589934592", gpus: [{ name: "Fixture GPU", dedicatedBytes: "8589934592", software: false }], os: "Fixture OS", architecture: "x86_64" };
  }
  if (cmd === "read_dialogue_page") {
    const matching = records.filter((r) => r.sessionId === args.sessionId);
    if (matching.length === 0) throw "missing session";
    const idx = args.after === undefined || args.after === null ? -1 : matching.findIndex((r) => r.generationId === args.after);
    if (args.after != null && idx === -1) throw "unknown cursor";
    const rest = matching.slice(idx + 1);
    const entries = rest.slice(0, 20);
    const nextCursor = rest.length > 20 ? rest[19].generationId : null;
    return { entries, nextCursor };
  }
  if (cmd === "read_generation") {
    const rec = records.find((r) => r.generationId === args.generationId);
    if (!rec) throw "unknown generation";
    return rec;
  }
  throw "unknown command";
}
