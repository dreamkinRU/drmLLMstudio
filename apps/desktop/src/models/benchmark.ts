export const BENCHMARK_REPORT_SCHEMA = "drm.benchmark-lab.report.v1";
export const turnBenchmarkMetricNames = ["ttftMs", "prefillMs", "decodeMs", "decodeTokensPerSecond", "prefillTokensPerSecond"] as const;
export const processBenchmarkMetricNames = ["peakRamBytes", "steadyRamBytes", "deviceVramPeakUsedBytes", "deviceVramSteadyUsedBytes", "modelLoadMs", "loadWallMs", "unloadProcessMs"] as const;
export const benchmarkMetricNames = [...turnBenchmarkMetricNames, ...processBenchmarkMetricNames] as const;

export type BenchmarkMetricName = typeof benchmarkMetricNames[number];
export type BenchmarkStats = {
  sampleCount: number;
  expectedCount: number;
  median: number | null;
  p50: number | null;
  p95: number | null;
  min: number | null;
  max: number | null;
  source: "measured" | "derived";
  status: "UNKNOWN" | "PARTIAL" | "MEASURED";
};
export type BenchmarkPlacement = { backend: "cpu" | "vulkan"; device: string; processSamples: number };
export type BenchmarkRun = {
  cache: "cold" | "warm";
  turnSamplesExpected: number;
  processSamplesExpected: number;
  status: "MEASURED_COMPLETE" | "MEASURED_PARTIAL";
  placements: BenchmarkPlacement[];
  metrics: Record<BenchmarkMetricName, BenchmarkStats>;
};
export type BenchmarkReport = {
  schema: typeof BENCHMARK_REPORT_SCHEMA;
  suiteVersion: 1;
  status: "MEASURED_COMPLETE" | "MEASURED_PARTIAL";
  sourceSha: string;
  createdUtc: string;
  environment: {
    os: string;
    osBuild: string;
    powerShell: string;
    webView2: string;
    cpu: string;
    ramBytes: number;
    gpus: { name: string; driverVersion: string }[];
    thermal: string;
  };
  workload: {
    promptSha256: string[];
    promptBytes: number[];
    seed: number;
    sampling: { temperature: number; topK: number; topP: number; repeatPenalty: number };
    responseMode: string;
    repetitions: number;
    warmupRepetitions: number;
    cacheModes: string[];
    plannedTurns: number | null;
    outputTokenBudget: number | null;
    percentileMethod: string;
  };
  worker: { sha256: string; wireVersion: number };
  tiers: {
    tier: "small" | "medium" | "large";
    model: { sha256: string; bytes: number };
    settings: { backend: string; context: number; outputTokens: number; threads: number; gpuLayers: number };
    runs: BenchmarkRun[];
  }[];
};

type ObjectValue = Record<string, unknown>;

const objectValue = (value: unknown, path: string): ObjectValue => {
  if (typeof value !== "object" || value === null || Array.isArray(value)) throw new Error(`${path}: expected object`);
  return value as ObjectValue;
};
const stringValue = (value: unknown, path: string, max = 256): string => {
  if (typeof value !== "string" || value.length === 0 || value.length > max) throw new Error(`${path}: invalid string`);
  return value;
};
const optionalMetadataString = (value: unknown, path: string): string => value === undefined ? "NOT_CAPTURED" : stringValue(value, path, 128);
const optionalBudgetNumber = (value: unknown, path: string, max: number): number | null => value === undefined ? null : numberValue(value, path, 1, max, true);
const numberValue = (value: unknown, path: string, min: number, max: number, integer = false): number => {
  if (typeof value !== "number" || !Number.isFinite(value) || value < min || value > max || (integer && !Number.isSafeInteger(value))) throw new Error(`${path}: invalid number`);
  return value;
};
const hashValue = (value: unknown, path: string, length: 40 | 64): string => {
  const text = stringValue(value, path, length);
  if (!new RegExp(`^[0-9a-f]{${length}}$`).test(text)) throw new Error(`${path}: invalid lowercase hash`);
  return text;
};
const nullableNumber = (value: unknown, path: string): number | null => {
  if (value === null) return null;
  return numberValue(value, path, 0, Number.MAX_SAFE_INTEGER);
};

