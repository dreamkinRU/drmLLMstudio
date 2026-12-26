import type { HardwarePassport, PerformanceSnapshot } from "../../../../packages/contracts/enums.generated";
import type { BenchmarkMetricName, BenchmarkReport, BenchmarkRun, BenchmarkStats } from "../benchmark";
import { inferencePlan, type InferenceSettings, type LocalModel } from "./plan";

export const SIMULATOR_STALE_MS = 10 * 60 * 1000;
const MIB = 1048576;

export type EvidenceStatus = "measured" | "estimated" | "unknown" | "stale";
export type BenchmarkCacheMode = "cold" | "warm";
export type BenchmarkCalibrationSource = { report: BenchmarkReport; cacheMode: BenchmarkCacheMode };
export type SimulatorRow = {
  id: string;
  label: string;
  unit: "bytes" | "mib" | "ms" | "rate";
  status: EvidenceStatus;
  measured: number | null;
  estimated: number | null;
  reason: string;
};
export type SimulatorWarning = { id: string; message: string };
export type ResourceSimulation = {
  calibration: { status: EvidenceStatus; reason: string; source?: "live" | "benchmark"; cacheMode?: BenchmarkCacheMode };
  target: { context: number; gpuLayers: number; source: "recommended" | "configured" };
  rows: SimulatorRow[];
  warnings: SimulatorWarning[];
};

const finite = (value: number | null | undefined) =>
  typeof value === "number" && Number.isFinite(value) && value >= 0 ? value : null;
const bytes = (value: string | null | undefined) => {
  if (!value || !/^(0|[1-9][0-9]*)$/.test(value)) return null;
  const parsed = Number(value);
  return Number.isSafeInteger(parsed) && parsed >= 0 ? parsed : null;
};
const mib = (value: number | null) => value === null ? null : value / MIB;

type Calibration = { status: EvidenceStatus; reason: string; matching: boolean; source?: "live" | "benchmark"; cacheMode?: BenchmarkCacheMode };
type BenchmarkCalibration = { calibration: Calibration; run: BenchmarkRun | null };

function calibrationFor(
  model: LocalModel | null,
  hardware: HardwarePassport | null,
  settings: InferenceSettings,
  snapshot: PerformanceSnapshot | null,
  target: { context: number; gpuLayers: number },
  nowMs: number,
): Calibration {
  if (!model || !hardware || !snapshot) {
    return { status: "unknown", reason: "Нет модели, аппаратного паспорта или snapshot Performance Inspector.", matching: false };
  }
  if (snapshot.modelSha256 !== model.sha256) {
    return { status: "unknown", reason: "Snapshot относится к другому SHA-256 модели.", matching: false };
  }
  if (snapshot.contextLength !== target.context) {
    return { status: "unknown", reason: `Snapshot контекст ${snapshot.contextLength ?? "unknown"} не совпадает с целевым ${target.context}.`, matching: false };
  }
  if (snapshot.gpuLayers !== target.gpuLayers) {
    return { status: "unknown", reason: `Snapshot GPU-sлои ${snapshot.gpuLayers ?? "unknown"} не совпадают с целевыми ${target.gpuLayers}.`, matching: false };
  }
  const actualBackend = snapshot.backend;
  const backendMatches = settings.backend === "auto"
    ? actualBackend === "cpu" || actualBackend === "vulkan"
    : actualBackend === settings.backend;
  if (!backendMatches) {
    return { status: "unknown", reason: "Backend snapshot не совпадает с целевой конфигурацией.", matching: false };
  }
  if (actualBackend === "vulkan") {
    const deviceMatches = !!snapshot.device && (hardware.gpus ?? []).some(gpu =>
      !gpu.software && gpu.name === snapshot.device);
    if (!deviceMatches) {
      return { status: "unknown", reason: "GPU из snapshot не подтверждён аппаратным паспортом.", matching: false };
    }
  }
  const sampledAt = finite(snapshot.sampledAtUnixMs);
  if (sampledAt === null || !Number.isSafeInteger(sampledAt) || !Number.isSafeInteger(nowMs)) {
    return { status: "unknown", reason: "Время native snapshot неизвестно.", matching: true };
  }
  const age = nowMs - sampledAt;
  if (age < -5000) {
    return { status: "unknown", reason: "Время snapshot находится в будущем за пределами clock skew.", matching: true };
  }
  if (age > SIMULATOR_STALE_MS) {
    return { status: "stale", reason: `Snapshot старше ${SIMULATOR_STALE_MS / 60000} минут; нужен новый замер.`, matching: true };
  }
  return { status: "measured", reason: "SHA-256, контекст, backend, GPU и GPU-слои совпадают; snapshot свежий.", matching: true };
}

