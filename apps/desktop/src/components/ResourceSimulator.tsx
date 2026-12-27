import React, { useState } from "react";
import type { HardwarePassport, PerformanceSnapshot } from "../../../../packages/contracts/enums.generated";
import type { BenchmarkReport } from "../benchmark";
import type { InferenceSettings, LocalModel } from "../models/plan";
import { simulateResources, type BenchmarkCacheMode, type SimulatorRow } from "../models/simulator";
import { formatGib } from "../performance";

const displayValue = (row: SimulatorRow, value: number | null) => {
  if (value === null) return "—";
  if (row.unit === "bytes") return formatGib(String(value));
  if (row.unit === "mib") return `${value.toFixed(2)} MiB`;
  if (row.unit === "ms") return `${value} мс`;
  return value.toFixed(2);
};

export function ResourceSimulator({ model, hardware, settings, snapshot, nowMs, benchmarkReport }: {
  model: LocalModel | null;
  hardware: HardwarePassport | null;
  settings: InferenceSettings;
  snapshot: PerformanceSnapshot | null;
  nowMs?: number;
  benchmarkReport?: BenchmarkReport | null;
}) {
  const [cacheMode, setCacheMode] = useState<BenchmarkCacheMode>("warm");
  const simulation = simulateResources(model, hardware, settings, snapshot, nowMs, benchmarkReport ? { report: benchmarkReport, cacheMode } : null);
  const guidance = simulation.calibration.status === "unknown"
    ? "Выберите и зарегистрируйте GGUF, обновите аппаратный паспорт и выполните генерацию с целевым контекстом, backend и GPU-слоями. До matching snapshot measured-значения недоступны."
    : simulation.calibration.status === "stale"
      ? "Snapshot старше 10 минут. Выполните новый замер в Performance Inspector; stale-значения не применяются автоматически."
      : null;
  return <section className="resource-simulator" aria-label="Resource Simulator" data-testid="resource-simulator">
    <h4>Resource Simulator · <span data-calibration-status={simulation.calibration.status}>{simulation.calibration.status}</span></h4>
    {benchmarkReport && <div className="benchmark-cache" aria-label="Benchmark cache">
      <span>Benchmark cache:</span>
      {(["cold", "warm"] as const).map(mode => <button type="button" key={mode} aria-pressed={cacheMode === mode} onClick={() => setCacheMode(mode)}>{mode}</button>)}
    </div>}
    <p>Цель: контекст {simulation.target.context} · GPU-слои {simulation.target.gpuLayers} · {simulation.target.source === "recommended" ? "рекомендованный профиль" : "текущая конфигурация"}.</p>
    <p className="muted">{simulation.calibration.source === "benchmark" ? `Источник: validated Benchmark report · ${cacheMode}. ` : "Источник: live PerformanceSnapshot. "}{simulation.calibration.reason}</p>
    {guidance&&<p className="muted" data-testid="simulator-guidance" data-status={simulation.calibration.status}>{guidance}</p>}
    <p><a href="#performance-inspector-measurement">Перейти к замеру Performance Inspector</a></p>
    {simulation.warnings.length > 0 && <div aria-live="polite">{simulation.warnings.map(warning =>
      <p className="warning" role="alert" key={warning.id} data-warning-id={warning.id}>{warning.message}</p>)}
    </div>}
    <table>
      <thead><tr><th>Метрика</th><th>Статус</th><th>Measured</th><th>Estimated</th></tr></thead>
      <tbody>{simulation.rows.map(row => <tr key={row.id} data-metric-id={row.id} data-status={row.status} title={row.reason}>
        <th scope="row">{row.label}</th><td>{row.status}</td>
        <td>{displayValue(row, row.measured)}</td><td>{displayValue(row, row.estimated)}</td>
      </tr>)}</tbody>
    </table>
    <small>Measured — fresh matching native PerformanceSnapshot или validated Benchmark report с actual placement и полным coverage. Estimated — conservative inferencePlan, не измерение. Benchmark derived values подписаны derived; worker RAM не подменяет system RAM. Live и Benchmark measured sources не смешиваются. Stale и unknown не используются для автоматического применения профиля.</small>
  </section>;
}
