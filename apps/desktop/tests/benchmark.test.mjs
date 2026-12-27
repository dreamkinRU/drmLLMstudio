import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
import test from 'node:test';
import { build } from 'esbuild';

const here = dirname(fileURLToPath(import.meta.url));
const compiled = await build({
  entryPoints: [resolve(here, '../src/benchmark.ts')],
  bundle: true,
  platform: 'node',
  format: 'esm',
  write: false,
  logLevel: 'silent',
});
const moduleUrl = `data:text/javascript;base64,${Buffer.from(compiled.outputFiles[0].text).toString('base64')}`;
const { parseBenchmarkReport, benchmarkMetricNames } = await import(moduleUrl);

const stats = (expected, source = 'measured') => ({
  sampleCount: expected,
  expectedCount: expected,
  median: 100,
  p50: 100,
  p95: 100,
  min: 100,
  max: 100,
  source,
  status: 'MEASURED',
});

const report = () => {
  const metrics = (turns, processes) => ({
    ttftMs: stats(turns),
    prefillMs: stats(turns),
    decodeMs: stats(turns),
    decodeTokensPerSecond: stats(turns),
    prefillTokensPerSecond: stats(turns, 'derived'),
    peakRamBytes: stats(processes),
    steadyRamBytes: stats(processes),
    deviceVramPeakUsedBytes: stats(processes, 'derived'),
    deviceVramSteadyUsedBytes: stats(processes, 'derived'),
    modelLoadMs: stats(processes),
    loadWallMs: stats(processes),
    unloadProcessMs: stats(processes),
  });
  return {
    schema: 'drm.benchmark-lab.report.v1',
    suiteVersion: 1,
    status: 'MEASURED_COMPLETE',
    sourceSha: 'a'.repeat(40),
    createdUtc: '2026-01-01T00:00:00.000Z',
    environment: {
      os: 'Windows 10 19045', osBuild: '19045', powerShell: 'WindowsPowerShell 5.1.19045.1', webView2: '131.0.0.0',
      cpu: 'Fixture CPU', ramBytes: 17179869184,
      gpus: [{ name: 'Radeon RX 7800 XT', driverVersion: '1.0' }], thermal: 'NOT_CAPTURED',
    },
    workload: {
      promptSha256: ['c'.repeat(64)], promptBytes: [32], seed: 0,
      sampling: { temperature: 0.7, topK: 0, topP: 1, repeatPenalty: 1 },
      responseMode: 'model_default', repetitions: 2, warmupRepetitions: 1,
      cacheModes: ['cold', 'warm'], plannedTurns: 18, outputTokenBudget: 4608,
      percentileMethod: 'nearest-rank; median=p50; all repetitions included',
    },
    worker: { sha256: 'b'.repeat(64), wireVersion: 2 },
    tiers: ['small', 'medium', 'large'].map(tier => ({
      tier,
      model: { sha256: 'd'.repeat(64), bytes: 1024 },
      settings: { backend: 'vulkan', context: 4096, outputTokens: 256, threads: 8, gpuLayers: 1024 },
      runs: [
        { cache: 'cold', turnSamplesExpected: 2, processSamplesExpected: 2, status: 'MEASURED_COMPLETE', metrics: metrics(2, 2) },
        { cache: 'warm', turnSamplesExpected: 2, processSamplesExpected: 1, status: 'MEASURED_COMPLETE', metrics: metrics(2, 1) },
      ],
    })),
  };
};

const encode = value => JSON.stringify(value);

test('versioned measured report imports all tiers and twelve metrics', () => {
  const parsed = parseBenchmarkReport(encode(report()));
  assert.equal(parsed.tiers.length, 3);
  assert.equal(benchmarkMetricNames.length, 12);
  assert.equal(parsed.tiers[0].runs[0].metrics.ttftMs.median, 100);
  assert.equal(parsed.tiers[0].runs[1].metrics.peakRamBytes.expectedCount, 1);
  assert.equal(parsed.workload.seed, 0);
  assert.equal(parsed.workload.plannedTurns, 18);
  assert.equal(parsed.workload.outputTokenBudget, 4608);
  assert.equal(parsed.environment.osBuild, '19045');
  assert.equal(parsed.environment.webView2, '131.0.0.0');
  assert.deepEqual(parsed.tiers[0].runs[0].placements, []);
});

test('legacy v1 reports keep unknown environment metadata explicit', () => {
  const value = report();
  delete value.environment.osBuild;
  delete value.environment.powerShell;
  delete value.environment.webView2;
  delete value.workload.plannedTurns;
  delete value.workload.outputTokenBudget;
  const parsed = parseBenchmarkReport(encode(value));
  assert.equal(parsed.environment.osBuild, 'NOT_CAPTURED');
  assert.equal(parsed.environment.powerShell, 'NOT_CAPTURED');
  assert.equal(parsed.environment.webView2, 'NOT_CAPTURED');
  assert.equal(parsed.workload.plannedTurns, null);
  assert.equal(parsed.workload.outputTokenBudget, null);
  const invalid = report();
  invalid.environment.webView2 = '';
  assert.throws(() => parseBenchmarkReport(encode(invalid)), /environment.webView2: invalid string/);
});

test('partial report keeps unknown values null and visible coverage', () => {
  const value = report();
  const metric = value.tiers[0].runs[0].metrics.ttftMs;
  Object.assign(metric, { sampleCount: 0, median: null, p50: null, p95: null, min: null, max: null, status: 'UNKNOWN' });
  value.tiers[0].runs[0].status = 'MEASURED_PARTIAL';
  value.status = 'MEASURED_PARTIAL';
  const parsed = parseBenchmarkReport(encode(value));
  assert.equal(parsed.status, 'MEASURED_PARTIAL');
  assert.equal(parsed.tiers[0].runs[0].metrics.ttftMs.median, null);
  assert.equal(parsed.tiers[0].runs[0].metrics.ttftMs.sampleCount, 0);
});

