import React, { useState } from "react";
import { benchmarkMetricNames, parseBenchmarkReport } from "../benchmark";
import type { BenchmarkMetricName, BenchmarkReport, BenchmarkStats } from "../benchmark";
import { formatGib } from "../performance";

const labels: Record<BenchmarkMetricName, string> = {
  ttftMs: "TTFT worker",
  prefillMs: "Prefill",
  decodeMs: "Decode",
  decodeTokensPerSecond: "Decode tokens/s",
  prefillTokensPerSecond: "Prefill tokens/s",
  peakRamBytes: "Peak worker RAM",
  steadyRamBytes: "Steady worker RAM",
  deviceVramPeakUsedBytes: "Peak device VRAM used",
  deviceVramSteadyUsedBytes: "Steady device VRAM used",
  modelLoadMs: "Model load",
  loadWallMs: "Process start → ready",
  unloadProcessMs: "Unload + process exit",
};
const byteMetrics = new Set<BenchmarkMetricName>(["peakRamBytes", "steadyRamBytes", "deviceVramPeakUsedBytes", "deviceVramSteadyUsedBytes"]);
const rateMetrics = new Set<BenchmarkMetricName>(["decodeTokensPerSecond", "prefillTokensPerSecond"]);

const formatValue = (name: BenchmarkMetricName, value: number | null): string => {
  if (value === null) return "—";
  if (byteMetrics.has(name)) return formatGib(String(value));
  if (rateMetrics.has(name)) return value.toFixed(2);
  return `${value.toFixed(0)} мс`;
};

const formatStats = (name: BenchmarkMetricName, stats: BenchmarkStats): string => {
  if (stats.sampleCount === 0) return "—";
  return `${formatValue(name, stats.median)} / ${formatValue(name, stats.p95)} · n=${stats.sampleCount}/${stats.expectedCount}`;
};

export function BenchmarkLab({ onReportChange }: { onReportChange?: (report: BenchmarkReport | null) => void }) {
  const [report, setReport] = useState<BenchmarkReport | null>(null);
  const [fileName, setFileName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const importReport = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) return;
    setReport(null);
    setFileName("");
    setError(null);
    onReportChange?.(null);
    try {
      if (file.size > 1024 * 1024) throw new Error("Файл больше 1 МиБ");
      const parsed = parseBenchmarkReport(await file.text());
      setReport(parsed);
      onReportChange?.(parsed);
      setFileName(file.name);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      event.target.value = "";
    }
  };
  return <section className="benchmark-lab" data-testid="benchmark-lab" aria-label="Benchmark Lab">
    <h3>Benchmark Lab · versioned measured suite</h3>
    <label>Импорт measured report JSON
      <input type="file" accept=".json,application/json" aria-label="Импорт Benchmark Lab report" onChange={event => void importReport(event)} />
    </label>
    <small>Локальный импорт без network и автозапуска inference. В таблице: median / p95 и фактическое покрытие samples. Derived values отдельно подписаны; unknown остаётся «—».</small>
    {error && <p role="alert" className="warning">Не удалось импортировать отчёт: {error}</p>}
    {!report && !error && <p className="muted">Отчёт не импортирован. Компонент не выполняет физические замеры.</p>}
    {report && <>
      <p className={report.status === "MEASURED_COMPLETE" ? "" : "warning"}>
        {fileName} · suite v{report.suiteVersion} · {report.status === "MEASURED_COMPLETE" ? "полное покрытие" : "неполное покрытие"}
      </p>
      <dl>
        <dt>Source SHA</dt><dd><code>{report.sourceSha}</code></dd>
        <dt>Worker SHA-256 / wire</dt><dd><code>{report.worker.sha256}</code> / v{report.worker.wireVersion}</dd>
        <dt>Environment</dt><dd>{report.environment.os} · {report.environment.cpu} · {report.environment.gpus.map(gpu => `${gpu.name} (${gpu.driverVersion})`).join(", ")}</dd>
        <dt>OS build / PowerShell</dt><dd>{report.environment.osBuild} · {report.environment.powerShell}</dd>
        <dt>WebView2</dt><dd>{report.environment.webView2}</dd>
        <dt>Workload</dt><dd>seed={report.workload.seed} · temp={report.workload.sampling.temperature} · topK={report.workload.sampling.topK} · topP={report.workload.sampling.topP} · repeat={report.workload.sampling.repeatPenalty} · repetitions={report.workload.repetitions} · warmup={report.workload.warmupRepetitions} · turns={report.workload.plannedTurns ?? "NOT_CAPTURED"} · outputBudget={report.workload.outputTokenBudget ?? "NOT_CAPTURED"}</dd>
        <dt>Method</dt><dd>{report.workload.percentileMethod}</dd>
        <dt>Thermal</dt><dd>{report.environment.thermal}</dd>
      </dl>
      {report.tiers.map(tier => <article key={tier.tier} className="history-list">
        <h4>{tier.tier} · <code>{tier.model.sha256}</code></h4>
        <p className="muted">GGUF bytes={tier.model.bytes} · backend={tier.settings.backend} · context={tier.settings.context} · output={tier.settings.outputTokens} · threads={tier.settings.threads} · gpuLayers={tier.settings.gpuLayers}</p>
        {tier.runs.map(run => <section key={run.cache}>
          <h5>{run.cache} · {run.status} · turns={run.turnSamplesExpected} · processes={run.processSamplesExpected}</h5>
          <p className="muted">Actual placement: {run.placements.length === 0 ? "NOT_CAPTURED" : run.placements.map(placement => `${placement.backend}/${placement.device || "—"} (n=${placement.processSamples})`).join("; ")}</p>
          <dl>{benchmarkMetricNames.map(name => <React.Fragment key={name}>
            <dt>{labels[name]} · {run.metrics[name].source}</dt>
            <dd>{formatStats(name, run.metrics[name])}</dd>
          </React.Fragment>)}</dl>
        </section>)}
      </article>)}
    </>}
  </section>;
}
