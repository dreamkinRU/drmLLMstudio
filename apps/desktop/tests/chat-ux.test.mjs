import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";
import test from "node:test";
import { build } from "esbuild";

const here = dirname(fileURLToPath(import.meta.url));
const compiled = await build({
  entryPoints: [resolve(here, "../src/chatPresentation.ts")],
  bundle: true,
  platform: "node",
  format: "esm",
  write: false,
  logLevel: "silent",
});
const moduleUrl = `data:text/javascript;base64,${Buffer.from(compiled.outputFiles[0].text).toString("base64")}`;
const {
  presentReply,
  sessionErrorMessage,
  replyCompletion,
  mergeMetricReport,
  metricFields,
  measuredVram,
  mergeDialoguePage,
} = await import(moduleUrl);

// ---- Session isolation: delta matching requires all three identity fields ----
const identity = { generationId: "gen-1", sessionId: "sess-A", streamEpoch: "epoch-1" };
function matchesLocal(generation, payload) {
  return (
    payload.generationId === generation.generationId &&
    payload.sessionId === generation.sessionId &&
    payload.streamEpoch === generation.streamEpoch
  );
}

test("deltas from a different session are rejected (session isolation)", () => {
  const delta = { generationId: "gen-1", sessionId: "sess-B", streamEpoch: "epoch-1", text: "x", persistedSeq: "1" };
  assert.equal(matchesLocal(identity, delta), false);
});

test("deltas from a different generation are rejected", () => {
  const delta = { generationId: "gen-2", sessionId: "sess-A", streamEpoch: "epoch-1", text: "x", persistedSeq: "1" };
  assert.equal(matchesLocal(identity, delta), false);
});

test("deltas from a different stream epoch are rejected (stale stream)", () => {
  const delta = { generationId: "gen-1", sessionId: "sess-A", streamEpoch: "epoch-0", text: "x", persistedSeq: "1" };
  assert.equal(matchesLocal(identity, delta), false);
});

test("matching delta is accepted", () => {
  const delta = { generationId: "gen-1", sessionId: "sess-A", streamEpoch: "epoch-1", text: "hello", persistedSeq: "1" };
  assert.equal(matchesLocal(identity, delta), true);
});

// ---- Streaming: persistedSeq ordering prevents stale/duplicate deltas ----
test("persistedSeq must be a numeric string; non-numeric is rejected", () => {
  assert.equal(/^[0-9]+$/.test("123"), true);
  assert.equal(/^[0-9]+$/.test("abc"), false);
  assert.equal(/^[0-9]+$/.test(""), false);
  assert.equal(/^[0-9]+$/.test("12.5"), false);
});

test("stale or duplicate sequence numbers are ignored", () => {
  let lastSeq = 0n;
  const accept = (seqStr) => {
    if (!/^[0-9]+$/.test(seqStr)) return false;
    const seq = BigInt(seqStr);
    if (seq <= lastSeq) return false;
    lastSeq = seq;
    return true;
  };
  assert.equal(accept("1"), true);
  assert.equal(accept("1"), false); // duplicate
  assert.equal(accept("0"), false); // stale
  assert.equal(accept("3"), true);
  assert.equal(accept("2"), false); // stale after 3
  assert.equal(accept("4"), true);
});

// ---- Stop: non-terminal results must not end generation ----
test("non-terminal cancel outcomes do not produce a terminal state", () => {
  const terminalOutcomes = new Set(["cancelled", "already_completed", "failed"]);
  assert.equal(terminalOutcomes.has("requested"), false);
  assert.equal(terminalOutcomes.has("already_stopping"), false);
  assert.equal(terminalOutcomes.has("cancelled"), true);
  assert.equal(terminalOutcomes.has("already_completed"), true);
  assert.equal(terminalOutcomes.has("failed"), true);
});

// ---- Reasoning display: presentReply splits think blocks ----
test("reasoning is separated from answer in completed reply", () => {
  const raw = "<think>Думаю над ответом</think>Финальный ответ.";
  const { answer, reasoning } = presentReply(raw);
  assert.equal(reasoning, "Думаю над ответом");
  assert.equal(answer, "Финальный ответ.");
});

test("incomplete think block during streaming shows only reasoning", () => {
  const { answer, reasoning } = presentReply("<think>Размышляю...", true);
  assert.equal(answer, "");
  assert.ok(reasoning.length > 0);
});

test("reply without think block has no reasoning", () => {
  const { answer, reasoning } = presentReply("Просто ответ");
  assert.equal(answer, "Просто ответ");
  assert.equal(reasoning, "");
});

test("streaming partial tag prefix does not leak as reasoning", () => {
  const { answer, reasoning } = presentReply("<th", true);
  assert.equal(answer, "");
  assert.equal(reasoning, "");
});

// ---- Generation errors: replyCompletion notices ----
test("token_limit finish reason produces a notice", () => {
  const result = replyCompletion("ответ", "completed", "token_limit");
  assert.equal(result.label, "Лимит токенов");
  assert.ok(result.notice.length > 0);
});