function benchmarkCalibrationFor(
  model: LocalModel | null,
  hardware: HardwarePassport | null,
  settings: InferenceSettings,
  source: BenchmarkCalibrationSource,
  target: { context: number; gpuLayers: number },
  nowMs: number,
): BenchmarkCalibration {
  const result = (status: EvidenceStatus, reason: string, matching: boolean, run: BenchmarkRun | null = null): BenchmarkCalibration => ({
    calibration: { status, reason, matching, source: "benchmark", cacheMode: source.cacheMode }, run,
  });
  if (!model || !hardware) return result("unknown", "Нет модели или аппаратного паспорта для Benchmark report.", false);
  const candidates = source.report.tiers.filter(tier => tier.model.sha256 === model.sha256);
  if (candidates.length !== 1) return result("unknown", "Benchmark report должен содержать ровно один tier с SHA-256 выбранной модели.", false);
  const tier = candidates[0];
  if (tier.settings.context !== target.context) return result("unknown", `Benchmark контекст ${tier.settings.context} не совпадает с целевым ${target.context}.`, false);
  if (tier.settings.gpuLayers !== target.gpuLayers) return result("unknown", `Benchmark GPU-слои ${tier.settings.gpuLayers} не совпадают с целевыми ${target.gpuLayers}.`, false);
  if (tier.settings.threads !== settings.threads) return result("unknown", "Benchmark threads не совпадают с текущей конфигурацией.", false);
  if (tier.settings.outputTokens !== settings.maxNewTokens) return result("unknown", "Benchmark output token limit не совпадает с текущей конфигурацией.", false);
  if (source.report.workload.responseMode !== settings.responseMode) return result("unknown", "Benchmark response mode не совпадает с текущей конфигурацией.", false);
  const requestedBackendMatches = settings.backend === "auto"
    ? ["auto", "cpu", "vulkan"].includes(tier.settings.backend)
    : tier.settings.backend === settings.backend;
  if (!requestedBackendMatches) return result("unknown", "Requested backend Benchmark report не совпадает с целевой конфигурацией.", false);
  const run = tier.runs.find(candidate => candidate.cache === source.cacheMode);
  if (!run) return result("unknown", `Benchmark run ${source.cacheMode} отсутствует.`, false);
  if (run.placements.length !== 1) return result("unknown", "Benchmark run должен иметь один consistent actual placement; legacy/mixed placement не калибрует.", false, run);
  const placement = run.placements[0];
  const actualBackendMatches = settings.backend === "auto"
    ? placement.backend === "cpu" || placement.backend === "vulkan"
    : placement.backend === settings.backend;
  if (!actualBackendMatches) return result("unknown", "Actual backend Benchmark report не совпадает с целевой конфигурацией.", false, run);
  if (tier.settings.backend !== "auto" && tier.settings.backend !== placement.backend) return result("unknown", "Requested и actual backend Benchmark report противоречат друг другу.", false, run);
  if (placement.backend === "vulkan") {
    const hardwareDeviceMatches = (hardware.gpus ?? []).some(gpu => !gpu.software && gpu.name === placement.device);
    const reportDeviceMatches = source.report.environment.gpus.some(gpu => gpu.name === placement.device);
    if (!hardwareDeviceMatches || !reportDeviceMatches) return result("unknown", "Actual GPU Benchmark report не подтверждён report environment и аппаратным паспортом.", false, run);
  }
  const createdMs = Date.parse(source.report.createdUtc);
  if (!Number.isSafeInteger(createdMs) || !Number.isSafeInteger(nowMs)) return result("unknown", "Время Benchmark report неизвестно.", true, run);
  const age = nowMs - createdMs;
  if (age < -5000) return result("unknown", "Время Benchmark report находится в будущем за пределами clock skew.", true, run);
  if (age > SIMULATOR_STALE_MS) return result("stale", `Benchmark report старше ${SIMULATOR_STALE_MS / 60000} минут; нужен новый замер.`, true, run);
  return result("measured", `Benchmark ${source.cacheMode}: SHA-256, контекст, requested/actual backend, GPU, GPU-слои, threads/output/response совпадают; report свежий.`, true, run);
}