test('estimated or malformed reports are rejected', () => {
  const estimated = report();
  estimated.status = 'ESTIMATED';
  assert.throws(() => parseBenchmarkReport(encode(estimated)), /not measured/);
  assert.throws(() => parseBenchmarkReport('{'), /invalid JSON/);
  const wrongSchema = report();
  wrongSchema.schema = 'drm.benchmark-lab.report.v2';
  assert.throws(() => parseBenchmarkReport(encode(wrongSchema)), /unsupported schema/);
});

test('identity and tier inventory are fail closed', () => {
  const uppercase = report();
  uppercase.worker.sha256 = 'A'.repeat(64);
  assert.throws(() => parseBenchmarkReport(encode(uppercase)), /lowercase hash/);
  const duplicate = report();
  duplicate.tiers[1].tier = 'small';
  assert.throws(() => parseBenchmarkReport(encode(duplicate)), /duplicate tier/);
  const wrongWorker = report();
  wrongWorker.worker.wireVersion = 1;
  assert.throws(() => parseBenchmarkReport(encode(wrongWorker)), /invalid number/);
});

test('budgeted tier subsets and actual placement inventory are validated', () => {
  const subset = report();
  subset.tiers = subset.tiers.slice(0, 2);
  subset.workload.plannedTurns = 12;
  subset.workload.outputTokenBudget = 3072;
  assert.equal(parseBenchmarkReport(encode(subset)).tiers.length, 2);
  const empty = report();
  empty.tiers = [];
  assert.throws(() => parseBenchmarkReport(encode(empty)), /one to three/);
  const excessive = report();
  excessive.tiers.push(excessive.tiers[2]);
  assert.throws(() => parseBenchmarkReport(encode(excessive)), /one to three/);
  const excessiveBudget = report();
  excessiveBudget.workload.plannedTurns = 65;
  assert.throws(() => parseBenchmarkReport(encode(excessiveBudget)), /plannedTurns: invalid number/);
  const forgedBudget = report();
  forgedBudget.workload.plannedTurns = 1;
  assert.throws(() => parseBenchmarkReport(encode(forgedBudget)), /plannedTurns: budget mismatch/);
  const forgedOutputBudget = report();
  forgedOutputBudget.workload.outputTokenBudget = 1;
  assert.throws(() => parseBenchmarkReport(encode(forgedOutputBudget)), /outputTokenBudget: budget mismatch/);

  const placed = report();
  for (const tier of placed.tiers) for (const run of tier.runs) {
    run.placements = [{ backend: 'vulkan', device: 'RX 7800 XT', processSamples: run.processSamplesExpected }];
  }
  const parsed = parseBenchmarkReport(encode(placed));
  assert.equal(parsed.tiers[0].runs[0].placements[0].device, 'RX 7800 XT');
  const wrongCoverage = report();
  wrongCoverage.tiers[0].runs[0].placements = [{ backend: 'vulkan', device: 'RX 7800 XT', processSamples: 1 }];
  assert.throws(() => parseBenchmarkReport(encode(wrongCoverage)), /process coverage mismatch/);
  const missingDevice = report();
  missingDevice.tiers[0].runs[0].placements = [{ backend: 'vulkan', device: '', processSamples: 2 }];
  assert.throws(() => parseBenchmarkReport(encode(missingDevice)), /Vulkan device is required/);
});

test('coverage and percentile invariants cannot be forged', () => {
  const coverage = report();
  coverage.tiers[0].runs[0].metrics.ttftMs.sampleCount = 1;
  assert.throws(() => parseBenchmarkReport(encode(coverage)), /inconsistent coverage/);
  const ordering = report();
  ordering.tiers[0].runs[0].metrics.ttftMs.p95 = 50;
  assert.throws(() => parseBenchmarkReport(encode(ordering)), /percentile ordering/);
  const source = report();
  source.tiers[0].runs[0].metrics.ttftMs.source = 'estimated';
  assert.throws(() => parseBenchmarkReport(encode(source)), /invalid source/);
  const mislabeled = report();
  mislabeled.tiers[0].runs[0].metrics.prefillTokensPerSecond.source = 'measured';
  assert.throws(() => parseBenchmarkReport(encode(mislabeled)), /expected derived/);
});

test('declared cache coverage and process boundaries cannot be omitted', () => {
  const missingWarm = report();
  missingWarm.tiers[0].runs.pop();
  assert.throws(() => parseBenchmarkReport(encode(missingWarm)), /missing declared cache mode/);
  const wrongProcesses = report();
  const cold = wrongProcesses.tiers[0].runs[0];
  cold.processSamplesExpected = 1;
  for (const name of ['peakRamBytes', 'steadyRamBytes', 'deviceVramPeakUsedBytes', 'deviceVramSteadyUsedBytes', 'modelLoadMs', 'loadWallMs', 'unloadProcessMs']) {
    cold.metrics[name].sampleCount = 1;
    cold.metrics[name].expectedCount = 1;
  }
  assert.throws(() => parseBenchmarkReport(encode(wrongProcesses)), /process sample expectation mismatch/);
  const wrongMode = report();
  wrongMode.workload.responseMode = 'unknown';
  assert.throws(() => parseBenchmarkReport(encode(wrongMode)), /invalid mode/);
});