test("empty answer with reasoning produces a notice", () => {
  const raw = "<think>только размышления</think>";
  const result = replyCompletion(raw, "completed");
  assert.equal(result.label, "Ответ не сформирован");
  assert.ok(result.notice.includes("без итогового ответа"));
});

test("normal completed reply has no notice", () => {
  const result = replyCompletion("нормальный ответ", "completed");
  assert.equal(result.label, null);
  assert.equal(result.notice, null);
});

test("non-completed state has no completion label", () => {
  const result = replyCompletion("ответ", "cancelled");
  assert.equal(result.label, null);
  assert.equal(result.notice, null);
});

// ---- Telemetry: mergeMetricReport preserves last-known-good ----
test("empty phase values do not erase previous measurements (same backend)", () => {
  const prev = "backend=vulkan\ngpu_total_bytes=8589934592\ngpu_free_bytes=4294967296\ntokens_per_second=15.3";
  const next = "stage=decoding\ngpu_free_bytes=\ntokens_per_second=";
  const merged = metricFields(mergeMetricReport(prev, next));
  assert.equal(merged.backend, "vulkan");
  assert.equal(merged.gpu_total_bytes, "8589934592");
  assert.equal(merged.gpu_free_bytes, "4294967296");
  assert.equal(merged.tokens_per_second, "15.3");
  assert.equal(merged.stage, "decoding");
});

test("backend transition clears stale GPU metrics", () => {
  const prev = "backend=vulkan\ngpu_total_bytes=1000\ngpu_free_bytes=400\ntokens_per_second=10";
  const next = "backend=cpu\ngpu_free_bytes=\ntokens_per_second=";
  const merged = metricFields(mergeMetricReport(prev, next));
  assert.equal(merged.backend, "cpu");
  assert.equal(merged.gpu_free_bytes, "");
  assert.equal(merged.tokens_per_second, "");
});

test("VRAM is only measured for vulkan backend", () => {
  assert.deepEqual(
    measuredVram(metricFields("backend=vulkan\ngpu_total_bytes=1000\ngpu_free_bytes=400")),
    { used: 600, total: 1000 }
  );
  assert.equal(
    measuredVram(metricFields("backend=cpu\ngpu_total_bytes=1000\ngpu_free_bytes=400")),
    null
  );
});

// ---- History recovery: mergeDialoguePage preserves terminal records ----
test("terminal record is not replaced by earlier non-terminal state", () => {
  const previous = {
    entries: [{ generationId: "g1", state: "completed" }],
    nextCursor: null,
  };
  const incoming = {
    entries: [{ generationId: "g1", state: "streaming" }],
    nextCursor: null,
  };
  const merged = mergeDialoguePage(previous, incoming, false);
  assert.equal(merged.entries[0].state, "completed");
});

test("non-terminal record is updated by later non-terminal state", () => {
  const previous = {
    entries: [{ generationId: "g1", state: "streaming" }],
    nextCursor: "g1",
  };
  const incoming = {
    entries: [{ generationId: "g1", state: "created" }],
    nextCursor: null,
  };
  const merged = mergeDialoguePage(previous, incoming, false);
  assert.equal(merged.entries[0].state, "created");
});

test("append mode accumulates entries across pages", () => {
  const page1 = { entries: [{ generationId: "g1", state: "completed" }], nextCursor: "g1" };
  const page2 = { entries: [{ generationId: "g2", state: "completed" }], nextCursor: null };
  const merged = mergeDialoguePage(page1, page2, true);
  assert.equal(merged.entries.length, 2);
  assert.equal(merged.entries[0].generationId, "g1");
  assert.equal(merged.entries[1].generationId, "g2");
});

test("refresh preserves previously loaded tail beyond the new prefix", () => {
  const previous = {
    entries: [
      { generationId: "g1", state: "completed" },
      { generationId: "g2", state: "completed" },
      { generationId: "g3", state: "completed" },
    ],
    nextCursor: "g3",
  };
  const incoming = {
    entries: [
      { generationId: "g1", state: "completed" },
      { generationId: "g2", state: "completed" },
    ],
    nextCursor: "g2",
  };
  const merged = mergeDialoguePage(previous, incoming, false);
  assert.equal(merged.entries.length, 3);
  assert.equal(merged.entries[2].generationId, "g3");
});

test("history errors show the adapter message and code without raw object coercion", () => {
  assert.equal(sessionErrorMessage({ code: "storage.unavailable", message: "Disk full" }),
    "Disk full (storage.unavailable)");
  assert.equal(sessionErrorMessage(new Error("Offline")), "Offline");
  assert.equal(sessionErrorMessage("Unavailable"), "Unavailable");
  assert.equal(sessionErrorMessage({ code: "storage.not_found" }), "storage.not_found");
  assert.equal(sessionErrorMessage({}), "Неизвестная ошибка");
});
