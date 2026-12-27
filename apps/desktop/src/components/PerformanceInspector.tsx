import React, { useState } from "react";
import type { HardwarePassport, PerformanceSnapshot } from "../../../../packages/contracts/enums.generated";
import type { BenchmarkReport } from "../benchmark";
import type { InferenceSettings, LocalModel } from "../models/plan";
import { formatGib, measuredNumber, performanceRam, performanceVram, performanceWarnings } from "../performance";
import { BenchmarkLab } from "./BenchmarkLab";
import { ResourceSimulator } from "./ResourceSimulator";

const milliseconds = (value: number | null) => {
  const measured = measuredNumber(value);
  return measured === null ? "—" : `${measured} мс`;
};

export function PerformanceInspector({ snapshot, model, hardware, settings }: {
  snapshot: PerformanceSnapshot | null;
  model: LocalModel | null;
  hardware: HardwarePassport | null;
  settings: InferenceSettings;
}) {
  const [benchmarkReport, setBenchmarkReport] = useState<BenchmarkReport | null>(null);
  const vram = performanceVram(snapshot);
  const ram = performanceRam(snapshot);
  const rate = measuredNumber(snapshot?.decodeTokensPerSecond ?? null);
  const tokens = measuredNumber(snapshot?.generatedTokens ?? null);
  const warnings = performanceWarnings(snapshot);
  return <div id="performance-inspector-measurement" tabIndex={-1} className="hardware-detail" data-testid="performance-inspector">
    {warnings.length > 0 && <div aria-live="polite">{warnings.map(warning => <p className="warning" role="alert" key={warning.id}>{warning.message}</p>)}</div>}
    <dl>
      <dt>TTFT worker</dt><dd>{milliseconds(snapshot?.firstTokenMs ?? null)}</dd>
      <dt>Prefill / decode</dt><dd>{milliseconds(snapshot?.prefillMs ?? null)} / {milliseconds(snapshot?.decodeMs ?? null)}</dd>
      <dt>Decode tokens/s</dt><dd>{rate === null ? "—" : rate.toFixed(2)}</dd>
      <dt>Сгенерировано токенов</dt><dd>{tokens === null ? "—" : String(tokens)}</dd>
      <dt>VRAM всего устройства</dt><dd>{vram ? `${formatGib(String(vram.used))} / ${formatGib(String(vram.total))}` : "—"}</dd>
      <dt>RAM, снимок Core</dt><dd>{ram ? `${formatGib(String(ram.used))} / ${formatGib(String(ram.total))}` : "—"}</dd>
      <dt>Backend / устройство</dt><dd>{snapshot?.backend ?? "—"} / {snapshot?.device || "—"}</dd>
      <dt>Этап / генерация</dt><dd>{snapshot?.stage ?? "—"} / {snapshot?.generationId ?? "—"}</dd>
    </dl>
    <small>TTFT — first_token_ms/native worker, включая подготовку контекста, не end-to-end latency. Decode tokens/s и VRAM приходят из worker; VRAM относится ко всему устройству. RAM читается Core при запросе snapshot. После завершения показаны последние замеры, неизвестные значения не заменяются оценками.</small>
    <ResourceSimulator model={model} hardware={hardware} settings={settings} snapshot={snapshot} benchmarkReport={benchmarkReport} />
    <BenchmarkLab onReportChange={setBenchmarkReport} />
  </div>;
}
