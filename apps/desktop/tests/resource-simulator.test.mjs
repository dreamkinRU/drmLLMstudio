import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const { outputFiles } = await build({
  entryPoints: [fileURLToPath(new URL("../src/models/simulator.ts", import.meta.url))],
  bundle: true,
  platform: "node",
  format: "esm",
  write: false,
});
const { simulateResources, SIMULATOR_STALE_MS } = await import(
  "data:text/javascript;base64," + Buffer.from(outputFiles[0].contents).toString("base64")
);

const GiB = 2 ** 30;
const NOW = 1_800_000_000_000;
const model = {
  name: "fixture.gguf", sizeBytes: String(4 * GiB), sha256: "a".repeat(64), mode: "local",
  architecture: "llama", contextLength: 4096, layers: 32,
  embeddingLength: 4096, attentionHeads: 32, kvHeads: 8,
};
const hardware = {
  ramAvailableBytes: String(32 * GiB), ramTotalBytes: String(64 * GiB),
  gpus: [{ name: "RX 7800 XT", software: false, dedicatedBytes: String(16 * GiB) }],
  architecture: "x86_64",
};
const settings = { backend: "vulkan", context: 4096, maxNewTokens: 1024, threads: 8, gpuLayers: 16, responseMode: "fast" };
const baseline = simulateResources(model, hardware, settings, null, NOW);
const snapshot = (fields = {}) => ({
  generationId: "generation", sessionId: "session", stage: "decoding",
  backend: "vulkan", device: "RX 7800 XT",
  firstTokenMs: 125, prefillMs: 100, decodeMs: 1000, generatedTokens: 20,
  decodeTokensPerSecond: 20, gpuTotalBytes: "1000", gpuFreeBytes: "250",
  ramTotalBytes: "2000", ramAvailableBytes: "500",
  modelSha256: model.sha256, contextLength: baseline.target.context,
  gpuLayers: baseline.target.gpuLayers, gpuModelBufferMib: 1536,
  hostModelBufferMib: 512, promptTokens: 128, sampledAtUnixMs: NOW,
  ...fields,
});
const metric = (result, id) => result.rows.find(row => row.id === id);

test("missing snapshot keeps estimates separate and measured values unknown", () => {
  const result = simulateResources(model, hardware, settings, null, NOW);
  assert.equal(result.calibration.status, "unknown");
  assert.equal(metric(result, "gpu-total").status, "estimated");
  assert.ok(metric(result, "gpu-total").estimated > 0);
  assert.equal(metric(result, "device-vram").status, "unknown");
  assert.equal(metric(result, "device-vram").measured, null);
  assert.equal(metric(result, "ttft").estimated, null);
  assert.equal(metric(result, "ttft").measured, null);
  assert.ok(result.warnings.some(warning => warning.id === "unknown"));
});

test("fresh matching native snapshot calibrates process buffers and device metrics", () => {
  const result = simulateResources(model, hardware, settings, snapshot(), NOW);
  assert.equal(result.calibration.status, "measured");
  assert.equal(metric(result, "gpu-model").status, "measured");
  assert.equal(metric(result, "gpu-model").measured, 1536);
  assert.ok(metric(result, "gpu-model").estimated > 0);
  assert.equal(metric(result, "device-vram").measured, 750);
  assert.equal(metric(result, "device-ram").measured, 1500);
  assert.equal(metric(result, "ttft").measured, 125);
  assert.equal(metric(result, "decode").measured, 20);
  assert.equal(result.warnings.some(warning => warning.id === "unknown" || warning.id === "stale"), false);
});

test("different model SHA never presents an old measurement as current", () => {
  const result = simulateResources(model, hardware, settings, snapshot({ modelSha256: "b".repeat(64) }), NOW);
  assert.equal(result.calibration.status, "unknown");
  assert.equal(metric(result, "gpu-model").measured, null);
  assert.equal(metric(result, "gpu-model").status, "estimated");
  assert.equal(metric(result, "ttft").status, "unknown");
  assert.match(result.calibration.reason, /SHA-256/);
});

test("context, GPU layers, backend and device must all match", () => {
  for (const fields of [
    { contextLength: baseline.target.context + 1 },
    { gpuLayers: baseline.target.gpuLayers + 1 },
    { backend: "cpu" },
    { device: "other GPU" },
  ]) {
    const result = simulateResources(model, hardware, settings, snapshot(fields), NOW);
    assert.equal(result.calibration.status, "unknown", JSON.stringify(fields));
    assert.equal(metric(result, "gpu-model").measured, null);
  }
});

test("stale boundary is explicit and old measured values are labelled stale", () => {
  const atBoundary = simulateResources(model, hardware, settings, snapshot(), NOW + SIMULATOR_STALE_MS);
  assert.equal(atBoundary.calibration.status, "measured");
  const stale = simulateResources(model, hardware, settings, snapshot(), NOW + SIMULATOR_STALE_MS + 1);
  assert.equal(stale.calibration.status, "stale");
  assert.equal(metric(stale, "gpu-model").status, "stale");
  assert.equal(metric(stale, "gpu-model").measured, 1536);
  assert.equal(metric(stale, "gpu-total").status, "estimated");
  assert.ok(stale.warnings.some(warning => warning.id === "stale"));
});

test("missing or future timestamps cannot calibrate", () => {
  for (const sampledAtUnixMs of [null, Number.NaN, NOW + 5001]) {
    const result = simulateResources(model, hardware, settings, snapshot({ sampledAtUnixMs }), NOW);
    assert.equal(result.calibration.status, "unknown");
    assert.equal(metric(result, "gpu-model").measured, null);
  }
});

test("measured buffer 20 percent above estimate emits a calibration warning", () => {
  const estimated = metric(baseline, "gpu-model").estimated;
  const atThreshold = simulateResources(model, hardware, settings, snapshot({ gpuModelBufferMib: estimated * 1.2 }), NOW);
  assert.equal(atThreshold.warnings.some(warning => warning.id === "gpu-model-variance"), false);
  const above = simulateResources(model, hardware, settings, snapshot({ gpuModelBufferMib: estimated * 1.2001 }), NOW);
  assert.ok(above.warnings.some(warning => warning.id === "gpu-model-variance"));
});

test("estimated process VRAM above matching free VRAM emits a budget warning", () => {
  const estimated = metric(baseline, "gpu-total").estimated;
  const result = simulateResources(model, hardware, settings, snapshot({
    gpuTotalBytes: String(estimated + 1000), gpuFreeBytes: "1",
  }), NOW);
  assert.ok(result.warnings.some(warning => warning.id === "vram-budget"));
});

test("invalid measured values stay unknown instead of becoming zero", () => {
  const result = simulateResources(model, hardware, settings, snapshot({
    gpuTotalBytes: "invalid", gpuFreeBytes: "-1", ramTotalBytes: "2000", ramAvailableBytes: "2001",
    gpuModelBufferMib: Number.NaN, hostModelBufferMib: -1, firstTokenMs: -1,
    decodeTokensPerSecond: Number.POSITIVE_INFINITY,
  }), NOW);
  assert.equal(metric(result, "device-vram").measured, null);
  assert.equal(metric(result, "device-ram").measured, null);
  assert.equal(metric(result, "ttft").measured, null);
  assert.equal(metric(result, "decode").measured, null);
});
