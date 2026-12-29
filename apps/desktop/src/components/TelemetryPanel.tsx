import React, { useEffect, useState } from "react";
import type { HardwarePassport, PerformanceSnapshot } from "../../../../packages/contracts/enums.generated";
import { performanceRam, performanceVram } from "../performance";
import { ResourceGraph } from "./ResourceGraph";

// Local copy of the RAM usage projection: the frontend architecture graph
// forbids a components -> visual edge, so visual/hardware is not imported here.
function ramUsagePercent(h: HardwarePassport | null): number | null {
  if (!h || h.ramTotalBytes === null || h.ramAvailableBytes === null) return null;
  const total = Number(h.ramTotalBytes), free = Number(h.ramAvailableBytes);
  return Number.isFinite(total) && Number.isFinite(free) && total > 0 && free >= 0 && free <= total
    ? (total - free) / total * 100
    : null;
}

// Telemetry DTO per owner decision #506: value, unit, timestamp, source, quality, deviceId.
export type TelemetryQuality = "measured" | "estimated" | "unknown" | "stale";
export type TelemetryValue = {
  value: number;
  unit: string;
  timestamp: string;
  source: string;
  quality: TelemetryQuality;
  deviceId?: string;
};

const qualityLabel: Record<TelemetryQuality, string> = {
  measured: "измерено",
  estimated: "оценка",
  unknown: "неизвестно",
  stale: "устарело",
};

export function TemperatureCard({ label, sensor, icon = "thermometer" }: { label: string; sensor?: TelemetryValue; icon?: "thermometer" }) {
  const quality: TelemetryQuality = sensor?.quality ?? "unknown";
  return (
    <div className="temp-card" data-testid={`temp-${label.includes("CPU") ? "cpu" : "gpu"}`} data-quality={quality}>
      <span className="metric-label">{label}</span>
      {sensor && Number.isFinite(sensor.value) ? (
        <>
          <strong>{sensor.value.toFixed(0)}<span className="unit">{sensor.unit}</span></strong>
          <small>{qualityLabel[quality]} · {sensor.source}{sensor.deviceId ? ` · ${sensor.deviceId}` : ""}{sensor.timestamp ? ` · ${sensor.timestamp}` : ""}</small>
        </>
      ) : (
        <>
          <strong>—</strong>
          <small>нет данных · неизвестно</small>
        </>
      )}
    </div>
  );
}

export function TelemetryView({ ramHistory, vramHistory, cpuTemp, gpuTemp }: {
  ramHistory: number[];
  vramHistory: number[];
  cpuTemp?: TelemetryValue;
  gpuTemp?: TelemetryValue;
}) {
  return (
    <div className="telemetry-panel" data-testid="telemetry-panel">
      <div className="temp-grid">
        <TemperatureCard label="CPU температура" sensor={cpuTemp} />
        <TemperatureCard label="GPU температура" sensor={gpuTemp} />
      </div>
      <ResourceGraph label="RAM" samples={ramHistory} unit="%" />
      <ResourceGraph label="VRAM" samples={vramHistory} unit="%" accent />
      <small className="muted">Температуры показываются только при наличии реального сенсора; иначе «— / нет данных», цифры не выдумываются. Графики строятся по реальным замерам снимка производительности.</small>
    </div>
  );
}

const HISTORY_MAX = 60;
function useHistory(value: number | null): number[] {
  const [history, setHistory] = useState<number[]>([]);
  useEffect(() => {
    if (value === null || !Number.isFinite(value)) return;
    setHistory(prev => (prev.length > 0 && prev[prev.length - 1] === value ? prev : [...prev.slice(-(HISTORY_MAX - 1)), value]));
  }, [value]);
  return history;
}

export function TelemetryPanel({ snapshot, hardware, cpuTemp, gpuTemp }: {
  snapshot: PerformanceSnapshot | null;
  hardware: HardwarePassport | null;
  cpuTemp?: TelemetryValue;
  gpuTemp?: TelemetryValue;
}) {
  const ram = performanceRam(snapshot);
  const vram = performanceVram(snapshot);
  const ramPct = ram && ram.total > 0 ? (ram.used / ram.total) * 100 : ramUsagePercent(hardware);
  const vramPct = vram && vram.total > 0 ? (vram.used / vram.total) * 100 : null;
  const ramHistory = useHistory(ramPct);
  const vramHistory = useHistory(vramPct);
  return <TelemetryView ramHistory={ramHistory} vramHistory={vramHistory} cpuTemp={cpuTemp} gpuTemp={gpuTemp} />;
}