function row(
  id: string,
  label: string,
  unit: SimulatorRow["unit"],
  measured: number | null,
  estimated: number | null,
  calibration: Calibration,
): SimulatorRow {
  const usable = calibration.matching && calibration.status !== "unknown" ? measured : null;
  const status: EvidenceStatus = usable !== null
    ? calibration.status === "stale" ? "stale" : "measured"
    : estimated !== null ? "estimated" : calibration.status === "stale" ? "stale" : "unknown";
  return { id, label, unit, status, measured: usable, estimated, reason: calibration.reason };
}

function benchmarkMetricCalibration(calibration: Calibration, stats: BenchmarkStats, name: BenchmarkMetricName): Calibration {
  if (!calibration.matching || calibration.status === "unknown") return calibration;
  if (stats.sampleCount !== stats.expectedCount || stats.median === null) {
    return { ...calibration, status: "unknown", reason: `${name}: неполное Benchmark coverage ${stats.sampleCount}/${stats.expectedCount}; measured value неизвестно.` };
  }
  return { ...calibration, reason: `${name} [${stats.source}]: median=p50=${stats.median}, p95=${stats.p95}, n=${stats.sampleCount}/${stats.expectedCount}; ${calibration.reason}` };
}

export function simulateResources(
  model: LocalModel | null,
  hardware: HardwarePassport | null,
  settings: InferenceSettings,
  snapshot: PerformanceSnapshot | null,
  nowMs = Date.now(),
  benchmarkSource: BenchmarkCalibrationSource | null = null,
): ResourceSimulation {
  const plan = model && hardware ? inferencePlan(model, hardware, settings.backend) : null;
  const configuredLayers = settings.backend === "cpu"
    ? 0
    : settings.gpuLayers === 1024 ? (model?.layers ?? settings.gpuLayers) : settings.gpuLayers;
  const target = plan
    ? { context: plan.context, gpuLayers: plan.gpuLayers, source: "recommended" as const }
    : { context: settings.context, gpuLayers: configuredLayers, source: "configured" as const };
  const liveCalibration = calibrationFor(model, hardware, settings, snapshot, target, nowMs);
  const benchmark = benchmarkSource ? benchmarkCalibrationFor(model, hardware, settings, benchmarkSource, target, nowMs) : null;
  const calibration = benchmark?.calibration ?? liveCalibration;
  const benchmarkMetric = (name: BenchmarkMetricName) => {
    if (!benchmark?.run) return { value: null, calibration };
    const stats = benchmark.run.metrics[name];
    return { value: finite(stats.median), calibration: benchmarkMetricCalibration(calibration, stats, name) };
  };
  const estimatedGpuModel = plan && plan.kv !== null
    ? mib(Math.max(0, plan.vram - (plan.gpuLayers > 0 ? plan.kv : 0)))
    : plan ? mib(0) : null;
  const estimatedHostModel = plan && plan.kv !== null
    ? mib(Math.max(0, plan.ram - (plan.gpuLayers === 0 ? plan.kv : 0)))
    : plan ? mib(plan.ram) : null;
  const gpuBuffer = benchmarkSource ? null : finite(snapshot?.gpuModelBufferMib);
  const hostBuffer = benchmarkSource ? null : finite(snapshot?.hostModelBufferMib);
  const firstToken = benchmarkSource ? benchmarkMetric("ttftMs") : { value: finite(snapshot?.firstTokenMs), calibration: liveCalibration };
  const decodeRate = benchmarkSource ? benchmarkMetric("decodeTokensPerSecond") : { value: finite(snapshot?.decodeTokensPerSecond), calibration: liveCalibration };
  const vramTotal = benchmarkSource ? null : bytes(snapshot?.gpuTotalBytes);
  const vramFree = benchmarkSource ? null : bytes(snapshot?.gpuFreeBytes);
  const ramTotal = benchmarkSource ? null : bytes(snapshot?.ramTotalBytes);
  const ramAvailable = benchmarkSource ? null : bytes(snapshot?.ramAvailableBytes);
  const liveDeviceVram = vramTotal !== null && vramFree !== null && vramFree <= vramTotal && snapshot?.backend === "vulkan"
    ? vramTotal - vramFree
    : null;
  const deviceVram = benchmarkSource ? benchmarkMetric("deviceVramSteadyUsedBytes") : { value: liveDeviceVram, calibration: liveCalibration };
  const systemRam = ramTotal !== null && ramAvailable !== null && ramAvailable <= ramTotal
    ? ramTotal - ramAvailable
    : null;
  const rows = [
    row("gpu-model", "GPU model buffer", "mib", gpuBuffer, estimatedGpuModel, calibration),
    row("host-model", "Host model buffer", "mib", hostBuffer, estimatedHostModel, calibration),
    row("gpu-total", "VRAM процесса, оценка полностью", "bytes", null, plan?.vram ?? null, calibration),
    row("ram-total", "RAM процесса, оценка полностью", "bytes", null, plan?.ram ?? null, calibration),
    row("device-vram", benchmarkSource ? "VRAM устройства, steady median · derived" : "VRAM всего устройства", "bytes", deviceVram.value, null, deviceVram.calibration),
    row("device-ram", "RAM всей системы", "bytes", systemRam, null, calibration),
    row("ttft", "TTFT worker", "ms", firstToken.value, null, firstToken.calibration),
    row("decode", "Decode tokens/s", "rate", decodeRate.value, null, decodeRate.calibration),
  ];
  if (benchmarkSource) {
    const prefillRate = benchmarkMetric("prefillTokensPerSecond");
    const peakVram = benchmarkMetric("deviceVramPeakUsedBytes");
    const peakRam = benchmarkMetric("peakRamBytes");
    const steadyRam = benchmarkMetric("steadyRamBytes");
    rows.push(
      row("prefill", "Prefill tokens/s · derived", "rate", prefillRate.value, null, prefillRate.calibration),
      row("device-vram-peak", "VRAM устройства, peak median · derived", "bytes", peakVram.value, null, peakVram.calibration),
      row("worker-ram-peak", "Worker RAM, peak median", "bytes", peakRam.value, null, peakRam.calibration),
      row("worker-ram-steady", "Worker RAM, steady median", "bytes", steadyRam.value, null, steadyRam.calibration),
    );
  }
  const warnings: SimulatorWarning[] = [];
  if (calibration.status === "stale") {
    warnings.push({ id: "stale", message: calibration.reason });
  } else if (calibration.status === "unknown") {
    warnings.push({ id: "unknown", message: `Калибровка unknown: ${calibration.reason}` });
  }
  for (const [id, label, measured, estimated] of [
    ["gpu-model", "GPU model buffer", gpuBuffer, estimatedGpuModel],
    ["host-model", "Host model buffer", hostBuffer, estimatedHostModel],
  ] as const) {
    if (calibration.status === "measured" && measured !== null && estimated !== null && estimated > 0) {
      const variance = (measured - estimated) / estimated;
      if (variance > 0.2) {
        warnings.push({
          id: `${id}-variance`,
          message: `${label}: факт на ${(variance * 100).toFixed(1)}% выше оценки. Профиль не применяется автоматически; нужен новый замер.`,
        });
      }
    }
  }
  if (calibration.status === "measured" && liveDeviceVram !== null && vramFree !== null && plan && plan.vram > vramFree) {
    warnings.push({
      id: "vram-budget",
      message: "Оценка VRAM процесса превышает свободную VRAM в matching snapshot. Уменьшите контекст или GPU-слои и повторите замер.",
    });
  }
  return { calibration, target, rows, warnings };
}