const parseStats = (value: unknown, path: string, expectedCount: number): BenchmarkStats => {
  const stats = objectValue(value, path);
  const sampleCount = numberValue(stats.sampleCount, `${path}.sampleCount`, 0, expectedCount, true);
  if (numberValue(stats.expectedCount, `${path}.expectedCount`, 1, Number.MAX_SAFE_INTEGER, true) !== expectedCount) throw new Error(`${path}.expectedCount: mismatch`);
  const source = stringValue(stats.source, `${path}.source`, 16);
  if (source !== "measured" && source !== "derived") throw new Error(`${path}.source: invalid source`);
  const median = nullableNumber(stats.median, `${path}.median`);
  const p50 = nullableNumber(stats.p50, `${path}.p50`);
  const p95 = nullableNumber(stats.p95, `${path}.p95`);
  const min = nullableNumber(stats.min, `${path}.min`);
  const max = nullableNumber(stats.max, `${path}.max`);
  const expectedStatus = sampleCount === 0 ? "UNKNOWN" : sampleCount === expectedCount ? "MEASURED" : "PARTIAL";
  if (stats.status !== expectedStatus) throw new Error(`${path}.status: inconsistent coverage`);
  if (sampleCount === 0) {
    if ([median, p50, p95, min, max].some(value => value !== null)) throw new Error(`${path}: unknown metrics must be null`);
  } else {
    if (median === null || p50 === null || p95 === null || min === null || max === null) throw new Error(`${path}: measured values are incomplete`);
    if (median !== p50 || min > median || median > p95 || p95 > max) throw new Error(`${path}: inconsistent percentile ordering`);
  }
  return { sampleCount, expectedCount, median, p50, p95, min, max, source, status: expectedStatus };
};

const parseRun = (value: unknown, path: string): BenchmarkRun => {
  const run = objectValue(value, path);
  const cache = stringValue(run.cache, `${path}.cache`, 8);
  if (cache !== "cold" && cache !== "warm") throw new Error(`${path}.cache: invalid cache mode`);
  const turnSamplesExpected = numberValue(run.turnSamplesExpected, `${path}.turnSamplesExpected`, 1, 20, true);
  const processSamplesExpected = numberValue(run.processSamplesExpected, `${path}.processSamplesExpected`, 1, 20, true);
  const metricsValue = objectValue(run.metrics, `${path}.metrics`);
  const metrics = {} as Record<BenchmarkMetricName, BenchmarkStats>;
  for (const name of turnBenchmarkMetricNames) {
    metrics[name] = parseStats(metricsValue[name], `${path}.metrics.${name}`, turnSamplesExpected);
    const expectedSource = name === "prefillTokensPerSecond" ? "derived" : "measured";
    if (metrics[name].source !== expectedSource) throw new Error(`${path}.metrics.${name}.source: expected ${expectedSource}`);
  }
  for (const name of processBenchmarkMetricNames) {
    metrics[name] = parseStats(metricsValue[name], `${path}.metrics.${name}`, processSamplesExpected);
    const expectedSource = name === "deviceVramPeakUsedBytes" || name === "deviceVramSteadyUsedBytes" ? "derived" : "measured";
    if (metrics[name].source !== expectedSource) throw new Error(`${path}.metrics.${name}.source: expected ${expectedSource}`);
  }
  const placements: BenchmarkPlacement[] = [];
  if (run.placements !== undefined) {
    if (!Array.isArray(run.placements) || run.placements.length < 1 || run.placements.length > 20) throw new Error(`${path}.placements: invalid inventory`);
    const placementKeys = new Set<string>();
    for (const [index, value] of run.placements.entries()) {
      const placementPath = `${path}.placements[${index}]`;
      const placement = objectValue(value, placementPath);
      const backend = stringValue(placement.backend, `${placementPath}.backend`, 16);
      if (backend !== "cpu" && backend !== "vulkan") throw new Error(`${placementPath}.backend: invalid backend`);
      if (typeof placement.device !== "string" || placement.device.length > 128) throw new Error(`${placementPath}.device: invalid device`);
      if (backend === "vulkan" && placement.device.length === 0) throw new Error(`${placementPath}.device: Vulkan device is required`);
      const processSamples = numberValue(placement.processSamples, `${placementPath}.processSamples`, 1, 20, true);
      const key = `${backend}/${placement.device}`;
      if (placementKeys.has(key)) throw new Error(`${placementPath}: duplicate placement`);
      placementKeys.add(key);
      placements.push({ backend, device: placement.device, processSamples });
    }
    if (placements.reduce((sum, placement) => sum + placement.processSamples, 0) !== processSamplesExpected) throw new Error(`${path}.placements: process coverage mismatch`);
  }
  const complete = benchmarkMetricNames.every(name => metrics[name].status === "MEASURED");
  const status = complete ? "MEASURED_COMPLETE" : "MEASURED_PARTIAL";
  if (run.status !== status) throw new Error(`${path}.status: inconsistent run coverage`);
  return { cache, turnSamplesExpected, processSamplesExpected, status, placements, metrics };
};

