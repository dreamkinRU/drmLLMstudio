import React from "react";
import type { HardwarePassport, PerformanceSnapshot } from "../../../../packages/contracts/enums.generated";
import type { InferenceSettings, LocalModel } from "../models/plan";
import { simulateResources, type SimulatorRow } from "../models/simulator";
import { formatGib } from "../performance";

const displayValue = (row: SimulatorRow, value: number | null) => {
  if (value === null) return "—";
  if (row.unit === "bytes") return formatGib(String(value));
  if (row.unit === "mib") return `${value.toFixed(2)} MiB`;
  if (row.unit === "ms") return `${value} мс`;
  return value.toFixed(2);
};

export function ResourceSimulator({ model, hardware, settings, snapshot, nowMs }: {
  model: LocalModel | null;
  hardware: HardwarePassport | null;
  settings: InferenceSettings;
  snapshot: PerformanceSnapshot | null;
  nowMs?: number;
}) {
  const simulation = simulateResources(model, hardware, settings, snapshot, nowMs);
  const guidance = simulation.calibration.status === "unknown"
    ? "Выберите и зарегистрируйте GGUF, обновите аппаратный паспорт и выполните генерацию с целевым контекстом, backend и GPU-слоями. До matching snapshot measured-значения недоступны."
    : simulation.calibration.status === "stale"
      ? "Snapshot старше 10 минут. Выполните новый замер в Performance Inspector; stale-значения не применяются автоматически."
      : null;
  return <section className="resource-simulator" aria-label="Resource Simulator" data-testid="resource-simulator">
    <h4>Resource Simulator · <span data-calibration-status={simulation.calibration.status}>{simulation.calibration.status}</span></h4>
    <p>Цель: контекст {simulation.target.context} · GPU-слои {simulation.target.gpuLayers} · {simulation.target.source === "recommended" ? "рекомендованный профиль" : "текущая конфигурация"}.</p>
    <p className="muted">{simulation.calibration.reason}</p>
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
    <small>Measured — только matching native PerformanceSnapshot. Estimated — conservative inferencePlan, не измерение. GPU/Host model buffer исключают transient KV/compute; device-wide VRAM и RAM не атрибутируются процессу. Stale и unknown не используются для автоматического применения профиля.</small>
  </section>;
}
