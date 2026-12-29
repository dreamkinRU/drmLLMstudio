import React from "react";

// Readable SVG area chart over real samples only. Empty input renders an explicit "Нет данных" state.
export function ResourceGraph({ label, samples, unit = "%", accent }: {
  label: string;
  samples: number[];
  unit?: string;
  accent?: boolean;
}) {
  const w = 220, h = 56, pad = 4;
  if (!samples.length || !samples.every(v => Number.isFinite(v))) {
    return (
      <div className="resource-graph empty" data-testid={`resource-graph-${label.toLowerCase()}`}>
        <span className="metric-label">{label}</span>
        <p className="muted">Нет данных</p>
      </div>
    );
  }
  const min = Math.min(...samples), max = Math.max(...samples);
  const range = max - min || 1;
  const step = samples.length > 1 ? (w - pad * 2) / (samples.length - 1) : 0;
  const pts = samples.map((v, i) => [pad + i * step, h - pad - ((v - min) / range) * (h - pad * 2)] as const);
  const line = pts.map((p, i) => (i ? "L" : "M") + p[0].toFixed(1) + "," + p[1].toFixed(1)).join(" ");
  const area = line + ` L${(pad + (samples.length - 1) * step).toFixed(1)},${h - pad} L${pad},${h - pad} Z`;
  const last = samples[samples.length - 1];
  return (
    <figure className={"resource-graph" + (accent ? " accent" : "")} data-testid={`resource-graph-${label.toLowerCase()}`}
      role="img" aria-label={`${label}: ${last.toFixed(1)}${unit}, минимум ${min.toFixed(1)}${unit}, максимум ${max.toFixed(1)}${unit}, ${samples.length} замеров`}>
      <figcaption><span className="metric-label">{label}</span><strong>{last.toFixed(1)}<span className="unit">{unit}</span></strong></figcaption>
      <svg viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none" aria-hidden="true" focusable="false">
        <path className="rg-area" d={area} />
        <path className="rg-line" d={line} />
      </svg>
    </figure>
  );
}
