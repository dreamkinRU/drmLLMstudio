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

const benchmarkReport = () => {
  const stats = (expected, value, source = "measured") => ({
    sampleCount: expected, expectedCount: expected, median: value, p50: value,
    p95: value + 10, min: Math.max(0, value - 5), max: value + 10, source, status: "MEASURED",
  });
  const metrics = (turns, processes, ttft) => ({
    ttftMs: stats(turns, ttft), prefillMs: stats(turns, 50), decodeMs: stats(turns, 500),
    decodeTokensPerSecond: stats(turns, 20), prefillTokensPerSecond: stats(turns, 30, "derived"),
    peakRamBytes: stats(processes, 1000), steadyRamBytes: stats(processes, 900),
    deviceVramPeakUsedBytes: stats(processes, 800, "derived"), deviceVramSteadyUsedBytes: stats(processes, 700, "derived"),
    modelLoadMs: stats(processes, 100), loadWallMs: stats(processes, 200), unloadProcessMs: stats(processes, 20),
  });
  return {
    schema: "drm.benchmark-lab.report.v1", suiteVersion: 1, status: "MEASURED_COMPLETE",
    sourceSha: "b".repeat(40), createdUtc: new Date(NOW).toISOString(),
    environment: {
      os: "Windows 10", osBuild: "19045", powerShell: "WindowsPowerShell 5.1", webView2: "131.0.0.0",
      cpu: "Fixture CPU", ramBytes: 64 * GiB, gpus: [{ name: "RX 7800 XT", driverVersion: "1.0" }], thermal: "NOT_CAPTURED",
    },
    workload: {
      promptSha256: ["c".repeat(64)], promptBytes: [32], seed: 0,
      sampling: { temperature: 0.7, topK: 0, topP: 1, repeatPenalty: 1 }, responseMode: "fast",
      repetitions: 2, warmupRepetitions: 1, cacheModes: ["cold", "warm"],
      plannedTurns: 6, outputTokenBudget: 6 * settings.maxNewTokens,
      percentileMethod: "nearest-rank; median=p50; all repetitions included",
    },
    worker: { sha256: "d".repeat(64), wireVersion: 2 },
    tiers: [{
      tier: "small", model: { sha256: model.sha256, bytes: 4 * GiB },
      settings: { backend: "vulkan", context: baseline.target.context, outputTokens: settings.maxNewTokens, threads: settings.threads, gpuLayers: baseline.target.gpuLayers },
      runs: [
        { cache: "cold", turnSamplesExpected: 2, processSamplesExpected: 2, status: "MEASURED_COMPLETE",
          placements: [{ backend: "vulkan", device: "RX 7800 XT", processSamples: 2 }], metrics: metrics(2, 2, 100) },
        { cache: "warm", turnSamplesExpected: 2, processSamplesExpected: 1, status: "MEASURED_COMPLETE",
          placements: [{ backend: "vulkan", device: "RX 7800 XT", processSamples: 1 }], metrics: metrics(2, 1, 80) },
      ],
    }],
  };
};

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

test("fresh matching Benchmark report calibrates cold and warm without mixing live snapshot", () => {
  const cold = simulateResources(model, hardware, settings, snapshot(), NOW, { report: benchmarkReport(), cacheMode: "cold" });
  assert.equal(cold.calibration.status, "measured");
  assert.equal(cold.calibration.source, "benchmark");
  assert.equal(cold.calibration.cacheMode, "cold");
  assert.equal(metric(cold, "ttft").measured, 100);
  assert.equal(metric(cold, "decode").measured, 20);
  assert.equal(metric(cold, "prefill").measured, 30);
  assert.equal(metric(cold, "worker-ram-peak").measured, 1000);
  assert.equal(metric(cold, "worker-ram-steady").measured, 900);
  assert.equal(metric(cold, "device-vram").measured, 700);
  assert.equal(metric(cold, "device-vram-peak").measured, 800);
  assert.equal(metric(cold, "device-ram").measured, null);
  assert.equal(metric(cold, "gpu-model").measured, null);
  assert.equal(metric(cold, "gpu-model").status, "estimated");
  assert.equal(metric(cold, "gpu-total").status, "estimated");
  assert.match(metric(cold, "ttft").reason, /median=p50=100, p95=110, n=2\/2/);

  const warm = simulateResources(model, hardware, settings, null, NOW, { report: benchmarkReport(), cacheMode: "warm" });
  assert.equal(metric(warm, "ttft").measured, 80);
  assert.equal(warm.calibration.cacheMode, "warm");
});

test("Benchmark staleness, placement mismatch and legacy placement fail closed", () => {
  const staleReport = benchmarkReport();
  staleReport.createdUtc = new Date(NOW - SIMULATOR_STALE_MS - 1).toISOString();
  const stale = simulateResources(model, hardware, settings, null, NOW, { report: staleReport, cacheMode: "cold" });
  assert.equal(stale.calibration.status, "stale");
  assert.equal(metric(stale, "ttft").status, "stale");
  assert.equal(metric(stale, "ttft").measured, 100);
  assert.ok(stale.warnings.some(warning => warning.id === "stale"));

  const wrongDevice = benchmarkReport();
  wrongDevice.tiers[0].runs[0].placements[0].device = "other GPU";
  const mismatch = simulateResources(model, hardware, settings, null, NOW, { report: wrongDevice, cacheMode: "cold" });
  assert.equal(mismatch.calibration.status, "unknown");
  assert.equal(metric(mismatch, "ttft").measured, null);
  assert.equal(metric(mismatch, "gpu-total").status, "estimated");

  const wrongOutput = benchmarkReport();
  wrongOutput.tiers[0].settings.outputTokens += 1;
  const wrongWorkload = simulateResources(model, hardware, settings, null, NOW, { report: wrongOutput, cacheMode: "cold" });
  assert.equal(wrongWorkload.calibration.status, "unknown");
  assert.match(wrongWorkload.calibration.reason, /output token limit/);

  const inconsistent = benchmarkReport();
  inconsistent.tiers[0].settings.backend = "cpu";
  const contradictory = simulateResources(model, hardware, { ...settings, backend: "auto" }, null, NOW, { report: inconsistent, cacheMode: "cold" });
  assert.equal(contradictory.calibration.status, "unknown");
  assert.match(contradictory.calibration.reason, /противоречат/);

  const legacy = benchmarkReport();
  legacy.tiers[0].runs[0].placements = [];
  const unknown = simulateResources(model, hardware, settings, null, NOW, { report: legacy, cacheMode: "cold" });
  assert.equal(unknown.calibration.status, "unknown");
  assert.equal(metric(unknown, "ttft").measured, null);
});

test("incomplete Benchmark metric coverage stays unknown while complete metrics remain usable", () => {
  const partial = benchmarkReport();
  const cold = partial.tiers[0].runs[0];
  Object.assign(cold.metrics.ttftMs, { sampleCount: 1, status: "PARTIAL" });
  cold.status = "MEASURED_PARTIAL";
  partial.status = "MEASURED_PARTIAL";
  const result = simulateResources(model, hardware, settings, null, NOW, { report: partial, cacheMode: "cold" });
  assert.equal(result.calibration.status, "measured");
  assert.equal(metric(result, "ttft").status, "unknown");
  assert.equal(metric(result, "ttft").measured, null);
  assert.equal(metric(result, "decode").status, "measured");
  assert.equal(metric(result, "decode").measured, 20);
});