export function parseBenchmarkReport(text: string): BenchmarkReport {
  let decoded: unknown;
  try {
    decoded = JSON.parse(text);
  } catch {
    throw new Error("benchmark report: invalid JSON");
  }
  const report = objectValue(decoded, "benchmark report");
  if (report.schema !== BENCHMARK_REPORT_SCHEMA || report.suiteVersion !== 1) throw new Error("benchmark report: unsupported schema or version");
  if (report.status !== "MEASURED_COMPLETE" && report.status !== "MEASURED_PARTIAL") throw new Error("benchmark report: report is not measured");
  const sourceSha = hashValue(report.sourceSha, "benchmark report.sourceSha", 40);
  const createdUtc = stringValue(report.createdUtc, "benchmark report.createdUtc", 64);
  if (!Number.isFinite(Date.parse(createdUtc))) throw new Error("benchmark report.createdUtc: invalid date");
  const environmentValue = objectValue(report.environment, "benchmark report.environment");
  const gpusValue = environmentValue.gpus;
  if (!Array.isArray(gpusValue) || gpusValue.length === 0 || gpusValue.length > 16) throw new Error("benchmark report.environment.gpus: invalid inventory");
  const gpus = gpusValue.map((value, index) => {
    const gpu = objectValue(value, `benchmark report.environment.gpus[${index}]`);
    return { name: stringValue(gpu.name, `benchmark report.environment.gpus[${index}].name`, 128), driverVersion: stringValue(gpu.driverVersion, `benchmark report.environment.gpus[${index}].driverVersion`, 128) };
  });
  const environment = {
    os: stringValue(environmentValue.os, "benchmark report.environment.os"),
    osBuild: optionalMetadataString(environmentValue.osBuild, "benchmark report.environment.osBuild"),
    powerShell: optionalMetadataString(environmentValue.powerShell, "benchmark report.environment.powerShell"),
    webView2: optionalMetadataString(environmentValue.webView2, "benchmark report.environment.webView2"),
    cpu: stringValue(environmentValue.cpu, "benchmark report.environment.cpu"),
    ramBytes: numberValue(environmentValue.ramBytes, "benchmark report.environment.ramBytes", 1, Number.MAX_SAFE_INTEGER, true),
    gpus,
    thermal: stringValue(environmentValue.thermal, "benchmark report.environment.thermal", 64),
  };
  const workloadValue = objectValue(report.workload, "benchmark report.workload");
  if (!Array.isArray(workloadValue.promptSha256) || workloadValue.promptSha256.length < 1 || workloadValue.promptSha256.length > 16) throw new Error("benchmark report.workload.promptSha256: invalid prompts");
  const promptSha256 = workloadValue.promptSha256.map((value, index) => hashValue(value, `benchmark report.workload.promptSha256[${index}]`, 64));
  if (!Array.isArray(workloadValue.promptBytes) || workloadValue.promptBytes.length !== promptSha256.length) throw new Error("benchmark report.workload.promptBytes: length mismatch");
  const promptBytes = workloadValue.promptBytes.map((value, index) => numberValue(value, `benchmark report.workload.promptBytes[${index}]`, 1, 128 * 1024, true));
  const samplingValue = objectValue(workloadValue.sampling, "benchmark report.workload.sampling");
  const sampling = {
    temperature: numberValue(samplingValue.temperature, "benchmark report.workload.sampling.temperature", 0, 2),
    topK: numberValue(samplingValue.topK, "benchmark report.workload.sampling.topK", 0, 256, true),
    topP: numberValue(samplingValue.topP, "benchmark report.workload.sampling.topP", 0, 1),
    repeatPenalty: numberValue(samplingValue.repeatPenalty, "benchmark report.workload.sampling.repeatPenalty", 0, 2),
  };
  if (numberValue(workloadValue.seed, "benchmark report.workload.seed", 0, 0, true) !== 0) throw new Error("benchmark report.workload.seed: only zero is supported");
  const repetitions = numberValue(workloadValue.repetitions, "benchmark report.workload.repetitions", 1, 20, true);
  const warmupRepetitions = numberValue(workloadValue.warmupRepetitions, "benchmark report.workload.warmupRepetitions", 0, 5, true);
  if (!Array.isArray(workloadValue.cacheModes) || workloadValue.cacheModes.length < 1 || workloadValue.cacheModes.length > 2 || workloadValue.cacheModes.some(mode => mode !== "cold" && mode !== "warm") || new Set(workloadValue.cacheModes).size !== workloadValue.cacheModes.length) throw new Error("benchmark report.workload.cacheModes: invalid modes");
  const cacheModes = workloadValue.cacheModes as string[];
  const responseMode = stringValue(workloadValue.responseMode, "benchmark report.workload.responseMode", 32);
  if (responseMode !== "model_default" && responseMode !== "fast") throw new Error("benchmark report.workload.responseMode: invalid mode");
  const workload = {
    promptSha256,
    promptBytes,
    seed: 0,
    sampling,
    responseMode,
    repetitions,
    warmupRepetitions,
    cacheModes,
    plannedTurns: optionalBudgetNumber(workloadValue.plannedTurns, "benchmark report.workload.plannedTurns", 64),
    outputTokenBudget: optionalBudgetNumber(workloadValue.outputTokenBudget, "benchmark report.workload.outputTokenBudget", 131072),
    percentileMethod: stringValue(workloadValue.percentileMethod, "benchmark report.workload.percentileMethod", 128),
  };
  if (!workload.percentileMethod.includes("nearest-rank") || !workload.percentileMethod.includes("median=p50")) throw new Error("benchmark report.workload.percentileMethod: unsupported method");
  const workerValue = objectValue(report.worker, "benchmark report.worker");
  const worker = { sha256: hashValue(workerValue.sha256, "benchmark report.worker.sha256", 64), wireVersion: numberValue(workerValue.wireVersion, "benchmark report.worker.wireVersion", 2, 2, true) };
  if (!Array.isArray(report.tiers) || report.tiers.length < 1 || report.tiers.length > 3) throw new Error("benchmark report.tiers: expected one to three small/medium/large tiers");
  const tierNames = new Set<string>();
  const cacheNames = new Set<string>();
  const tiers = report.tiers.map((value, tierIndex) => {
    const path = `benchmark report.tiers[${tierIndex}]`;
    const tier = objectValue(value, path);
    const name = stringValue(tier.tier, `${path}.tier`, 8);
    if (name !== "small" && name !== "medium" && name !== "large") throw new Error(`${path}.tier: invalid tier`);
    if (tierNames.has(name)) throw new Error(`${path}.tier: duplicate tier`);
    tierNames.add(name);
    const modelValue = objectValue(tier.model, `${path}.model`);
    const model = { sha256: hashValue(modelValue.sha256, `${path}.model.sha256`, 64), bytes: numberValue(modelValue.bytes, `${path}.model.bytes`, 1, Number.MAX_SAFE_INTEGER, true) };
    const settingsValue = objectValue(tier.settings, `${path}.settings`);
    const settings = {
      backend: stringValue(settingsValue.backend, `${path}.settings.backend`, 16),
      context: numberValue(settingsValue.context, `${path}.settings.context`, 1024, 32768, true),
      outputTokens: numberValue(settingsValue.outputTokens, `${path}.settings.outputTokens`, 1, 16384, true),
      threads: numberValue(settingsValue.threads, `${path}.settings.threads`, 1, 256, true),
      gpuLayers: numberValue(settingsValue.gpuLayers, `${path}.settings.gpuLayers`, 1, 1024, true),
    };
    if (!["auto", "cpu", "vulkan"].includes(settings.backend) || settings.outputTokens >= settings.context) throw new Error(`${path}.settings: invalid worker settings`);
    if (!Array.isArray(tier.runs) || tier.runs.length < 1 || tier.runs.length > 2) throw new Error(`${path}.runs: invalid runs`);
    const runs = tier.runs.map((runValue, runIndex) => {
      const run = parseRun(runValue, `${path}.runs[${runIndex}]`);
      const key = `${name}/${run.cache}`;
      if (cacheNames.has(key)) throw new Error(`${path}.runs: duplicate tier/cache`);
      cacheNames.add(key);
      if (!cacheModes.includes(run.cache)) throw new Error(`${path}.runs: cache mode absent from workload`);
      if (run.turnSamplesExpected !== repetitions) throw new Error(`${path}.runs: repetition mismatch`);
      const expectedProcesses = run.cache === "cold" ? repetitions : 1;
      if (run.processSamplesExpected !== expectedProcesses) throw new Error(`${path}.runs: process sample expectation mismatch`);
      return run;
    });
    if (runs.length !== cacheModes.length || cacheModes.some(mode => !runs.some(run => run.cache === mode))) throw new Error(`${path}.runs: missing declared cache mode`);
    return { tier: name as "small" | "medium" | "large", model, settings, runs };
  });
  if (tierNames.size !== tiers.length) throw new Error("benchmark report.tiers: duplicate tier");
  const computedTurns = tiers.reduce((sum, tier) => sum + tier.runs.length * (repetitions + warmupRepetitions), 0);
  const computedOutputTokens = tiers.reduce((sum, tier) => sum + tier.runs.length * (repetitions + warmupRepetitions) * tier.settings.outputTokens, 0);
  if (workload.plannedTurns !== null && workload.plannedTurns !== computedTurns) throw new Error("benchmark report.workload.plannedTurns: budget mismatch");
  if (workload.outputTokenBudget !== null && workload.outputTokenBudget !== computedOutputTokens) throw new Error("benchmark report.workload.outputTokenBudget: budget mismatch");
  const complete = tiers.every(tier => tier.runs.every(run => run.status === "MEASURED_COMPLETE"));
  const status = complete ? "MEASURED_COMPLETE" : "MEASURED_PARTIAL";
  if (report.status !== status) throw new Error("benchmark report.status: inconsistent total coverage");
  return { schema: BENCHMARK_REPORT_SCHEMA, suiteVersion: 1, status, sourceSha, createdUtc, environment, workload, worker, tiers };
}
